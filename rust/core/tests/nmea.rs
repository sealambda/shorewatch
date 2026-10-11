//! NMEA (ADR 0038): property tests against a floating-point oracle, and the
//! L76K's sentence stream driving `TagApp` end to end through the accuracy
//! model and the speed-accuracy gate (7.4).
#![allow(
    clippy::arithmetic_side_effects,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use beacon_core::crypto::Keys;
use beacon_core::nmea::{self, Gga, NmeaParser, Sentence};
use beacon_core::params::{NmeaAccuracy, SportProfile, TagConfig};
use beacon_core::state::State;
use beacon_core::tag::{ActionBuf, Event, TagApp};
use beacon_core::{Duration, Instant};
use proptest::prelude::*;
use rand_chacha::ChaCha8Rng;
use rand_core::SeedableRng;

fn line(body: &str) -> Vec<u8> {
    let mut out = vec![0u8; body.len() + 6];
    let n = nmea::write_sentence(body.as_bytes(), &mut out).unwrap();
    out.truncate(n);
    out
}

fn sentences(p: &mut NmeaParser, bytes: &[u8]) -> Vec<Sentence> {
    bytes.iter().filter_map(|&b| p.push(b)).collect()
}

/// `hhmmss.sss` for second `t` of the day.
fn hms(t: u64) -> String {
    let t = t % 86_400;
    format!("{:02}{:02}{:02}.000", t / 3600, t / 60 % 60, t % 60)
}

/// One L76K epoch after `$PCAS03`: GGA then RMC (or the reverse), as it
/// prints them: `ddmm.mmmmm`, speed in knots with two decimals.
fn epoch(t: u64, knots_e2: u32, hdop: &str, status: char, gga_first: bool) -> Vec<u8> {
    let utc = hms(t);
    let quality = i32::from(status == 'A');
    let gga = line(&format!(
        "GNGGA,{utc},4609.00000,N,00921.00000,E,{quality},08,{hdop},300.0,M,48.0,M,,"
    ));
    let mode = if status == 'A' { 'A' } else { 'N' };
    let rmc = line(&format!(
        "GNRMC,{utc},{status},4609.00000,N,00921.00000,E,{}.{:02},90.00,091026,,,{mode},V",
        knots_e2 / 100,
        knots_e2 % 100
    ));
    if gga_first {
        [gga, rmc].concat()
    } else {
        [rmc, gga].concat()
    }
}

/// The firmware's L76K decoder in miniature: the latest GGA, and a solution
/// per RMC.
struct Kit {
    parser: NmeaParser,
    gga: Option<Gga>,
    acc: NmeaAccuracy,
    app: TagApp,
    rng: ChaCha8Rng,
    now: Instant,
    fixes: Vec<beacon_core::tag::Fix>,
}

impl Kit {
    fn new() -> Self {
        Self {
            parser: NmeaParser::default(),
            gga: None,
            acc: NmeaAccuracy::default(),
            app: TagApp::new(
                TagConfig::new(0x42, SportProfile::Wing),
                Keys::derive(&[0x11; 16]),
                0,
            )
            .unwrap(),
            rng: ChaCha8Rng::seed_from_u64(7),
            now: Instant::ZERO,
            fixes: Vec::new(),
        }
    }

    /// One second of receiver output.
    fn second(&mut self, bytes: &[u8]) {
        self.now = self.now + Duration::from_secs(1);
        for s in sentences(&mut self.parser, bytes) {
            match s {
                Sentence::Gga(g) => self.gga = Some(g),
                Sentence::Rmc(r) => {
                    let ev = match r.to_fix(self.gga.as_ref(), &self.acc) {
                        Some(f) => {
                            self.fixes.push(f);
                            Event::Fix(f)
                        }
                        None => Event::NoFix,
                    };
                    let mut out = ActionBuf::new();
                    self.app
                        .handle(self.now, ev, &mut self.rng, &mut out)
                        .unwrap();
                }
                _ => {}
            }
        }
    }

    fn ride(&mut self, secs: u64, knots_e2: u32, hdop: &str, gga_first: bool) {
        for _ in 0..secs {
            let t = 43_200 + self.now.as_millis() / 1000;
            self.second(&epoch(t, knots_e2, hdop, 'A', gga_first));
        }
    }
}

#[test]
fn an_l76k_stream_rides_and_stops_in_either_sentence_order() {
    for gga_first in [true, false] {
        let mut k = Kit::new();
        // 16 knots = 8.2 m/s, HDOP 0.8.
        k.ride(20, 1600, "0.8", gga_first);
        assert_eq!(k.app.state(), State::Riding, "gga_first {gga_first}");
        let f = k.fixes.last().unwrap();
        assert_eq!((f.lat_e7, f.lon_e7), (461_500_000, 93_500_000));
        assert_eq!(
            (f.h_acc_mm, f.speed_mmps, f.speed_acc_mmps),
            (2400, 8231, 160)
        );
        assert_eq!(f.course_e5, 9_000_000);
        k.ride(25, 0, "0.8", gga_first);
        assert_eq!(k.app.state(), State::Stopped, "gga_first {gga_first}");
        assert_eq!(k.parser.errors, 0);
    }
}

#[test]
fn rmc_first_uses_the_previous_epochs_hdop_except_on_the_very_first() {
    let mut k = Kit::new();
    k.ride(2, 1600, "0.8", false);
    assert_eq!(k.fixes[0].h_acc_mm, u32::MAX, "no GGA yet");
    assert_eq!(k.fixes[1].h_acc_mm, 2400);
}

#[test]
fn poor_hdop_drops_speed_samples_so_the_rider_never_rides() {
    // HDOP 6 → speed_acc 1.2 m/s > speed_acc_max (1 m/s): every sample ignored.
    let mut k = Kit::new();
    k.ride(30, 1600, "6.0", true);
    assert_eq!(k.app.state(), State::Idle);
    assert_eq!(k.fixes.last().unwrap().speed_acc_mmps, 1200);
    // HDOP 5 is still accepted.
    let mut k = Kit::new();
    k.ride(30, 1600, "5.0", true);
    assert_eq!(k.app.state(), State::Riding);
}

#[test]
fn without_gga_the_position_is_kept_but_speed_is_not_trusted() {
    let mut k = Kit::new();
    for _ in 0..30 {
        let t = 43_200 + k.now.as_millis() / 1000;
        let both = epoch(t, 1600, "0.8", 'A', true);
        // Keep only the RMC: the second line.
        let rmc_start = both.iter().rposition(|&b| b == b'$').unwrap();
        k.second(&both[rmc_start..]);
    }
    assert_eq!(k.app.state(), State::Idle);
    let f = k.fixes.last().unwrap();
    assert_eq!(
        (f.lat_e7, f.h_acc_mm, f.speed_acc_mmps),
        (461_500_000, u32::MAX, u32::MAX)
    );
}

#[test]
fn a_receiver_without_a_fix_reports_no_fix() {
    let mut k = Kit::new();
    for t in 0..30 {
        k.second(&epoch(t, 0, "99.0", 'V', true));
    }
    assert!(k.fixes.is_empty(), "{:?}", k.fixes);
    assert_eq!(k.app.state(), State::Idle);
}

fn arb_garbage() -> impl Strategy<Value = Vec<u8>> {
    proptest::collection::vec(any::<u8>(), 0..300)
}

proptest! {
    #[test]
    fn parser_never_panics(bytes in arb_garbage()) {
        let mut p = NmeaParser::default();
        let acc = NmeaAccuracy::default();
        let mut gga = None;
        for b in &bytes {
            match p.push(*b) {
                Some(Sentence::Gga(g)) => gga = Some(g),
                Some(Sentence::Rmc(r)) => { let _ = r.to_fix(gga.as_ref(), &acc); }
                _ => {}
            }
        }
    }

    /// The checksum stops random bytes before the field parsers, so take a
    /// valid GGA and RMC, put garbage in one field and checksum the result.
    #[test]
    fn a_garbage_field_never_panics(
        which in 0usize..2,
        field in 1usize..14,
        garbage in "[0-9]{0,6}(\\.[0-9]{0,8})?|[0-9.NSEWAVM+-]{0,12}|[ -#%-)+-~]{0,12}",
    ) {
        let good = [
            "GNGGA,071556.000,3149.29103,N,11706.92916,E,1,21,0.7,75.7,M,-5.0,M,,",
            "GNRMC,120000.000,A,4609.00000,N,00921.00000,E,1.00,90.00,091026,,,A,V",
        ];
        let mut fields: Vec<&str> = good[which].split(',').collect();
        if let Some(f) = fields.get_mut(field) { *f = &garbage; }
        let mut out = [0u8; 96];
        let Ok(n) = nmea::write_sentence(fields.join(",").as_bytes(), &mut out) else {
            return Ok(()); // over the 82-character limit
        };
        let mut p = NmeaParser::default();
        let acc = NmeaAccuracy::default();
        let mut gga = None;
        for s in sentences(&mut p, &out[..n]) {
            match s {
                Sentence::Gga(g) => gga = Some(g),
                Sentence::Rmc(r) => { let _ = r.to_fix(gga.as_ref(), &acc); }
                _ => {}
            }
        }
    }

    #[test]
    fn a_sentence_after_any_garbage_is_parsed(garbage in arb_garbage(), knots_e2 in 0u32..100_000) {
        let mut p = NmeaParser::default();
        let mut stream = garbage;
        let rmc = line(&format!(
            "GNRMC,120000.000,A,4609.00000,N,00921.00000,E,{}.{:02},90.00,091026,,,A,V",
            knots_e2 / 100, knots_e2 % 100
        ));
        stream.extend_from_slice(&rmc);
        let got = sentences(&mut p, &stream);
        match got.last() {
            Some(Sentence::Rmc(r)) => prop_assert_eq!(r.lat_e7, Some(461_500_000)),
            other => prop_assert!(false, "{:?}", other),
        }
    }

    #[test]
    fn rmc_fields_match_a_float_oracle(
        lat_deg in 0u32..90, lat_min_e5 in 0u32..6_000_000, south in any::<bool>(),
        lon_deg in 0u32..180, lon_min_e5 in 0u32..6_000_000, west in any::<bool>(),
        knots_e2 in 0u32..200_000, cog_e2 in 0u32..36_000,
    ) {
        let body = format!(
            "GNRMC,120000.000,A,{lat_deg:02}{:02}.{:05},{},{lon_deg:03}{:02}.{:05},{},{}.{:02},{}.{:02},091026,,,A,V",
            lat_min_e5 / 100_000, lat_min_e5 % 100_000, if south { 'S' } else { 'N' },
            lon_min_e5 / 100_000, lon_min_e5 % 100_000, if west { 'W' } else { 'E' },
            knots_e2 / 100, knots_e2 % 100, cog_e2 / 100, cog_e2 % 100,
        );
        let mut p = NmeaParser::default();
        let r = match sentences(&mut p, &line(&body)).pop() {
            Some(Sentence::Rmc(r)) => r,
            other => return Err(TestCaseError::fail(format!("{body}: {other:?}"))),
        };
        let deg = |d: u32, m_e5: u32, neg: bool| {
            let v = (f64::from(d) + f64::from(m_e5) / 1e5 / 60.0) * 1e7;
            if neg { -v } else { v }
        };
        // Rounded to the nearest 1e-7 degree.
        let lat = f64::from(r.lat_e7.unwrap());
        let lon = f64::from(r.lon_e7.unwrap());
        prop_assert!((lat - deg(lat_deg, lat_min_e5, south)).abs() <= 0.5 + 1e-6, "{body}");
        prop_assert!((lon - deg(lon_deg, lon_min_e5, west)).abs() <= 0.5 + 1e-6, "{body}");
        let mmps = f64::from(knots_e2) / 100.0 * 1852.0 / 3.6;
        prop_assert!((f64::from(r.sog_mmps.unwrap()) - mmps).abs() <= 0.5 + 1e-6, "{body}");
        prop_assert_eq!(r.cog_e5, Some(i32::try_from(cog_e2 * 1000).unwrap()));
    }

    #[test]
    fn written_sentences_parse_back(body in "[A-Z]{2}[A-Z]{3}(,[ -#%-)+-~]{0,8}){0,6}") {
        // Printable bodies without `$` or `*` (the class skips 0x24 and 0x2A).
        let mut out = [0u8; 96];
        let Ok(n) = nmea::write_sentence(body.as_bytes(), &mut out) else {
            prop_assert!(body.len() + 4 > nmea::MAX_LINE);
            return Ok(());
        };
        let mut p = NmeaParser::default();
        let got = sentences(&mut p, &out[..n]);
        // RMC and GGA may be malformed (random fields); anything else parses.
        let address = &body.as_bytes()[2..5];
        if address != b"RMC" && address != b"GGA" {
            prop_assert_eq!(got.len(), 1);
            prop_assert_eq!(p.errors, 0);
        } else {
            prop_assert_eq!(got.len() + p.errors as usize, 1);
        }
    }
}

//! Minimal NMEA 0183 support for the reference kit's Quectel L76K (ADR 0038):
//! a streaming sentence parser that checks the checksum, RMC and GGA decoding
//! into the tag's [`Fix`], and sentence framing for PCAS commands.
//!
//! Integer arithmetic only: no float parsing reaches the firmware, and
//! positions keep their full 1e-7 degree resolution.
//!
//! Formats follow Quectel *L76K&L26K GNSS 协议规范* v1.2 (2021-12-16):
//! 2.1 (sentence structure and checksum), 2.2.1 (RMC), 2.2.2 (GGA) and 2.3
//! (PCAS sentences).

#![deny(clippy::arithmetic_side_effects)] // ADR 0039 #9

use crate::params::NmeaAccuracy;
use crate::tag::Fix;

/// Longest sentence the parser keeps, from `$` through the checksum: the NMEA
/// 0183 limit of 82 characters less the CR LF. Longer lines are dropped whole.
pub const MAX_LINE: usize = 80;

/// Milliseconds in a UTC day.
const DAY_MS: u32 = 86_400_000;

/// A GGA at most this much older than the RMC (by UTC) still describes its
/// solution: the same epoch, or the one before at 1 Hz. This makes the pairing
/// independent of the order in which the receiver sends them.
pub const GGA_MAX_AGE_MS: u32 = 1000;

/// A checksum-verified sentence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sentence {
    Rmc(Rmc),
    Gga(Gga),
    /// `TXT`: boot banners and antenna status.
    Txt,
    /// Any other sentence, by the last three characters of its address
    /// (`GSV`, `GSA`, …).
    Other([u8; 3]),
}

/// Recommended minimum data (2.2.1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rmc {
    /// UTC time of day, ms.
    pub utc_ms: Option<u32>,
    /// Status `A` (valid) or `D` (differential).
    pub status_ok: bool,
    pub lat_e7: Option<i32>,
    pub lon_e7: Option<i32>,
    /// Speed over ground, mm/s.
    pub sog_mmps: Option<u32>,
    /// Course over ground, 1e-5 degrees.
    pub cog_e5: Option<i32>,
    /// Mode indicator (`A`, `D`, `E`, `N`), absent before NMEA 2.3.
    pub mode: Option<u8>,
}

/// Fix data (2.2.2). Only the fields the tag uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Gga {
    /// UTC time of day, ms.
    pub utc_ms: Option<u32>,
    /// 0 invalid, 1 SPS, 2 differential, 6 estimated (dead reckoning).
    pub quality: u8,
    pub num_sv: u8,
    /// Horizontal dilution of precision × 100.
    pub hdop_e2: Option<u32>,
}

impl Rmc {
    /// Status `A`/`D`, mode `A`/`D` when present, and a position. Mode `E` is
    /// a dead-reckoning-only solution and `N` none at all.
    #[must_use]
    pub fn has_fix(&self) -> bool {
        self.status_ok
            && self.mode.is_none_or(|m| matches!(m, b'A' | b'D'))
            && self.lat_e7.is_some()
            && self.lon_e7.is_some()
    }

    /// The tag's view of this solution, or `None` without a valid fix.
    ///
    /// NMEA carries no accuracy, so `h_acc` and `speed_acc` are HDOP times the
    /// [`NmeaAccuracy`] model. HDOP comes from `gga` when it is a valid
    /// solution of the same or the previous epoch ([`GGA_MAX_AGE_MS`]).
    /// Without it, or without a speed, the accuracy is unknown (`u32::MAX`),
    /// so `TagApp` keeps the position but ignores the speed sample.
    #[must_use]
    pub fn to_fix(&self, gga: Option<&Gga>, acc: &NmeaAccuracy) -> Option<Fix> {
        if !self.has_fix() {
            return None;
        }
        let hdop = gga.and_then(|g| self.hdop_from(g));
        let scale = |per_unit: u32| {
            hdop.map_or(u32::MAX, |h| {
                let v = u64::from(h)
                    .saturating_mul(u64::from(per_unit))
                    .saturating_add(50)
                    / 100;
                u32::try_from(v).unwrap_or(u32::MAX)
            })
        };
        Some(Fix {
            lat_e7: self.lat_e7.unwrap_or(0),
            lon_e7: self.lon_e7.unwrap_or(0),
            h_acc_mm: scale(acc.uere_mm),
            speed_mmps: self.sog_mmps.unwrap_or(0),
            speed_acc_mmps: if self.sog_mmps.is_some() {
                scale(acc.speed_uere_mmps)
            } else {
                u32::MAX
            },
            course_e5: self.cog_e5.unwrap_or(0),
        })
    }

    fn hdop_from(&self, g: &Gga) -> Option<u32> {
        let (rmc, gga) = (i64::from(self.utc_ms?), i64::from(g.utc_ms?));
        let age = rmc.saturating_sub(gga).rem_euclid(i64::from(DAY_MS));
        (age <= i64::from(GGA_MAX_AGE_MS) && matches!(g.quality, 1..=5))
            .then_some(g.hdop_e2)
            .flatten()
    }
}

/// Streaming sentence parser: feed bytes, get checksum-verified sentences.
///
/// A `$` always starts a new sentence. A line that is too long, holds a
/// non-printable byte, lacks a valid checksum or has a malformed RMC or GGA
/// field is dropped and counted in `errors`.
#[derive(Clone, Debug)]
pub struct NmeaParser {
    buf: [u8; MAX_LINE],
    len: usize,
    in_line: bool,
    /// Lines dropped since creation.
    pub errors: u32,
}

impl Default for NmeaParser {
    fn default() -> Self {
        Self {
            buf: [0; MAX_LINE],
            len: 0,
            in_line: false,
            errors: 0,
        }
    }
}

impl NmeaParser {
    pub fn push(&mut self, b: u8) -> Option<Sentence> {
        match b {
            b'$' => {
                if self.in_line {
                    self.drop_line();
                }
                self.in_line = true;
                self.len = 0;
                self.store(b);
                None
            }
            b'\r' | b'\n' => {
                if !self.in_line {
                    return None;
                }
                self.in_line = false;
                let s = self.buf.get(..self.len).and_then(parse_line);
                if s.is_none() {
                    self.errors = self.errors.saturating_add(1);
                }
                s
            }
            0x20..=0x7E if self.in_line => {
                self.store(b);
                None
            }
            _ if self.in_line => {
                self.drop_line();
                None
            }
            _ => None,
        }
    }

    fn store(&mut self, b: u8) {
        match self.buf.get_mut(self.len) {
            Some(slot) => {
                *slot = b;
                self.len = self.len.saturating_add(1);
            }
            None => self.drop_line(),
        }
    }

    fn drop_line(&mut self) {
        self.in_line = false;
        self.errors = self.errors.saturating_add(1);
    }
}

/// XOR of every byte between `$` and `*` (2.1).
#[must_use]
pub fn checksum(body: &[u8]) -> u8 {
    body.iter().fold(0, |a, b| a ^ b)
}

/// Frames `body`, the text between `$` and `*`, as `$<body>*<HH>\r\n` into
/// `out` and returns the length. Fails on a body that is too long for one
/// sentence or contains a byte NMEA reserves.
///
/// # Errors
///
/// [`NmeaError::BadBody`] for a body that is too long or holds a reserved byte, and
/// [`NmeaError::BufferTooSmall`] when `out` cannot hold the sentence.
pub fn write_sentence(body: &[u8], out: &mut [u8]) -> Result<usize, NmeaError> {
    if body.len().saturating_add(4) > MAX_LINE
        || body
            .iter()
            .any(|b| !(0x20..=0x7E).contains(b) || matches!(b, b'$' | b'*'))
    {
        return Err(NmeaError::BadBody);
    }
    let total = body.len().saturating_add(6);
    let out = out.get_mut(..total).ok_or(NmeaError::BufferTooSmall)?;
    let (head, rest) = out.split_at_mut(1);
    let (mid, tail) = rest.split_at_mut(body.len());
    head.copy_from_slice(b"$");
    mid.copy_from_slice(body);
    let c = checksum(body);
    tail.copy_from_slice(&[b'*', hex(c >> 4), hex(c & 0x0F), b'\r', b'\n']);
    Ok(total)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NmeaError {
    /// Too long for one sentence, or holds `$`, `*` or a non-printable byte.
    BadBody,
    BufferTooSmall,
}

fn hex(n: u8) -> u8 {
    b"0123456789ABCDEF"
        .get(usize::from(n))
        .copied()
        .unwrap_or(b'0')
}

fn unhex(c: u8) -> Option<u8> {
    char::from(c)
        .to_digit(16)
        .and_then(|d| u8::try_from(d).ok())
}

/// Parses `$<body>*HH` (no CR LF).
fn parse_line(line: &[u8]) -> Option<Sentence> {
    let rest = line.strip_prefix(b"$")?;
    let star = rest.iter().rposition(|&b| b == b'*')?;
    let (body, ck) = rest.split_at(star);
    let &[_, h, l] = ck else { return None };
    if checksum(body) != (unhex(h)? << 4 | unhex(l)?) {
        return None;
    }
    let mut fields = body.split(|&b| b == b',');
    let address = fields.next()?;
    if address.first() == Some(&b'P') {
        return Some(Sentence::Other(last3(address)?));
    }
    match &last3(address)? {
        b"RMC" => parse_rmc(fields).map(Sentence::Rmc),
        b"GGA" => parse_gga(fields).map(Sentence::Gga),
        b"TXT" => Some(Sentence::Txt),
        other => Some(Sentence::Other(*other)),
    }
}

fn last3(address: &[u8]) -> Option<[u8; 3]> {
    let tail = address.get(address.len().checked_sub(3)?..)?;
    <[u8; 3]>::try_from(tail).ok()
}

/// A field that may be empty: `Some(None)` when empty, `None` when malformed.
type Field<T> = Option<Option<T>>;

fn parse_rmc<'a>(mut f: impl Iterator<Item = &'a [u8]>) -> Option<Rmc> {
    let utc_ms = utc(f.next()?)?;
    let status_ok = matches!(f.next()?, b"A" | b"D");
    let lat_e7 = coord(f.next()?, f.next()?, 90, b'N', b'S')?;
    let lon_e7 = coord(f.next()?, f.next()?, 180, b'E', b'W')?;
    let sog_mmps = optional(f.next()?, |s| {
        // knots → mm/s: × 1852 m / 3600 s, from thousandths of a knot.
        let mmps = fixed(s, 3)?.checked_mul(1852)?.checked_add(1800)? / 3600;
        u32::try_from(mmps).ok()
    })?;
    let cog_e5 = optional(f.next()?, |s| {
        let v = fixed(s, 5)?;
        (v < 360 * 100_000).then(|| i32::try_from(v).ok())?
    })?;
    // Date, magnetic variation and its direction are not used.
    for _ in 0..3 {
        f.next()?;
    }
    let mode = match f.next() {
        None | Some([]) => None,
        Some([m]) => Some(*m),
        Some(_) => return None,
    };
    Some(Rmc {
        utc_ms,
        status_ok,
        lat_e7,
        lon_e7,
        sog_mmps,
        cog_e5,
        mode,
    })
}

fn parse_gga<'a>(mut f: impl Iterator<Item = &'a [u8]>) -> Option<Gga> {
    let utc_ms = utc(f.next()?)?;
    // Position: RMC's copy is the one used.
    for _ in 0..4 {
        f.next()?;
    }
    let quality = optional(f.next()?, |s| u8::try_from(fixed(s, 0)?).ok())?.unwrap_or(0);
    let num_sv = optional(f.next()?, |s| u8::try_from(fixed(s, 0)?).ok())?.unwrap_or(0);
    let hdop_e2 = optional(f.next()?, |s| u32::try_from(fixed(s, 2)?).ok())?;
    Some(Gga {
        utc_ms,
        quality,
        num_sv,
        hdop_e2,
    })
}

fn optional<T>(s: &[u8], parse: impl FnOnce(&[u8]) -> Option<T>) -> Field<T> {
    if s.is_empty() {
        Some(None)
    } else {
        parse(s).map(Some)
    }
}

/// An unsigned decimal (`123`, `123.45`, `.5`) scaled by 10^`frac`; extra
/// fractional digits are truncated. `None` for anything else or on overflow.
fn fixed(s: &[u8], frac: u32) -> Option<u64> {
    let (int, dec) = match s.iter().position(|&b| b == b'.') {
        Some(i) => {
            let (int, dot_dec) = s.split_at_checked(i)?;
            (int, dot_dec.get(1..)?)
        }
        None => (s, &[][..]),
    };
    if int.is_empty() && dec.is_empty() {
        return None;
    }
    let mut v: u64 = 0;
    for &d in int {
        v = v.checked_mul(10)?.checked_add(digit(d)?)?;
    }
    let mut taken = 0;
    for &d in dec {
        let d = digit(d)?;
        if taken < frac {
            v = v.checked_mul(10)?.checked_add(d)?;
            taken = taken.saturating_add(1);
        }
    }
    v.checked_mul(10u64.checked_pow(frac.checked_sub(taken)?)?)
}

fn digit(b: u8) -> Option<u64> {
    char::from(b).to_digit(10).map(u64::from)
}

/// `hhmmss.sss` → ms of the UTC day.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "hh < 24, mm < 60, ss < 61 and ms < 1000 are checked first: at most 86,460,999"
)]
fn utc(s: &[u8]) -> Field<u32> {
    optional(s, |s| {
        let v = fixed(s, 3)?;
        let (ms, secs) = (v % 1000, v / 1000);
        let (ss, mm, hh) = (secs % 100, secs / 100 % 100, secs / 10_000);
        if hh >= 24 || mm >= 60 || ss >= 61 {
            return None;
        }
        u32::try_from(((hh * 60 + mm) * 60 + ss) * 1000 + ms).ok()
    })
}

/// `(d)ddmm.mmmm` with its hemisphere → 1e-7 degrees. Both fields empty is
/// no position; one empty, minutes ≥ 60 or beyond `max_deg` is malformed.
fn coord(value: &[u8], hemi: &[u8], max_deg: u64, pos: u8, neg: u8) -> Field<i32> {
    let sign: i32 = match (value.is_empty(), hemi) {
        (true, []) => return Some(None),
        (false, [h]) if *h == pos => 1,
        (false, [h]) if *h == neg => -1,
        _ => return None,
    };
    // ddmm.mmmmmmm × 1e7: degrees above 1e9, minutes × 1e7 below.
    let v = fixed(value, 7)?;
    let (deg, min_e7) = (v / 1_000_000_000, v % 1_000_000_000);
    if min_e7 >= 600_000_000 {
        return None;
    }
    let e7 = deg
        .checked_mul(10_000_000)?
        .checked_add(min_e7.checked_add(30)? / 60)?;
    if e7 > max_deg.checked_mul(10_000_000)? {
        return None;
    }
    Some(Some(sign.checked_mul(i32::try_from(e7).ok()?)?))
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use std::string::String;
    use std::vec::Vec;
    use std::{format, vec};

    fn feed(p: &mut NmeaParser, bytes: &[u8]) -> Vec<Sentence> {
        bytes.iter().filter_map(|&b| p.push(b)).collect()
    }

    fn one(line: &str) -> Option<Sentence> {
        let mut p = NmeaParser::default();
        let mut v = feed(&mut p, line.as_bytes());
        assert!(v.len() <= 1);
        v.pop()
    }

    fn rmc(line: &str) -> Rmc {
        match one(line) {
            Some(Sentence::Rmc(r)) => r,
            other => panic!("{line}: {other:?}"),
        }
    }

    fn gga(line: &str) -> Gga {
        match one(line) {
            Some(Sentence::Gga(g)) => g,
            other => panic!("{line}: {other:?}"),
        }
    }

    /// Builds a line with a correct checksum.
    fn line(body: &str) -> String {
        format!("${body}*{:02X}\r\n", checksum(body.as_bytes()))
    }

    const ACC: NmeaAccuracy = NmeaAccuracy {
        uere_mm: 3000,
        speed_uere_mmps: 200,
    };

    #[test]
    fn quectel_rmc_example() {
        // Quectel 2.2.1, checksum as published.
        let r = rmc("$GNRMC,071556.000,A,3149.29103,N,11706.92916,E,0.00,0.00,250420,,,A,V*09\r\n");
        assert_eq!(r.utc_ms, Some((7 * 3600 + 15 * 60 + 56) * 1000));
        assert!(r.status_ok);
        // 31° 49.29103' = 31.8215171667°; 117° 06.92916' = 117.115486°.
        assert_eq!(r.lat_e7, Some(318_215_172));
        assert_eq!(r.lon_e7, Some(1_171_154_860));
        assert_eq!(r.sog_mmps, Some(0));
        assert_eq!(r.cog_e5, Some(0));
        assert_eq!(r.mode, Some(b'A'));
        assert!(r.has_fix());
    }

    #[test]
    fn quectel_gga_example() {
        // Quectel 2.2.2, checksum as published.
        let g = gga("$GNGGA,071556.000,3149.29103,N,11706.92916,E,1,21,0.7,75.7,M,-5.0,M,,*69\r\n");
        assert_eq!(g.utc_ms, Some((7 * 3600 + 15 * 60 + 56) * 1000));
        assert_eq!(g.quality, 1);
        assert_eq!(g.num_sv, 21);
        assert_eq!(g.hdop_e2, Some(70));
    }

    #[test]
    fn other_quectel_examples_are_classified() {
        // Every example sentence in Quectel 2.2, checksums as published.
        for (l, f) in [
            (
                "$GPGSV,3,1,12,02,49,123,43,05,60,005,43,06,06,127,29,07,05,042,33,0*66",
                *b"GSV",
            ),
            (
                "$BDGSV,4,4,16,32,65,305,41,38,68,046,40,39,59,181,38,41,40,042,38,0*78",
                *b"GSV",
            ),
            ("$GNGSA,A,3,10,13,15,20,,,,,,,,,2.5,2.0,1.5,1*35", *b"GSA"),
            ("$GNVTG,0.00,T,,M,0.00,N,0.00,K,A*23", *b"VTG"),
            (
                "$GNGLL,3149.29103,N,11706.92916,E,071556.000,A,A*45",
                *b"GLL",
            ),
            ("$GNZDA,053712.000,21,10,2021,00,00*49", *b"ZDA"),
        ] {
            assert_eq!(one(&format!("{l}\r\n")), Some(Sentence::Other(f)), "{l}");
        }
        assert_eq!(one("$GPTXT,01,01,02,MA=CASIC*27\r\n"), Some(Sentence::Txt));
        assert_eq!(
            one("$GPTXT,01,01,01,ANTENNA OPEN*25\r\n"),
            Some(Sentence::Txt)
        );
    }

    #[test]
    fn pcas_commands_match_the_published_checksums() {
        // Quectel 2.3 examples, and the PCAS03 Meshtastic sends to the L76K.
        let mut out = [0u8; 64];
        for (body, want) in [
            ("PCAS01,1", "$PCAS01,1*1D\r\n"),
            ("PCAS02,1000", "$PCAS02,1000*2E\r\n"),
            (
                "PCAS03,1,1,1,1,1,1,1,1,0,0,,,0,0",
                "$PCAS03,1,1,1,1,1,1,1,1,0,0,,,0,0*02\r\n",
            ),
            (
                "PCAS03,1,0,0,0,1,0,0,0,0,0,,,0,0",
                "$PCAS03,1,0,0,0,1,0,0,0,0,0,,,0,0*02\r\n",
            ),
            ("PCAS04,3", "$PCAS04,3*1A\r\n"),
            ("PCAS04,7", "$PCAS04,7*1E\r\n"),
            ("PCAS10,0", "$PCAS10,0*1C\r\n"),
        ] {
            let n = write_sentence(body.as_bytes(), &mut out).unwrap();
            assert_eq!(core::str::from_utf8(&out[..n]).unwrap(), want);
            // A proprietary sentence is never taken for RMC or GGA.
            let address = body.split(',').next().unwrap().as_bytes();
            assert_eq!(one(want), Some(Sentence::Other(last3(address).unwrap())));
        }
    }

    #[test]
    fn write_sentence_refuses_bad_bodies_and_small_buffers() {
        let mut out = [0u8; 16];
        assert_eq!(
            write_sentence(b"PCAS04,3", &mut out[..13]),
            Err(NmeaError::BufferTooSmall)
        );
        assert_eq!(write_sentence(b"PCAS04,3", &mut out[..14]), Ok(14));
        for bad in [&b"A*B"[..], b"A$B", b"A\rB", b"A\nB", b"A\x00B", b"A\xC3B"] {
            assert_eq!(write_sentence(bad, &mut out), Err(NmeaError::BadBody));
        }
        let mut big = [0u8; 128];
        assert_eq!(
            write_sentence(&[b'A'; MAX_LINE - 4], &mut big),
            Ok(MAX_LINE + 2)
        );
        assert_eq!(
            write_sentence(&[b'A'; MAX_LINE - 3], &mut big),
            Err(NmeaError::BadBody)
        );
    }

    #[test]
    fn every_talker_is_accepted() {
        for t in ["GP", "GL", "BD", "GN", "GA", "GB"] {
            let body =
                format!("{t}RMC,120000.000,A,4609.00000,N,00921.00000,E,1.00,45.00,091026,,,A,V");
            assert!(rmc(&line(&body)).has_fix(), "{t}");
        }
    }

    #[test]
    fn southern_and_western_hemispheres_are_negative() {
        let r = rmc(&line(
            "GNRMC,000000.000,A,3352.12800,S,15112.39000,W,,,010126,,,A,V",
        ));
        // 33° 52.128' = 33.8688°, 151° 12.39' = 151.2065°.
        assert_eq!(r.lat_e7, Some(-338_688_000));
        assert_eq!(r.lon_e7, Some(-1_512_065_000));
    }

    #[test]
    fn coordinates_at_and_beyond_their_limits() {
        assert_eq!(
            coord(b"9000.00000", b"N", 90, b'N', b'S'),
            Some(Some(900_000_000))
        );
        assert_eq!(
            coord(b"18000.0", b"W", 180, b'E', b'W'),
            Some(Some(-1_800_000_000))
        );
        assert_eq!(coord(b"9000.00001", b"N", 90, b'N', b'S'), None);
        assert_eq!(
            coord(b"4660.00000", b"N", 90, b'N', b'S'),
            None,
            "minutes ≥ 60"
        );
        assert_eq!(
            coord(b"4659.99999", b"N", 90, b'N', b'S'),
            Some(Some(469_999_998))
        );
        assert_eq!(coord(b"", b"", 90, b'N', b'S'), Some(None));
        assert_eq!(coord(b"4609.0", b"", 90, b'N', b'S'), None);
        assert_eq!(coord(b"", b"N", 90, b'N', b'S'), None);
        assert_eq!(
            coord(b"4609.0", b"E", 90, b'N', b'S'),
            None,
            "wrong hemisphere letter"
        );
        assert_eq!(coord(b"4609.0", b"NN", 90, b'N', b'S'), None);
        assert_eq!(coord(b"-4609.0", b"N", 90, b'N', b'S'), None);
        // Fractional digits beyond 1e-7 minutes are truncated, not rejected.
        assert_eq!(
            coord(b"0000.000000065", b"N", 90, b'N', b'S'),
            Some(Some(0))
        );
        // Fewer digits than usual still scale correctly.
        assert_eq!(
            coord(b"4630", b"N", 90, b'N', b'S'),
            Some(Some(465_000_000))
        );
    }

    #[test]
    fn fixed_point_parsing() {
        assert_eq!(fixed(b"0", 3), Some(0));
        assert_eq!(fixed(b"12", 2), Some(1200));
        assert_eq!(fixed(b"12.3", 2), Some(1230));
        assert_eq!(fixed(b"12.345", 2), Some(1234), "truncates");
        assert_eq!(fixed(b".5", 1), Some(5));
        assert_eq!(fixed(b"5.", 1), Some(50));
        for bad in [
            &b""[..],
            b".",
            b"1.2.3",
            b"1,2",
            b"-1",
            b"+1",
            b" 1",
            b"1e3",
        ] {
            assert_eq!(fixed(bad, 2), None, "{:?}", core::str::from_utf8(bad));
        }
        assert_eq!(fixed(b"18446744073709551615", 0), Some(u64::MAX));
        assert_eq!(fixed(b"18446744073709551616", 0), None, "overflow");
        assert_eq!(
            fixed(b"18446744073709551615", 1),
            None,
            "overflow when scaled"
        );
    }

    #[test]
    fn utc_parsing() {
        assert_eq!(utc(b"000000.000"), Some(Some(0)));
        assert_eq!(utc(b"235959.999"), Some(Some(DAY_MS - 1)));
        assert_eq!(utc(b"235960.5"), Some(Some(DAY_MS + 500)), "leap second");
        assert_eq!(
            utc(b"123456"),
            Some(Some(((12 * 60 + 34) * 60 + 56) * 1000))
        );
        assert_eq!(
            utc(b"123456.7"),
            Some(Some(((12 * 60 + 34) * 60 + 56) * 1000 + 700))
        );
        assert_eq!(utc(b""), Some(None));
        for bad in [&b"240000.000"[..], b"126000", b"123461", b"12:34:56"] {
            assert_eq!(utc(bad), None, "{:?}", core::str::from_utf8(bad));
        }
    }

    #[test]
    fn speed_and_course_conversion() {
        // 10 knots = 5.144 m/s; 359.99999° keeps its five decimals.
        let r = rmc(&line(
            "GNRMC,120000.000,A,4609.0,N,00921.0,E,10.00,359.99999,091026,,,A,V",
        ));
        assert_eq!(r.sog_mmps, Some(5144));
        assert_eq!(r.cog_e5, Some(35_999_999));
        // 1 knot rounds to 514 mm/s; 0.001 knot to 1 mm/s.
        assert_eq!(
            rmc(&line("GNRMC,,A,4609.0,N,00921.0,E,1,,,,,A")).sog_mmps,
            Some(514)
        );
        assert_eq!(
            rmc(&line("GNRMC,,A,4609.0,N,00921.0,E,0.001,,,,,A")).sog_mmps,
            Some(1)
        );
        // A course of 360° or more is malformed.
        assert_eq!(one(&line("GNRMC,,A,4609.0,N,00921.0,E,1,360.0,,,,A")), None);
        // A speed beyond u32 mm/s is malformed, also where × 1852 would
        // overflow u64 (13 integer digits, ADR 0039 #9).
        assert_eq!(
            one(&line("GNRMC,,A,4609.0,N,00921.0,E,8350000,,,,,A")),
            None
        );
        assert_eq!(
            one(&line("GNRMC,,A,4609.0,N,00921.0,E,9999999999999.999,,,,,A")),
            None
        );
    }

    #[test]
    fn status_and_mode_decide_the_fix() {
        let base = |status: &str, mode: &str| {
            rmc(&line(&format!(
                "GNRMC,120000.000,{status},4609.0,N,00921.0,E,1.0,0.0,091026,,,{mode},V"
            )))
            .has_fix()
        };
        assert!(base("A", "A"));
        assert!(base("D", "D"));
        assert!(base("A", "D"));
        assert!(!base("V", "A"), "invalid status");
        assert!(!base("V", "N"));
        assert!(!base("A", "E"), "dead reckoning only");
        assert!(!base("A", "N"), "no fix");
        assert!(!base("", "A"));
        // NMEA 2.0 RMC has no mode field: the status alone decides.
        assert!(
            rmc(&line(
                "GPRMC,120000.000,A,4609.0,N,00921.0,E,1.0,0.0,091026,,"
            ))
            .has_fix()
        );
        // An empty position is no fix even with status A.
        assert!(!rmc(&line("GNRMC,120000.000,A,,,,,,,091026,,,A,V")).has_fix());
        // A mode longer than one character is malformed.
        assert_eq!(
            one(&line(
                "GNRMC,120000.000,A,4609.0,N,00921.0,E,1.0,0.0,091026,,,AA,V"
            )),
            None
        );
    }

    #[test]
    fn the_no_fix_output_of_a_cold_receiver_parses() {
        // What the L76K sends before its first fix: empty fields, status V.
        let r = rmc(&line("GNRMC,,V,,,,,,,,,,N,V"));
        assert_eq!(
            r,
            Rmc {
                mode: Some(b'N'),
                ..Rmc::default()
            }
        );
        assert_eq!(r.to_fix(None, &ACC), None);
        let g = gga(&line("GNGGA,,,,,,0,00,25.5,,,,,,"));
        assert_eq!(
            (g.utc_ms, g.quality, g.num_sv, g.hdop_e2),
            (None, 0, 0, Some(2550))
        );
        let g = gga(&line("GNGGA,,,,,,,,,,,,,,"));
        assert_eq!(g, Gga::default());
    }

    #[test]
    fn short_sentences_are_malformed() {
        assert_eq!(one(&line("GNRMC,120000.000,A,4609.0,N")), None);
        assert_eq!(one(&line("GNGGA,120000.000,4609.0,N,00921.0,E,1,08")), None);
        assert_eq!(one(&line("RMC")), None, "an address with no fields");
        assert_eq!(one(&line("MC")), None, "address too short");
        assert_eq!(one(&line("")), None);
    }

    #[test]
    fn fix_with_hdop_from_the_matching_gga() {
        let r = rmc(&line(
            "GNRMC,120001.000,A,4609.0,N,00921.0,E,10.00,90.0,091026,,,A,V",
        ));
        let g = gga(&line(
            "GNGGA,120001.000,4609.0,N,00921.0,E,1,08,0.8,300.0,M,48.0,M,,",
        ));
        let f = r.to_fix(Some(&g), &ACC).unwrap();
        assert_eq!(f.lat_e7, 461_500_000);
        assert_eq!(f.lon_e7, 93_500_000);
        assert_eq!(f.h_acc_mm, 2400, "HDOP 0.8 × 3 m");
        assert_eq!(f.speed_mmps, 5144);
        assert_eq!(f.speed_acc_mmps, 160, "HDOP 0.8 × 0.2 m/s");
        assert_eq!(f.course_e5, 9_000_000);
    }

    #[test]
    fn gga_pairs_with_its_own_or_the_previous_epoch_only() {
        let r = rmc(&line(
            "GNRMC,120001.000,A,4609.0,N,00921.0,E,1.0,0.0,091026,,,A,V",
        ));
        let at = |t: &str| {
            gga(&line(&format!(
                "GNGGA,{t},4609.0,N,00921.0,E,1,08,1.0,,,,,,"
            )))
        };
        let h_acc = |g: &Gga| r.to_fix(Some(g), &ACC).unwrap().h_acc_mm;
        assert_eq!(h_acc(&at("120001.000")), 3000, "same epoch");
        assert_eq!(h_acc(&at("120000.000")), 3000, "previous epoch");
        assert_eq!(h_acc(&at("115959.999")), u32::MAX, "older");
        assert_eq!(h_acc(&at("120001.001")), u32::MAX, "newer than the RMC");
        assert_eq!(h_acc(&at("")), u32::MAX, "no time");
        assert_eq!(r.to_fix(None, &ACC).unwrap().h_acc_mm, u32::MAX, "no GGA");
        // Across midnight.
        let r = rmc(&line(
            "GNRMC,000000.500,A,4609.0,N,00921.0,E,1.0,0.0,091026,,,A,V",
        ));
        let g = gga(&line("GNGGA,235959.500,4609.0,N,00921.0,E,1,08,1.0,,,,,,"));
        assert_eq!(r.to_fix(Some(&g), &ACC).unwrap().h_acc_mm, 3000);
        // An RMC without time cannot be paired.
        let r = rmc(&line("GNRMC,,A,4609.0,N,00921.0,E,1.0,0.0,091026,,,A,V"));
        assert_eq!(
            r.to_fix(Some(&at("120000.000")), &ACC).unwrap().h_acc_mm,
            u32::MAX
        );
    }

    #[test]
    fn gga_without_a_valid_solution_gives_no_hdop() {
        let r = rmc(&line(
            "GNRMC,120001.000,A,4609.0,N,00921.0,E,1.0,0.0,091026,,,A,V",
        ));
        for (q, want) in [(0, u32::MAX), (1, 3000), (2, 3000), (6, u32::MAX)] {
            let g = gga(&line(&format!(
                "GNGGA,120001.000,4609.0,N,00921.0,E,{q},08,1.0,,,,,,"
            )));
            assert_eq!(
                r.to_fix(Some(&g), &ACC).unwrap().h_acc_mm,
                want,
                "quality {q}"
            );
        }
        let g = gga(&line("GNGGA,120001.000,4609.0,N,00921.0,E,1,08,,,,,,,"));
        assert_eq!(
            r.to_fix(Some(&g), &ACC).unwrap().h_acc_mm,
            u32::MAX,
            "empty HDOP"
        );
    }

    #[test]
    fn unknown_speed_has_unknown_accuracy() {
        let r = rmc(&line(
            "GNRMC,120001.000,A,4609.0,N,00921.0,E,,,091026,,,A,V",
        ));
        let g = gga(&line("GNGGA,120001.000,4609.0,N,00921.0,E,1,08,1.0,,,,,,"));
        let f = r.to_fix(Some(&g), &ACC).unwrap();
        assert_eq!(
            (f.speed_mmps, f.speed_acc_mmps, f.course_e5),
            (0, u32::MAX, 0)
        );
        assert_eq!(f.h_acc_mm, 3000);
    }

    #[test]
    fn accuracy_saturates() {
        let r = rmc(&line(
            "GNRMC,120001.000,A,4609.0,N,00921.0,E,1.0,0.0,091026,,,A,V",
        ));
        let g = gga(&line(
            "GNGGA,120001.000,4609.0,N,00921.0,E,1,08,99.99,,,,,,",
        ));
        let huge = NmeaAccuracy {
            uere_mm: u32::MAX,
            speed_uere_mmps: u32::MAX,
        };
        let f = r.to_fix(Some(&g), &huge).unwrap();
        assert_eq!((f.h_acc_mm, f.speed_acc_mmps), (u32::MAX, u32::MAX));
        // Rounding: HDOP 0.01 × 3 m = 30 mm; × 0.2 m/s = 2 mm/s.
        let g = gga(&line("GNGGA,120001.000,4609.0,N,00921.0,E,1,08,0.01,,,,,,"));
        let f = r.to_fix(Some(&g), &ACC).unwrap();
        assert_eq!((f.h_acc_mm, f.speed_acc_mmps), (30, 2));
    }

    #[test]
    fn checksum_is_required_and_checked() {
        let mut p = NmeaParser::default();
        let body = "GNGGA,120001.000,,,,,1,08,1.0,,,,,,";
        let ck = checksum(body.as_bytes());
        assert_eq!(feed(&mut p, line(body).as_bytes()).len(), 1);
        assert_eq!(p.errors, 0);
        let bad_ck = format!("${body}*{:02X}\r\n", ck ^ 1);
        assert_eq!(feed(&mut p, bad_ck.as_bytes()), Vec::<Sentence>::new());
        assert_eq!(p.errors, 1);
        // Lower-case hex is accepted.
        let lower = "$GPGSV,3,2,12,13,79,139,44,15,55,225,44,18,12,314,36,20,44,055,42,0*6c\r\n";
        assert_eq!(
            feed(&mut p, lower.as_bytes()),
            vec![Sentence::Other(*b"GSV")]
        );
        // Missing, short, non-hex and long checksums.
        assert_eq!(
            feed(&mut p, b"$GPTXT,01,01,02,MA=CASIC\r\n"),
            Vec::<Sentence>::new()
        );
        assert_eq!(
            feed(&mut p, b"$GPTXT,01,01,02,MA=CASIC*2\r\n"),
            Vec::<Sentence>::new()
        );
        assert_eq!(
            feed(&mut p, b"$GPTXT,01,01,02,MA=CASIC*2G\r\n"),
            Vec::<Sentence>::new()
        );
        assert_eq!(
            feed(&mut p, b"$GPTXT,01,01,02,MA=CASIC*272\r\n"),
            Vec::<Sentence>::new()
        );
        assert_eq!(p.errors, 5);
    }

    #[test]
    fn lines_end_at_cr_or_lf_and_blank_line_ends_are_ignored() {
        let mut p = NmeaParser::default();
        let s = "$GPTXT,01,01,02,MA=CASIC*27";
        assert_eq!(
            feed(&mut p, format!("{s}\r\n{s}\n{s}\r\r\n\n").as_bytes()).len(),
            3
        );
        assert_eq!(p.errors, 0);
    }

    #[test]
    fn garbage_and_truncation_resync_at_the_next_dollar() {
        let mut p = NmeaParser::default();
        let good = "$GPTXT,01,01,02,MA=CASIC*27\r\n";
        // Noise before, a sentence cut by a new `$`, binary bytes mid-line, and
        // a CASIC binary frame between sentences.
        let mut stream = Vec::new();
        stream.extend_from_slice(b"\x00\xFFjunk*12\r\n");
        stream.extend_from_slice(b"$GNRMC,1200");
        stream.extend_from_slice(good.as_bytes());
        stream.extend_from_slice(b"$GPT\x00XT,01*00\r\n");
        stream.extend_from_slice(&[0xBA, 0xCE, 0x04, 0x00, 0x05, 0x01, 0x06, 0x00]);
        stream.extend_from_slice(good.as_bytes());
        assert_eq!(feed(&mut p, &stream), vec![Sentence::Txt, Sentence::Txt]);
        assert_eq!(p.errors, 2, "the cut sentence and the one with a NUL");
    }

    #[test]
    fn overlong_lines_are_dropped_whole() {
        let mut p = NmeaParser::default();
        let body = format!("GPTXT,01,01,02,{}", "X".repeat(MAX_LINE - 4 - 15));
        let fits = line(&body);
        assert_eq!(fits.len(), MAX_LINE + 2);
        assert_eq!(feed(&mut p, fits.as_bytes()), vec![Sentence::Txt]);
        let long = line(&format!("{body}X"));
        assert_eq!(feed(&mut p, long.as_bytes()), Vec::<Sentence>::new());
        assert_eq!(p.errors, 1);
        // The tail of the long line does not leak into the next sentence.
        assert_eq!(feed(&mut p, fits.as_bytes()), vec![Sentence::Txt]);
        assert_eq!(p.errors, 1);
    }

    #[test]
    fn bytes_outside_a_line_are_ignored() {
        let mut p = NmeaParser::default();
        assert_eq!(
            feed(&mut p, b"\r\n\r\nGNRMC,1,2,3*00\r\n\x00\xFF"),
            Vec::<Sentence>::new()
        );
        // Far more than a line's worth of text between sentences.
        assert_eq!(
            feed(&mut p, "x".repeat(4 * MAX_LINE).as_bytes()),
            Vec::<Sentence>::new()
        );
        assert_eq!(p.errors, 0);
        assert_eq!(
            feed(&mut p, b"$GPTXT,01,01,02,MA=CASIC*27\r\n"),
            vec![Sentence::Txt]
        );
    }

    #[test]
    fn a_corrupted_byte_drops_an_otherwise_valid_sentence() {
        // A UART framing error mid-sentence is not skipped over: the
        // checksum covers what was sent, and this byte was not.
        let mut p = NmeaParser::default();
        for bad in [0x00, 0x7F, 0x80, 0xFF] {
            let mut l = b"$GPTXT,01,01,02,MA=CASIC*27\r\n".to_vec();
            l.insert(10, bad);
            assert!(feed(&mut p, &l).is_empty(), "{bad:#04x}");
        }
        assert_eq!(p.errors, 4);
    }

    #[test]
    fn errors_saturate() {
        let mut p = NmeaParser {
            errors: u32::MAX,
            ..NmeaParser::default()
        };
        feed(&mut p, b"$X*00\r\n");
        assert_eq!(p.errors, u32::MAX);
    }
}

//! Relay and coverage (spec 7.9, 7.10, ADRs 0112, 0113): one test per rule.
//!
//! The rig is a relaying tag R. X is a distressed tag it hears; the station
//! and other relayers are frames built here and fed to R as received.
#![allow(
    clippy::arithmetic_side_effects,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use beacon_core::airtime;
use beacon_core::crypto::Keys;
use beacon_core::frame::{
    self, Decoded, Flags, Frame, FrameBuf, MsgType, Position, Relay, Seen, Shore,
};
use beacon_core::params::{RadioConfig, SportProfile, TagConfig};
use beacon_core::state::{Pattern, Press, State};
use beacon_core::tag::{Action, ActionBuf, Event, RxFrame, TagApp};
use beacon_core::{Duration, Instant};
use rand_chacha::ChaCha8Rng;
use rand_core::SeedableRng;

const R: u32 = 0x00_0042;
const X: u32 = 0x00_0077;
const OTHER: u32 = 0x00_0088;
const STATION: u32 = 0xF0_0001;
const MOBILE: u32 = 0xF1_0001;
const KEY: [u8; 16] = [0x11; 16];

fn keys() -> Keys {
    Keys::derive(&KEY)
}

struct Rig {
    app: TagApp,
    rng: ChaCha8Rng,
    now: Instant,
    /// Every RELAY transmitted: when, the RELAY, its inner frame and airtime.
    relays: Vec<(Instant, Decoded, u32)>,
    buzzes: Vec<(Instant, Pattern)>,
}

impl Rig {
    fn new() -> Self {
        Self::with(TagConfig::new(R, SportProfile::Wing), 1)
    }

    #[expect(
        clippy::large_types_passed_by_value,
        reason = "moved into TagApp::new, which keeps it"
    )]
    fn with(cfg: TagConfig, seed: u64) -> Self {
        Self {
            app: TagApp::new(cfg, keys(), 0).unwrap(),
            rng: ChaCha8Rng::seed_from_u64(seed),
            now: Instant::from_secs(100),
            relays: Vec::new(),
            buzzes: Vec::new(),
        }
    }

    fn handle(&mut self, ev: Event<'_>) {
        let mut out = ActionBuf::new();
        self.app
            .handle(self.now, ev, &mut self.rng, &mut out)
            .unwrap();
        for a in &out {
            match *a {
                Action::Persist(v) => self.app.persisted(v),
                Action::Retain(r) => self.app.retained_written(r),
                Action::Buzz(p) => self.buzzes.push((self.now, p)),
                Action::Transmit {
                    frame,
                    msg_type: MsgType::Relay,
                    airtime_us,
                    ..
                } => {
                    let d = frame::decode_relayed(&keys(), frame.as_slice()).unwrap();
                    self.relays.push((self.now, d, airtime_us));
                }
                _ => {}
            }
        }
    }

    /// Advances to `now + ms`, honouring every deadline on the way.
    fn wait(&mut self, ms: u64) {
        let target = self.now + Duration::from_millis(ms);
        let mut n = 0;
        while let Some(t) = self.app.next_tx_at() {
            if t > target {
                break;
            }
            n += 1;
            assert!(n < 1000, "next_tx_at stuck at {t:?}");
            self.now = t.max(self.now);
            self.handle(Event::Tick);
        }
        self.now = target;
        self.handle(Event::Tick);
    }

    fn hear(&mut self, bytes: &[u8]) {
        self.handle(Event::Rx(RxFrame {
            bytes,
            rssi_dbm_x10: -974,
            snr_db_x10: -45,
        }));
    }

    fn distress_relays(&self) -> usize {
        self.relays
            .iter()
            .filter(|(_, d, _)| d.inner.unwrap().header.msg_type != MsgType::Seen)
            .count()
    }
}

fn pos(state: State, flags: u8) -> Position {
    Position {
        lat: 0x0041_5555,
        lon: 0x0006_aaaa,
        state: state as u8,
        flags: Flags(Flags::FIX_VALID | flags),
        battery: 70,
        ..Position::default()
    }
}

fn enc(f: &Frame) -> Vec<u8> {
    frame::encode(&keys(), f).unwrap().as_slice().to_vec()
}

fn sos(src: u32, seq: u32, flags: u8) -> Vec<u8> {
    enc(&Frame::sos(src, seq, pos(State::Sos, flags)))
}

fn beacon(src: u32, seq: u32, state: State, flags: u8) -> Vec<u8> {
    enc(&Frame::beacon(src, seq, pos(state, flags)))
}

fn seen(from: u32, seq: u32, target: u32, target_seq: u32) -> Vec<u8> {
    let kind = if from == MOBILE { 2 } else { 1 };
    enc(&Frame::seen(
        from,
        seq,
        Seen {
            target_id: target,
            target_seq,
            level: 1,
            responder_kind: kind,
        },
    ))
}

fn relay(by: u32, seq: u32, inner: &[u8]) -> Vec<u8> {
    enc(&Frame::relay(
        by,
        seq,
        Relay {
            hops: 1,
            rssi_dbm: -100,
            snr_db_x4: 0,
            inner: FrameBuf::from_slice(inner).unwrap(),
        },
    ))
}

fn shore(from: u32, period_s: u8) -> Vec<u8> {
    enc(&Frame::shore(
        from,
        1,
        Shore {
            tx_power_dbm: 14,
            period_s,
        },
    ))
}

#[test]
fn relays_an_sos_heard_directly_after_its_rx_window() {
    let mut r = Rig::new();
    let x = sos(X, 10, 0);
    let heard = r.now;
    r.hear(&x);
    r.wait(4000);
    assert_eq!(r.relays.len(), 1);
    let (at, d, airtime_us) = &r.relays[0];
    let delay = at.saturating_since(heard).as_millis();
    assert!((1500..3500).contains(&delay), "{delay} ms");
    let body = d.frame.relay_body().unwrap();
    assert_eq!(d.frame.header.src_id, R, "the relayer's own header");
    assert_eq!(body.hops, 1);
    assert_eq!(
        body.inner.as_slice(),
        &x[..],
        "the inner frame byte for byte"
    );
    assert_eq!((body.rssi_dbm, body.snr_db_x4), (-97, -18));
    // 39 bytes, 82.2 ms at SF7 (6.7), charged to the duty ledger.
    let want = airtime::airtime_us(&RadioConfig::tag_v0().modulation(), 39);
    assert_eq!(*airtime_us, want);
    assert!((82_000..82_500).contains(airtime_us), "{airtime_us}");
    assert_eq!(r.app.relay_stats().distress_sent, 1);
}

#[test]
fn relays_an_alert_beacon_but_no_other_beacon() {
    let mut r = Rig::new();
    for (seq, state) in [
        (1, State::Idle),
        (2, State::Riding),
        (3, State::Stopped),
        (4, State::PreAlert),
    ] {
        r.hear(&beacon(X, seq, state, 0));
        r.wait(5000);
    }
    assert_eq!(r.relays.len(), 0, "never other BEACONs, never PRE_ALERT");
    r.hear(&beacon(X, 5, State::Alert, 0));
    r.wait(5000);
    assert_eq!(r.relays.len(), 1);
}

#[test]
fn never_relays_station_or_mobile_frames_or_its_own() {
    let mut r = Rig::new();
    // An SOS-typed frame from a station or mobile ID is not a tag's distress.
    r.hear(&sos(0xF0_0002, 1, 0));
    r.hear(&sos(MOBILE, 1, 0));
    // Its own SOS, heard back through someone's RELAY or an echo.
    r.hear(&sos(R, 1, 0));
    r.wait(5000);
    assert_eq!(r.relays.len(), 0);
}

#[test]
fn a_tag_in_distress_itself_does_not_relay() {
    let mut r = Rig::new();
    r.handle(Event::Button(Press::Hold3s));
    assert_eq!(r.app.state(), State::Sos);
    r.hear(&sos(X, 10, 0));
    r.wait(5000);
    assert_eq!(r.relays.len(), 0);
}

#[test]
fn entering_sos_drops_a_pending_relay() {
    let mut r = Rig::new();
    r.hear(&sos(X, 10, 0));
    r.wait(500);
    r.handle(Event::Button(Press::Hold3s));
    r.wait(5000);
    assert_eq!(r.relays.len(), 0, "its own frames come first");
}

#[test]
fn below_critical_battery_the_tag_does_not_relay() {
    let mut r = Rig::new();
    r.handle(Event::Battery { percent: 4 });
    assert!(!r.app.rx_continuous());
    r.hear(&sos(X, 10, 0));
    r.wait(5000);
    assert_eq!(r.relays.len(), 0);
    // At the threshold, or unknown, it listens and relays.
    for pct in [5, 255] {
        let mut r = Rig::new();
        r.handle(Event::Battery { percent: pct });
        assert!(r.app.rx_continuous());
        r.hear(&sos(X, 10, 0));
        r.wait(5000);
        assert_eq!(r.relays.len(), 1, "battery {pct}");
    }
}

#[test]
fn an_acknowledged_source_is_not_relayed() {
    // X's frames carry seen_received.
    let mut r = Rig::new();
    r.hear(&sos(X, 10, Flags::SEEN_RECEIVED));
    r.wait(5000);
    assert_eq!(r.relays.len(), 0);
    // A SEEN for X, from the station or a mobile responder, holds relays for
    // relay_ack_hold (30 s).
    for from in [STATION, MOBILE] {
        let mut r = Rig::new();
        r.hear(&seen(from, 1, X, 9));
        r.hear(&sos(X, 10, 0));
        r.wait(5000);
        r.hear(&sos(X, 11, 0));
        r.wait(20_000);
        assert_eq!(r.relays.len(), 0, "held after a SEEN from {from:#x}");
        r.wait(6000);
        r.hear(&sos(X, 16, 0));
        r.wait(4000);
        assert_eq!(r.relays.len(), 1, "relays again after the hold");
    }
}

#[test]
fn a_seen_from_a_tag_id_does_not_acknowledge() {
    let mut r = Rig::new();
    r.hear(&seen(OTHER, 1, X, 9));
    r.hear(&sos(X, 10, 0));
    r.wait(5000);
    assert_eq!(r.relays.len(), 1);
}

#[test]
fn suppressed_by_another_relay_a_seen_or_an_acknowledged_frame() {
    // Each before R's own relay is due (at least 1.5 s after X's frame).
    let cases: [(&str, Vec<u8>); 3] = [
        ("RELAY of the same frame", relay(OTHER, 5, &sos(X, 10, 0))),
        ("SEEN for X", seen(STATION, 1, X, 10)),
        ("X with seen_received", sos(X, 11, Flags::SEEN_RECEIVED)),
    ];
    for (what, cancel) in cases {
        let mut r = Rig::new();
        r.hear(&sos(X, 10, 0));
        r.wait(1000);
        r.hear(&cancel);
        r.wait(5000);
        assert_eq!(r.relays.len(), 0, "{what}");
        assert_eq!(r.app.relay_stats().suppressed, 1, "{what}");
    }
    // A RELAY of another frame of X does not cancel this one.
    let mut r = Rig::new();
    r.hear(&sos(X, 10, 0));
    r.wait(1000);
    r.hear(&relay(OTHER, 5, &sos(X, 9, 0)));
    r.wait(5000);
    assert_eq!(r.relays.len(), 1);
}

#[test]
fn covered_relayers_draw_from_the_first_half_of_the_backoff() {
    // 7.9: X's RX window closes at +1500 ms; covered tags then wait
    // [0, 1 s), others [1 s, 2 s).
    for seed in 0..40 {
        for covered in [false, true] {
            let mut r = Rig::with(TagConfig::new(R, SportProfile::Wing), seed);
            if covered {
                r.hear(&shore(STATION, 60));
                assert!(r.app.covered(r.now));
            }
            let heard = r.now;
            r.hear(&sos(X, 10, 0));
            r.wait(4000);
            let delay = r.relays[0].0.saturating_since(heard).as_millis();
            let want = if covered { 1500..2500 } else { 2500..3500 };
            assert!(
                want.contains(&delay),
                "seed {seed} covered {covered}: {delay}"
            );
        }
    }
}

#[test]
fn at_most_one_relay_of_a_source_per_min_interval() {
    let mut r = Rig::new();
    // X in SOS sends every 5 s for a minute.
    for k in 0..12 {
        r.hear(&sos(X, 10 + k, 0));
        r.wait(5000);
    }
    // The first relay waits ~2.5 s after its frame, so with X at 5 s the
    // next frame 15 s after it comes 20 s later: frames 0, 20 and 40 s.
    let n = r.distress_relays();
    assert_eq!(n, 3, "{n} relays in 60 s at one per 15 s");
    let times: Vec<_> = r.relays.iter().map(|(t, ..)| t.as_millis()).collect();
    assert!(times.windows(2).all(|w| w[1] - w[0] >= 15_000), "{times:?}");
}

#[test]
fn a_relay_the_duty_ledger_refuses_is_dropped_not_deferred() {
    let mut cfg = TagConfig::new(R, SportProfile::Wing);
    cfg.sched.duty_budget = Duration::from_millis(50);
    let mut r = Rig::with(cfg, 1);
    r.hear(&sos(X, 10, 0));
    r.wait(60_000);
    assert_eq!(r.relays.len(), 0);
    assert_eq!(r.app.relay_stats().dropped_duty, 1);
    assert_eq!(
        r.app.next_tx_at(),
        r.app.next_tx_at().filter(|t| *t > r.now)
    );
}

#[test]
fn a_relayed_frame_is_never_relayed_again() {
    // relay_hop_limit 1: a tag that hears X only through a RELAY stays quiet.
    let mut r = Rig::new();
    r.hear(&relay(OTHER, 5, &sos(X, 10, 0)));
    r.wait(10_000);
    assert_eq!(r.relays.len(), 0);
}

/// R relays X's SOS, then hears the station's SEEN for X.
fn after_relay_and_station_seen() -> Rig {
    let mut r = Rig::new();
    r.hear(&sos(X, 10, 0));
    r.wait(3600);
    assert_eq!(r.relays.len(), 1);
    r.wait(400);
    r.hear(&seen(STATION, 7, X, 10));
    r
}

#[test]
fn passes_the_seen_back_in_the_relay_slot_after_x_next_frame() {
    let mut r = after_relay_and_station_seen();
    let station_seen = seen(STATION, 7, X, 10);
    r.wait(1000);
    let heard = r.now;
    r.hear(&sos(X, 11, 0));
    r.wait(3000);
    assert_eq!(r.relays.len(), 2);
    let (at, d, airtime_us) = &r.relays[1];
    let delay = at.saturating_since(heard).as_millis();
    assert!((1250..=1350).contains(&delay), "{delay} ms, +1300 ± 50");
    assert_eq!(
        d.frame.relay_body().unwrap().inner.as_slice(),
        &station_seen[..]
    );
    assert_eq!(d.inner.unwrap().header.src_id, STATION);
    // 33 bytes, 71.9 ms at SF7 (6.7).
    assert!((71_700..72_200).contains(airtime_us), "{airtime_us}");
    assert_eq!(r.app.relay_stats().seen_sent, 1);
    // Once: X's next frame gets nothing more, and the ack hold stops relays.
    r.hear(&sos(X, 12, 0));
    r.wait(5000);
    assert_eq!(r.relays.len(), 2);
}

#[test]
fn no_seen_back_when_x_already_has_it_or_stays_silent() {
    let mut r = after_relay_and_station_seen();
    r.wait(1000);
    r.hear(&sos(X, 11, Flags::SEEN_RECEIVED));
    r.wait(5000);
    assert_eq!(r.relays.len(), 1, "X's frame carries seen_received");

    let mut r = after_relay_and_station_seen();
    r.wait(31_000);
    r.hear(&sos(X, 11, 0));
    r.wait(5000);
    assert!(
        r.relays
            .iter()
            .all(|(_, d, _)| d.inner.unwrap().header.msg_type == MsgType::Sos),
        "X silent for relay_ack_hold: no SEEN passed back"
    );
}

#[test]
fn only_the_relayer_the_station_answered_passes_the_seen_back() {
    // 7.9: the SEEN answers X's frame 10, which this tag relayed. A SEEN
    // for X's frame 11, relayed by someone else, is not this tag's to pass
    // back: in the fixed slot the copies would collide at X.
    let mut r = Rig::new();
    r.hear(&sos(X, 10, 0));
    r.wait(3600);
    assert_eq!(r.relays.len(), 1);
    r.wait(400);
    r.hear(&seen(STATION, 7, X, 11));
    r.wait(1000);
    r.hear(&sos(X, 12, 0));
    r.wait(5000);
    assert_eq!(
        r.relays.len(),
        1,
        "no pass-back for another relayer's frame"
    );
    assert_eq!(r.app.relay_stats().seen_sent, 0);
}

#[test]
fn a_seen_heard_without_relaying_x_is_not_passed_back() {
    let mut r = Rig::new();
    r.hear(&seen(STATION, 7, X, 10));
    r.wait(1000);
    r.hear(&sos(X, 11, 0));
    r.wait(5000);
    assert_eq!(r.relays.len(), 0);
}

#[test]
fn a_seen_heard_inside_a_relay_is_not_passed_back_but_acknowledges() {
    let mut r = Rig::new();
    r.hear(&sos(X, 10, 0));
    r.wait(3600);
    assert_eq!(r.relays.len(), 1);
    r.hear(&relay(OTHER, 3, &seen(STATION, 7, X, 10)));
    r.wait(1000);
    r.hear(&sos(X, 11, 0));
    r.wait(5000);
    assert_eq!(r.relays.len(), 1, "no pass-back, and the ack hold holds");
}

#[test]
fn the_rider_hears_nearby_distress_at_most_every_minute() {
    let mut r = Rig::new();
    for k in 0..30 {
        r.hear(&sos(X, 10 + k, 0));
        r.wait(5000);
    }
    let buzz: Vec<_> = r
        .buzzes
        .iter()
        .filter(|(_, p)| *p == Pattern::NearbyDistress)
        .map(|(t, _)| t.as_millis())
        .collect();
    assert!(r.distress_relays() >= 8);
    assert!((2..=3).contains(&buzz.len()), "{buzz:?}");
    assert!(buzz.windows(2).all(|w| w[1] - w[0] >= 60_000), "{buzz:?}");
    // The relaying tag never changes its own state or flags.
    assert_eq!(r.app.state(), State::Idle);
    assert!(!r.app.position(r.now).flags.seen_received());
}

#[test]
fn tracks_at_most_four_sources() {
    let mut r = Rig::new();
    for k in 0..5 {
        r.hear(&sos(0x100 + k, 1, 0));
    }
    r.wait(10_000);
    assert_eq!(r.relays.len(), 4);
    assert_eq!(r.app.relay_stats().sources_ignored, 1);
    let mut relaying: Vec<u32> = r.app.relaying().collect();
    relaying.sort_unstable();
    assert_eq!(relaying, [0x100, 0x101, 0x102, 0x103]);
}

#[test]
fn a_source_that_ends_its_emergency_is_forgotten() {
    let mut r = Rig::new();
    r.hear(&sos(X, 10, 0));
    r.wait(500);
    r.hear(&beacon(X, 11, State::Stopped, 0));
    r.wait(5000);
    assert_eq!(r.relays.len(), 0, "the pending relay is cancelled");
    assert_eq!(r.app.relaying().count(), 0);
}

/// X's own view: SEENs inside a RELAY (7.8).
mod distressed_tag {
    use super::*;

    fn in_sos() -> (Rig, u32) {
        let mut r = Rig::new();
        r.handle(Event::Button(Press::Hold3s));
        let seq = r.app.seq() - 1;
        (r, seq)
    }

    fn accepted(r: &mut Rig, bytes: &[u8]) -> bool {
        let mut out = ActionBuf::new();
        r.app
            .handle(
                r.now,
                Event::Rx(RxFrame {
                    bytes,
                    rssi_dbm_x10: -1000,
                    snr_db_x10: 0,
                }),
                &mut r.rng,
                &mut out,
            )
            .unwrap();
        out.iter().any(|a| matches!(a, Action::SeenAccepted { .. }))
    }

    #[test]
    fn accepts_a_station_seen_carried_in_a_relay() {
        let (mut r, seq) = in_sos();
        assert!(accepted(
            &mut r,
            &relay(OTHER, 3, &seen(STATION, 7, R, seq))
        ));
        assert!(r.app.machine().seen_received());
        // The same SEEN again, directly or relayed, is a replay.
        assert!(!accepted(&mut r, &seen(STATION, 7, R, seq)));
        assert!(!accepted(
            &mut r,
            &relay(0x99, 4, &seen(STATION, 7, R, seq))
        ));
    }

    #[test]
    fn rejects_a_relayed_seen_from_a_tag_id() {
        let (mut r, seq) = in_sos();
        assert!(!accepted(
            &mut r,
            &relay(OTHER, 3, &seen(0x00_0055, 7, R, seq))
        ));
        assert!(!r.app.machine().seen_received());
    }
}

#[test]
fn covered_while_a_shore_was_heard_within_three_periods() {
    let mut r = Rig::new();
    assert!(!r.app.covered(r.now));
    r.hear(&shore(STATION, 60));
    let s = *r.app.shore().unwrap();
    assert_eq!(
        (s.station_id, s.tx_power_dbm, s.period_s),
        (STATION, 14, 60)
    );
    assert_eq!(s.rssi_dbm_x10, -974);
    r.wait(180_000);
    assert!(r.app.covered(r.now), "exactly 3 × period_s");
    r.wait(1);
    assert!(!r.app.covered(r.now));
    // Only a shore-station ID counts.
    let mut r = Rig::new();
    r.hear(&shore(MOBILE, 60));
    r.hear(&shore(OTHER, 60));
    assert!(r.app.shore().is_none());
}

//! `TagApp` behaviour: scheduling, sequence persistence, RX windows, SEEN
//! handling and the flags carried on air.
#![allow(
    clippy::arithmetic_side_effects,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use beacon_core::crypto::Keys;
use beacon_core::frame::{self, Frame, MsgType, SEQ_LIMIT, Seen, SeenLevel};
use beacon_core::geo::Circle;
use beacon_core::params::{SportProfile, TagConfig};
use beacon_core::state::{Cause, Pattern, Press, Reason, Retained, Start, State};
use beacon_core::tag::{
    Action, ActionBuf, Event, Fix, RxFrame, SEQ_RESERVE_STEP, SeqReserve, TagApp,
};
use beacon_core::{CoreError, Duration, Instant};
use rand_chacha::ChaCha8Rng;
use rand_core::SeedableRng;

const TAG: u32 = 0x00_0042;
const STATION: u32 = 0xF0_0001;
const KEY: [u8; 16] = [0x11; 16];

fn keys() -> Keys {
    Keys::derive(&KEY)
}

fn fix(speed_mmps: u32) -> Fix {
    Fix {
        lat_e7: 461_500_000,
        lon_e7: 93_500_000,
        h_acc_mm: 2400,
        speed_mmps,
        speed_acc_mmps: 300,
        course_e5: 90 * 100_000,
    }
}

struct Rig {
    app: TagApp,
    rng: ChaCha8Rng,
    now: Instant,
    tx: Vec<(Instant, Frame, MsgType)>,
    actions: Vec<(Instant, Action)>,
    /// Whether `Persist` writes succeed (and are confirmed to the app).
    flash_ok: bool,
}

impl Rig {
    fn new() -> Self {
        Self::with(TagConfig::new(TAG, SportProfile::Wing), 0)
    }

    #[expect(
        clippy::large_types_passed_by_value,
        reason = "moved into TagApp::new, which keeps it"
    )]
    fn with(cfg: TagConfig, seq_reserved: u32) -> Self {
        Self {
            app: TagApp::new(cfg, keys(), seq_reserved).unwrap(),
            rng: ChaCha8Rng::seed_from_u64(7),
            now: Instant::ZERO,
            tx: Vec::new(),
            actions: Vec::new(),
            flash_ok: true,
        }
    }

    fn handle(&mut self, ev: Event<'_>) -> Result<Vec<Action>, CoreError> {
        let mut out = ActionBuf::new();
        let r = self.app.handle(self.now, ev, &mut self.rng, &mut out);
        let v: Vec<Action> = out.iter().copied().collect();
        for a in &v {
            self.actions.push((self.now, *a));
            if self.flash_ok {
                match a {
                    Action::Persist(v) => self.app.persisted(*v),
                    Action::Retain(r) => self.app.retained_written(*r),
                    _ => {}
                }
            }
            if let Action::Transmit {
                frame, msg_type, ..
            } = a
            {
                let f = frame::decode(&keys(), frame.as_slice()).unwrap();
                self.tx.push((self.now, f, *msg_type));
            }
        }
        r.map(|()| v)
    }

    /// Advances one second, feeding a GNSS fix (or none) and honouring TX deadlines.
    fn second(&mut self, ev: Event<'_>) -> Vec<Action> {
        let target = self.now + Duration::from_secs(1);
        let mut all = Vec::new();
        // Bounded so a schedule that stops advancing fails instead of hanging.
        let mut deadlines = 0;
        while let Some(t) = self.app.next_tx_at() {
            if t >= target || t < self.now {
                break;
            }
            deadlines += 1;
            assert!(deadlines <= 100, "next_tx_at stuck at {t:?}");
            self.now = t;
            all.extend(self.handle(Event::Tick).unwrap());
        }
        self.now = target;
        all.extend(self.handle(ev).unwrap());
        all
    }

    fn run(&mut self, secs: u64, speed: Option<u32>) {
        for _ in 0..secs {
            match speed {
                Some(s) => self.second(Event::Fix(fix(s))),
                None => self.second(Event::NoFix),
            };
        }
    }

    fn last_tx(&self) -> &(Instant, Frame, MsgType) {
        self.tx.last().unwrap()
    }
}

fn rx(bytes: &[u8]) -> Event<'_> {
    Event::Rx(RxFrame {
        bytes,
        rssi_dbm_x10: -900,
        snr_db_x10: 50,
    })
}

fn seen_frame(seq: u32, target_seq: u32, level: u8) -> Vec<u8> {
    let f = Frame::seen(
        STATION,
        seq,
        Seen {
            target_id: TAG,
            target_seq,
            level,
            responder_kind: 1,
        },
    );
    frame::encode(&keys(), &f).unwrap().as_slice().to_vec()
}

#[test]
fn rejects_non_tag_ids() {
    let cfg = TagConfig::new(STATION, SportProfile::Wing);
    assert_eq!(
        TagApp::new(cfg, keys(), 0).err(),
        Some(CoreError::InvalidConfig)
    );
}

#[test]
fn first_transmission_persists_reserve_first_and_uses_idle_interval() {
    let mut r = Rig::with(TagConfig::new(TAG, SportProfile::Wing), 5000);
    r.run(31, Some(0));
    let first_tx = r
        .actions
        .iter()
        .position(|(_, a)| matches!(a, Action::Transmit { .. }))
        .unwrap();
    assert!(first_tx > 0);
    assert_eq!(
        r.actions[first_tx - 1].1,
        Action::Persist(SeqReserve(5000 + SEQ_RESERVE_STEP)),
        "persist before the first transmission (6.5)"
    );
    assert_eq!(r.tx[0].1.header.seq, 5000);
    r.run(120, Some(0));
    let gaps: Vec<u64> =
        r.tx.windows(2)
            .map(|w| (w[1].0 - w[0].0).as_secs())
            .collect();
    assert!(
        gaps.iter().all(|g| (27..=33).contains(g)),
        "IDLE ≈ 30 s ±10%: {gaps:?}"
    );
}

#[test]
fn persists_again_when_seq_reaches_reserve() {
    let mut cfg = TagConfig::new(TAG, SportProfile::Wing);
    cfg.test_mode = true; // 2 s interval to burn through seqs quickly
    let mut r = Rig::with(cfg, 0);
    r.run(2200, Some(0));
    let persists: Vec<u32> = r
        .actions
        .iter()
        .filter_map(|(_, a)| match a {
            Action::Persist(SeqReserve(v)) => Some(*v),
            _ => None,
        })
        .collect();
    let steps = u32::try_from(r.tx.len())
        .unwrap()
        .div_ceil(SEQ_RESERVE_STEP);
    assert!(steps >= 3, "{steps}");
    let want: Vec<u32> = (1..=steps).map(|k| k * SEQ_RESERVE_STEP).collect();
    assert_eq!(persists, want, "one write per step, none in between");
    assert!(
        r.tx.iter()
            .all(|(_, f, _)| f.position_body().unwrap().flags.test_mode())
    );
}

#[test]
fn stops_at_seq_exhaustion() {
    let mut r = Rig::with(TagConfig::new(TAG, SportProfile::Wing), SEQ_LIMIT - 1);
    r.handle(Event::Button(Press::Hold3s)).unwrap();
    assert_eq!(r.last_tx().1.header.seq, SEQ_LIMIT - 1);
    r.now = r.now + Duration::from_secs(6);
    assert_eq!(r.handle(Event::Tick), Err(CoreError::SeqExhausted));
    assert_eq!(r.tx.len(), 1);
}

#[test]
fn sos_transmits_immediately_and_opens_rx_window() {
    let mut r = Rig::new();
    r.run(5, Some(0));
    let acts = r.handle(Event::Button(Press::Hold3s)).unwrap();
    assert!(acts.contains(&Action::Buzz(Pattern::SosSent)));
    let (t, f, ty) = *r.last_tx();
    assert_eq!((t, ty), (r.now, MsgType::Sos));
    assert_eq!(f.position_body().unwrap().state, State::Sos as u8);
    let end = r.now + Duration::from_millis(62);
    let acts = r.handle(Event::TxDone { end }).unwrap();
    assert!(acts.contains(&Action::OpenRx {
        from: end + Duration::from_millis(200),
        until: end + Duration::from_millis(1500),
    }));
    // SOS beacons every 5 s ±10%.
    r.run(60, Some(0));
    let sos: Vec<_> = r.tx.iter().filter(|x| x.2 == MsgType::Sos).collect();
    assert!((11..=14).contains(&sos.len()), "{}", sos.len());
}

#[test]
fn no_rx_window_outside_emergency() {
    let mut r = Rig::new();
    r.run(40, Some(0));
    let acts = r.handle(Event::TxDone { end: r.now }).unwrap();
    assert!(!acts.iter().any(|a| matches!(a, Action::OpenRx { .. })));
}

#[test]
fn seen_level_2_reaches_the_frame_flags() {
    let mut r = Rig::new();
    r.run(3, Some(0));
    r.handle(Event::Button(Press::Hold3s)).unwrap();
    let sos_seq = r.last_tx().1.header.seq;
    let bytes = seen_frame(1, sos_seq, 2);
    let acts = r.handle(rx(&bytes)).unwrap();
    assert!(acts.contains(&Action::SeenAccepted {
        level: SeenLevel::ResponderComing,
        from_id: STATION
    }));
    assert!(acts.contains(&Action::Buzz(Pattern::ResponderComing)));
    // Replay of the same SEEN is rejected.
    let acts = r.handle(rx(&bytes)).unwrap();
    assert!(acts.is_empty(), "{acts:?}");
    r.run(6, Some(0));
    let flags = r.last_tx().1.position_body().unwrap().flags;
    assert!(flags.seen_received() && flags.responder_coming());
    assert_eq!(
        r.app.state(),
        State::Sos,
        "keeps transmitting at the SOS rate"
    );
}

#[test]
fn seen_level_3_resolves_sos() {
    let mut r = Rig::new();
    r.run(3, Some(0));
    r.handle(Event::Button(Press::Hold3s)).unwrap();
    let seq = r.last_tx().1.header.seq;
    let bytes = seen_frame(1, seq, 3);
    r.handle(rx(&bytes)).unwrap();
    assert_eq!(r.app.state(), State::Stopped);
    // The next frames tell the station who ended it (ADR 0122).
    r.run(20, Some(0));
    assert!(
        r.last_tx()
            .1
            .position_body()
            .unwrap()
            .flags
            .resolved_remotely()
    );
}

fn sos_times(r: &Rig) -> Vec<Instant> {
    r.tx.iter()
        .filter(|x| x.2 == MsgType::Sos)
        .map(|x| x.0)
        .collect()
}

fn gap_ms(a: Instant, b: Instant) -> u64 {
    b.saturating_since(a).as_millis()
}

#[test]
fn the_first_sos_frame_repeats_once_after_its_rx_window() {
    // ADR 0122: start + 62 ms airtime + 1500 ms window + up to 1 s, then the
    // 5 s interval.
    let mut r = Rig::new();
    r.run(3, Some(0));
    r.handle(Event::Button(Press::Hold3s)).unwrap();
    r.run(12, Some(0));
    let sos = sos_times(&r);
    assert!((1562..=2562).contains(&gap_ms(sos[0], sos[1])), "{sos:?}");
    assert!((4500..=5500).contains(&gap_ms(sos[1], sos[2])), "{sos:?}");
}

#[test]
fn without_spread_the_repeat_starts_as_the_rx_window_closes() {
    // 62 ms of airtime plus the 1500 ms window, to the millisecond.
    let mut cfg = TagConfig::new(TAG, SportProfile::Wing);
    cfg.sched.emergency_repeat_spread = Duration::ZERO;
    let mut r = Rig::with(cfg, 0);
    r.run(3, Some(0));
    r.handle(Event::Button(Press::Hold3s)).unwrap();
    r.run(4, Some(0));
    let sos = sos_times(&r);
    assert_eq!(gap_ms(sos[0], sos[1]), 1562, "{sos:?}");
}

#[test]
fn an_acknowledged_first_sos_frame_is_not_repeated() {
    let mut r = Rig::new();
    r.run(3, Some(0));
    r.handle(Event::Button(Press::Hold3s)).unwrap();
    let seq = r.last_tx().1.header.seq;
    r.handle(rx(&seen_frame(1, seq, 1))).unwrap();
    r.run(8, Some(0));
    let sos = sos_times(&r);
    assert!((4500..=5500).contains(&gap_ms(sos[0], sos[1])), "{sos:?}");
}

#[test]
fn a_cancel_frame_is_not_repeated() {
    let mut r = Rig::new();
    r.run(3, Some(0));
    r.handle(Event::Button(Press::Hold3s)).unwrap();
    r.run(11, Some(0));
    r.handle(Event::Button(Press::Hold10s)).unwrap();
    let (cancel, _, ty) = *r.last_tx();
    assert_eq!((cancel, ty), (r.now, MsgType::Beacon));
    r.run(10, Some(0));
    assert_eq!(r.last_tx().0, cancel, "STOPPED waits its 15 s interval");
}

#[test]
fn seen_for_others_or_stale_frames_is_rejected() {
    let mut r = Rig::new();
    r.run(3, Some(0));
    r.handle(Event::Button(Press::Hold3s)).unwrap();
    let seq = r.last_tx().1.header.seq;
    // Future seq (not sent yet).
    let b = seen_frame(1, seq + 1, 2);
    let acts = r.handle(rx(&b)).unwrap();
    assert!(acts.is_empty(), "{acts:?}");
    // Addressed to another tag.
    let other = frame::encode(
        &keys(),
        &Frame::seen(
            STATION,
            2,
            Seen {
                target_id: TAG + 1,
                target_seq: seq,
                level: 2,
                responder_kind: 1,
            },
        ),
    )
    .unwrap();
    let acts = r.handle(rx(other.as_slice())).unwrap();
    assert!(acts.is_empty(), "{acts:?}");
    // Sent by a tag ID.
    let forged = frame::encode(
        &keys(),
        &Frame::seen(
            0x00_0099,
            2,
            Seen {
                target_id: TAG,
                target_seq: seq,
                level: 2,
                responder_kind: 3,
            },
        ),
    )
    .unwrap();
    let acts = r.handle(rx(forged.as_slice())).unwrap();
    assert!(acts.is_empty(), "{acts:?}");
    // Wrong key.
    let foreign = frame::encode(
        &Keys::derive(&[0; 16]),
        &Frame::seen(
            STATION,
            3,
            Seen {
                target_id: TAG,
                target_seq: seq,
                level: 2,
                responder_kind: 1,
            },
        ),
    )
    .unwrap();
    let acts = r.handle(rx(foreign.as_slice())).unwrap();
    assert!(acts.is_empty(), "{acts:?}");
    // A SEEN for another tag is not rejected: it acknowledges that tag's
    // distress for relaying (7.9).
    assert_eq!(r.app.stats().rx_rejected, 3);
    assert!(!r.app.machine().seen_received());
}

#[test]
fn full_escalation_from_riding_to_alert() {
    let mut r = Rig::new();
    r.run(20, Some(8000));
    assert_eq!(r.app.state(), State::Riding);
    // Median filter + 20 s stop confirm + 300 s pre-alert + 60 s cancel.
    r.run(25, Some(0));
    assert_eq!(r.app.state(), State::Stopped);
    r.run(300, Some(0));
    assert_eq!(r.app.state(), State::PreAlert);
    let n_before = r.tx.len();
    r.run(60, Some(0));
    assert_eq!(r.app.state(), State::Alert);
    let alert_tx = r.tx[n_before..]
        .iter()
        .find(|x| x.1.position_body().unwrap().state == State::Alert as u8)
        .unwrap();
    let entered = r
        .actions
        .iter()
        .find_map(|(t, a)| match a {
            Action::StateChanged {
                to: State::Alert, ..
            } => Some(*t),
            _ => None,
        })
        .unwrap();
    assert_eq!(alert_tx.0, entered, "ALERT transmits immediately");
    assert_eq!(alert_tx.2, MsgType::Beacon, "ALERT uses BEACON frames");
}

#[test]
fn submerging_crash_alarms_within_a_minute() {
    // ADR 0008: impact, then the tag goes under and loses its fix.
    let mut r = Rig::new();
    r.run(20, Some(8000));
    assert_eq!(r.app.state(), State::Riding);
    let t0 = r.now;
    r.handle(Event::Impact { g: 9 }).unwrap();
    r.run(5, None);
    assert_eq!(
        r.app.state(),
        State::PreAlert,
        "pre-alert a few seconds after the impact"
    );
    r.run(31, None);
    assert_eq!(r.app.state(), State::Alert);
    let alert_at = r
        .actions
        .iter()
        .find_map(|(t, a)| match a {
            Action::StateChanged {
                to: State::Alert, ..
            } => Some(*t),
            _ => None,
        })
        .unwrap();
    assert!((alert_at - t0).as_secs() <= 40, "{:?}", alert_at - t0);
    let p = r.last_tx().1.position_body().copied().unwrap();
    assert!(p.flags.impact_detected() && !p.flags.fix_valid());
}

#[test]
fn lost_fix_while_riding_counts_as_stopped() {
    let mut r = Rig::new();
    r.run(20, Some(8000));
    assert_eq!(r.app.state(), State::Riding);
    r.run(30, None);
    assert_eq!(r.app.state(), State::Riding);
    r.run(22, None);
    assert_eq!(r.app.state(), State::Stopped);
    let p = r.last_tx().1.position_body().copied().unwrap();
    assert!(!p.flags.fix_valid());
    assert!(p.fix_age >= 30);
    assert_eq!(
        p.lat,
        beacon_core::geo::lat_to_i24(46.15),
        "last known position kept"
    );
}

#[test]
fn idle_never_escalates_without_fix() {
    let mut r = Rig::new();
    r.run(1200, None);
    assert_eq!(r.app.state(), State::Idle);
    assert!(
        r.tx.iter()
            .all(|x| x.1.position_body().unwrap().fix_age == 255)
    );
}

#[test]
fn launch_zone_ends_session_quietly() {
    let mut cfg = TagConfig::new(TAG, SportProfile::Wing);
    cfg.add_zone(Circle::new(46.15, 9.35, 100.0));
    let mut r = Rig::with(cfg, 0);
    r.run(20, Some(8000));
    r.run(30, Some(0));
    assert_eq!(r.app.state(), State::Idle);
}

#[test]
fn low_battery_flag_beeps_and_critical_stretches_interval() {
    let mut r = Rig::new();
    r.run(20, Some(8000));
    r.handle(Event::Battery { percent: 12 }).unwrap();
    r.run(130, Some(8000));
    let beeps = r
        .actions
        .iter()
        .filter(|(_, a)| *a == Action::Buzz(Pattern::LowBattery))
        .count();
    assert_eq!(beeps, 3, "beep every 60 s");
    assert!(r.last_tx().1.position_body().unwrap().flags.low_battery());
    assert_eq!(r.last_tx().1.position_body().unwrap().battery, 12);
    r.handle(Event::Battery { percent: 4 }).unwrap();
    r.run(70, Some(8000));
    let n = r.tx.len();
    r.run(300, Some(8000));
    let sent = r.tx.len() - n;
    assert!((4..=6).contains(&sent), "≥ 60 s interval below 5%: {sent}");
}

#[test]
fn duty_cycle_budget_defers_transmissions() {
    let mut cfg = TagConfig::new(TAG, SportProfile::Wing);
    cfg.test_mode = true;
    cfg.sched.duty_budget = Duration::from_secs(1); // ≈ 16 frames per hour
    let mut r = Rig::with(cfg, 0);
    r.run(600, Some(0));
    assert_eq!(r.tx.len(), 16);
    // One frame is waiting, however often it was retried.
    assert_eq!(r.app.stats().tx_deferred_duty, 1);
    // An SOS is deferred too rather than breaking the budget.
    r.handle(Event::Button(Press::Hold3s)).unwrap();
    assert_eq!(r.tx.len(), 16);
}

#[test]
fn each_deferred_transmission_is_counted_once() {
    // A tight budget defers again and again, and the tag retries a deferred
    // frame many times before it fits. Each deferral ends in a transmission
    // (bar the last), and each long gap holds at least one deferral.
    let mut cfg = TagConfig::new(TAG, SportProfile::Wing);
    cfg.test_mode = true;
    cfg.sched.duty_window = Duration::from_secs(60);
    cfg.sched.duty_budget = Duration::from_millis(200); // 3 frames a minute
    let mut r = Rig::with(cfg, 0);
    r.run(600, Some(0));
    let long_gaps =
        r.tx.windows(2)
            .filter(|w| w[1].0 - w[0].0 > Duration::from_millis(2300))
            .count();
    let deferred = r.app.stats().tx_deferred_duty as usize;
    assert!(long_gaps > 3, "{long_gaps}");
    assert!((long_gaps..=r.tx.len()).contains(&deferred), "{deferred}");
}

#[test]
fn h_acc_and_course_encoding() {
    let mut r = Rig::new();
    r.run(40, Some(0));
    let p = r.last_tx().1.position_body().copied().unwrap();
    assert_eq!(p.h_acc, 3, "2.4 m rounds up to 3 m");
    assert_eq!(p.course, 64, "90° = 64/256");
    assert!(p.flags.fix_valid());
}

fn transmits(r: &Rig) -> Vec<Instant> {
    r.actions
        .iter()
        .filter(|(_, a)| matches!(a, Action::Transmit { .. }))
        .map(|(t, _)| *t)
        .collect()
}

fn entered(r: &Rig, state: State) -> Option<Instant> {
    r.actions.iter().find_map(|(t, a)| match a {
        Action::StateChanged { to, .. } if *to == state => Some(*t),
        _ => None,
    })
}

#[test]
fn accessors_report_identity_sequence_speed_and_duty() {
    let mut r = Rig::with(TagConfig::new(TAG, SportProfile::Wing), 5000);
    assert_eq!(r.app.id(), TAG);
    assert_eq!(r.app.config().id, TAG);
    assert_eq!(r.app.seq(), 5000);
    assert_eq!(r.app.duty_used_us(r.now), 0);
    assert_eq!(r.app.speed_mmps(r.now), 0);
    r.run(40, Some(8000));
    let n = u32::try_from(r.tx.len()).unwrap();
    assert!(n >= 2);
    assert_eq!(r.app.seq(), 5000 + n, "next seq to use");
    assert_eq!(r.app.speed_mmps(r.now), 8000);
    let airtime = u64::from(n) * 61_696;
    assert_eq!(r.app.duty_used_us(r.now), airtime);
    assert_eq!(r.app.stats().tx_airtime_us, airtime);
    assert_eq!(r.app.stats().tx_frames, n);
}

#[test]
fn battery_reading_above_100_is_unknown() {
    // Spec 6.2: battery is a percentage 0–100, 255 = unknown.
    let mut r = Rig::new();
    r.handle(Event::Battery { percent: 100 }).unwrap();
    assert_eq!(r.app.position(r.now).battery, 100);
    r.handle(Event::Battery { percent: 101 }).unwrap();
    assert_eq!(r.app.position(r.now).battery, 255);
    r.handle(Event::Battery { percent: 0 }).unwrap();
    assert_eq!(r.app.position(r.now).battery, 0);
    r.handle(Event::Battery { percent: 200 }).unwrap();
    assert_eq!(r.app.position(r.now).battery, 255);
}

#[test]
fn low_battery_flag_only_at_or_below_threshold() {
    // Spec 7.8: `low_battery` at or below 15%; unknown never sets it.
    let mut r = Rig::new();
    for (pct, low) in [
        (80, false),
        (16, false),
        (15, true),
        (1, true),
        (255, false),
    ] {
        r.handle(Event::Battery { percent: pct }).unwrap();
        assert_eq!(r.app.position(r.now).flags.low_battery(), low, "{pct}%");
    }
    let mut r = Rig::new();
    r.handle(Event::Battery { percent: 80 }).unwrap();
    r.run(130, Some(0));
    assert!(
        !r.actions
            .iter()
            .any(|(_, a)| *a == Action::Buzz(Pattern::LowBattery))
    );
    assert!(
        r.tx.iter()
            .all(|x| !x.1.position_body().unwrap().flags.low_battery())
    );
}

#[test]
fn test_mode_can_be_switched_at_runtime() {
    // Spec 7.8: test mode overrides the interval to 2 s and sets the flag.
    let mut r = Rig::new();
    r.run(40, Some(0));
    assert!(!r.app.position(r.now).flags.test_mode());
    r.app.set_test_mode(true);
    assert!(r.app.config().test_mode);
    assert!(r.app.position(r.now).flags.test_mode());
    r.run(35, Some(0)); // the pending IDLE slot comes first
    let n = r.tx.len();
    r.run(20, Some(0));
    let sent = r.tx.len() - n;
    assert!((9..=11).contains(&sent), "every 2 s: {sent}");
    assert!(r.last_tx().1.position_body().unwrap().flags.test_mode());
}

#[test]
fn a_sensor_fault_is_flagged_without_changing_the_state_or_interval() {
    // Spec 7.8, ADR 0129: the flag follows the firmware's report, nothing else.
    let mut r = Rig::new();
    r.run(40, Some(0));
    let state = r.app.state();
    r.app.set_sensor_fault(true);
    let n = r.tx.len();
    r.run(65, Some(0));
    assert_eq!(r.app.state(), state);
    assert_eq!(r.tx.len() - n, 2, "IDLE interval unchanged");
    assert!(r.last_tx().1.position_body().unwrap().flags.sensor_fault());
    r.app.set_sensor_fault(false);
    assert!(!r.app.position(r.now).flags.sensor_fault());
}

#[test]
fn intervals_use_the_whole_jitter_range() {
    // Spec 7.6: uniform ±10% jitter. Gaps must not drift to the low end.
    let mut r = Rig::new();
    r.run(1000, Some(0));
    let t = transmits(&r);
    let gaps: Vec<u64> = t.windows(2).map(|w| (w[1] - w[0]).as_millis()).collect();
    assert!(gaps.len() >= 25);
    assert!(
        gaps.iter().all(|g| (27_000..=33_000).contains(g)),
        "{gaps:?}"
    );
    let mean = gaps.iter().sum::<u64>() / gaps.len() as u64;
    assert!((28_500..=31_500).contains(&mean), "mean {mean}: {gaps:?}");
    assert!(gaps.iter().any(|g| *g > 31_000), "{gaps:?}");
}

/// Runs IDLE seconds until the next beacon (at most one IDLE interval and
/// jitter) and returns its time.
fn idle_until_next_tx(r: &mut Rig) -> Instant {
    let n = r.tx.len();
    for _ in 0..40 {
        r.second(Event::Fix(fix(0)));
        if r.tx.len() > n {
            return r.last_tx().0;
        }
    }
    panic!("no IDLE beacon within 40 s");
}

#[test]
fn state_change_reschedules_to_the_new_interval() {
    // IDLE (30 s) → RIDING (15 s): the next beacon follows the last one by
    // the RIDING interval, without an extra transmission at the transition.
    let mut r = Rig::new();
    let last = idle_until_next_tx(&mut r);
    r.run(30, Some(8000));
    let ride = entered(&r, State::Riding).unwrap();
    assert!((ride - last).as_millis() < 13_500, "{:?}", ride - last);
    let after: Vec<Instant> = transmits(&r).into_iter().filter(|t| *t > last).collect();
    assert!(after[0] > ride, "no transmission at the transition");
    let gap = (after[0] - last).as_millis();
    assert!((13_500..=16_500).contains(&gap), "{gap}");
}

#[test]
fn late_state_change_transmits_at_once() {
    // A state change more than the new interval after the last beacon
    // brings the next one forward to now.
    // Start riding 5 s after an IDLE beacon: with the 10 s ride confirm,
    // RIDING begins more than 16.5 s after that beacon.
    let mut r = Rig::new();
    idle_until_next_tx(&mut r);
    let last = idle_until_next_tx(&mut r);
    r.run(5, Some(0));
    r.run(15, Some(8000));
    let ride = entered(&r, State::Riding).unwrap();
    assert!((ride - last).as_millis() > 16_500, "{:?}", ride - last);
    let next = transmits(&r).into_iter().find(|t| *t > last).unwrap();
    assert_eq!(next, ride);
}

#[test]
fn first_transmission_is_at_a_random_phase_of_the_first_interval() {
    // Spec 7.8: uniformly random within the first interval, never in the past.
    let boot = Instant::from_secs(1000);
    let mut phases = Vec::new();
    for seed in 0..20 {
        let mut app = TagApp::new(TagConfig::new(TAG, SportProfile::Wing), keys(), 0).unwrap();
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let mut out = ActionBuf::new();
        app.handle(boot, Event::Tick, &mut rng, &mut out).unwrap();
        assert!(out.is_empty(), "nothing sent at boot");
        let at = app.next_tx_at().unwrap();
        assert!(at >= boot && at <= boot + Duration::from_secs(30), "{at:?}");
        phases.push((at - boot).as_millis());
    }
    assert!(phases.iter().any(|p| *p < 10_000), "{phases:?}");
    assert!(phases.iter().any(|p| *p > 20_000), "{phases:?}");
}

#[test]
fn seq_exhaustion_waits_an_interval_before_retrying() {
    let mut r = Rig::with(TagConfig::new(TAG, SportProfile::Wing), SEQ_LIMIT);
    r.now = Instant::from_secs(100);
    assert_eq!(
        r.handle(Event::Button(Press::Hold3s)),
        Err(CoreError::SeqExhausted)
    );
    assert!(r.tx.is_empty(), "{:?}", r.tx);
    assert_eq!(r.app.next_tx_at(), Some(r.now + Duration::from_secs(5)));
    r.now = r.now + Duration::from_secs(1);
    assert!(r.handle(Event::Tick).is_ok(), "not due yet");
    r.now = r.now + Duration::from_secs(4);
    assert_eq!(r.handle(Event::Tick), Err(CoreError::SeqExhausted));
    assert!(r.tx.is_empty(), "{:?}", r.tx);
}

#[test]
fn sos_frames_carry_the_sos_type_on_air() {
    let mut r = Rig::new();
    r.run(5, Some(0));
    r.handle(Event::Button(Press::Hold3s)).unwrap();
    r.run(12, Some(0));
    let sos: Vec<_> = r.tx.iter().filter(|x| x.2 == MsgType::Sos).collect();
    assert!(sos.len() >= 2);
    assert!(sos.iter().all(|x| x.1.header.msg_type == MsgType::Sos));
    assert!(
        r.tx.iter()
            .filter(|x| x.2 == MsgType::Beacon)
            .all(|x| x.1.header.msg_type == MsgType::Beacon)
    );
}

#[test]
fn transmitted_position_matches_the_fix() {
    let mut r = Rig::new();
    r.run(40, Some(0));
    let p = r.last_tx().1.position_body().copied().unwrap();
    assert_eq!(p.lat, beacon_core::geo::lat_to_i24(46.15));
    assert_eq!(p.lon, beacon_core::geo::lon_to_i24(9.35));
    assert!(p.has_position());
    assert_eq!(p.speed, 0);
    assert_eq!(p.state, State::Idle as u8);
}

#[test]
fn state_age_counts_ten_seconds_then_five_minutes() {
    // Spec 6.2, ADR 0136: 10 s steps for the first half hour, then 5 min
    // steps, saturating at 6 h 45 min.
    let mut r = Rig::new();
    r.run(125, Some(0));
    assert_eq!(r.app.state(), State::Idle);
    assert_eq!(r.app.position(r.now).state_age, 12);
    // 125 + 5000 s = 5125 s: 30 min plus 11 whole 5-minute steps.
    let p = r.app.position(r.now + Duration::from_secs(5000));
    assert_eq!(p.state_age, 191);
    assert_eq!(p.state_age_s(), 5100);
    assert_eq!(
        r.app
            .position(r.now + Duration::from_secs(30_000))
            .state_age,
        255
    );
}

#[test]
fn state_age_starts_at_the_first_event_after_a_rebuild() {
    // The firmware rebuilds the app at any uptime (spec 10, console reload).
    // IDLE starts at its first event, so state_age (6.2) does not report the
    // uptime since boot (ADR 0037).
    let mut r = Rig::new();
    r.now = r.now + Duration::from_secs(600);
    r.run(5, Some(0));
    assert_eq!(r.app.state(), State::Idle);
    assert_eq!(r.app.position(r.now).state_age, 0);
    r.run(20, Some(0));
    assert_eq!(r.app.position(r.now).state_age, 2);
}

#[test]
fn launch_zone_needs_a_fresh_fix() {
    // Spec 7.8: without a fix fresher than 30 s the zone rule does not apply.
    let mut cfg = TagConfig::new(TAG, SportProfile::Wing);
    cfg.add_zone(Circle::new(46.15, 9.35, 100.0));
    let mut r = Rig::with(cfg, 0);
    r.run(20, Some(8000));
    assert_eq!(r.app.state(), State::Riding, "riding through the zone");
    r.run(52, None);
    assert_eq!(r.app.state(), State::Stopped);
    r.run(30, None);
    assert_eq!(r.app.state(), State::Stopped, "stale fix in the zone");
    r.run(1, Some(0));
    assert_eq!(r.app.state(), State::Idle, "fresh fix in the zone");
}

#[test]
fn seen_must_acknowledge_one_of_the_last_64_frames() {
    // Spec 7.8: a SEEN counts only for one of the tag's last 64 transmitted seqs.
    let mut cfg = TagConfig::new(TAG, SportProfile::Wing);
    cfg.test_mode = true;
    let mut r = Rig::with(cfg, 1000);
    r.run(160, Some(0));
    assert!(r.tx.len() >= 70, "{}", r.tx.len());
    let last = r.app.seq() - 1;
    assert_eq!(r.last_tx().1.header.seq, last);
    let accepted = |acts: &[Action]| {
        acts.iter()
            .any(|a| matches!(a, Action::SeenAccepted { .. }))
    };
    let b = seen_frame(1, last - 64, 1);
    assert!(!accepted(&r.handle(rx(&b)).unwrap()), "65th most recent");
    let b = seen_frame(2, last - 63, 1);
    assert!(accepted(&r.handle(rx(&b)).unwrap()), "64th most recent");
    let b = seen_frame(3, last, 1);
    assert!(accepted(&r.handle(rx(&b)).unwrap()), "most recent");
    let b = seen_frame(4, 0, 1);
    assert!(
        !accepted(&r.handle(rx(&b)).unwrap()),
        "far outside the window"
    );
    assert_eq!(r.app.stats().seen_accepted, 2);
    assert_eq!(r.app.stats().rx_rejected, 2);
    assert_eq!(r.app.stats().rx_frames, 4);
}

#[test]
fn state_change_before_the_first_beacon_keeps_a_future_slot() {
    // Before any transmission a state change schedules from now, never in the past.
    for seed in 0..64 {
        let mut r = Rig::new();
        r.rng = ChaCha8Rng::seed_from_u64(seed);
        r.handle(Event::Tick).unwrap();
        let first = r.app.next_tx_at().unwrap();
        if first < Instant::from_secs(20) {
            continue;
        }
        r.run(14, Some(8000));
        let ride = entered(&r, State::Riding).unwrap();
        assert!(ride < first);
        let t = transmits(&r);
        assert!(t.iter().all(|x| *x > ride), "{t:?}");
        let next = r.app.next_tx_at().unwrap();
        assert!(next > ride && next <= first, "{next:?}");
        return;
    }
    panic!("no seed with a late first phase");
}

#[test]
fn frame_larger_than_the_whole_budget_is_retried_an_hour_later() {
    // Spec 7.8: a refused transmission waits until it fits. When it never can
    // (budget below one frame's airtime), the tag tries again an hour later.
    let mut cfg = TagConfig::new(TAG, SportProfile::Wing);
    cfg.sched.duty_budget = Duration::from_millis(50); // one frame is 61.7 ms
    let mut r = Rig::with(cfg, 0);
    r.handle(Event::Tick).unwrap();
    let phase = r.app.next_tx_at().unwrap();
    r.run(40, Some(0));
    assert!(r.tx.is_empty(), "{:?}", r.tx);
    assert_eq!(r.app.stats().tx_deferred_duty, 1);
    assert_eq!(r.app.next_tx_at(), Some(phase + Duration::from_secs(3600)));
    assert_eq!(r.app.duty_used_us(r.now), 0);
}

/// The actions before each transmission, back to the previous one.
fn before_each_tx(actions: &[(Instant, Action)]) -> Vec<Vec<Action>> {
    let mut out = Vec::new();
    let mut cur = Vec::new();
    for (_, a) in actions {
        if matches!(a, Action::Transmit { .. }) {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(*a);
        }
    }
    out
}

#[test]
fn an_unconfirmed_reservation_is_requested_before_every_transmission() {
    // ADR 0033 amendment: a failed write is asked for again before each TX,
    // and the tag transmits regardless.
    let mut r = Rig::new();
    r.flash_ok = false;
    r.handle(Event::Button(Press::Hold3s)).unwrap();
    r.run(20, Some(0));
    let n_failing = r.tx.len();
    assert!(n_failing >= 4, "SOS kept transmitting: {n_failing}");
    r.flash_ok = true;
    r.run(20, Some(0));
    let want = Action::Persist(SeqReserve(SEQ_RESERVE_STEP));
    let per_tx = before_each_tx(&r.actions);
    for (k, acts) in per_tx.iter().enumerate() {
        let persisted = acts.contains(&want);
        // Every TX while failing, plus the first after the flash recovers,
        // which writes and confirms; none after that.
        assert_eq!(persisted, k <= n_failing, "tx {k}: {acts:?}");
    }
    assert!(per_tx.len() > n_failing + 1);
}

#[test]
fn retain_precedes_the_transmission_and_tracks_the_emergency() {
    let mut r = Rig::new();
    r.run(15, Some(5000)); // RIDING
    assert_eq!(r.app.state(), State::Riding);
    let acts = r.handle(Event::Button(Press::Hold3s)).unwrap();
    let sos = Retained {
        state: State::Sos,
        seen_level: 0,
        impact: false,
        reason: Reason::Manual,
    };
    let retain = acts.iter().position(|a| *a == Action::Retain(sos)).unwrap();
    let tx = acts
        .iter()
        .position(|a| matches!(a, Action::Transmit { .. }))
        .unwrap();
    assert!(retain < tx, "{acts:?}");

    // A new SEEN level is retained too.
    let seq = r.last_tx().1.header.seq;
    let acts = r.handle(rx(&seen_frame(1, seq, 1))).unwrap();
    assert!(
        acts.contains(&Action::Retain(Retained {
            seen_level: 1,
            ..sos
        })),
        "{acts:?}"
    );
    // A repeated level or a quiet second changes nothing.
    let acts = r.handle(rx(&seen_frame(2, seq, 1))).unwrap();
    assert!(!acts.iter().any(|a| matches!(a, Action::Retain(_))));
}

#[test]
fn riding_and_stopping_do_not_rewrite_the_retained_state() {
    let mut r = Rig::new();
    r.run(15, Some(5000));
    assert_eq!(r.app.state(), State::Riding);
    r.run(30, Some(0));
    assert_eq!(r.app.state(), State::Stopped);
    r.run(15, Some(5000));
    assert_eq!(r.app.state(), State::Riding);
    let retains: Vec<Action> = r
        .actions
        .iter()
        .map(|(_, a)| *a)
        .filter(|a| matches!(a, Action::Retain(_)))
        .collect();
    assert_eq!(
        retains,
        vec![Action::Retain(Retained {
            state: State::Stopped,
            seen_level: 0,
            impact: false,
            reason: Reason::None,
        })],
        "IDLE → session once; RIDING and STOPPED are one retained state"
    );
}

#[test]
fn a_resumed_sos_transmits_at_once_with_its_flags() {
    let mut r = Rig::with(TagConfig::new(TAG, SportProfile::Wing), 640);
    let kept = Retained {
        state: State::Sos,
        seen_level: 2,
        impact: true,
        reason: Reason::Manual,
    };
    r.app.resume(kept);
    r.now = Instant::from_secs(7);
    let acts = r.handle(Event::NoFix).unwrap();
    assert_eq!(
        acts[0],
        Action::StateChanged {
            from: State::Idle,
            to: State::Sos,
            cause: Cause::Resumed,
        }
    );
    assert!(
        !acts.iter().any(|a| matches!(a, Action::Retain(_))),
        "{acts:?}"
    );
    let (_, f, msg) = r.last_tx();
    assert_eq!(*msg, MsgType::Sos);
    assert_eq!(f.header.seq, 640);
    let flags = f.position_body().unwrap().flags;
    assert!(flags.seen_received() && flags.responder_coming() && flags.impact_detected());
    // Its clock starts at the boot.
    assert_eq!(r.app.machine().entered_at(), Instant::from_secs(7));
}

#[test]
fn a_resumed_session_waits_for_its_slot_in_stopped() {
    let mut r = Rig::new();
    r.app.resume(Retained {
        state: State::Riding,
        seen_level: 2,
        impact: false,
        reason: Reason::None,
    });
    let acts = r.handle(Event::NoFix).unwrap();
    assert_eq!(r.app.state(), State::Stopped);
    assert!(!acts.iter().any(|a| matches!(a, Action::Transmit { .. })));
    // No SEEN level outside an emergency.
    assert_eq!(r.app.machine().retained().seen_level, 0);
}

#[test]
fn retained_after_each_start() {
    let r = |state| Retained {
        state,
        seen_level: 1,
        impact: true,
        reason: Reason::Impact,
    };
    let idle = Retained::default();
    for s in [State::Alert, State::Sos] {
        assert_eq!(r(s).after(Start::PowerOn), r(s));
        assert_eq!(r(s).after(Start::Fault), r(s));
        assert_eq!(r(s).after(Start::Docked), idle);
    }
    assert_eq!(r(State::Stopped).after(Start::Fault), r(State::Stopped));
    assert_eq!(r(State::Stopped).after(Start::PowerOn), idle);
    assert_eq!(r(State::Stopped).after(Start::Docked), idle);
}

#[test]
fn an_unwritten_retained_state_is_requested_before_every_transmission() {
    // An SOS whose record failed is written again before each TX, so a
    // brownout after a failed write still finds it (ADR 0039 #1).
    let mut r = Rig::new();
    r.flash_ok = false;
    r.handle(Event::Button(Press::Hold3s)).unwrap();
    r.run(20, Some(0));
    let n_failing = r.tx.len();
    assert!(n_failing >= 4, "{n_failing}");
    r.flash_ok = true;
    r.run(20, Some(0));
    let want = Action::Retain(Retained {
        state: State::Sos,
        seen_level: 0,
        impact: false,
        reason: Reason::Manual,
    });
    for (k, acts) in before_each_tx(&r.actions).iter().enumerate() {
        let n = acts.iter().filter(|a| **a == want).count();
        assert_eq!(n, usize::from(k <= n_failing), "tx {k}: {acts:?}");
    }
}

/// The alert reason sent in every frame's state byte (ADR 0114).
fn reasons(r: &Rig) -> Vec<(u8, u8)> {
    let mut v: Vec<(u8, u8)> =
        r.tx.iter()
            .filter_map(|(_, f, _)| f.position_body().map(|p| (p.state, p.reason)))
            .collect();
    v.dedup();
    v
}

#[test]
fn stop_timer_escalation_sends_stopped_timeout() {
    let mut r = Rig::new();
    r.run(20, Some(8000));
    r.run(25 + 300 + 60, Some(0));
    assert_eq!(r.app.state(), State::Alert);
    assert_eq!(r.app.machine().reason(), Reason::StoppedTimeout);
    // RIDING and STOPPED send 0; PRE_ALERT sets the reason and ALERT keeps it.
    let got = reasons(&r);
    let tail: Vec<_> = got.iter().skip_while(|(s, _)| *s != 3).copied().collect();
    assert_eq!(tail, [(3, 1), (4, 1)], "{got:?}");
    assert!(
        got.iter().all(|&(s, reason)| s >= 3 || reason == 0),
        "{got:?}"
    );
    // The rider's OK clears it.
    r.handle(Event::Button(Press::Hold1s)).unwrap();
    assert_eq!(r.last_tx().1.position_body().unwrap().reason, 0);
    assert_eq!(r.app.machine().reason(), Reason::None);
}

#[test]
fn impact_escalation_sends_impact_and_sos_sends_manual() {
    let mut r = Rig::new();
    r.run(20, Some(8000));
    r.handle(Event::Impact { g: 9 }).unwrap();
    r.run(40, Some(0));
    assert_eq!(r.app.state(), State::Alert);
    let got = reasons(&r);
    assert!(got.contains(&(3, 2)) && got.contains(&(4, 2)), "{got:?}");
    // ALERT → SOS: SOS always sends manual, even after an impact.
    r.handle(Event::Button(Press::Hold3s)).unwrap();
    let p = *r.last_tx().1.position_body().unwrap();
    assert_eq!((p.state, p.reason), (5, 5));
    assert!(
        p.flags.impact_detected(),
        "impact_detected is separate from the reason"
    );
    assert_eq!(r.app.machine().retained().reason, Reason::Manual);
}

#[test]
fn a_cancelled_prealert_takes_the_next_cause() {
    // ADR 0114: a rider who crashed, cancelled and sat still past T_prealert
    // sends stopped_timeout with impact_detected set.
    let mut r = Rig::new();
    r.run(20, Some(8000));
    r.handle(Event::Impact { g: 9 }).unwrap();
    r.run(10, Some(0));
    assert_eq!(r.app.state(), State::PreAlert);
    assert_eq!(r.app.machine().reason(), Reason::Impact);
    r.handle(Event::Button(Press::Short)).unwrap();
    assert_eq!(r.app.state(), State::Stopped);
    assert_eq!(r.last_tx().1.position_body().unwrap().reason, 0);
    r.run(301, Some(0));
    assert_eq!(r.app.state(), State::PreAlert);
    let p = *r.last_tx().1.position_body().unwrap();
    assert_eq!((p.state, p.reason), (3, 1));
    assert!(p.flags.impact_detected());
}

#[test]
fn a_resumed_alert_keeps_its_reason() {
    let mut r = Rig::with(TagConfig::new(TAG, SportProfile::Wing), 64);
    r.app.resume(Retained {
        state: State::Alert,
        seen_level: 0,
        impact: true,
        reason: Reason::Impact,
    });
    r.handle(Event::NoFix).unwrap();
    let p = *r.last_tx().1.position_body().unwrap();
    assert_eq!((p.state, p.reason), (4, 2));
}

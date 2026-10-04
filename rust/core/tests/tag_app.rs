//! `TagApp` behaviour: scheduling, sequence persistence, RX windows, SEEN
//! handling and the flags carried on air.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use beacon_core::crypto::Keys;
use beacon_core::frame::{self, Frame, MsgType, SEQ_LIMIT, Seen, SeenLevel};
use beacon_core::geo::Circle;
use beacon_core::params::{SportProfile, TagConfig};
use beacon_core::state::{Pattern, Press, State};
use beacon_core::tag::{Action, ActionBuf, Event, Fix, RxFrame, SeqReserve, TagApp};
use beacon_core::{CoreError, Duration, Instant};
use rand_chacha::ChaCha8Rng;
use rand_core::SeedableRng;

const TAG: u32 = 0x000042;
const STATION: u32 = 0xF00001;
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
}

impl Rig {
    fn new() -> Self {
        Self::with(TagConfig::new(TAG, SportProfile::Wing), 0)
    }

    fn with(cfg: TagConfig, seq_reserved: u32) -> Self {
        Self {
            app: TagApp::new(cfg, keys(), seq_reserved).unwrap(),
            rng: ChaCha8Rng::seed_from_u64(7),
            now: Instant::ZERO,
            tx: Vec::new(),
            actions: Vec::new(),
        }
    }

    fn handle(&mut self, ev: Event<'_>) -> Result<Vec<Action>, CoreError> {
        let mut out = ActionBuf::new();
        let r = self.app.handle(self.now, ev, &mut self.rng, &mut out);
        let v: Vec<Action> = out.iter().copied().collect();
        for a in &v {
            self.actions.push((self.now, *a));
            if let Action::Transmit {
                frame, msg_type, ..
            } = a
            {
                let f = frame::decode(&keys(), frame.as_slice()).unwrap();
                self.tx.push((self.now, f, *msg_type));
            }
        }
        r.map(|_| v)
    }

    /// Advances one second, feeding a GNSS fix (or none) and honouring TX deadlines.
    fn second(&mut self, ev: Event<'_>) -> Vec<Action> {
        let target = self.now + Duration::from_secs(1);
        let mut all = Vec::new();
        while let Some(t) = self.app.next_tx_at() {
            if t >= target || t < self.now {
                break;
            }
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

    fn seen_frame(&self, seq: u32, target_seq: u32, level: u8) -> Vec<u8> {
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
}

fn rx(bytes: &[u8]) -> Event<'_> {
    Event::Rx(RxFrame {
        bytes,
        rssi_dbm_x10: -900,
        snr_db_x10: 50,
    })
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
        Action::Persist(SeqReserve(5000 + 1024)),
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
    assert_eq!(persists, vec![1024, 2048]);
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
    let bytes = r.seen_frame(1, sos_seq, 2);
    let acts = r.handle(rx(&bytes)).unwrap();
    assert!(acts.contains(&Action::SeenAccepted {
        level: SeenLevel::ResponderComing,
        from_id: STATION
    }));
    assert!(acts.contains(&Action::Buzz(Pattern::ResponderComing)));
    // Replay of the same SEEN is rejected.
    let acts = r.handle(rx(&bytes)).unwrap();
    assert!(acts.is_empty());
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
    let bytes = r.seen_frame(1, seq, 3);
    r.handle(rx(&bytes)).unwrap();
    assert_eq!(r.app.state(), State::Stopped);
}

#[test]
fn seen_for_others_or_stale_frames_is_rejected() {
    let mut r = Rig::new();
    r.run(3, Some(0));
    r.handle(Event::Button(Press::Hold3s)).unwrap();
    let seq = r.last_tx().1.header.seq;
    // Future seq (not sent yet).
    let b = r.seen_frame(1, seq + 1, 2);
    assert!(r.handle(rx(&b)).unwrap().is_empty());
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
    assert!(r.handle(rx(other.as_slice())).unwrap().is_empty());
    // Sent by a tag ID.
    let forged = frame::encode(
        &keys(),
        &Frame::seen(
            0x000099,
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
    assert!(r.handle(rx(forged.as_slice())).unwrap().is_empty());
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
    assert!(r.handle(rx(foreign.as_slice())).unwrap().is_empty());
    assert_eq!(r.app.stats().rx_rejected, 4);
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
    assert!(r.app.stats().tx_deferred_duty > 0);
    // An SOS is deferred too rather than breaking the budget.
    r.handle(Event::Button(Press::Hold3s)).unwrap();
    assert_eq!(r.tx.len(), 16);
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

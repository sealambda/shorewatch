//! Property tests (spec 16): codec round trips, decoders never panic, and
//! state-machine / scheduler invariants.
#![allow(
    clippy::arithmetic_side_effects,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use beacon_core::crypto::Keys;
use beacon_core::duty::DutyLedger;
use beacon_core::frame::{self, Flags, Frame, IdKind, Position, Relay, Seen, SeenLevel, Shore};
use beacon_core::modem_proto::{self, HostMsg, ModemMsg};
use beacon_core::params::{Params, SportProfile, TagConfig};
use beacon_core::replay::{ReplayWindow, Verdict};
use beacon_core::state::{Cause, Effect, Effects, Inputs, Machine, Press, State};
use beacon_core::tag::{Action, ActionBuf, Event, Fix, TagApp};
use beacon_core::ubx;
use beacon_core::{Duration, Instant};
use proptest::prelude::*;
use rand_chacha::ChaCha8Rng;
use rand_core::SeedableRng;

fn arb_position() -> impl Strategy<Value = Position> {
    (
        -(1i32 << 23)..(1 << 23),
        -(1i32 << 23)..(1 << 23),
        any::<u8>(),
        any::<u8>(),
        0u8..6,
        0u8..16,
        0u8..128,
        any::<u8>(),
        any::<u8>(),
        any::<u8>(),
        any::<u8>(),
    )
        .prop_map(
            |(
                lat,
                lon,
                speed,
                course,
                state,
                reason,
                flags,
                battery,
                fix_age,
                h_acc,
                state_age,
            )| {
                Position {
                    lat,
                    lon,
                    speed,
                    course,
                    state,
                    reason,
                    flags: Flags(flags),
                    battery,
                    fix_age,
                    h_acc,
                    state_age,
                }
            },
        )
}

fn arb_src() -> impl Strategy<Value = u32> {
    (1u32..0xFF_FFFF).prop_filter("assigned", |id| IdKind::of(*id) != IdKind::Reserved)
}

proptest! {
    #[test]
    fn position_frames_round_trip(key in any::<[u8; 16]>(), src in arb_src(), seq in 0u32..(1 << 24), pos in arb_position(), sos in any::<bool>()) {
        let keys = Keys::derive(&key);
        let f = if sos { Frame::sos(src, seq, pos) } else { Frame::beacon(src, seq, pos) };
        let fb = frame::encode(&keys, &f).unwrap();
        prop_assert_eq!(fb.len(), 25);
        prop_assert_eq!(frame::decode(&keys, fb.as_slice()).unwrap(), f);
    }

    #[test]
    fn seen_frames_round_trip(key in any::<[u8; 16]>(), src in arb_src(), seq in 0u32..(1 << 24), target in 0u32..(1 << 24), tseq in 0u32..(1 << 24), level in any::<u8>(), kind in any::<u8>()) {
        let keys = Keys::derive(&key);
        let f = Frame::seen(src, seq, Seen { target_id: target, target_seq: tseq, level, responder_kind: kind });
        let fb = frame::encode(&keys, &f).unwrap();
        prop_assert_eq!(fb.len(), 19);
        prop_assert_eq!(frame::decode(&keys, fb.as_slice()).unwrap(), f);
    }

    #[test]
    fn relay_frames_round_trip(key in any::<[u8; 16]>(), src in arb_src(), seq in 0u32..(1 << 24), pos in arb_position(), sos in any::<bool>(), hops in 1u8..=2, rssi_dbm in any::<i8>(), snr_db_x4 in any::<i8>()) {
        // Spec 6.7: every SOS and ALERT BEACON relays at hops 1 and 2.
        let keys = Keys::derive(&key);
        let inner = if sos { Frame::sos(0x123, 7, pos) } else { Frame::beacon(0x123, 7, Position { state: 4, ..pos }) };
        let inner_fb = frame::encode(&keys, &inner).unwrap();
        let f = Frame::relay(src, seq, Relay { hops, rssi_dbm, snr_db_x4, inner: inner_fb });
        let fb = frame::encode(&keys, &f).unwrap();
        prop_assert_eq!(fb.len(), 39);
        let d = frame::decode_relayed(&keys, fb.as_slice()).unwrap();
        prop_assert_eq!(d.frame, f);
        prop_assert_eq!(d.inner, Some(inner));
    }

    #[test]
    fn relay_bit_flips_are_rejected(key in any::<[u8; 16]>(), pos in arb_position(), bit in 0usize..(39 * 8)) {
        let keys = Keys::derive(&key);
        let inner = frame::encode(&keys, &Frame::sos(0x123, 7, pos)).unwrap();
        let fb = frame::encode(&keys, &Frame::relay(0x456, 1, Relay { hops: 1, rssi_dbm: -90, snr_db_x4: 20, inner })).unwrap();
        let mut b = fb.as_slice().to_vec();
        b[bit / 8] ^= 1 << (bit % 8);
        prop_assert!(frame::decode(&keys, &b).is_err());
    }

    #[test]
    fn shore_frames_round_trip(key in any::<[u8; 16]>(), src in arb_src(), seq in 0u32..(1 << 24), tx_power_dbm in any::<i8>(), period_s in 1u8..=255) {
        let keys = Keys::derive(&key);
        let f = Frame::shore(src, seq, Shore { tx_power_dbm, period_s });
        let fb = frame::encode(&keys, &f).unwrap();
        prop_assert_eq!(fb.len(), 13);
        prop_assert_eq!(frame::decode(&keys, fb.as_slice()).unwrap(), f);
    }

    #[test]
    fn any_bit_flip_is_rejected(key in any::<[u8; 16]>(), pos in arb_position(), bit in 0usize..(25 * 8)) {
        let keys = Keys::derive(&key);
        let fb = frame::encode(&keys, &Frame::beacon(1, 1, pos)).unwrap();
        let mut b = fb.as_slice().to_vec();
        b[bit / 8] ^= 1 << (bit % 8);
        prop_assert!(frame::decode(&keys, &b).is_err());
    }

    #[test]
    fn decode_never_panics(key in any::<[u8; 16]>(), bytes in proptest::collection::vec(any::<u8>(), 0..64)) {
        let _ = frame::decode(&Keys::derive(&key), &bytes);
        let mut scratch = [0u8; 600];
        let _ = modem_proto::unframe(&bytes, &mut scratch);
        let _ = HostMsg::parse_raw(&bytes);
        let _ = ModemMsg::parse_raw(&bytes);
        let mut p = beacon_core::ubx::UbxParser::default();
        for b in &bytes { let _ = p.push(*b); }
    }

    /// Random bytes rarely start with a known type, so pick one and fill up to
    /// MAX_RAW (the garbage above stops at 64 bytes).
    #[test]
    fn modem_messages_never_panic(
        t in prop::sample::select(&[
            modem_proto::T_CONFIG, modem_proto::T_TX, modem_proto::T_PING, modem_proto::T_GET_STATUS,
            modem_proto::T_RX, modem_proto::T_TX_DONE, modem_proto::T_TX_REJECTED, modem_proto::T_PONG,
            modem_proto::T_STATUS, modem_proto::T_LOG, modem_proto::T_HELLO,
        ][..]),
        rest in proptest::collection::vec(any::<u8>(), 0..=modem_proto::MAX_RAW),
    ) {
        let mut raw = vec![t];
        raw.extend_from_slice(&rest);
        let _ = HostMsg::parse_raw(&raw);
        let _ = ModemMsg::parse_raw(&raw);
        let mut d = modem_proto::Deframer::<{ modem_proto::MAX_ENCODED }>::default();
        let mut scratch = [0u8; modem_proto::MAX_RAW + 4];
        for b in raw.iter().chain(&rest).chain(&rest) {
            if let Some(f) = d.push(*b) {
                let _ = modem_proto::unframe(f, &mut scratch);
            }
        }
    }

    /// The checksum stops random bytes at the UBX framer, so wrap arbitrary
    /// payloads in valid frames to reach the NAV-PVT and ACK decoders.
    #[test]
    fn ubx_payloads_never_panic(
        class_id in prop::sample::select(&[
            (ubx::CLASS_NAV, ubx::ID_NAV_PVT), (ubx::CLASS_ACK, ubx::ID_ACK_ACK), (ubx::CLASS_ACK, ubx::ID_ACK_NAK),
        ][..]),
        // Half at NAV-PVT's exact length, which parse_payload requires.
        payload in prop_oneof![
            proptest::collection::vec(any::<u8>(), ubx::NAV_PVT_LEN),
            proptest::collection::vec(any::<u8>(), 0..=120),
        ],
    ) {
        let _ = ubx::NavPvt::parse_payload(&payload).map(|p| p.to_fix());
        let mut out = [0u8; 160];
        let n = ubx::write_frame(class_id.0, class_id.1, &payload, &mut out).unwrap();
        let mut p = ubx::UbxParser::default();
        let msgs: Vec<_> = out[..n].iter().filter_map(|b| p.push(*b)).collect();
        for m in &msgs {
            let _ = ubx::NavPvt::parse(m).map(|p| p.to_fix());
            let _ = ubx::ack_for(m, ubx::CLASS_CFG, ubx::ID_CFG_VALSET);
        }
    }

    /// ADR 0101: whatever lost bytes leave in front (a false header, a cut
    /// frame), every real NAV-PVT behind them decodes.
    #[test]
    fn ubx_garbage_hides_no_frame_behind_it(
        garbage in proptest::collection::vec(any::<u8>(), 0..300),
        false_len in any::<u16>(),
        lats in proptest::collection::vec(any::<i32>(), 1..5),
    ) {
        // Garbage, then a false NAV-PVT header with any length.
        let mut stream = garbage;
        stream.extend_from_slice(&[ubx::SYNC1, ubx::SYNC2, ubx::CLASS_NAV, ubx::ID_NAV_PVT]);
        stream.extend_from_slice(&false_len.to_le_bytes());
        let mut out = [0u8; 128];
        for lat in &lats {
            let mut payload = [0u8; ubx::NAV_PVT_LEN];
            payload[28..32].copy_from_slice(&lat.to_le_bytes());
            let n = ubx::write_frame(ubx::CLASS_NAV, ubx::ID_NAV_PVT, &payload, &mut out).unwrap();
            stream.extend_from_slice(&out[..n]);
        }
        // A false frame ends at most one whole frame later (MAX_PAYLOAD + 8);
        // the receiver's next bytes, here zeros, close it.
        stream.extend_from_slice(&[0u8; ubx::MAX_PAYLOAD + 8]);
        let mut p = ubx::UbxParser::default();
        let got: Vec<i32> = stream
            .iter()
            .filter_map(|b| p.push(*b))
            .filter_map(|m| ubx::NavPvt::parse(&m).ok())
            .map(|pvt| pvt.lat_e7)
            .collect();
        // Garbage can decode as a frame of its own only with a valid checksum;
        // the real ones are the last of what comes out, in order.
        prop_assert!(got.ends_with(&lats), "got {got:?}, want {lats:?}");
    }

    #[test]
    fn cobs_round_trip(data in proptest::collection::vec(any::<u8>(), 0..600)) {
        let mut enc = vec![0u8; data.len() + data.len() / 254 + 2];
        let n = modem_proto::cobs_encode(&data, &mut enc).unwrap();
        prop_assert!(!enc[..n].contains(&0));
        let mut dec = vec![0u8; data.len() + 1];
        let m = modem_proto::cobs_decode(&enc[..n], &mut dec).unwrap();
        prop_assert_eq!(&dec[..m], &data[..]);
    }

    #[test]
    fn modem_rx_round_trip(t in any::<u64>(), rssi in any::<i16>(), snr in any::<i16>(), frame in proptest::collection::vec(any::<u8>(), 0..=255)) {
        let m = ModemMsg::Rx { rx_done_us: t, rssi_dbm_x10: rssi, snr_db_x10: snr, frame: &frame };
        let mut wire = [0u8; modem_proto::MAX_ENCODED];
        let n = m.encode(&mut wire).unwrap();
        let mut scratch = [0u8; modem_proto::MAX_RAW + 4];
        let raw = modem_proto::unframe(&wire[..n - 1], &mut scratch).unwrap();
        prop_assert_eq!(ModemMsg::parse_raw(raw).unwrap(), m);
    }

    #[test]
    fn replay_never_accepts_twice(seqs in proptest::collection::vec(0u32..400, 1..300)) {
        let mut w = ReplayWindow::new();
        let mut accepted = std::collections::HashSet::new();
        for s in seqs {
            if w.accept(s).is_accept() {
                prop_assert!(accepted.insert(s), "seq {} accepted twice", s);
            }
        }
    }

    #[test]
    fn replay_accepts_every_unseen_seq_within_window(order in Just((0u32..64).collect::<Vec<_>>()).prop_shuffle()) {
        let mut w = ReplayWindow::from_parts(1000, 0);
        for o in order {
            prop_assert_eq!(w.accept(999 - o), Verdict::Accept { advanced: false, gap: 0 });
        }
    }

    /// Scheduled airtime never exceeds the budget in any rolling window.
    #[test]
    fn duty_ledger_never_exceeds_budget(steps in proptest::collection::vec((0u64..120_000_000, 1u64..400_000), 1..400)) {
        let window = 3_600_000_000u64;
        let budget = 20_000_000u64;
        let mut l: DutyLedger = DutyLedger::new(window, budget);
        let mut t = 0u64;
        let mut sent: Vec<(u64, u64)> = Vec::new();
        for (dt, air) in steps {
            t += dt;
            if l.can_transmit(t, air) {
                l.record(t, air);
                sent.push((t, air));
            }
        }
        for (i, &(end, _)) in sent.iter().enumerate() {
            let used: u64 = sent[..=i].iter().filter(|(s, _)| *s + window > end).map(|(_, a)| a).sum();
            prop_assert!(used <= budget, "window ending {} used {}", end, used);
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum In {
    Speed(u32),
    Press(Press),
    Seen(u8),
    Impact(u8),
    Zone(bool),
}

fn arb_input() -> impl Strategy<Value = (u64, In)> {
    let input = prop_oneof![
        6 => prop_oneof![Just(0u32), Just(500), Just(2000), Just(8000)].prop_map(In::Speed),
        2 => prop_oneof![Just(Press::Short), Just(Press::Hold3s), Just(Press::Hold10s)].prop_map(In::Press),
        1 => (1u8..=3).prop_map(In::Seen),
        1 => (0u8..20).prop_map(In::Impact),
        1 => any::<bool>().prop_map(In::Zone),
    ];
    (1u64..120, input)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    /// SOS is never left without a 10 s hold started in SOS or a SEEN level 3 (spec 16).
    #[test]
    fn sos_only_left_by_hold_or_resolve(inputs in proptest::collection::vec(arb_input(), 1..300), kite in any::<bool>()) {
        let p = if kite { Params::kite() } else { Params::wing() };
        let mut m = Machine::new(Instant::ZERO);
        let mut now = Instant::ZERO;
        let (mut speed, mut zone) = (0u32, false);
        for (dt, inp) in inputs {
            now = now + Duration::from_secs(dt);
            let mut i = Inputs { now, speed_mmps: speed, in_launch_zone: zone, ..Inputs::default() };
            match inp {
                In::Speed(s) => { speed = s; i.speed_mmps = s; }
                In::Press(pr) => i.press = Some(pr),
                In::Seen(l) => i.seen = SeenLevel::from_u8(l),
                In::Impact(g) => i.impact_g = Some(g),
                In::Zone(z) => { zone = z; i.in_launch_zone = z; }
            }
            let before = m.state();
            let in_state_for = m.time_in_state(now);
            let mut fx = Effects::new();
            m.step(&i, &p, &mut fx);
            for e in &fx {
                if let Effect::Transition { from: State::Sos, cause, .. } = e {
                    prop_assert!(matches!(cause, Cause::SosCancelled | Cause::Resolved), "{:?}", cause);
                    if *cause == Cause::SosCancelled {
                        prop_assert_eq!(i.press, Some(Press::Hold10s));
                        prop_assert!(in_state_for >= p.sos_cancel_hold);
                    } else {
                        prop_assert_eq!(i.seen, Some(SeenLevel::Resolved));
                    }
                }
                if let Effect::Transition { from, to, .. } = e {
                    prop_assert_eq!(*from, before);
                    prop_assert!(*to != State::Idle || matches!(before, State::Stopped | State::PreAlert));
                    prop_assert!(!(before == State::Idle && matches!(to, State::Stopped | State::PreAlert | State::Alert)), "IDLE never escalates on its own");
                }
            }
            if i.press == Some(Press::Hold3s) {
                prop_assert_eq!(m.state(), State::Sos);
            }
        }
    }

}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// A tag's own transmissions never exceed 360 s of airtime in any rolling hour.
    #[test]
    fn tag_airtime_within_duty_budget(seed in any::<u64>(), presses in proptest::collection::vec((0u64..14_400, 0u8..3), 0..40)) {
        let mut cfg = TagConfig::new(1, SportProfile::Wing);
        cfg.test_mode = true;
        cfg.sched.duty_budget = Duration::from_secs(30); // tight, so the cap binds
        let mut app = TagApp::new(cfg, Keys::derive(&[3; 16]), 0).unwrap();
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let mut tx: Vec<(u64, u64)> = Vec::new();
        let mut out = ActionBuf::new();
        for s in 0..14_400u64 {
            let now = Instant::from_secs(s);
            let ev = match presses.iter().find(|(t, _)| *t == s) {
                Some((_, 0)) => Event::Button(Press::Hold3s),
                Some((_, 1)) => Event::Button(Press::Short),
                Some(_) => Event::Button(Press::Hold10s),
                None => Event::Fix(Fix { speed_mmps: 0, speed_acc_mmps: 100, ..Fix::default() }),
            };
            out.clear();
            app.handle(now, ev, &mut rng, &mut out).unwrap();
            for a in &out {
                if let Action::Transmit { at, airtime_us, .. } = a {
                    tx.push((at.as_micros(), u64::from(*airtime_us)));
                }
            }
        }
        prop_assert!(!tx.is_empty());
        for (i, &(end, _)) in tx.iter().enumerate() {
            let used: u64 = tx[..=i].iter().filter(|(s, _)| *s + 3_600_000_000 > end).map(|(_, a)| a).sum();
            prop_assert!(used <= 30_000_000, "used {} µs in the hour ending {}", used, end);
        }
    }
}

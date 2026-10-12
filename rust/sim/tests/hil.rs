//! HIL bridge (spec 11.5) without hardware: a pty plays the real modem.
//!
//! A "real tag" frame received by the real modem enters the twin as one more
//! tag; the station host answers through its twin modem; the SEEN goes out
//! through the real modem at the real modem's `rx_done` + 400 ms.

use std::io::{Read, Write};
use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use beacon_core::crypto::{Keys, parse_hex_key};
use beacon_core::frame::{self, Flags, Frame, MsgType, Position, Seen};
use beacon_core::modem_proto::{HostMsg, ModemMsg};
use beacon_core::params::RadioConfig;
use beacon_sim::pty::{HostOwned, ModemOwned, Pty, StreamDecoder, open_serial, spawn_modem_reader};
use beacon_sim::scenario::{DEFAULT_KEY_HEX, Scenario};
use beacon_sim::twin::{self, TwinOpts};

const REAL_TAG: u32 = 0x00_0100;

fn modem_bytes(m: ModemMsg<'_>) -> Vec<u8> {
    let mut b = vec![0u8; 400];
    let n = m.encode(&mut b).unwrap();
    b.truncate(n);
    b
}

#[test]
#[expect(
    clippy::cast_possible_wrap,
    clippy::too_many_lines,
    reason = "one end-to-end HIL scenario; µs timestamps are far below 2^63"
)]
fn real_tag_frames_join_the_twin_and_seen_goes_out_on_the_real_modem() {
    let sc = Scenario::from_toml(
        r#"
name = "hil-test"
duration_s = 3600
[spot]
origin = { lat = 46.15, lon = 9.35 }
[[station]]
id = 0xF00001
pos = { lat = 46.16, lon = 9.33 }
[riders]
count = 3
start_on_water = true
"#,
    )
    .unwrap();
    // The "real modem": the twin opens its slave path; we hold the master.
    let mut real = Pty::open().unwrap();
    let mut real_rd = real.reader().unwrap();
    let h = twin::start(
        sc,
        &TwinOpts {
            hil_modem: Some(real.path.clone()),
            ..Default::default()
        },
    )
    .unwrap();

    // The twin configures the real modem like a station radio.
    let mut dec = StreamDecoder::default();
    let mut seen_cfg = false;
    let end = Instant::now() + Duration::from_secs(3);
    let mut buf = [0u8; 512];
    while !seen_cfg && Instant::now() < end {
        if let Ok(n) = real_rd.read(&mut buf) {
            for raw in dec.feed(&buf[..n]) {
                seen_cfg |= matches!(HostMsg::parse_raw(&raw), Ok(HostMsg::Config(c)) if c == RadioConfig::station_v0());
            }
        } else {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    assert!(seen_cfg, "CONFIG sent to the real modem");

    // Station host on the twin's station pty.
    let st = open_serial(&h.receivers[0].pty).unwrap();
    let mut st_w = st.try_clone().unwrap();
    let (tx, rx) = mpsc::channel();
    spawn_modem_reader(st, tx, Arc::default());
    st_w.write_all(&HostOwned::Ping { token: 1 }.encode())
        .unwrap();

    // The real modem hears an SOS from the real tag at its own clock 5000 s.
    // On the twin's channel it can collide with a virtual rider's beacon
    // (ADR 0016), so the tag repeats it, as it would every 5 s, until the
    // station host hears one.
    let keys = Keys::derive(&parse_hex_key(DEFAULT_KEY_HEX).unwrap());
    let pos = Position {
        state: 5,
        flags: Flags(Flags::FIX_VALID),
        battery: 80,
        ..Default::default()
    };
    let mut answered = None;
    for k in 0..5u32 {
        let sos = frame::encode(&keys, &Frame::sos(REAL_TAG, 77 + k, pos)).unwrap();
        let real_rx_done = 5_000_000_000 + u64::from(k) * 1_000_000;
        real.write_lossy(&modem_bytes(ModemMsg::Rx {
            rx_done_us: real_rx_done,
            rssi_dbm_x10: -950,
            snr_db_x10: 80,
            frame: sos.as_slice(),
        }));
        // The station host sees it through the twin and answers in the shore slot.
        let end = Instant::now() + Duration::from_secs(1);
        while answered.is_none() && Instant::now() < end {
            if let Ok(ModemOwned::Rx {
                rx_done_us,
                frame: f,
                rssi_dbm_x10,
                ..
            }) = rx.recv_timeout(Duration::from_millis(50))
            {
                let fr = frame::decode(&keys, &f).unwrap();
                if fr.header.src_id == REAL_TAG {
                    assert_eq!(fr.header.msg_type, MsgType::Sos);
                    assert_eq!(rssi_dbm_x10, -950, "real RSSI passes through");
                    let seq = fr.header.seq;
                    let seen = Frame::seen(
                        0xF0_0001,
                        0,
                        Seen {
                            target_id: REAL_TAG,
                            target_seq: seq,
                            level: 1,
                            responder_kind: 1,
                        },
                    );
                    let b = frame::encode(&keys, &seen).unwrap().as_slice().to_vec();
                    st_w.write_all(
                        &HostOwned::Tx {
                            tx_at_us: rx_done_us + 400_000,
                            frame: b,
                        }
                        .encode(),
                    )
                    .unwrap();
                    answered = Some(5_000_000_000 + u64::from(seq - 77) * 1_000_000);
                }
            }
        }
        if answered.is_some() {
            break;
        }
    }
    let real_rx_done = answered.expect("station host received the real tag's frame via the twin");

    // The real modem gets the SEEN scheduled on its own clock.
    let end = Instant::now() + Duration::from_secs(3);
    let mut got = None;
    while got.is_none() && Instant::now() < end {
        if let Ok(n) = real_rd.read(&mut buf) {
            for raw in dec.feed(&buf[..n]) {
                if let Ok(HostMsg::Tx { tx_at_us, frame: f }) = HostMsg::parse_raw(&raw) {
                    let fr = frame::decode(&keys, f).unwrap();
                    got = Some((tx_at_us, fr.seen_body().copied().unwrap()));
                }
            }
        } else {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    let (at, seen) = got.expect("TX on the real modem");
    assert_eq!(seen.target_id, REAL_TAG);
    assert!(
        (at as i64 - (real_rx_done + 400_000) as i64).abs() <= 2_000,
        "tx_at {at} vs {}",
        real_rx_done + 400_000
    );
    // The real modem stays quiet: stop still closes its port (spec 19).
    let t = Instant::now();
    h.stop();
    assert!(
        t.elapsed() < Duration::from_secs(2),
        "stop waits on the real modem"
    );
}

#[test]
fn hil_requires_real_time() {
    let sc = Scenario::from_toml(
        "name='x'\nduration_s=10\n[spot]\norigin={lat=46.15,lon=9.35}\n[riders]\ncount=1\n",
    )
    .unwrap();
    let real = Pty::open().unwrap();
    let r = twin::start(
        sc,
        &TwinOpts {
            speed: 20.0,
            hil_modem: Some(real.path.clone()),
            ..Default::default()
        },
    );
    assert!(r.is_err());
}

// ---------------------------------------------------------------- air model
//
// ADR 0016: a real tag's frame is a transmission on the twin's shared
// channel. These drive a twin `World` directly, without ptys.

use beacon_core::geo;
use beacon_sim::modem::ModemEvent;
use beacon_sim::world::{Mode, Node, World};

/// Upper-Como spot, one station, one RIB, and one virtual rider whose
/// beacons are an hour apart so it stays off the air during a test.
fn air_world(rib_behaviour: &str) -> World {
    air_world_with(rib_behaviour, "")
}

fn air_world_with(rib_behaviour: &str, channel: &str) -> World {
    let sc = Scenario::from_toml(&format!(
        r#"
name = "hil-air"
seed = 3
duration_s = 3600
[spot]
origin = {{ lat = 46.15, lon = 9.35 }}
water_polygon = "scenarios/upper-como/water.geojson"
launch_zones = [{{ lat = 46.149109, lon = 9.333255, radius_m = 70 }}]
[[station]]
id = 0xF00001
pos = {{ lat = 46.148633, lon = 9.330871 }}
[[rib]]
id = 0xF10001
start = {{ lat = 46.149109, lon = 9.333255 }}
behaviour = "{rib_behaviour}"
[riders]
count = 1
first_id = 0x000200
[tag]
interval_s = [3600.0, 3600.0, 3600.0, 3600.0, 3600.0, 3600.0]
[channel]
{channel}
"#
    ))
    .unwrap();
    let mut w = World::new(sc, 1, Mode::Twin).unwrap();
    w.advance_to(10_000);
    w.take_modem_out(Node::Station(0));
    w.take_modem_out(Node::Rib(0));
    w
}

fn keys() -> Keys {
    Keys::derive(&parse_hex_key(DEFAULT_KEY_HEX).unwrap())
}

/// A real tag's frame; `at` is a position with a fix, `None` no fix ever.
fn real_frame(id: u32, seq: u32, at: Option<(f64, f64)>, sos: bool) -> Vec<u8> {
    let pos = Position {
        lat: at.map_or(0, |(lat, _)| geo::lat_to_i24(lat)),
        lon: at.map_or(0, |(_, lon)| geo::lon_to_i24(lon)),
        state: if sos { 5 } else { 1 },
        flags: Flags(if at.is_some() { Flags::FIX_VALID } else { 0 }),
        battery: 80,
        ..Default::default()
    };
    let f = if sos {
        Frame::sos(id, seq, pos)
    } else {
        Frame::beacon(id, seq, pos)
    };
    frame::encode(&keys(), &f).unwrap().as_slice().to_vec()
}

/// A RIB host transmits `bytes` at `at_ms` through the RIB's twin modem.
fn rib_host_tx(w: &mut World, at_ms: u64, bytes: &[u8]) {
    let now_us = w.now * 1000;
    w.host_message(
        Node::Rib(0),
        HostMsg::Tx {
            tx_at_us: at_ms * 1000,
            frame: bytes,
        },
        now_us,
    );
}

/// Frames the station's twin modem delivered to its host.
fn station_heard(w: &mut World) -> Vec<(u64, i16, Vec<u8>)> {
    w.take_modem_out(Node::Station(0))
        .into_iter()
        .filter_map(|e| match e {
            ModemEvent::Rx {
                rx_done_us,
                rssi_dbm_x10,
                frame,
                ..
            } => Some((rx_done_us, rssi_dbm_x10, frame)),
            _ => None,
        })
        .collect()
}

const RIB_FRAME: &[u8] = b"a frame from the RIB, 32 bytes!!";
/// On the lake, about 3.5 km from the station.
const FAR_ON_WATER: (f64, f64) = (46.12, 9.312);
/// Milan: a real tag with a fix, but nowhere near the spot.
const OFF_SPOT: (f64, f64) = (45.46, 9.19);

/// Injects `bytes` (real RSSI `rssi_dbm`) while the RIB transmits 10 ms
/// later, and returns (real frame decoded, RIB frame decoded) at the station.
fn against_rib_frame(w: &mut World, bytes: &[u8], rssi_dbm: i16) -> (bool, bool) {
    let t = w.now;
    rib_host_tx(w, t + 10, RIB_FRAME);
    w.inject_real_frame(bytes, rssi_dbm * 10, 80).unwrap();
    w.advance_to(t + 2_000);
    let heard = station_heard(w);
    (
        heard.iter().any(|h| h.2 == bytes),
        heard.iter().any(|h| h.2 == RIB_FRAME),
    )
}

#[test]
fn a_real_frame_arrives_one_airtime_later_with_the_real_rssi() {
    let mut w = air_world("idle");
    let f = real_frame(0x100, 1, None, false);
    let (id, rx_done) = w.inject_real_frame(&f, -950, 80).unwrap();
    assert_eq!((id, rx_done), (0x100, 10_062), "25 bytes at SF7: 61.7 ms");
    w.advance_to(10_061);
    assert!(station_heard(&mut w).is_empty(), "still on air");
    w.advance_to(10_062);
    assert_eq!(station_heard(&mut w), vec![(10_062_000, -950, f)]);
}

#[test]
fn real_and_virtual_frames_collide_under_the_capture_rule() {
    // No fix: the real RSSI is the frame's power at every twin receiver.
    // Strong, it destroys the RIB's overlapping frame; weak, it is lost.
    let mut w = air_world("idle");
    let strong = real_frame(0x100, 1, None, false);
    assert_eq!(against_rib_frame(&mut w, &strong, -40), (true, false));
    let weak = real_frame(0x100, 2, None, false);
    assert_eq!(against_rib_frame(&mut w, &weak, -115), (false, true));
    // Alone, the same weak frame is decoded: it was lost to the collision.
    let alone = real_frame(0x100, 3, None, false);
    w.inject_real_frame(&alone, -1150, 80).unwrap();
    let t = w.now;
    w.advance_to(t + 2_000);
    assert!(station_heard(&mut w).iter().any(|h| h.2 == alone));
}

#[test]
fn an_on_spot_position_sets_the_power_and_is_remembered() {
    let mut w = air_world("idle");
    // 3.5 km out on the lake the modelled link is ~30 dB weaker than the
    // RIB's at the beach, whatever the real modem measured on the desk.
    let far = real_frame(0x100, 1, Some(FAR_ON_WATER), false);
    assert_eq!(against_rib_frame(&mut w, &far, -40), (false, true));
    // A later frame without a fix is sent from that last position.
    let no_fix = real_frame(0x100, 2, None, false);
    assert_eq!(against_rib_frame(&mut w, &no_fix, -40), (false, true));
    // A fix off the spot does not count: the real RSSI is used.
    let elsewhere = real_frame(0x101, 1, Some(OFF_SPOT), false);
    assert_eq!(against_rib_frame(&mut w, &elsewhere, -40), (true, false));
    let placed: Vec<&str> = w
        .log
        .iter()
        .filter(|e| e["event"] == "hil_rx")
        .filter_map(|e| e["placed"].as_str())
        .collect();
    assert_eq!(placed, ["position", "position", "real_rssi"]);
}

#[test]
fn autopilot_seens_reach_the_real_modem_only_once_accepted() {
    // The RIB autopilot answers a real tag's SOS with SEEN level 2 in the
    // mobile slot (rx_done + 900 ± 50 ms). Before ADR 0016 the SEEN went to
    // the real modem even when the RIB's radio then refused it. (A fix, so
    // the autopilot has somewhere to go, ADR 0026; off the spot, so the
    // real RSSI carries it.)
    let sos = real_frame(0x100, 1, Some(OFF_SPOT), true);
    let mut w = air_world("dispatch_on_alert");
    let (_, rx_done) = w.inject_real_frame(&sos, -600, 80).unwrap();
    w.advance_to(rx_done + 2_000);
    assert_eq!(w.hil_out.len(), 1, "accepted SEEN is forwarded");
    let at = w.hil_out[0].0;
    assert!((rx_done + 850..=rx_done + 950).contains(&at), "{at}");
    assert_eq!(w.metrics.seen_dropped_duty, 0);

    // Same, but a host keeps the RIB's radio busy over the whole slot.
    let mut w = air_world("dispatch_on_alert");
    let t = w.now;
    rib_host_tx(&mut w, t + 62 + 800, &[0u8; 200]);
    let (_, rx_done) = w.inject_real_frame(&sos, -600, 80).unwrap();
    w.advance_to(rx_done + 2_000);
    assert!(w.hil_out.is_empty(), "refused SEEN is not forwarded");
    assert_eq!(w.metrics.seen_dropped_duty, 1);
}

#[test]
fn preamble_lock_ignores_a_stronger_frame_after_the_preamble() {
    // ADR 0016, with frames placed to the millisecond: the RIB starts a long
    // frame (200 bytes, ~300 ms) at t; a much stronger real frame arrives
    // `delay` ms later. The RIB frame's preamble lasts 12.5 ms at SF7.
    let run = |capture: &str, delay: u64, seq: u32| {
        let mut w = air_world_with("idle", &format!("capture = \"{capture}\""));
        let t = w.now;
        let long = [7u8; 200];
        rib_host_tx(&mut w, t, &long);
        w.advance_to(t + delay);
        let strong = real_frame(0x100, seq, None, false);
        w.inject_real_frame(&strong, -400, 80).unwrap();
        w.advance_to(t + 2_000);
        let heard = station_heard(&mut w);
        (
            heard.iter().any(|h| h.2 == strong),
            heard.iter().any(|h| h.2 == long),
        )
    };
    // During the preamble the stronger frame is captured under both rules.
    assert_eq!(run("sum", 5, 1), (true, false));
    assert_eq!(run("preamble_lock", 5, 2), (true, false));
    // After it, `sum` still captures; the locked receiver loses both.
    assert_eq!(run("sum", 50, 3), (true, false));
    assert_eq!(run("preamble_lock", 50, 4), (false, false));
}

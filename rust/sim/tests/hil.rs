//! HIL bridge (spec 11.5) without hardware: a pty plays the real modem.
//!
//! A "real tag" frame received by the real modem enters the twin as one more
//! tag; the station host answers through its twin modem; the SEEN goes out
//! through the real modem at the real modem's rx_done + 400 ms.

use std::io::{Read, Write};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use beacon_core::crypto::{Keys, parse_hex_key};
use beacon_core::frame::{self, Flags, Frame, MsgType, Position, Seen};
use beacon_core::modem_proto::{HostMsg, ModemMsg};
use beacon_core::params::RadioConfig;
use beacon_sim::pty::{HostOwned, ModemOwned, Pty, StreamDecoder, open_serial, spawn_modem_reader};
use beacon_sim::scenario::{DEFAULT_KEY_HEX, Scenario};
use beacon_sim::twin::{self, TwinOpts};

const REAL_TAG: u32 = 0x000100;

fn modem_bytes(m: ModemMsg<'_>) -> Vec<u8> {
    let mut b = vec![0u8; 400];
    let n = m.encode(&mut b).unwrap();
    b.truncate(n);
    b
}

#[test]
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
        TwinOpts {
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
    spawn_modem_reader(st, tx);
    st_w.write_all(&HostOwned::Ping { token: 1 }.encode())
        .unwrap();

    // The real modem hears an SOS from the real tag at its own clock 5000 s.
    let keys = Keys::derive(&parse_hex_key(DEFAULT_KEY_HEX).unwrap());
    let pos = Position {
        state: 5,
        flags: Flags(Flags::FIX_VALID),
        battery: 80,
        ..Default::default()
    };
    let sos = frame::encode(&keys, &Frame::sos(REAL_TAG, 77, pos)).unwrap();
    let real_rx_done: u64 = 5_000_000_000;
    real.write_lossy(&modem_bytes(ModemMsg::Rx {
        rx_done_us: real_rx_done,
        rssi_dbm_x10: -950,
        snr_db_x10: 80,
        frame: sos.as_slice(),
    }));

    // The station host sees it through the twin and answers in the shore slot.
    let end = Instant::now() + Duration::from_secs(5);
    let mut answered = false;
    while !answered && Instant::now() < end {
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
                let seen = Frame::seen(
                    0xF00001,
                    0,
                    Seen {
                        target_id: REAL_TAG,
                        target_seq: 77,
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
                answered = true;
            }
        }
    }
    assert!(
        answered,
        "station host received the real tag's frame via the twin"
    );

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
    h.stop();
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
        TwinOpts {
            speed: 20.0,
            hil_modem: Some(real.path.clone()),
            ..Default::default()
        },
    );
    assert!(r.is_err());
}

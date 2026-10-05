//! The twin's virtual modem, driven exactly as a host drives a real modem
//! over a serial port (spec 8, 11.4, ADR 0006).

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use beacon_core::crypto::{Keys, parse_hex_key};
use beacon_core::frame::{self, Frame, Seen};
use beacon_core::modem_proto::RejectReason;
use beacon_core::params::RadioConfig;
use beacon_sim::pty::{HostOwned, ModemOwned, open_serial, spawn_modem_reader};
use beacon_sim::scenario::{DEFAULT_KEY_HEX, Scenario};
use beacon_sim::twin::{self, TwinOpts};
use serde_json::Value;

fn scenario(extra: &str) -> Scenario {
    let text = format!(
        r#"
name = "twin-test"
seed = 3
duration_s = 3600
[spot]
origin = {{ lat = 46.15, lon = 9.35 }}
water_polygon = "scenarios/upper-como/water.geojson"
launch_zones = [{{ lat = 46.149109, lon = 9.333255, radius_m = 70 }}]
[[station]]
id = 0xF00001
pos = {{ lat = 46.148633, lon = 9.330871 }}
[riders]
count = 8
start_on_water = true
max_distance_m = 1500
{extra}
"#
    );
    Scenario::from_toml(&text).unwrap()
}

fn wait_for(
    rx: &Receiver<ModemOwned>,
    timeout: Duration,
    mut pred: impl FnMut(&ModemOwned) -> bool,
) -> Option<ModemOwned> {
    let end = Instant::now() + timeout;
    while Instant::now() < end {
        if let Ok(m) = rx.recv_timeout(Duration::from_millis(50))
            && pred(&m)
        {
            return Some(m);
        }
    }
    None
}

fn http(url: &str, method: &str, path: &str, body: &str) -> (u16, Value) {
    let addr = url.trim_start_matches("http://");
    let mut s = TcpStream::connect(addr).unwrap();
    write!(s, "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
    let mut resp = String::new();
    s.read_to_string(&mut resp).unwrap();
    let code = resp.split_whitespace().nth(1).unwrap().parse().unwrap();
    let json = resp.split("\r\n\r\n").nth(1).unwrap_or("null");
    (code, serde_json::from_str(json).unwrap_or(Value::Null))
}

#[test]
fn virtual_modem_speaks_spec8_over_a_pty() {
    let h = twin::start(
        scenario(""),
        TwinOpts {
            speed: 20.0,
            ..Default::default()
        },
    )
    .unwrap();
    let lines = h.discovery_lines();
    assert!(
        lines[0].contains("\"kind\":\"station\"") && lines[0].contains("\"pty\""),
        "{lines:?}"
    );
    assert!(lines.last().unwrap().contains("\"event\":\"ready\""));
    let station = &h.receivers[0];
    assert_eq!(station.id, 0xF00001);

    let port = open_serial(&station.pty).unwrap();
    let mut w = port.try_clone().unwrap();
    let (tx, rx) = mpsc::channel();
    spawn_modem_reader(port, tx);
    w.write_all(&HostOwned::Config(RadioConfig::station_v0()).encode())
        .unwrap();
    w.write_all(&HostOwned::Ping { token: 42 }.encode())
        .unwrap();
    let pong = wait_for(&rx, Duration::from_secs(3), |m| {
        matches!(m, ModemOwned::Pong { .. })
    })
    .expect("PONG");
    let ModemOwned::Pong {
        token,
        modem_now_us,
    } = pong
    else {
        unreachable!()
    };
    assert_eq!(token, 42);
    assert!(modem_now_us > 0);

    // RX frames decode with the community key and come from riders 1..=8.
    let keys = Keys::derive(&parse_hex_key(DEFAULT_KEY_HEX).unwrap());
    let mut decoded = Vec::new();
    let end = Instant::now() + Duration::from_secs(10);
    while decoded.len() < 5 && Instant::now() < end {
        if let Ok(ModemOwned::Rx {
            rx_done_us,
            frame,
            rssi_dbm_x10,
            ..
        }) = rx.recv_timeout(Duration::from_millis(100))
        {
            let f = frame::decode(&keys, &frame).expect("RX frame decodes");
            assert!((1..=8).contains(&f.header.src_id));
            assert!(rssi_dbm_x10 < 0);
            decoded.push((rx_done_us, f));
        }
    }
    assert!(decoded.len() >= 5, "got {} frames", decoded.len());

    // Schedule a SEEN in the shore slot after the latest RX: TX_DONE follows.
    let (rx_done, f) = *decoded.last().unwrap();
    let seen = Frame::seen(
        0xF00001,
        0,
        Seen {
            target_id: f.header.src_id,
            target_seq: f.header.seq,
            level: 1,
            responder_kind: 1,
        },
    );
    let bytes = frame::encode(&keys, &seen).unwrap().as_slice().to_vec();
    // The latest RX may already be > 400 ms old in simulation time; aim at
    // "now + 400 ms" from a fresh PONG instead.
    w.write_all(&HostOwned::Ping { token: 7 }.encode()).unwrap();
    let Some(ModemOwned::Pong {
        modem_now_us: now, ..
    }) = wait_for(&rx, Duration::from_secs(3), |m| {
        matches!(m, ModemOwned::Pong { token: 7, .. })
    })
    else {
        panic!("PONG 7")
    };
    assert!(now >= rx_done);
    let at = now + 400_000;
    w.write_all(
        &HostOwned::Tx {
            tx_at_us: at,
            frame: bytes.clone(),
        }
        .encode(),
    )
    .unwrap();
    let done = wait_for(&rx, Duration::from_secs(3), |m| {
        matches!(m, ModemOwned::TxDone { .. } | ModemOwned::TxRejected(_))
    })
    .expect("TX outcome");
    match done {
        ModemOwned::TxDone {
            tx_end_us,
            airtime_us,
        } => {
            assert_eq!(airtime_us, 51_456);
            assert!(
                tx_end_us >= at + 51_000 && tx_end_us <= at + 54_000,
                "{tx_end_us} vs {at}"
            );
        }
        other => panic!("expected TX_DONE, got {other:?}"),
    }

    // A TX whose time has passed is rejected with reason 2.
    w.write_all(
        &HostOwned::Tx {
            tx_at_us: 1_000,
            frame: bytes,
        }
        .encode(),
    )
    .unwrap();
    let rej = wait_for(&rx, Duration::from_secs(3), |m| {
        matches!(m, ModemOwned::TxRejected(_))
    })
    .expect("TX_REJECTED");
    assert_eq!(rej, ModemOwned::TxRejected(RejectReason::TooLate));

    // STATUS reports the configuration we sent.
    w.write_all(&HostOwned::GetStatus.encode()).unwrap();
    let Some(ModemOwned::Status(st)) = wait_for(&rx, Duration::from_secs(3), |m| {
        matches!(m, ModemOwned::Status(_))
    }) else {
        panic!("STATUS")
    };
    assert_eq!(st.config, RadioConfig::station_v0());
    assert!(st.rx_count >= 5);
    assert!(st.duty_used_ms_last_hour >= 51);

    // Control interface over HTTP.
    let (code, state) = http(&h.control_url, "GET", "/state", "");
    assert_eq!(code, 200);
    assert_eq!(state["tags"].as_array().unwrap().len(), 8);
    let (code, _) = http(&h.control_url, "POST", "/cmd", "sos 3");
    assert_eq!(code, 200);
    let (code, err) = http(&h.control_url, "POST", "/cmd", "sos 99");
    assert_eq!(code, 400, "{err}");
    let (code, _) = http(&h.control_url, "GET", "/nope", "");
    assert_eq!(code, 404);
    // Rider 3's SOS reaches the virtual modem as an SOS frame.
    let sos = wait_for(&rx, Duration::from_secs(5), |m| match m {
        ModemOwned::Rx { frame, .. } => frame::decode(&keys, frame)
            .is_ok_and(|f| f.header.src_id == 3 && f.header.msg_type == frame::MsgType::Sos),
        _ => false,
    });
    assert!(sos.is_some(), "SOS frame from rider 3");
    h.stop();
}

#[test]
fn pause_freezes_the_modem_clock() {
    let h = twin::start(
        scenario(""),
        TwinOpts {
            speed: 10.0,
            ..Default::default()
        },
    )
    .unwrap();
    h.command("pause").unwrap();
    let t1 = h.state()["t_ms"].as_u64().unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let t2 = h.state()["t_ms"].as_u64().unwrap();
    assert_eq!(t1, t2);
    assert_eq!(h.state()["paused"], Value::Bool(true));
    h.command("resume").unwrap();
    std::thread::sleep(Duration::from_millis(300));
    assert!(h.state()["t_ms"].as_u64().unwrap() > t2 + 1000);
    assert!(h.command("bogus").is_err());
    h.stop();
}

#[test]
fn a_modem_on_the_wrong_channel_hears_nothing() {
    // The twin honours the host's CONFIG on air, so the end-to-end test can
    // catch a station that configures the wrong SF or sync word.
    let h = twin::start(
        scenario(""),
        TwinOpts {
            speed: 20.0,
            ..Default::default()
        },
    )
    .unwrap();
    let port = open_serial(&h.receivers[0].pty).unwrap();
    let mut w = port.try_clone().unwrap();
    let (tx, rx) = mpsc::channel();
    spawn_modem_reader(port, tx);
    let sf8 = RadioConfig {
        sf: 8,
        ..RadioConfig::station_v0()
    };
    // CONFIG then PING: the modem answers in order, so everything queued
    // before the new CONFIG took effect arrives before the PONG. After it,
    // SF7 tags must be inaudible to an SF8 modem.
    w.write_all(&HostOwned::Config(sf8).encode()).unwrap();
    w.write_all(&HostOwned::Ping { token: 7 }.encode()).unwrap();
    wait_for(&rx, Duration::from_secs(5), |m| {
        matches!(m, ModemOwned::Pong { token: 7, .. })
    })
    .expect("PONG after CONFIG");
    let heard = wait_for(&rx, Duration::from_secs(3), |m| {
        matches!(m, ModemOwned::Rx { .. })
    });
    assert!(heard.is_none(), "an SF8 modem must not hear SF7 tags");

    w.write_all(&HostOwned::Config(RadioConfig::station_v0()).encode())
        .unwrap();
    let heard = wait_for(&rx, Duration::from_secs(5), |m| {
        matches!(m, ModemOwned::Rx { .. })
    });
    assert!(heard.is_some(), "back on SF7 the tags are heard again");
}

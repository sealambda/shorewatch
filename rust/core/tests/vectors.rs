//! Conformance: `beacon-core` against the committed test vectors (spec 6.6).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::path::PathBuf;

use beacon_core::crypto::{Keys, parse_hex_key};
use beacon_core::frame::{self, Body, FrameError, MsgType};
use beacon_core::geo;
use beacon_core::modem_proto::{self, HostMsg, ModemMsg};
use serde_json::Value;

fn load(name: &str) -> Value {
    // BEACON_REPO_ROOT: for tools that test a copy of `rust/` (`just mutants`).
    let root = std::env::var_os("BEACON_REPO_ROOT").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."),
        PathBuf::from,
    );
    let p = root.join("spec/test-vectors").join(name);
    serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap()
}

fn u(v: &Value, k: &str) -> u64 {
    v[k].as_u64().unwrap_or_else(|| panic!("{k} in {v}"))
}

#[test]
fn ota_frames_decode_and_encode() {
    let v = load("v0.json");
    let keys = Keys::derive(&parse_hex_key(v["key"].as_str().unwrap()).unwrap());
    assert_eq!(hex::encode(keys.k_enc()), v["k_enc"].as_str().unwrap());
    assert_eq!(hex::encode(keys.k_mic()), v["k_mic"].as_str().unwrap());
    let frames = v["frames"].as_array().unwrap();
    assert!(frames.len() >= 10);
    for case in frames {
        let name = case["name"].as_str().unwrap();
        let bytes = hex::decode(case["frame_hex"].as_str().unwrap()).unwrap();
        let d = frame::decode_relayed(&keys, &bytes).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        check_case(case, &d.frame);
        match (&case["inner"], d.inner) {
            (Value::Null, None) => {}
            (inner, Some(f)) => check_case(inner, &f),
            (inner, got) => panic!("{name}: inner {inner} decoded as {got:?}"),
        }
        // Re-encoding yields the exact same bytes.
        assert_eq!(
            frame::encode(&keys, &d.frame).unwrap().as_slice(),
            &bytes[..],
            "{name}"
        );
    }
}

/// A decoded frame against a case's type, header and fields.
fn check_case(case: &Value, f: &frame::Frame) {
    let name = case["name"].as_str().unwrap_or("inner");
    assert_eq!(u64::from(f.header.src_id), u(case, "src_id"), "{name}");
    assert_eq!(u64::from(f.header.seq), u(case, "seq"), "{name}");
    let fields = &case["fields"];
    {
        match (case["type"].as_str().unwrap(), f.body) {
            (t @ ("BEACON" | "SOS"), Body::Position(p)) => {
                assert_eq!(
                    f.header.msg_type,
                    if t == "SOS" {
                        MsgType::Sos
                    } else {
                        MsgType::Beacon
                    }
                );
                assert_eq!(i64::from(p.lat), fields["lat"].as_i64().unwrap(), "{name}");
                assert_eq!(i64::from(p.lon), fields["lon"].as_i64().unwrap(), "{name}");
                for (k, got) in [
                    ("speed", p.speed),
                    ("course", p.course),
                    ("state", p.state),
                    ("reason", p.reason),
                    ("flags", p.flags.0),
                    ("battery", p.battery),
                    ("fix_age", p.fix_age),
                    ("h_acc", p.h_acc),
                    ("state_age", p.state_age),
                ] {
                    assert_eq!(u64::from(got), u(fields, k), "{name}.{k}");
                }
                if let Some(i) = case.get("input") {
                    assert_eq!(
                        geo::lat_to_i24(i["lat_deg"].as_f64().unwrap()),
                        p.lat,
                        "{name}"
                    );
                    assert_eq!(
                        geo::lon_to_i24(i["lon_deg"].as_f64().unwrap()),
                        p.lon,
                        "{name}"
                    );
                    assert_eq!(
                        frame::units::speed_from_mps(i["speed_mps"].as_f64().unwrap()),
                        p.speed,
                        "{name}"
                    );
                    assert_eq!(
                        frame::units::course_from_deg(i["course_deg"].as_f64().unwrap()),
                        p.course,
                        "{name}"
                    );
                }
            }
            ("SEEN", Body::Seen(s)) => {
                assert_eq!(u64::from(s.target_id), u(fields, "target_id"));
                assert_eq!(u64::from(s.target_seq), u(fields, "target_seq"));
                assert_eq!(u64::from(s.level), u(fields, "level"));
                assert_eq!(u64::from(s.responder_kind), u(fields, "responder_kind"));
            }
            ("SHORE", Body::Shore(s)) => {
                assert_eq!(
                    i64::from(s.tx_power_dbm),
                    fields["tx_power_dbm"].as_i64().unwrap()
                );
                assert_eq!(u64::from(s.period_s), u(fields, "period_s"));
            }
            ("RELAY", Body::Relay(r)) => {
                assert_eq!(u64::from(r.hops), u(fields, "hops"), "{name}");
                assert_eq!(i64::from(r.rssi_dbm), fields["rssi_dbm"].as_i64().unwrap());
                assert_eq!(
                    i64::from(r.snr_db_x4),
                    fields["snr_db_x4"].as_i64().unwrap()
                );
                assert_eq!(
                    hex::encode(r.inner.as_slice()),
                    fields["inner_hex"].as_str().unwrap(),
                    "{name}"
                );
            }
            (t, b) => panic!("{name}: type {t} decoded as {b:?}"),
        }
    }
}

#[test]
fn ota_error_cases() {
    let v = load("v0.json");
    let keys = Keys::derive(&parse_hex_key(v["key"].as_str().unwrap()).unwrap());
    for case in v["errors"].as_array().unwrap() {
        let bytes = hex::decode(case["frame_hex"].as_str().unwrap()).unwrap();
        let want = case["error"].as_str().unwrap();
        assert_eq!(
            frame::decode(&keys, &bytes).map_err(FrameError::as_str),
            Err(want),
            "{}",
            case["name"]
        );
    }
}

#[test]
fn geo_cases() {
    let v = load("v0.json");
    for g in v["geo"].as_array().unwrap() {
        let d = g["deg"].as_f64().unwrap();
        assert_eq!(
            i64::from(geo::lat_to_i24(d)),
            g["lat_i24"].as_i64().unwrap(),
            "lat {d}"
        );
        assert_eq!(
            i64::from(geo::lon_to_i24(d)),
            g["lon_i24"].as_i64().unwrap(),
            "lon {d}"
        );
    }
}

#[test]
fn modem_messages() {
    let v = load("modem-v0.json");
    assert_eq!(
        u64::from(modem_proto::crc16_ccitt_false(b"123456789")),
        u(&v["crc16_check"], "crc")
    );
    for case in v["messages"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let wire = hex::decode(case["wire_hex"].as_str().unwrap()).unwrap();
        let raw_want = hex::decode(case["raw_hex"].as_str().unwrap()).unwrap();
        let mut scratch = [0u8; modem_proto::MAX_RAW + 4];
        let raw = modem_proto::unframe(&wire[..wire.len() - 1], &mut scratch).unwrap();
        assert_eq!(raw, &raw_want[..], "{name}");
        let mut out = [0u8; modem_proto::MAX_ENCODED];
        let n = match case["direction"].as_str().unwrap() {
            "host_to_modem" => HostMsg::parse_raw(raw).unwrap().encode(&mut out).unwrap(),
            _ => ModemMsg::parse_raw(raw).unwrap().encode(&mut out).unwrap(),
        };
        assert_eq!(&out[..n], &wire[..], "{name}");
    }
}

/// Signed firmware images (spec 10.7), checked as a bootloader would.
#[cfg(feature = "fw-verify")]
#[test]
fn fwimage_cases_verify_as_recorded() {
    use beacon_core::fwimage::{self, Expect, Target, layout};
    let v = load("fwimage-v1.json");
    assert_eq!(u(&v, "format"), u64::from(fwimage::FORMAT));
    assert_eq!(
        u(&v["layout"], "active_start"),
        u64::from(layout::ACTIVE_START)
    );
    assert_eq!(u(&v["layout"], "active_len"), u64::from(layout::ACTIVE_LEN));
    let mut key = [0u8; 32];
    hex::decode_to_slice(v["public_key_hex"].as_str().unwrap(), &mut key).unwrap();
    let cases = v["cases"].as_array().unwrap();
    assert!(cases.len() >= 10);
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let file = hex::decode(case["file_hex"].as_str().unwrap()).unwrap();
        let expect = Expect {
            target: Target::from_u8(u8::try_from(u(&case["expect"], "target")).unwrap()).unwrap(),
            min_version: u32::try_from(u(&case["expect"], "min_version")).unwrap(),
        };
        let mut src = file.as_slice();
        let got = fwimage::verify(&mut src, u32::try_from(file.len()).unwrap(), expect, &[key]);
        match (&case["result"]["ok"], case["result"]["error"].as_str()) {
            (ok, None) => {
                let info = got.unwrap_or_else(|e| panic!("{name}: {e:?}"));
                assert_eq!(u64::from(info.target as u8), u(ok, "target"), "{name}");
                assert_eq!(u64::from(info.version), u(ok, "version"), "{name}");
            }
            (_, Some(err)) => {
                assert_eq!(got.map_err(fwimage::ImageError::as_str), Err(err), "{name}");
            }
        }
    }
}

/// Areas of responsibility (spec 14.10, ADR 0137): the decision both the
/// simulator and the station make, from `areas-v0.json`.
#[test]
fn areas_v0() {
    use beacon_core::areas::{self, Area, Slot};
    use beacon_core::frame::{Flags, Position};
    use beacon_core::params::SchedParams;

    let v = load("areas-v0.json");
    let p = SchedParams::v0();
    assert_eq!(p.seen_defer.as_secs(), u(&v, "seen_defer_s"));
    let rings: Vec<(u32, Vec<geo::LatLon>)> = v["areas"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| {
            let ring = a["ring"]
                .as_array()
                .unwrap()
                .iter()
                .map(|q| geo::LatLon::new(q[1].as_f64().unwrap(), q[0].as_f64().unwrap()))
                .collect();
            (u32::try_from(u(a, "station_id")).unwrap(), ring)
        })
        .collect();
    let list: Vec<Area> = rings
        .iter()
        .map(|(id, r)| Area {
            station_id: *id,
            ring: r,
        })
        .collect();
    let slot = |s: &str| match s {
        "own" => Slot::Own,
        "deferred" => Slot::Deferred,
        _ => panic!("slot {s}"),
    };
    for c in v["cases"].as_array().unwrap() {
        let mut flags = Flags(0);
        flags.set(Flags::FIX_VALID, c["fix_valid"].as_bool().unwrap());
        flags.set(Flags::SEEN_RECEIVED, c["seen_received"].as_bool().unwrap());
        let pos = Position {
            lat: geo::lat_to_i24(c["lat"].as_f64().unwrap()),
            lon: geo::lon_to_i24(c["lon"].as_f64().unwrap()),
            state: 4,
            flags,
            state_age: u8::try_from(u(c, "state_age")).unwrap(),
            ..Position::default()
        };
        let got = areas::answer(
            u32::try_from(u(c, "station_id")).unwrap(),
            &list,
            &pos,
            u8::try_from(u(c, "level")).unwrap(),
            slot(c["no_position_slot"].as_str().unwrap()),
            &p,
        );
        let want = c["expect"].as_str().map(slot);
        assert_eq!(got, want, "{}", c["name"]);
    }
}

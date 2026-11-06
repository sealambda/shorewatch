//! Test-vector generator (spec 6.6).
//!
//! Writes `spec/test-vectors/v0.json` (over-the-air frames),
//! `spec/test-vectors/modem-v0.json` (modem serial protocol) and
//! `spec/test-vectors/fwimage-v1.json` (signed firmware images, spec 10.7).
//! `core`, the station codec (frames and modem) and the Python checker must
//! pass every case in CI.
//!
//! Usage: `vecgen [--out-dir spec/test-vectors] [--check]`
//! `--check` regenerates in memory and fails if the committed files differ.

use std::path::PathBuf;
use std::process::ExitCode;

use beacon_core::crypto::{Keys, parse_hex_key};
use beacon_core::frame::{
    self, Flags, Frame, FrameBuf, Header, MsgType, Position, Relay, Seen, Shore, units,
};
use beacon_core::fwimage::{self, Expect, ImageInfo, Target, layout};
use beacon_core::geo;
use beacon_core::modem_proto::{self, HostMsg, ModemMsg, RejectReason, Status};
use beacon_core::params::RadioConfig;
use beacon_tools::fwsign;
use serde_json::{Value, json};

const KEY_HEX: &str = "000102030405060708090a0b0c0d0e0f";

/// A position given in engineering units, as a tag would produce it.
#[derive(Clone, Copy)]
struct PosInput {
    lat_deg: f64,
    lon_deg: f64,
    speed_mps: f64,
    course_deg: f64,
    state: u8,
    reason: u8,
    flags: u8,
    battery: u8,
    fix_age_s: u64,
    h_acc_m: u64,
    state_age_s: u64,
}

impl PosInput {
    fn to_position(self) -> Position {
        Position {
            lat: geo::lat_to_i24(self.lat_deg),
            lon: geo::lon_to_i24(self.lon_deg),
            speed: units::speed_from_mps(self.speed_mps),
            course: units::course_from_deg(self.course_deg),
            state: self.state,
            reason: self.reason,
            flags: Flags(self.flags),
            battery: self.battery,
            fix_age: units::sat_u8(self.fix_age_s),
            h_acc: units::sat_u8(self.h_acc_m),
            state_age: units::state_age_from_s(self.state_age_s),
        }
    }

    fn json(&self) -> Value {
        json!({
            "lat_deg": self.lat_deg,
            "lon_deg": self.lon_deg,
            "speed_mps": self.speed_mps,
            "course_deg": self.course_deg,
            "state": self.state,
            "reason": self.reason,
            "flags": self.flags,
            "battery": self.battery,
            "fix_age_s": self.fix_age_s,
            "h_acc_m": self.h_acc_m,
            "state_age_s": self.state_age_s,
        })
    }
}

fn position_fields(p: &Position) -> Value {
    json!({
        "lat": p.lat,
        "lon": p.lon,
        "speed": p.speed,
        "course": p.course,
        "state": p.state,
        "reason": p.reason,
        "flags": p.flags.0,
        "battery": p.battery,
        "fix_age": p.fix_age,
        "h_acc": p.h_acc,
        "state_age": p.state_age,
    })
}

fn type_name(t: MsgType) -> &'static str {
    match t {
        MsgType::Beacon => "BEACON",
        MsgType::Sos => "SOS",
        MsgType::Seen => "SEEN",
        MsgType::Relay => "RELAY",
        MsgType::Shore => "SHORE",
    }
}

fn position_case(
    keys: &Keys,
    name: &str,
    desc: &str,
    t: MsgType,
    src: u32,
    seq: u32,
    input: PosInput,
) -> Value {
    let pos = input.to_position();
    let f = match t {
        MsgType::Sos => Frame::sos(src, seq, pos),
        _ => Frame::beacon(src, seq, pos),
    };
    let fb = frame::encode(keys, &f).expect("encode");
    assert_eq!(frame::decode(keys, fb.as_slice()).expect("decode"), f);
    json!({
        "name": name,
        "description": desc,
        "type": type_name(t),
        "src_id": src,
        "seq": seq,
        "input": input.json(),
        "fields": position_fields(&pos),
        "frame_hex": hex::encode(fb.as_slice()),
    })
}

fn seen_case(keys: &Keys, name: &str, src: u32, seq: u32, s: Seen) -> Value {
    let f = Frame::seen(src, seq, s);
    let fb = frame::encode(keys, &f).expect("encode");
    assert_eq!(frame::decode(keys, fb.as_slice()).expect("decode"), f);
    json!({
        "name": name,
        "description": format!("SEEN level {} from {:#08x}", s.level, src),
        "type": "SEEN",
        "src_id": src,
        "seq": seq,
        "fields": {
            "target_id": s.target_id,
            "target_seq": s.target_seq,
            "level": s.level,
            "responder_kind": s.responder_kind,
        },
        "frame_hex": hex::encode(fb.as_slice()),
    })
}

fn error_case(keys: &Keys, name: &str, desc: &str, bytes: &[u8], error: &str) -> Value {
    let got = frame::decode(keys, bytes).expect_err("must fail");
    assert_eq!(got.as_str(), error, "{name}");
    json!({ "name": name, "description": desc, "frame_hex": hex::encode(bytes), "error": error })
}

fn shore_case(keys: &Keys, name: &str, src: u32, seq: u32, s: Shore) -> Value {
    let f = Frame::shore(src, seq, s);
    let fb = frame::encode(keys, &f).expect("encode");
    assert_eq!(frame::decode(keys, fb.as_slice()).expect("decode"), f);
    json!({
        "name": name,
        "description": format!("SHORE from {src:#08x}, {} dBm every {} s", s.tx_power_dbm, s.period_s),
        "type": "SHORE",
        "src_id": src,
        "seq": seq,
        "fields": { "tx_power_dbm": s.tx_power_dbm, "period_s": s.period_s },
        "frame_hex": hex::encode(fb.as_slice()),
    })
}

/// A RELAY of `inner`, a frame case built above; the case carries the inner
/// frame's own case under `inner` (6.7).
fn relay_case(
    keys: &Keys,
    name: &str,
    desc: &str,
    src: u32,
    seq: u32,
    hops: u8,
    inner: &Value,
) -> Value {
    let inner_bytes = hex::decode(inner["frame_hex"].as_str().expect("hex")).expect("hex");
    let relay = Relay {
        hops,
        rssi_dbm: -97,
        snr_db_x4: -18,
        inner: FrameBuf::from_slice(&inner_bytes).expect("fits"),
    };
    let f = Frame::relay(src, seq, relay);
    let fb = frame::encode(keys, &f).expect("encode");
    let d = frame::decode_relayed(keys, fb.as_slice()).expect("decode");
    assert_eq!(d.frame, f);
    assert_eq!(
        d.inner,
        Some(frame::decode(keys, &inner_bytes).expect("inner"))
    );
    json!({
        "name": name,
        "description": desc,
        "type": "RELAY",
        "src_id": src,
        "seq": seq,
        "fields": {
            "hops": hops,
            "rssi_dbm": relay.rssi_dbm,
            "snr_db_x4": relay.snr_db_x4,
            "inner_hex": inner["frame_hex"],
        },
        "inner": {
            "type": inner["type"],
            "src_id": inner["src_id"],
            "seq": inner["seq"],
            "fields": inner["fields"],
        },
        "frame_hex": hex::encode(fb.as_slice()),
    })
}

fn find_case(frames: &[Value], name: &str) -> Value {
    frames
        .iter()
        .find(|c| c["name"] == name)
        .cloned()
        .expect("case")
}

/// A RELAY body by hand: prefix plus the inner frame.
fn relay_plain(hops: u8, inner: &[u8]) -> Vec<u8> {
    [
        &[hops, (-97i8).to_le_bytes()[0], (-18i8).to_le_bytes()[0]][..],
        inner,
    ]
    .concat()
}

/// Builds a frame by hand (bypassing encode's checks) with a valid MIC.
fn raw_frame(keys: &Keys, header: [u8; 7], plain_body: &[u8]) -> Vec<u8> {
    let mut body = plain_body.to_vec();
    keys.apply_ctr(&header, &mut body);
    let mic = keys.mic(&header, &body);
    [&header[..], &body, &mic].concat()
}

#[expect(
    clippy::too_many_lines,
    reason = "one list of over-the-air vector cases, read top to bottom"
)]
fn ota_vectors() -> Value {
    let key = parse_hex_key(KEY_HEX).expect("key");
    let keys = Keys::derive(&key);
    let fix = Flags::FIX_VALID;
    let tag = 0x00_0123;

    let mut frames = vec![
        position_case(
            &keys,
            "beacon_normal",
            "Riding wing rider on upper Lake Como",
            MsgType::Beacon,
            tag,
            1000,
            PosInput {
                lat_deg: 46.1501,
                lon_deg: 9.3502,
                speed_mps: 8.54,
                course_deg: 200.0,
                state: 1,
                reason: 0,
                flags: fix,
                battery: 87,
                fix_age_s: 0,
                h_acc_m: 3,
                state_age_s: 125,
            },
        ),
        position_case(
            &keys,
            "beacon_no_fix",
            "Last known position, fix_valid = 0, growing fix_age",
            MsgType::Beacon,
            tag,
            1001,
            PosInput {
                lat_deg: 46.1501,
                lon_deg: 9.3502,
                speed_mps: 0.0,
                course_deg: 0.0,
                state: 2,
                reason: 0,
                flags: 0,
                battery: 86,
                fix_age_s: 47,
                h_acc_m: 3,
                state_age_s: 40,
            },
        ),
        position_case(
            &keys,
            "beacon_never_fixed",
            "No fix since boot: 0/0, fix_age and h_acc 255, battery unknown",
            MsgType::Beacon,
            tag,
            0,
            PosInput {
                lat_deg: 0.0,
                lon_deg: 0.0,
                speed_mps: 0.0,
                course_deg: 0.0,
                state: 0,
                reason: 0,
                flags: 0,
                battery: 255,
                fix_age_s: 255,
                h_acc_m: 255,
                state_age_s: 0,
            },
        ),
        position_case(
            &keys,
            "sos",
            "Manual SOS, seen and responder flags set",
            MsgType::Sos,
            0x0F_FFFF,
            0x00FF_FFFE,
            PosInput {
                lat_deg: 46.16,
                lon_deg: 9.33,
                speed_mps: 0.3,
                course_deg: 90.0,
                state: 5,
                reason: 0,
                flags: fix | Flags::SEEN_RECEIVED | Flags::RESPONDER_COMING,
                battery: 40,
                fix_age_s: 1,
                h_acc_m: 5,
                state_age_s: 30,
            },
        ),
        position_case(
            &keys,
            "alert_impact_low_battery",
            "ALERT after impact, low battery, test mode",
            MsgType::Beacon,
            0x00_0001,
            7,
            PosInput {
                lat_deg: -33.9,
                lon_deg: 18.4,
                speed_mps: 0.1,
                course_deg: 359.9,
                state: 4,
                reason: 0,
                flags: fix | Flags::LOW_BATTERY | Flags::IMPACT_DETECTED | Flags::TEST_MODE,
                battery: 4,
                fix_age_s: 2,
                h_acc_m: 8,
                state_age_s: 600,
            },
        ),
        position_case(
            &keys,
            "stopped_resolved_remotely",
            "STOPPED after a SEEN level 3 ended the SOS (ADR 0122)",
            MsgType::Beacon,
            tag,
            3001,
            PosInput {
                lat_deg: 46.155,
                lon_deg: 9.34,
                speed_mps: 0.4,
                course_deg: 180.0,
                state: 2,
                reason: 0,
                flags: fix | Flags::RESOLVED_REMOTELY,
                battery: 61,
                fix_age_s: 0,
                h_acc_m: 3,
                state_age_s: 20,
            },
        ),
        position_case(
            &keys,
            "beacon_sensor_fault",
            "RIDING with the accelerometer missing or stalled (ADR 0129)",
            MsgType::Beacon,
            tag,
            3002,
            PosInput {
                lat_deg: 46.152,
                lon_deg: 9.338,
                speed_mps: 7.4,
                course_deg: 30.0,
                state: 1,
                reason: 0,
                flags: fix | Flags::SENSOR_FAULT,
                battery: 80,
                fix_age_s: 0,
                h_acc_m: 3,
                state_age_s: 300,
            },
        ),
        position_case(
            &keys,
            "latlon_zero",
            "lat = lon = 0",
            MsgType::Beacon,
            tag,
            2000,
            PosInput {
                lat_deg: 0.0,
                lon_deg: 0.0,
                speed_mps: 1.0,
                course_deg: 45.0,
                state: 1,
                reason: 0,
                flags: fix,
                battery: 50,
                fix_age_s: 0,
                h_acc_m: 1,
                state_age_s: 0,
            },
        ),
        position_case(
            &keys,
            "latlon_max",
            "lat = +90, lon = +180 clamp to the i24 maximum",
            MsgType::Beacon,
            tag,
            2001,
            PosInput {
                lat_deg: 90.0,
                lon_deg: 180.0,
                speed_mps: 1.0,
                course_deg: 180.0,
                state: 1,
                reason: 0,
                flags: fix,
                battery: 50,
                fix_age_s: 0,
                h_acc_m: 1,
                state_age_s: 0,
            },
        ),
        position_case(
            &keys,
            "latlon_min",
            "lat = -90, lon = -180 hit the i24 minimum",
            MsgType::Beacon,
            tag,
            2002,
            PosInput {
                lat_deg: -90.0,
                lon_deg: -180.0,
                speed_mps: 1.0,
                course_deg: 270.0,
                state: 1,
                reason: 0,
                flags: fix,
                battery: 50,
                fix_age_s: 0,
                h_acc_m: 1,
                state_age_s: 0,
            },
        ),
        position_case(
            &keys,
            "saturation",
            "speed, fix_age, h_acc and state_age saturate at 255",
            MsgType::Beacon,
            tag,
            2003,
            PosInput {
                lat_deg: 46.0,
                lon_deg: 9.0,
                speed_mps: 31.0,
                course_deg: 10.0,
                state: 2,
                reason: 0,
                flags: 0,
                battery: 100,
                fix_age_s: 4000,
                h_acc_m: 900,
                // ADR 0136: 3000 s no longer saturates; 30000 s keeps the bytes.
                state_age_s: 30_000,
            },
        ),
        position_case(
            &keys,
            "state_age_coarse_start",
            "state_age 1800 s is 180, the first 5-minute step (ADR 0136)",
            MsgType::Beacon,
            tag,
            2004,
            PosInput {
                lat_deg: 46.0,
                lon_deg: 9.0,
                speed_mps: 0.0,
                course_deg: 0.0,
                state: 2,
                reason: 0,
                flags: fix,
                battery: 70,
                fix_age_s: 1,
                h_acc_m: 3,
                state_age_s: 1800,
            },
        ),
        position_case(
            &keys,
            "state_age_coarse",
            "state_age 7265 s rounds down to 198, 2 h (ADR 0136)",
            MsgType::Sos,
            tag,
            2005,
            PosInput {
                lat_deg: 46.0,
                lon_deg: 9.0,
                speed_mps: 0.2,
                course_deg: 0.0,
                state: 5,
                reason: 5,
                flags: fix,
                battery: 40,
                fix_age_s: 1,
                h_acc_m: 3,
                state_age_s: 7265,
            },
        ),
    ];
    for level in 1..=3u8 {
        let (src, kind) = if level == 2 {
            (0xF1_0001, 2)
        } else {
            (0xF0_0001, 1)
        };
        frames.push(seen_case(
            &keys,
            &format!("seen_level_{level}"),
            src,
            40 + u32::from(level),
            Seen {
                target_id: tag,
                target_seq: 1000,
                level,
                responder_kind: kind,
            },
        ));
    }

    // Alert reason in the high nibble of `state` (ADR 0114).
    let reason_pos = |state: u8, reason: u8, flags: u8| PosInput {
        lat_deg: 46.1523,
        lon_deg: 9.3311,
        speed_mps: 0.2,
        course_deg: 270.0,
        state,
        reason,
        flags,
        battery: 72,
        fix_age_s: 1,
        h_acc_m: 4,
        state_age_s: 20,
    };
    for (name, desc, t, state, reason, extra) in [
        (
            "prealert_stopped_timeout",
            "PRE_ALERT after the stop timer: state byte 0x13",
            MsgType::Beacon,
            3,
            1,
            0,
        ),
        (
            "alert_impact",
            "ALERT after impact then stillness: state byte 0x24",
            MsgType::Beacon,
            4,
            2,
            Flags::IMPACT_DETECTED,
        ),
        (
            "sos_manual",
            "Manual SOS: state byte 0x55",
            MsgType::Sos,
            5,
            5,
            0,
        ),
        (
            "alert_reserved_reason",
            "ALERT with reserved reason 15: state byte 0xF4, accepted",
            MsgType::Beacon,
            4,
            15,
            0,
        ),
    ] {
        frames.push(position_case(
            &keys,
            name,
            desc,
            t,
            0x00_0789,
            500 + u32::from(reason),
            reason_pos(state, reason, fix | extra),
        ));
    }

    // SHORE (6.8, ADR 0113).
    frames.push(shore_case(
        &keys,
        "shore",
        0xF0_0001,
        77,
        Shore {
            tx_power_dbm: 14,
            period_s: 60,
        },
    ));

    // RELAY (6.7, ADR 0112): a tag relays an SOS, an ALERT BEACON and a SEEN.
    let relayer = 0x00_0456;
    let relays = [
        ("sos_manual", "an SOS"),
        ("alert_impact", "an ALERT BEACON"),
        ("seen_level_1", "a station's SEEN"),
    ];
    let mut seq = 300;
    for hops in [1u8, 2] {
        for (inner, what) in relays {
            let inner = find_case(&frames, inner);
            let name = format!(
                "relay_{}_hops_{hops}",
                inner["type"].as_str().expect("type").to_lowercase()
            );
            let name = if inner["type"] == "BEACON" {
                format!("relay_alert_hops_{hops}")
            } else {
                name
            };
            frames.push(relay_case(
                &keys,
                &name,
                &format!("RELAY of {what} at hops {hops}"),
                relayer,
                seq,
                hops,
                &inner,
            ));
            seq += 1;
        }
    }

    let good = frame::encode(
        &keys,
        &Frame::beacon(
            tag,
            1000,
            PosInput {
                lat_deg: 46.1501,
                lon_deg: 9.3502,
                speed_mps: 8.54,
                course_deg: 200.0,
                state: 1,
                reason: 0,
                flags: fix,
                battery: 87,
                fix_age_s: 0,
                h_acc_m: 3,
                state_age_s: 125,
            }
            .to_position(),
        ),
    )
    .expect("encode");
    let g = good.as_slice();
    let mut bad_mic = g.to_vec();
    bad_mic[24] ^= 0x01;
    let mut bad_body = g.to_vec();
    bad_body[10] ^= 0x80;
    let mut v1 = g.to_vec();
    v1[0] = 0x11;
    let mut t6 = g.to_vec();
    t6[0] = 0x06;
    let foreign = frame::encode(
        &Keys::derive(&[0xAA; 16]),
        &Frame::beacon(tag, 1000, Position::default()),
    )
    .expect("encode");
    let reserved = raw_frame(
        &keys,
        Header {
            msg_type: MsgType::Beacon,
            src_id: 0,
            seq: 5,
        }
        .to_bytes(),
        &[0u8; 14],
    );
    let sos_bytes = hex::decode(
        find_case(&frames, "sos_manual")["frame_hex"]
            .as_str()
            .expect("hex"),
    )
    .expect("hex");
    let mut bad_inner = sos_bytes.clone();
    bad_inner[24] ^= 0x01;
    let nested = raw_frame(
        &keys,
        Header {
            msg_type: MsgType::Relay,
            src_id: relayer,
            seq: 9,
        }
        .to_bytes(),
        &[0u8; 14],
    );
    let relay_raw = |hops: u8, inner: &[u8]| {
        raw_frame(
            &keys,
            Header {
                msg_type: MsgType::Relay,
                src_id: relayer,
                seq: 400,
            }
            .to_bytes(),
            &relay_plain(hops, inner),
        )
    };
    let mut state6 = [0u8; 14];
    state6[8] = 0x06;
    let errors = vec![
        error_case(
            &keys,
            "bad_mic",
            "beacon_normal with the last MIC byte flipped",
            &bad_mic,
            "bad_mic",
        ),
        error_case(
            &keys,
            "bad_mic_body_flip",
            "beacon_normal with a ciphertext bit flipped",
            &bad_body,
            "bad_mic",
        ),
        error_case(
            &keys,
            "foreign_key",
            "Valid frame under another community key",
            foreign.as_slice(),
            "bad_mic",
        ),
        error_case(
            &keys,
            "truncated",
            "beacon_normal without its last byte",
            &g[..24],
            "bad_length",
        ),
        error_case(
            &keys,
            "too_short",
            "Shorter than header + MIC",
            &g[..10],
            "too_short",
        ),
        error_case(
            &keys,
            "unsupported_version",
            "Version nibble 1",
            &v1,
            "unsupported_version",
        ),
        error_case(
            &keys,
            "unknown_type",
            "Reserved message type 0x6",
            &t6,
            "unknown_type",
        ),
        error_case(
            &keys,
            "state_6",
            "BEACON with state 6 and reason 0: no such state (ADR 0114)",
            &raw_frame(
                &keys,
                Header {
                    msg_type: MsgType::Beacon,
                    src_id: tag,
                    seq: 2100,
                }
                .to_bytes(),
                &state6,
            ),
            "bad_field",
        ),
        error_case(
            &keys,
            "shore_period_zero",
            "SHORE with period_s 0 (6.8)",
            &raw_frame(
                &keys,
                Header {
                    msg_type: MsgType::Shore,
                    src_id: 0xF0_0001,
                    seq: 78,
                }
                .to_bytes(),
                &[14, 0],
            ),
            "bad_field",
        ),
        error_case(
            &keys,
            "relay_bad_inner_mic",
            "RELAY whose inner SOS fails its own MIC (6.7)",
            &relay_raw(1, &bad_inner),
            "bad_relay",
        ),
        error_case(
            &keys,
            "relay_nested",
            "RELAY whose inner frame is itself a RELAY header with a valid MIC (6.7)",
            &relay_raw(1, &nested),
            "bad_relay",
        ),
        error_case(
            &keys,
            "relay_riding_beacon",
            "RELAY of a BEACON in state RIDING: not distress (6.7)",
            &relay_raw(1, g),
            "bad_relay",
        ),
        error_case(
            &keys,
            "relay_hops_0",
            "RELAY at hops 0 (6.7)",
            &relay_raw(0, &sos_bytes),
            "bad_relay",
        ),
        error_case(
            &keys,
            "relay_hops_3",
            "RELAY at hops 3 (6.7)",
            &relay_raw(3, &sos_bytes),
            "bad_relay",
        ),
        error_case(
            &keys,
            "reserved_src_id",
            "Valid MIC but src_id 0x000000",
            &reserved,
            "reserved_id",
        ),
    ];

    let geo_cases: Vec<Value> = [0.0, 0.5, -0.5, 46.1501, -33.9, 89.99999, 90.0, -90.0, 179.99999, 180.0, -180.0, 1e-7, -1e-7]
        .iter()
        .map(|d: &f64| json!({ "deg": d, "lat_i24": geo::lat_to_i24(*d), "lon_i24": geo::lon_to_i24(*d) }))
        .collect();

    json!({
        "description": "Over-the-air protocol v0 test vectors (docs/spec/06-over-the-air-protocol-v0.md). Generated by `just vectors`; do not edit.",
        "protocol_version": frame::PROTOCOL_VERSION,
        "key": KEY_HEX,
        "k_enc": hex::encode(keys.k_enc()),
        "k_mic": hex::encode(keys.k_mic()),
        "frames": frames,
        "errors": errors,
        "geo": geo_cases,
    })
}

fn modem_case(name: &str, dir: &str, fields: &Value, raw: &[u8], wire: &[u8]) -> Value {
    json!({ "name": name, "direction": dir, "fields": fields, "raw_hex": hex::encode(raw), "wire_hex": hex::encode(wire) })
}

#[expect(
    clippy::too_many_lines,
    reason = "one list of modem vector cases, read top to bottom"
)]
fn modem_vectors() -> Value {
    let frame = hex::decode("0123010000e80300112233445566778899aabbccddeeff0011").expect("hex");
    let mut cases = Vec::new();
    let mut push_host = |name: &str, m: HostMsg<'_>, fields: Value| {
        let mut raw = [0u8; modem_proto::MAX_RAW];
        let n = m.write_raw(&mut raw).expect("raw");
        let mut wire = [0u8; modem_proto::MAX_ENCODED];
        let w = m.encode(&mut wire).expect("wire");
        cases.push(modem_case(
            name,
            "host_to_modem",
            &fields,
            &raw[..n],
            &wire[..w],
        ));
    };
    let c = RadioConfig::station_v0();
    push_host(
        "config",
        HostMsg::Config(c),
        json!({ "freq_hz": c.freq_hz, "sf": c.sf, "bw_khz": c.bw_khz, "cr": c.cr, "preamble": c.preamble, "sync_word": c.sync_word, "tx_power_dbm": c.tx_power_dbm }),
    );
    push_host(
        "tx_scheduled",
        HostMsg::Tx {
            tx_at_us: 12_345_678_901,
            frame: &frame,
        },
        json!({ "tx_at_us": 12_345_678_901u64, "frame_hex": hex::encode(&frame) }),
    );
    push_host(
        "tx_asap",
        HostMsg::Tx {
            tx_at_us: 0,
            frame: &frame[..19],
        },
        json!({ "tx_at_us": 0, "frame_hex": hex::encode(&frame[..19]) }),
    );
    push_host(
        "ping",
        HostMsg::Ping { token: 0xDEAD_BEEF },
        json!({ "token": 0xDEAD_BEEF_u32 }),
    );
    push_host("get_status", HostMsg::GetStatus, json!({}));
    // ADR 0100: raw ‖ crc ends in exactly 254 non-zero bytes after a zero (the
    // low byte of tx_at_us). Our encoder writes a trailing 0x01 group there,
    // where canonical COBS stops one byte earlier; this pins that choice.
    let tx_at_us = 0x0102_0304_0506_0700_u64;
    let cobs_tail = (1..=u8::MAX)
        .map(|fill| {
            let mut f = [0u8; 244];
            for (i, b) in f.iter_mut().enumerate() {
                *b = u8::try_from(i % 255 + 1).expect("1..=255");
            }
            f[243] = fill;
            f
        })
        .find(|f| {
            let mut raw = [0u8; modem_proto::MAX_RAW];
            let n = HostMsg::Tx { tx_at_us, frame: f }
                .write_raw(&mut raw)
                .expect("raw");
            let crc = modem_proto::crc16_ccitt_false(&raw[..n]).to_le_bytes();
            !crc.contains(&0)
        })
        .expect("a fill byte with a zero-free CRC");
    push_host(
        "tx_cobs_254_tail",
        HostMsg::Tx {
            tx_at_us,
            frame: &cobs_tail,
        },
        json!({ "tx_at_us": tx_at_us, "frame_hex": hex::encode(cobs_tail) }),
    );

    let mut push_modem = |name: &str, m: ModemMsg<'_>, fields: Value| {
        let mut raw = [0u8; modem_proto::MAX_RAW];
        let n = m.write_raw(&mut raw).expect("raw");
        let mut wire = [0u8; modem_proto::MAX_ENCODED];
        let w = m.encode(&mut wire).expect("wire");
        cases.push(modem_case(
            name,
            "modem_to_host",
            &fields,
            &raw[..n],
            &wire[..w],
        ));
    };
    push_modem(
        "rx",
        ModemMsg::Rx {
            rx_done_us: 987_654_321,
            rssi_dbm_x10: -1123,
            snr_db_x10: -45,
            frame: &frame,
        },
        json!({ "rx_done_us": 987_654_321u64, "rssi_dbm_x10": -1123, "snr_db_x10": -45, "frame_hex": hex::encode(&frame) }),
    );
    push_modem(
        "tx_done",
        ModemMsg::TxDone {
            tx_end_us: 1_000_051_456,
            airtime_us: 51_456,
        },
        json!({ "tx_end_us": 1_000_051_456u64, "airtime_us": 51_456 }),
    );
    push_modem(
        "tx_rejected_too_late",
        ModemMsg::TxRejected {
            reason: RejectReason::TooLate,
        },
        json!({ "reason": 2 }),
    );
    push_modem(
        "pong",
        ModemMsg::Pong {
            token: 0xDEAD_BEEF,
            modem_now_us: 5_000_000,
        },
        json!({ "token": 0xDEAD_BEEF_u32, "modem_now_us": 5_000_000 }),
    );
    let st = Status {
        fw_version: 0x0000_0100,
        uptime_s: 3600,
        duty_used_ms_last_hour: 1234,
        rx_count: 99,
        crc_error_count: 3,
        config: RadioConfig::tag_v0(),
    };
    push_modem(
        "status",
        ModemMsg::Status(st),
        json!({ "fw_version": st.fw_version, "uptime_s": 3600, "duty_used_ms_last_hour": 1234, "rx_count": 99, "crc_error_count": 3,
        "config": { "freq_hz": st.config.freq_hz, "sf": 7, "bw_khz": 125, "cr": 5, "preamble": 8, "sync_word": 0x12, "tx_power_dbm": 22 } }),
    );
    push_modem(
        "log",
        ModemMsg::Log {
            level: 2,
            text: "radio ok",
        },
        json!({ "level": 2, "text": "radio ok" }),
    );
    push_modem(
        "hello",
        ModemMsg::Hello {
            protocol_version: 0,
            fw_version: 0x0000_0100,
            radio_chip: modem_proto::RADIO_SX1262,
        },
        json!({ "protocol_version": 0, "fw_version": 256, "radio_chip": 1 }),
    );

    json!({
        "description": "Modem serial protocol v0 test vectors (docs/spec/08-radio-modem-serial-protocol.md). raw = type ‖ payload; wire = COBS(raw ‖ crc16 LE) ‖ 0x00. Generated by `just vectors`; do not edit.",
        "crc16_check": { "input_ascii": "123456789", "crc": modem_proto::crc16_ccitt_false(b"123456789") },
        "messages": cases,
    })
}

/// Signing seed of the image vectors (not the dev key: the vectors stand alone).
const FW_SEED: [u8; 32] = [0x42; 32];
const FW_OTHER_SEED: [u8; 32] = [0x43; 32];

/// A 0x180-byte image: vector table, image info, then a counting pattern.
fn fw_image(target: Target, version: u32) -> Vec<u8> {
    let mut b: Vec<u8> = (0..0x180u32).map(|i| (i % 251) as u8).collect();
    b[..4].copy_from_slice(&layout::RAM_END.to_le_bytes());
    b[4..8].copy_from_slice(&(layout::ACTIVE_START + 0x121).to_le_bytes());
    b[0x100..0x110].copy_from_slice(&ImageInfo { target, version }.to_bytes());
    b
}

fn fw_signed(image: &[u8], seed: &[u8; 32]) -> Vec<u8> {
    fwsign::sign(image, seed).expect("vector image signs").0
}

/// Signs without the signer's checks, for an image the signer would refuse.
fn fw_sign_unchecked(image: &[u8], seed: &[u8; 32]) -> Vec<u8> {
    use ed25519_dalek::Signer;
    let mut f = image.to_vec();
    f.extend_from_slice(&fwimage::header_bytes(
        u32::try_from(image.len()).expect("small"),
    ));
    let mut src = f.as_slice();
    let digest = fwimage::digest(&mut src, u32::try_from(f.len()).expect("small")).expect("digest");
    let sig = ed25519_dalek::SigningKey::from_bytes(seed).sign(&digest);
    f.extend_from_slice(&sig.to_bytes());
    f
}

fn fw_case(name: &str, desc: &str, expect: Expect, file: &[u8]) -> Value {
    let keys = [fwsign::public_key(&FW_SEED)];
    let result = match fwsign::verify(file, &keys, Some(expect)) {
        Ok(info) => json!({ "ok": { "target": info.target as u8, "version": info.version } }),
        Err(e) => json!({ "error": e.as_str() }),
    };
    json!({
        "name": name,
        "description": desc,
        "expect": { "target": expect.target as u8, "min_version": expect.min_version },
        "file_hex": hex::encode(file),
        "result": result,
    })
}

fn fwimage_vectors() -> Value {
    let modem = Expect {
        target: Target::Modem,
        min_version: 0x0000_0100,
    };
    let good = fw_signed(&fw_image(Target::Modem, 0x0000_0100), &FW_SEED);
    let mut tampered = good.clone();
    tampered[0x150] ^= 0x01;
    let mut bad_sig = good.clone();
    let last = bad_sig.len() - 1;
    bad_sig[last] ^= 0x80;
    let mut bad_vectors = fw_image(Target::Modem, 0x0000_0100);
    bad_vectors[4..8].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
    let mut bad_info = good.clone();
    bad_info[0x104] = 2;
    let mut bad_header = good.clone();
    bad_header[0x180 + 8] ^= 0x01;
    let cases = vec![
        fw_case(
            "modem_ok",
            "A modem image, the installed version again",
            modem,
            &good,
        ),
        fw_case(
            "rev_b_upgrade_ok",
            "A rev B tag image newer than the installed one",
            Expect {
                target: Target::TagRevB,
                min_version: 0x0000_0100,
            },
            &fw_signed(&fw_image(Target::TagRevB, 0x0000_0201), &FW_SEED),
        ),
        fw_case(
            "payload_tampered",
            "One image byte flipped after signing",
            modem,
            &tampered,
        ),
        fw_case(
            "signature_tampered",
            "One signature bit flipped",
            modem,
            &bad_sig,
        ),
        fw_case(
            "untrusted_key",
            "Signed with a key the bootloader does not trust",
            modem,
            &fw_signed(&fw_image(Target::Modem, 0x0000_0100), &FW_OTHER_SEED),
        ),
        fw_case(
            "wrong_target",
            "A tag image sent to a modem bootloader",
            modem,
            &fw_signed(&fw_image(Target::TagWisblock, 0x0000_0100), &FW_SEED),
        ),
        fw_case(
            "downgrade",
            "Older than the installed image",
            modem,
            &fw_signed(&fw_image(Target::Modem, 0x0000_00FF), &FW_SEED),
        ),
        fw_case(
            "bad_vectors",
            "Signed, but the reset vector is erased flash",
            modem,
            &fw_sign_unchecked(&bad_vectors, &FW_SEED),
        ),
        fw_case("bad_info_format", "Image info format 2", modem, &bad_info),
        fw_case(
            "bad_header_length",
            "Trailer image_len off by one",
            modem,
            &bad_header,
        ),
        fw_case(
            "too_short",
            "Shorter than an image info plus a trailer",
            modem,
            &good[..0x110],
        ),
    ];
    json!({
        "description": "Signed firmware images, format 1 (spec 10.7). Each case is checked by a bootloader with `expect` that trusts `public_key_hex` only; `result` is the image info or the first failed check.",
        "format": fwimage::FORMAT,
        "signing_seed_hex": hex::encode(FW_SEED),
        "public_key_hex": hex::encode(fwsign::public_key(&FW_SEED)),
        "layout": {
            "active_start": layout::ACTIVE_START,
            "active_len": layout::ACTIVE_LEN,
            "ram_start": layout::RAM_START,
            "ram_end": layout::RAM_END,
        },
        "cases": cases,
    })
}

fn main() -> ExitCode {
    let mut out_dir = PathBuf::from("spec/test-vectors");
    let mut check = false;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--out-dir" => out_dir = args.next().map(PathBuf::from).unwrap_or(out_dir),
            "--check" => check = true,
            _ => {
                eprintln!("usage: vecgen [--out-dir DIR] [--check]");
                return ExitCode::from(2);
            }
        }
    }
    let files = [
        ("v0.json", ota_vectors()),
        ("modem-v0.json", modem_vectors()),
        ("fwimage-v1.json", fwimage_vectors()),
    ];
    let mut ok = true;
    for (name, v) in files {
        let text = serde_json::to_string_pretty(&v).expect("json") + "\n";
        let path = out_dir.join(name);
        if check {
            let current = std::fs::read_to_string(&path).unwrap_or_default();
            if current != text {
                eprintln!(
                    "{} is out of date; run `just vectors` (and bump the version if bytes changed)",
                    path.display()
                );
                ok = false;
            }
        } else {
            std::fs::create_dir_all(&out_dir).expect("mkdir");
            std::fs::write(&path, text).expect("write");
            println!("wrote {}", path.display());
        }
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

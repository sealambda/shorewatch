//! Rustler NIF exposing `beacon-core` to the station (spec 14.1 `Station.Codec`).
//!
//! The wire formats live in `beacon-core`; this crate only converts between
//! Erlang terms and core types. Every function is short and allocation-light,
//! so they run as normal (non-dirty) NIFs.

use beacon_core::airtime::{airtime_us as core_airtime, LoraModulation};
use beacon_core::crypto::{Keys, KEY_LEN};
use beacon_core::frame::{self, Body, Flags, Frame, FrameError, MsgType, Position, Seen};
use beacon_core::modem_proto::{
    self, HostMsg, ModemMsg, ProtoError, RejectReason, Status, MAX_ENCODED, MAX_RAW,
};
use beacon_core::params::RadioConfig;
use rustler::types::map::map_new;
use rustler::{Atom, Binary, Encoder, Env, NewBinary, NifResult, Term};

mod atoms {
    rustler::atoms! {
        ok,
        error,
        beacon,
        sos,
        seen,
        // position fields
        lat, lon, speed, course, state, flags, battery, fix_age, h_acc, state_age,
        // seen fields
        target_id, target_seq, level, responder_kind,
        // frame errors
        too_short, bad_length, unsupported_version, unknown_type, bad_mic, reserved_id,
        out_of_range, body_mismatch, buffer_too_small, bad_key, bad_term,
        // proto errors
        cobs, crc, truncated, too_long, bad_value,
        // modem messages
        config, tx, ping, get_status, rx, tx_done, tx_rejected, pong, status, log, hello,
        host_to_modem, modem_to_host,
        // config / status fields
        freq_hz, sf, bw_khz, cr, preamble, sync_word, tx_power_dbm,
        fw_version, uptime_s, duty_used_ms_last_hour, rx_count, crc_error_count,
    }
}

fn frame_error(e: FrameError) -> Atom {
    match e {
        FrameError::TooShort => atoms::too_short(),
        FrameError::BadLength => atoms::bad_length(),
        FrameError::UnsupportedVersion => atoms::unsupported_version(),
        FrameError::UnknownType => atoms::unknown_type(),
        FrameError::BadMic => atoms::bad_mic(),
        FrameError::ReservedId => atoms::reserved_id(),
        FrameError::OutOfRange => atoms::out_of_range(),
        FrameError::BodyMismatch => atoms::body_mismatch(),
        FrameError::BufferTooSmall => atoms::buffer_too_small(),
    }
}

fn proto_error(e: ProtoError) -> Atom {
    match e {
        ProtoError::BufferTooSmall => atoms::buffer_too_small(),
        ProtoError::Cobs => atoms::cobs(),
        ProtoError::Crc => atoms::crc(),
        ProtoError::Truncated => atoms::truncated(),
        ProtoError::UnknownType => atoms::unknown_type(),
        ProtoError::TooLong => atoms::too_long(),
        ProtoError::BadValue => atoms::bad_value(),
    }
}

fn keys_from(key: &Binary) -> Result<Keys, Atom> {
    let k: [u8; KEY_LEN] = key.as_slice().try_into().map_err(|_| atoms::bad_key())?;
    Ok(Keys::derive(&k))
}

fn binary<'a>(env: Env<'a>, bytes: &[u8]) -> Binary<'a> {
    let mut b = NewBinary::new(env, bytes.len());
    b.as_mut_slice().copy_from_slice(bytes);
    b.into()
}

fn ok<'a>(env: Env<'a>, t: impl Encoder) -> Term<'a> {
    (atoms::ok(), t).encode(env)
}

fn err(env: Env<'_>, a: Atom) -> Term<'_> {
    (atoms::error(), a).encode(env)
}

fn get<'a, T: rustler::Decoder<'a>>(map: Term<'a>, key: Atom) -> Result<T, Atom> {
    map.map_get(key)
        .and_then(|v| v.decode::<T>())
        .map_err(|_| atoms::bad_term())
}

fn position_map<'a>(env: Env<'a>, p: &Position) -> NifResult<Term<'a>> {
    map_new(env)
        .map_put(atoms::lat(), p.lat)?
        .map_put(atoms::lon(), p.lon)?
        .map_put(atoms::speed(), p.speed)?
        .map_put(atoms::course(), p.course)?
        .map_put(atoms::state(), p.state)?
        .map_put(atoms::flags(), p.flags.0)?
        .map_put(atoms::battery(), p.battery)?
        .map_put(atoms::fix_age(), p.fix_age)?
        .map_put(atoms::h_acc(), p.h_acc)?
        .map_put(atoms::state_age(), p.state_age)
}

fn seen_map<'a>(env: Env<'a>, s: &Seen) -> NifResult<Term<'a>> {
    map_new(env)
        .map_put(atoms::target_id(), s.target_id)?
        .map_put(atoms::target_seq(), s.target_seq)?
        .map_put(atoms::level(), s.level)?
        .map_put(atoms::responder_kind(), s.responder_kind)
}

/// `frame_decode(key, bytes)` → `{:ok, {type, src_id, seq, fields}}` | `{:error, reason}`.
#[rustler::nif]
fn frame_decode<'a>(env: Env<'a>, key: Binary<'a>, bytes: Binary<'a>) -> NifResult<Term<'a>> {
    let keys = match keys_from(&key) {
        Ok(k) => k,
        Err(a) => return Ok(err(env, a)),
    };
    match frame::decode(&keys, bytes.as_slice()) {
        Ok(f) => {
            let (ty, fields) = match (f.header.msg_type, &f.body) {
                (MsgType::Sos, Body::Position(p)) => (atoms::sos(), position_map(env, p)?),
                (_, Body::Position(p)) => (atoms::beacon(), position_map(env, p)?),
                (_, Body::Seen(s)) => (atoms::seen(), seen_map(env, s)?),
            };
            Ok(ok(env, (ty, f.header.src_id, f.header.seq, fields)))
        }
        Err(e) => Ok(err(env, frame_error(e))),
    }
}

fn frame_from_terms(ty: Atom, src_id: u32, seq: u32, fields: Term) -> Result<Frame, Atom> {
    if ty == atoms::seen() {
        let s = Seen {
            target_id: get(fields, atoms::target_id())?,
            target_seq: get(fields, atoms::target_seq())?,
            level: get(fields, atoms::level())?,
            responder_kind: get(fields, atoms::responder_kind())?,
        };
        return Ok(Frame::seen(src_id, seq, s));
    }
    let p = Position {
        lat: get(fields, atoms::lat())?,
        lon: get(fields, atoms::lon())?,
        speed: get(fields, atoms::speed())?,
        course: get(fields, atoms::course())?,
        state: get(fields, atoms::state())?,
        flags: Flags(get(fields, atoms::flags())?),
        battery: get(fields, atoms::battery())?,
        fix_age: get(fields, atoms::fix_age())?,
        h_acc: get(fields, atoms::h_acc())?,
        state_age: get(fields, atoms::state_age())?,
    };
    if ty == atoms::sos() {
        Ok(Frame::sos(src_id, seq, p))
    } else if ty == atoms::beacon() {
        Ok(Frame::beacon(src_id, seq, p))
    } else {
        Err(atoms::unknown_type())
    }
}

/// `frame_encode(key, type, src_id, seq, fields)` → `{:ok, bytes}` | `{:error, reason}`.
#[rustler::nif]
fn frame_encode<'a>(
    env: Env<'a>,
    key: Binary<'a>,
    ty: Atom,
    src_id: u32,
    seq: u32,
    fields: Term<'a>,
) -> NifResult<Term<'a>> {
    let result = keys_from(&key).and_then(|keys| {
        let f = frame_from_terms(ty, src_id, seq, fields)?;
        frame::encode(&keys, &f).map_err(frame_error)
    });
    Ok(match result {
        Ok(fb) => ok(env, binary(env, fb.as_slice())),
        Err(a) => err(env, a),
    })
}

fn config_from_term(t: Term) -> Result<RadioConfig, Atom> {
    Ok(RadioConfig {
        freq_hz: get(t, atoms::freq_hz())?,
        sf: get(t, atoms::sf())?,
        bw_khz: get(t, atoms::bw_khz())?,
        cr: get(t, atoms::cr())?,
        preamble: get(t, atoms::preamble())?,
        sync_word: get(t, atoms::sync_word())?,
        tx_power_dbm: get(t, atoms::tx_power_dbm())?,
    })
}

fn config_map<'a>(env: Env<'a>, c: &RadioConfig) -> NifResult<Term<'a>> {
    map_new(env)
        .map_put(atoms::freq_hz(), c.freq_hz)?
        .map_put(atoms::sf(), c.sf)?
        .map_put(atoms::bw_khz(), c.bw_khz)?
        .map_put(atoms::cr(), c.cr)?
        .map_put(atoms::preamble(), c.preamble)?
        .map_put(atoms::sync_word(), c.sync_word)?
        .map_put(atoms::tx_power_dbm(), c.tx_power_dbm)
}

fn tuple_elems(t: Term) -> Result<Vec<Term>, Atom> {
    if let Ok(a) = t.decode::<Atom>() {
        // Bare atom message, e.g. :get_status.
        return Ok(vec![a.encode(t.get_env())]);
    }
    rustler::types::tuple::get_tuple(t).map_err(|_| atoms::bad_term())
}

fn elem<'a, T: rustler::Decoder<'a>>(v: &[Term<'a>], i: usize) -> Result<T, Atom> {
    v.get(i)
        .ok_or(atoms::bad_term())?
        .decode::<T>()
        .map_err(|_| atoms::bad_term())
}

fn encode_wire<'a>(env: Env<'a>, r: Result<usize, ProtoError>, buf: &[u8]) -> Term<'a> {
    match r {
        Ok(n) => ok(env, binary(env, buf.get(..n).unwrap_or(&[]))),
        Err(e) => err(env, proto_error(e)),
    }
}

/// `modem_encode_host(msg)` → `{:ok, wire}`; wire = COBS(raw ‖ crc) ‖ 0x00.
#[rustler::nif]
fn modem_encode_host<'a>(env: Env<'a>, msg: Term<'a>) -> NifResult<Term<'a>> {
    let v = match tuple_elems(msg) {
        Ok(v) => v,
        Err(a) => return Ok(err(env, a)),
    };
    let tag: Atom = match elem(&v, 0) {
        Ok(t) => t,
        Err(a) => return Ok(err(env, a)),
    };
    let mut wire = [0u8; MAX_ENCODED];
    let frame_bin: Option<Binary> = if tag == atoms::tx() { elem(&v, 2).ok() } else { None };
    let m: Result<HostMsg, Atom> = if tag == atoms::config() {
        v.get(1).ok_or(atoms::bad_term()).and_then(|t| config_from_term(*t)).map(HostMsg::Config)
    } else if tag == atoms::tx() {
        match (elem::<u64>(&v, 1), frame_bin.as_ref()) {
            (Ok(tx_at_us), Some(f)) => Ok(HostMsg::Tx { tx_at_us, frame: f.as_slice() }),
            _ => Err(atoms::bad_term()),
        }
    } else if tag == atoms::ping() {
        elem::<u32>(&v, 1).map(|token| HostMsg::Ping { token })
    } else if tag == atoms::get_status() {
        Ok(HostMsg::GetStatus)
    } else {
        Err(atoms::unknown_type())
    };
    Ok(match m {
        Ok(m) => encode_wire(env, m.encode(&mut wire), &wire),
        Err(a) => err(env, a),
    })
}

/// `modem_encode_modem(msg)` → `{:ok, wire}` (used by the fake modem in tests).
#[rustler::nif]
fn modem_encode_modem<'a>(env: Env<'a>, msg: Term<'a>) -> NifResult<Term<'a>> {
    let v = match tuple_elems(msg) {
        Ok(v) => v,
        Err(a) => return Ok(err(env, a)),
    };
    let tag: Atom = match elem(&v, 0) {
        Ok(t) => t,
        Err(a) => return Ok(err(env, a)),
    };
    let mut wire = [0u8; MAX_ENCODED];
    let bin4: Option<Binary> = if tag == atoms::rx() { elem(&v, 4).ok() } else { None };
    let text: Option<String> = if tag == atoms::log() { elem(&v, 2).ok() } else { None };
    let m: Result<ModemMsg, Atom> = (|| {
        if tag == atoms::rx() {
            Ok(ModemMsg::Rx {
                rx_done_us: elem(&v, 1)?,
                rssi_dbm_x10: elem(&v, 2)?,
                snr_db_x10: elem(&v, 3)?,
                frame: bin4.as_ref().ok_or(atoms::bad_term())?.as_slice(),
            })
        } else if tag == atoms::tx_done() {
            Ok(ModemMsg::TxDone { tx_end_us: elem(&v, 1)?, airtime_us: elem(&v, 2)? })
        } else if tag == atoms::tx_rejected() {
            let r: u8 = elem(&v, 1)?;
            Ok(ModemMsg::TxRejected { reason: RejectReason::from_u8(r).ok_or(atoms::bad_value())? })
        } else if tag == atoms::pong() {
            Ok(ModemMsg::Pong { token: elem(&v, 1)?, modem_now_us: elem(&v, 2)? })
        } else if tag == atoms::status() {
            let t = *v.get(1).ok_or(atoms::bad_term())?;
            Ok(ModemMsg::Status(Status {
                fw_version: get(t, atoms::fw_version())?,
                uptime_s: get(t, atoms::uptime_s())?,
                duty_used_ms_last_hour: get(t, atoms::duty_used_ms_last_hour())?,
                rx_count: get(t, atoms::rx_count())?,
                crc_error_count: get(t, atoms::crc_error_count())?,
                config: config_from_term(get::<Term>(t, atoms::config())?)?,
            }))
        } else if tag == atoms::log() {
            Ok(ModemMsg::Log { level: elem(&v, 1)?, text: text.as_deref().ok_or(atoms::bad_term())? })
        } else if tag == atoms::hello() {
            Ok(ModemMsg::Hello {
                protocol_version: elem(&v, 1)?,
                fw_version: elem(&v, 2)?,
                radio_chip: elem(&v, 3)?,
            })
        } else {
            Err(atoms::unknown_type())
        }
    })();
    Ok(match m {
        Ok(m) => encode_wire(env, m.encode(&mut wire), &wire),
        Err(a) => err(env, a),
    })
}

/// `modem_decode(block, direction)` where `block` is one COBS block without
/// its 0x00 delimiter → `{:ok, msg}` | `{:error, reason}`.
#[rustler::nif]
fn modem_decode<'a>(env: Env<'a>, block: Binary<'a>, direction: Atom) -> NifResult<Term<'a>> {
    let mut scratch = [0u8; MAX_RAW + 8];
    let raw = match modem_proto::unframe(block.as_slice(), &mut scratch) {
        Ok(r) => r,
        Err(e) => return Ok(err(env, proto_error(e))),
    };
    if direction == atoms::host_to_modem() {
        return Ok(match HostMsg::parse_raw(raw) {
            Ok(HostMsg::Config(c)) => ok(env, (atoms::config(), config_map(env, &c)?)),
            Ok(HostMsg::Tx { tx_at_us, frame }) => ok(env, (atoms::tx(), tx_at_us, binary(env, frame))),
            Ok(HostMsg::Ping { token }) => ok(env, (atoms::ping(), token)),
            Ok(HostMsg::GetStatus) => ok(env, atoms::get_status()),
            Err(e) => err(env, proto_error(e)),
        });
    }
    Ok(match ModemMsg::parse_raw(raw) {
        Ok(ModemMsg::Rx { rx_done_us, rssi_dbm_x10, snr_db_x10, frame }) => ok(
            env,
            (atoms::rx(), rx_done_us, rssi_dbm_x10, snr_db_x10, binary(env, frame)),
        ),
        Ok(ModemMsg::TxDone { tx_end_us, airtime_us }) => {
            ok(env, (atoms::tx_done(), tx_end_us, airtime_us))
        }
        Ok(ModemMsg::TxRejected { reason }) => ok(env, (atoms::tx_rejected(), reason as u8)),
        Ok(ModemMsg::Pong { token, modem_now_us }) => ok(env, (atoms::pong(), token, modem_now_us)),
        Ok(ModemMsg::Status(s)) => {
            let m = map_new(env)
                .map_put(atoms::fw_version(), s.fw_version)?
                .map_put(atoms::uptime_s(), s.uptime_s)?
                .map_put(atoms::duty_used_ms_last_hour(), s.duty_used_ms_last_hour)?
                .map_put(atoms::rx_count(), s.rx_count)?
                .map_put(atoms::crc_error_count(), s.crc_error_count)?
                .map_put(atoms::config(), config_map(env, &s.config)?)?;
            ok(env, (atoms::status(), m))
        }
        Ok(ModemMsg::Log { level, text }) => ok(env, (atoms::log(), level, text)),
        Ok(ModemMsg::Hello { protocol_version, fw_version, radio_chip }) => {
            ok(env, (atoms::hello(), protocol_version, fw_version, radio_chip))
        }
        Err(e) => err(env, proto_error(e)),
    })
}

/// LoRa time on air in µs for `payload_len` bytes (spec 5).
#[rustler::nif]
fn airtime_us(sf: u8, bw_khz: u32, cr: u8, preamble: u16, payload_len: usize) -> u32 {
    let m = LoraModulation {
        sf,
        bw_hz: bw_khz.saturating_mul(1000),
        cr: cr.saturating_sub(4),
        preamble,
        explicit_header: true,
        crc: true,
        ldro: None,
    };
    core_airtime(&m, payload_len)
}

rustler::init!("Elixir.Station.Codec.Nif");

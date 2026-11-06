//! Rustler NIF exposing `beacon-core` to the station (spec 14.1 `Station.Codec`).
//!
//! The wire formats live in `beacon-core`; this crate only converts between
//! Erlang terms and core types. Every codec function is short and
//! allocation-light, so they run as normal (non-dirty) NIFs. The coverage layer
//! (`coverage`, spec 12.2) is the exception: it runs on a dirty CPU scheduler.

mod coverage;

use beacon_core::airtime::{LoraModulation, airtime_us as core_airtime};
use beacon_core::crypto::{KEY_LEN, Keys};
use beacon_core::frame::{
    self, BATTERY_UNKNOWN, Body, Flags, Frame, FrameBuf, FrameError, IdKind, MAX_REASON, MsgType,
    Position, RELAY_MAX_HOPS, Relay, ResponderKind, Seen, SeenLevel, Shore, U24_MAX,
};
use beacon_core::modem_proto::{
    self, HostMsg, MAX_ENCODED, MAX_RAW, ModemMsg, ProtoError, RejectReason, Status,
};
use beacon_core::params::RadioConfig;
use beacon_core::state::State;
use rustler::types::map::map_new;
use rustler::{Atom, Binary, Encoder, Env, NewBinary, NifResult, Term};

mod atoms {
    rustler::atoms! {
        ok,
        error,
        beacon,
        sos,
        seen,
        relay,
        shore,
        // position fields
        lat, lon, speed, course, state, reason, flags, battery, fix_age, h_acc, state_age,
        // seen fields
        target_id, target_seq, level, responder_kind,
        // relay and shore fields (tx_power_dbm is below)
        hops, rssi_dbm, snr_db_x4, inner, period_s,
        // frame errors
        too_short, bad_length, unsupported_version, unknown_type, bad_mic, reserved_id,
        bad_field, bad_relay, out_of_range, body_mismatch, buffer_too_small, bad_key, bad_term,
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
        FrameError::BadField => atoms::bad_field(),
        FrameError::BadRelay => atoms::bad_relay(),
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

fn ok(env: Env<'_>, t: impl Encoder) -> Term<'_> {
    (atoms::ok(), t).encode(env)
}

fn err(env: Env<'_>, a: Atom) -> Term<'_> {
    (atoms::error(), a).encode(env)
}

// Term checks (ADR 0022 amendment). Rustler's integer decoders truncate
// (`300 as u8`), so wire fields go through `int`: a missing or non-integer
// value is `bad_term`, an integer that does not fit its field `out_of_range`.
// `Station.Codec.Pure` applies the same rules in the same order.

fn int<T: TryFrom<i64> + TryFrom<u64>>(t: Term) -> Result<T, Atom> {
    if let Ok(v) = t.decode::<i64>() {
        return T::try_from(v).map_err(|_| atoms::out_of_range());
    }
    if let Ok(v) = t.decode::<u64>() {
        return T::try_from(v).map_err(|_| atoms::out_of_range());
    }
    Err(if t.is_integer() {
        atoms::out_of_range()
    } else {
        atoms::bad_term()
    })
}

fn get(map: Term<'_>, key: Atom) -> Result<Term<'_>, Atom> {
    map.map_get(key).map_err(|_| atoms::bad_term())
}

fn get_int<T: TryFrom<i64> + TryFrom<u64>>(map: Term, key: Atom) -> Result<T, Atom> {
    int(get(map, key)?)
}

/// A value that fits its wire width but must also be one spec 6 defines.
fn valid<T: Copy>(v: T, ok: impl Fn(T) -> bool) -> Result<T, Atom> {
    if ok(v) {
        Ok(v)
    } else {
        Err(atoms::out_of_range())
    }
}

fn i24(map: Term, key: Atom) -> Result<i32, Atom> {
    valid(get_int(map, key)?, |v: i32| {
        (-0x80_0000..=0x7F_FFFF).contains(&v)
    })
}

fn u24(map: Term, key: Atom) -> Result<u32, Atom> {
    valid(get_int(map, key)?, |v: u32| v <= U24_MAX)
}

fn bin(t: Term<'_>) -> Result<Binary<'_>, Atom> {
    t.decode::<Binary>().map_err(|_| atoms::bad_term())
}

fn position_map<'a>(env: Env<'a>, p: &Position) -> NifResult<Term<'a>> {
    map_new(env)
        .map_put(atoms::lat(), p.lat)?
        .map_put(atoms::lon(), p.lon)?
        .map_put(atoms::speed(), p.speed)?
        .map_put(atoms::course(), p.course)?
        .map_put(atoms::state(), p.state)?
        .map_put(atoms::reason(), p.reason)?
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

/// A RELAY's fields: `inner` is the inner frame's bytes, already verified.
fn relay_map<'a>(env: Env<'a>, r: &Relay) -> NifResult<Term<'a>> {
    map_new(env)
        .map_put(atoms::hops(), r.hops)?
        .map_put(atoms::rssi_dbm(), r.rssi_dbm)?
        .map_put(atoms::snr_db_x4(), r.snr_db_x4)?
        .map_put(atoms::inner(), binary(env, r.inner.as_slice()))
}

fn shore_map(env: Env<'_>, s: Shore) -> NifResult<Term<'_>> {
    map_new(env)
        .map_put(atoms::tx_power_dbm(), s.tx_power_dbm)?
        .map_put(atoms::period_s(), s.period_s)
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
                (_, Body::Relay(r)) => (atoms::relay(), relay_map(env, r)?),
                (_, Body::Shore(s)) => (atoms::shore(), shore_map(env, *s)?),
            };
            Ok(ok(env, (ty, f.header.src_id, f.header.seq, fields)))
        }
        Err(e) => Ok(err(env, frame_error(e))),
    }
}

/// Builds a frame from raw wire fields. Checks run in a fixed order (type,
/// `src_id`, `seq`, then the body in wire order), so input with several faults
/// gets the same atom from both backends. `beacon-core` checks IDs, u24
/// widths, state, reason, `period_s`, `hops` and the RELAY's inner frame; the
/// other spec 6 value ranges (SEEN level and responder kind, flags, battery)
/// are checked here.
fn frame_from_terms(ty: Atom, src_id: Term, seq: Term, fields: Term) -> Result<Frame, Atom> {
    let msg_type = if ty == atoms::beacon() {
        MsgType::Beacon
    } else if ty == atoms::sos() {
        MsgType::Sos
    } else if ty == atoms::seen() {
        MsgType::Seen
    } else if ty == atoms::relay() {
        MsgType::Relay
    } else if ty == atoms::shore() {
        MsgType::Shore
    } else {
        return Err(atoms::unknown_type());
    };
    let src_id: u32 = int(src_id).map_err(|a| {
        if a == atoms::out_of_range() {
            atoms::reserved_id()
        } else {
            a
        }
    })?;
    if IdKind::of(src_id) == IdKind::Reserved {
        return Err(atoms::reserved_id());
    }
    let seq: u32 = valid(int(seq)?, |s| s <= U24_MAX)?;
    if msg_type == MsgType::Seen {
        let s = Seen {
            target_id: u24(fields, atoms::target_id())?,
            target_seq: u24(fields, atoms::target_seq())?,
            level: valid(get_int(fields, atoms::level())?, |l| {
                SeenLevel::from_u8(l).is_some()
            })?,
            responder_kind: valid(get_int(fields, atoms::responder_kind())?, |k| {
                ResponderKind::from_u8(k).is_some()
            })?,
        };
        return Ok(Frame::seen(src_id, seq, s));
    }
    if msg_type == MsgType::Shore {
        let s = Shore {
            tx_power_dbm: get_int(fields, atoms::tx_power_dbm())?,
            period_s: valid(get_int(fields, atoms::period_s())?, |p: u8| p > 0)?,
        };
        return Ok(Frame::shore(src_id, seq, s));
    }
    if msg_type == MsgType::Relay {
        // `beacon-core` drops an inner frame receivers would not accept.
        let r = Relay {
            hops: valid(get_int(fields, atoms::hops())?, |h| {
                (1..=RELAY_MAX_HOPS).contains(&h)
            })?,
            rssi_dbm: get_int(fields, atoms::rssi_dbm())?,
            snr_db_x4: get_int(fields, atoms::snr_db_x4())?,
            inner: FrameBuf::from_slice(bin(get(fields, atoms::inner())?)?.as_slice())
                .ok_or_else(atoms::out_of_range)?,
        };
        return Ok(Frame::relay(src_id, seq, r));
    }
    // Struct fields evaluate in source order: wire order.
    let p = Position {
        lat: i24(fields, atoms::lat())?,
        lon: i24(fields, atoms::lon())?,
        speed: get_int(fields, atoms::speed())?,
        course: get_int(fields, atoms::course())?,
        state: valid(get_int(fields, atoms::state())?, |s| {
            State::from_u8(s).is_some()
        })?,
        reason: valid(get_int(fields, atoms::reason())?, |r| r <= MAX_REASON)?,
        flags: Flags(get_int(fields, atoms::flags())?),
        battery: valid(get_int(fields, atoms::battery())?, |b| {
            b <= 100 || b == BATTERY_UNKNOWN
        })?,
        fix_age: get_int(fields, atoms::fix_age())?,
        h_acc: get_int(fields, atoms::h_acc())?,
        state_age: get_int(fields, atoms::state_age())?,
    };
    Ok(if msg_type == MsgType::Sos {
        Frame::sos(src_id, seq, p)
    } else {
        Frame::beacon(src_id, seq, p)
    })
}

/// `frame_encode(key, type, src_id, seq, fields)` → `{:ok, bytes}` | `{:error, reason}`.
#[rustler::nif]
#[expect(
    clippy::unnecessary_wraps,
    reason = "errors return as {:error, reason} terms; NifResult matches the other NIFs, and rustler encodes Ok(t) as t"
)]
fn frame_encode<'a>(
    env: Env<'a>,
    key: Term<'a>,
    ty: Atom,
    src_id: Term<'a>,
    seq: Term<'a>,
    fields: Term<'a>,
) -> NifResult<Term<'a>> {
    let result = key
        .decode::<Binary>()
        .map_err(|_| atoms::bad_key())
        .and_then(|k| keys_from(&k))
        .and_then(|keys| {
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
        freq_hz: get_int(t, atoms::freq_hz())?,
        sf: get_int(t, atoms::sf())?,
        bw_khz: get_int(t, atoms::bw_khz())?,
        cr: get_int(t, atoms::cr())?,
        preamble: get_int(t, atoms::preamble())?,
        sync_word: get_int(t, atoms::sync_word())?,
        tx_power_dbm: get_int(t, atoms::tx_power_dbm())?,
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

/// A message as `[tag | args]`; a bare atom such as `:get_status` has no args.
fn tuple_elems(t: Term) -> Result<Vec<Term>, Atom> {
    if t.decode::<Atom>().is_ok() {
        return Ok(vec![t]);
    }
    rustler::types::tuple::get_tuple(t).map_err(|_| atoms::bad_term())
}

/// The message tag, then its arguments once the tag is known: an unknown tag
/// is `unknown_type`, a known one with the wrong number of arguments `bad_term`.
fn tag_of(v: &[Term]) -> Result<Atom, Atom> {
    v.first()
        .ok_or(atoms::bad_term())?
        .decode::<Atom>()
        .map_err(|_| atoms::bad_term())
}

fn msg_args<'a>(v: &[Term<'a>], n: usize) -> Result<Vec<Term<'a>>, Atom> {
    if v.len() == n + 1 {
        Ok(v.iter().skip(1).copied().collect())
    } else {
        Err(atoms::bad_term())
    }
}

fn msg_arg<'a>(a: &[Term<'a>], i: usize) -> Result<Term<'a>, Atom> {
    a.get(i).copied().ok_or(atoms::bad_term())
}

fn encode_wire<'a>(env: Env<'a>, r: Result<usize, Atom>, buf: &[u8]) -> Term<'a> {
    match r {
        Ok(n) => ok(env, binary(env, buf.get(..n).unwrap_or(&[]))),
        Err(a) => err(env, a),
    }
}

/// `modem_encode_host(msg)` → `{:ok, wire}`; wire = COBS(raw ‖ crc) ‖ 0x00.
#[rustler::nif]
#[expect(
    clippy::unnecessary_wraps,
    reason = "errors return as {:error, reason} terms; NifResult matches the other NIFs, and rustler encodes Ok(t) as t"
)]
fn modem_encode_host<'a>(env: Env<'a>, msg: Term<'a>) -> NifResult<Term<'a>> {
    let mut wire = [0u8; MAX_ENCODED];
    let r = (|| {
        let v = tuple_elems(msg)?;
        let tag = tag_of(&v)?;
        let m = if tag == atoms::config() {
            HostMsg::Config(config_from_term(msg_arg(&msg_args(&v, 1)?, 0)?)?)
        } else if tag == atoms::tx() {
            let a = msg_args(&v, 2)?;
            let tx_at_us = int(msg_arg(&a, 0)?)?;
            let f = bin(msg_arg(&a, 1)?)?;
            return HostMsg::Tx {
                tx_at_us,
                frame: f.as_slice(),
            }
            .encode(&mut wire)
            .map_err(proto_error);
        } else if tag == atoms::ping() {
            HostMsg::Ping {
                token: int(msg_arg(&msg_args(&v, 1)?, 0)?)?,
            }
        } else if tag == atoms::get_status() {
            msg_args(&v, 0)?;
            HostMsg::GetStatus
        } else {
            return Err(atoms::unknown_type());
        };
        m.encode(&mut wire).map_err(proto_error)
    })();
    Ok(encode_wire(env, r, &wire))
}

/// `modem_encode_modem(msg)` → `{:ok, wire}` (used by the fake modem in tests).
#[rustler::nif]
#[expect(
    clippy::unnecessary_wraps,
    reason = "errors return as {:error, reason} terms; NifResult matches the other NIFs, and rustler encodes Ok(t) as t"
)]
fn modem_encode_modem<'a>(env: Env<'a>, msg: Term<'a>) -> NifResult<Term<'a>> {
    let mut wire = [0u8; MAX_ENCODED];
    let r = (|| {
        let v = tuple_elems(msg)?;
        let tag = tag_of(&v)?;
        let m = if tag == atoms::rx() {
            let a = msg_args(&v, 4)?;
            let rx_done_us = int(msg_arg(&a, 0)?)?;
            let rssi_dbm_x10 = int(msg_arg(&a, 1)?)?;
            let snr_db_x10 = int(msg_arg(&a, 2)?)?;
            let f = bin(msg_arg(&a, 3)?)?;
            return ModemMsg::Rx {
                rx_done_us,
                rssi_dbm_x10,
                snr_db_x10,
                frame: f.as_slice(),
            }
            .encode(&mut wire)
            .map_err(proto_error);
        } else if tag == atoms::tx_done() {
            let a = msg_args(&v, 2)?;
            ModemMsg::TxDone {
                tx_end_us: int(msg_arg(&a, 0)?)?,
                airtime_us: int(msg_arg(&a, 1)?)?,
            }
        } else if tag == atoms::tx_rejected() {
            // Any reason outside 1–4 is `bad_value`, as when decoding (spec 8).
            let reason = match int::<u8>(msg_arg(&msg_args(&v, 1)?, 0)?) {
                Ok(r) => RejectReason::from_u8(r).ok_or(atoms::bad_value())?,
                Err(a) if a == atoms::out_of_range() => return Err(atoms::bad_value()),
                Err(a) => return Err(a),
            };
            ModemMsg::TxRejected { reason }
        } else if tag == atoms::pong() {
            let a = msg_args(&v, 2)?;
            ModemMsg::Pong {
                token: int(msg_arg(&a, 0)?)?,
                modem_now_us: int(msg_arg(&a, 1)?)?,
            }
        } else if tag == atoms::status() {
            let t = msg_arg(&msg_args(&v, 1)?, 0)?;
            ModemMsg::Status(Status {
                fw_version: get_int(t, atoms::fw_version())?,
                uptime_s: get_int(t, atoms::uptime_s())?,
                duty_used_ms_last_hour: get_int(t, atoms::duty_used_ms_last_hour())?,
                rx_count: get_int(t, atoms::rx_count())?,
                crc_error_count: get_int(t, atoms::crc_error_count())?,
                config: config_from_term(get(t, atoms::config())?)?,
            })
        } else if tag == atoms::log() {
            let a = msg_args(&v, 2)?;
            let level = int(msg_arg(&a, 0)?)?;
            let text: String = msg_arg(&a, 1)?.decode().map_err(|_| atoms::bad_term())?;
            return ModemMsg::Log { level, text: &text }
                .encode(&mut wire)
                .map_err(proto_error);
        } else if tag == atoms::hello() {
            let a = msg_args(&v, 3)?;
            ModemMsg::Hello {
                protocol_version: int(msg_arg(&a, 0)?)?,
                fw_version: int(msg_arg(&a, 1)?)?,
                radio_chip: int(msg_arg(&a, 2)?)?,
            }
        } else {
            return Err(atoms::unknown_type());
        };
        m.encode(&mut wire).map_err(proto_error)
    })();
    Ok(encode_wire(env, r, &wire))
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
            Ok(HostMsg::Tx { tx_at_us, frame }) => {
                ok(env, (atoms::tx(), tx_at_us, binary(env, frame)))
            }
            Ok(HostMsg::Ping { token }) => ok(env, (atoms::ping(), token)),
            Ok(HostMsg::GetStatus) => ok(env, atoms::get_status()),
            Err(e) => err(env, proto_error(e)),
        });
    }
    Ok(match ModemMsg::parse_raw(raw) {
        Ok(ModemMsg::Rx {
            rx_done_us,
            rssi_dbm_x10,
            snr_db_x10,
            frame,
        }) => ok(
            env,
            (
                atoms::rx(),
                rx_done_us,
                rssi_dbm_x10,
                snr_db_x10,
                binary(env, frame),
            ),
        ),
        Ok(ModemMsg::TxDone {
            tx_end_us,
            airtime_us,
        }) => ok(env, (atoms::tx_done(), tx_end_us, airtime_us)),
        Ok(ModemMsg::TxRejected { reason }) => ok(env, (atoms::tx_rejected(), reason as u8)),
        Ok(ModemMsg::Pong {
            token,
            modem_now_us,
        }) => ok(env, (atoms::pong(), token, modem_now_us)),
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
        Ok(ModemMsg::Hello {
            protocol_version,
            fw_version,
            radio_chip,
        }) => ok(
            env,
            (atoms::hello(), protocol_version, fw_version, radio_chip),
        ),
        Err(e) => err(env, proto_error(e)),
    })
}

/// `LoRa` time on air in µs for `payload_len` bytes (spec 5).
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

//! Over-the-air frame codec, protocol v0 (spec section 6).
//!
//! `header (7, cleartext) ‖ AES-CTR body ‖ MIC (4)`: 25 bytes for BEACON and
//! SOS, 19 for SEEN, 13 for SHORE, and 33 or 39 for a RELAY, which carries a
//! SEEN or a distress frame verbatim (6.7). All integers little-endian.

use crate::crypto::{Keys, MIC_LEN};
use crate::geo;
use crate::state::State;

pub use crate::crypto::HEADER_LEN;

/// Protocol version carried in the high nibble of `ver_type`.
pub const PROTOCOL_VERSION: u8 = 0;
pub const POSITION_BODY_LEN: usize = 14;
pub const SEEN_BODY_LEN: usize = 8;
pub const SHORE_BODY_LEN: usize = 2;
/// `hops`, `rssi_dbm` and `snr_db_x4` before a RELAY's inner frame (6.7).
pub const RELAY_PREFIX_LEN: usize = 3;
pub const POSITION_FRAME_LEN: usize = HEADER_LEN + POSITION_BODY_LEN + MIC_LEN; // 25
pub const SEEN_FRAME_LEN: usize = HEADER_LEN + SEEN_BODY_LEN + MIC_LEN; // 19
pub const SHORE_FRAME_LEN: usize = HEADER_LEN + SHORE_BODY_LEN + MIC_LEN; // 13
/// A RELAY of a SEEN (33 bytes) and of an SOS or ALERT BEACON (39 bytes).
pub const RELAY_SEEN_FRAME_LEN: usize = HEADER_LEN + RELAY_PREFIX_LEN + SEEN_FRAME_LEN + MIC_LEN;
pub const RELAY_DISTRESS_FRAME_LEN: usize =
    HEADER_LEN + RELAY_PREFIX_LEN + POSITION_FRAME_LEN + MIC_LEN;
/// Largest body: a RELAY of a distress frame.
pub const MAX_BODY_LEN: usize = RELAY_PREFIX_LEN + POSITION_FRAME_LEN; // 28
/// Largest frame defined by v0.
pub const MAX_FRAME_LEN: usize = RELAY_DISTRESS_FRAME_LEN; // 39
/// Highest state value (7.1) in the low nibble of the `state` byte.
pub const MAX_STATE: u8 = State::Sos as u8;
/// Highest alert reason, the whole high nibble (6.2, ADR 0114).
pub const MAX_REASON: u8 = 0x0F;
/// Receivers accept a RELAY at `hops` 1 and 2 (6.7).
pub const RELAY_MAX_HOPS: u8 = 2;
/// Largest u24 value; sequence numbers stop below 2^24.
pub const U24_MAX: u32 = 0x00FF_FFFF;
/// Sequence space size (6.5): at 2^24 the sender stops transmitting.
pub const SEQ_LIMIT: u32 = 1 << 24;

/// Message type (low nibble of `ver_type`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[repr(u8)]
pub enum MsgType {
    Beacon = 0x1,
    Sos = 0x2,
    Seen = 0x3,
    /// Another device's frame carried verbatim (6.7, ADR 0112).
    Relay = 0x4,
    /// The shore station's periodic beacon (6.8, ADR 0113).
    Shore = 0x5,
}

impl MsgType {
    #[must_use]
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0x1 => Some(MsgType::Beacon),
            0x2 => Some(MsgType::Sos),
            0x3 => Some(MsgType::Seen),
            0x4 => Some(MsgType::Relay),
            0x5 => Some(MsgType::Shore),
            _ => None,
        }
    }

    /// Whether a body of `len` bytes fits this type: one length per type,
    /// two for a RELAY (a SEEN or a distress frame inside).
    #[must_use]
    pub const fn body_len_ok(self, len: usize) -> bool {
        match self {
            MsgType::Beacon | MsgType::Sos => len == POSITION_BODY_LEN,
            MsgType::Seen => len == SEEN_BODY_LEN,
            MsgType::Shore => len == SHORE_BODY_LEN,
            MsgType::Relay => {
                len == RELAY_PREFIX_LEN + SEEN_FRAME_LEN
                    || len == RELAY_PREFIX_LEN + POSITION_FRAME_LEN
            }
        }
    }
}

/// What kind of device an ID belongs to (6.1 ID ranges).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum IdKind {
    Reserved,
    Tag,
    Station,
    Mobile,
    Unassigned,
}

impl IdKind {
    #[must_use]
    pub const fn of(id: u32) -> IdKind {
        match id {
            0 | U24_MAX => IdKind::Reserved,
            0x00_0001..=0x0F_FFFF => IdKind::Tag,
            0xF0_0000..=0xF0_FFFF => IdKind::Station,
            0xF1_0000..=0xF1_FFFF => IdKind::Mobile,
            _ if id > U24_MAX => IdKind::Reserved,
            _ => IdKind::Unassigned,
        }
    }
}

/// The 7-byte cleartext header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Header {
    pub msg_type: MsgType,
    pub src_id: u32,
    pub seq: u32,
}

impl Header {
    #[must_use]
    pub fn ver_type(&self) -> u8 {
        (PROTOCOL_VERSION << 4) | (self.msg_type as u8)
    }

    #[must_use]
    pub fn to_bytes(&self) -> [u8; HEADER_LEN] {
        let mut b = [0u8; HEADER_LEN];
        b[0] = self.ver_type();
        let mut t = [0u8; 3];
        geo::write_u24_le(&mut t, self.src_id);
        b[1..4].copy_from_slice(&t);
        geo::write_u24_le(&mut t, self.seq);
        b[4..7].copy_from_slice(&t);
        b
    }
}

/// Position body flags (6.2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Flags(pub u8);

impl Flags {
    pub const FIX_VALID: u8 = 1 << 0;
    pub const LOW_BATTERY: u8 = 1 << 1;
    pub const IMPACT_DETECTED: u8 = 1 << 2;
    pub const SEEN_RECEIVED: u8 = 1 << 3;
    pub const RESPONDER_COMING: u8 = 1 << 4;
    pub const TEST_MODE: u8 = 1 << 5;
    /// A SEEN level 3 ended the last SOS or ALERT (ADR 0122).
    pub const RESOLVED_REMOTELY: u8 = 1 << 6;
    /// A sensor the profile needs is missing or stalled (ADR 0129).
    pub const SENSOR_FAULT: u8 = 1 << 7;

    #[must_use]
    pub const fn has(self, bit: u8) -> bool {
        self.0 & bit != 0
    }

    pub fn set(&mut self, bit: u8, on: bool) {
        if on {
            self.0 |= bit;
        } else {
            self.0 &= !bit;
        }
    }

    #[must_use]
    pub const fn fix_valid(self) -> bool {
        self.has(Self::FIX_VALID)
    }
    #[must_use]
    pub const fn low_battery(self) -> bool {
        self.has(Self::LOW_BATTERY)
    }
    #[must_use]
    pub const fn impact_detected(self) -> bool {
        self.has(Self::IMPACT_DETECTED)
    }
    #[must_use]
    pub const fn seen_received(self) -> bool {
        self.has(Self::SEEN_RECEIVED)
    }
    #[must_use]
    pub const fn responder_coming(self) -> bool {
        self.has(Self::RESPONDER_COMING)
    }
    #[must_use]
    pub const fn test_mode(self) -> bool {
        self.has(Self::TEST_MODE)
    }
    #[must_use]
    pub const fn resolved_remotely(self) -> bool {
        self.has(Self::RESOLVED_REMOTELY)
    }
    #[must_use]
    pub const fn sensor_fault(self) -> bool {
        self.has(Self::SENSOR_FAULT)
    }
}

/// BEACON / SOS body: raw wire values (6.2). Helpers convert to units.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Position {
    /// i24, round(lat × 2^23 / 90).
    pub lat: i32,
    /// i24, round(lon × 2^23 / 180).
    pub lon: i32,
    /// 0.1 m/s units, saturating at 255.
    pub speed: u8,
    /// degrees × 256 / 360.
    pub course: u8,
    /// Tag state (section 7), 0–5: the low nibble of the `state` byte.
    pub state: u8,
    /// Alert reason, 0–15: the high nibble of the `state` byte (ADR 0114).
    /// Receivers accept any value; 6–15 are reserved.
    pub reason: u8,
    pub flags: Flags,
    /// Percent 0–100, 255 = unknown.
    pub battery: u8,
    /// Seconds since last valid fix, saturating.
    pub fix_age: u8,
    /// Estimated horizontal accuracy in metres, saturating.
    pub h_acc: u8,
    /// Time in current state on the two-step scale of
    /// [`units::state_age_from_s`] (ADR 0136).
    pub state_age: u8,
}

/// Battery value meaning "unknown".
pub const BATTERY_UNKNOWN: u8 = 255;

impl Position {
    #[must_use]
    pub fn lat_deg(&self) -> f64 {
        geo::i24_to_lat(self.lat)
    }
    #[must_use]
    pub fn lon_deg(&self) -> f64 {
        geo::i24_to_lon(self.lon)
    }
    #[must_use]
    pub fn latlon(&self) -> geo::LatLon {
        geo::LatLon::new(self.lat_deg(), self.lon_deg())
    }
    /// False for a tag with no fix since boot (spec 6.2, ADR 0026):
    /// `fix_valid` = 0 with lat = lon = 0 carries no position, and receivers
    /// must not plot, range or steer to 0°N 0°E.
    #[must_use]
    pub fn has_position(&self) -> bool {
        self.flags.fix_valid() || self.lat != 0 || self.lon != 0
    }
    #[must_use]
    pub fn speed_mps(&self) -> f64 {
        f64::from(self.speed) / 10.0
    }
    #[must_use]
    pub fn course_deg(&self) -> f64 {
        f64::from(self.course) * 360.0 / 256.0
    }
    /// Seconds in the current state, the start of the value's step (6.2,
    /// ADR 0136). At [`units::STATE_AGE_SATURATED`] it is a lower bound.
    #[must_use]
    pub fn state_age_s(&self) -> u32 {
        units::state_age_to_s(self.state_age)
    }
    /// SOS or ALERT: the frames a tag relays (7.9).
    #[must_use]
    pub const fn is_distress(&self) -> bool {
        self.state == State::Alert as u8 || self.state == State::Sos as u8
    }

    fn to_bytes(self) -> [u8; POSITION_BODY_LEN] {
        let mut b = [0u8; POSITION_BODY_LEN];
        let mut t = [0u8; 3];
        geo::write_i24_le(&mut t, self.lat);
        b[0..3].copy_from_slice(&t);
        geo::write_i24_le(&mut t, self.lon);
        b[3..6].copy_from_slice(&t);
        b[6] = self.speed;
        b[7] = self.course;
        b[8] = (self.reason << 4) | (self.state & 0x0F);
        b[9] = self.flags.0;
        b[10] = self.battery;
        b[11] = self.fix_age;
        b[12] = self.h_acc;
        b[13] = self.state_age;
        b
    }

    /// [`FrameError::BadField`] for a state above 5; any reason is accepted
    /// (ADR 0114).
    fn from_bytes(b: &[u8; POSITION_BODY_LEN]) -> Result<Self, FrameError> {
        let state = b[8] & 0x0F;
        if state > MAX_STATE {
            return Err(FrameError::BadField);
        }
        Ok(Self {
            lat: geo::read_i24_le(&[b[0], b[1], b[2]]),
            lon: geo::read_i24_le(&[b[3], b[4], b[5]]),
            speed: b[6],
            course: b[7],
            state,
            reason: b[8] >> 4,
            flags: Flags(b[9]),
            battery: b[10],
            fix_age: b[11],
            h_acc: b[12],
            state_age: b[13],
        })
    }
}

/// Encoding helpers from engineering units to wire values (6.2, 6.7).
pub mod units {
    /// m/s → 0.1 m/s units, saturating at 255; negative or NaN → 0.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to 0..=255 first; `as` maps NaN to 0"
    )]
    #[must_use]
    pub fn speed_from_mps(mps: f64) -> u8 {
        (libm::round(mps * 10.0)).clamp(0.0, 255.0) as u8
    }

    /// mm/s → 0.1 m/s units, rounded, saturating.
    #[must_use]
    pub fn speed_from_mmps(mmps: u32) -> u8 {
        u8::try_from(mmps.saturating_add(50) / 100).unwrap_or(u8::MAX)
    }

    /// Degrees → degrees × 256 / 360, wrapping 360 to 0.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "normalised to 0..=256 first; `% 256` keeps it in a u8"
    )]
    #[must_use]
    pub fn course_from_deg(deg: f64) -> u8 {
        let d = crate::geo::normalize_deg(deg);
        (libm::round(d * 256.0 / 360.0) as u32 % 256) as u8
    }

    /// Saturating conversion to u8.
    #[must_use]
    pub fn sat_u8(v: u64) -> u8 {
        u8::try_from(v).unwrap_or(u8::MAX)
    }

    /// `state_age` values below this count 10 s steps (6.2, ADR 0136).
    pub const STATE_AGE_FINE_STEPS: u8 = 180;
    /// Seconds per step below [`STATE_AGE_FINE_STEPS`].
    pub const STATE_AGE_FINE_S: u32 = 10;
    /// Seconds per step from [`STATE_AGE_FINE_STEPS`] on.
    pub const STATE_AGE_COARSE_S: u32 = 300;
    /// Where the 5-minute steps start: [`STATE_AGE_FINE_STEPS`] ×
    /// [`STATE_AGE_FINE_S`] (30 min).
    pub const STATE_AGE_COARSE_FROM_S: u32 = 1800;
    /// `state_age` meaning "at least [`state_age_to_s`] of it".
    pub const STATE_AGE_SATURATED: u8 = u8::MAX;

    /// Time in state → `state_age` (6.2, ADR 0136): 10 s steps to
    /// 29 min 50 s, then 5 min steps from 30 min, rounded down, saturating
    /// at 255 (6 h 45 min).
    #[must_use]
    pub fn state_age_from_s(s: u64) -> u8 {
        let coarse_from = u64::from(STATE_AGE_COARSE_FROM_S);
        if s < coarse_from {
            return sat_u8(s.checked_div(u64::from(STATE_AGE_FINE_S)).unwrap_or(0));
        }
        let coarse = s
            .saturating_sub(coarse_from)
            .checked_div(u64::from(STATE_AGE_COARSE_S))
            .unwrap_or(0);
        sat_u8(u64::from(STATE_AGE_FINE_STEPS).saturating_add(coarse))
    }

    /// `state_age` → seconds at the start of its step (6.2, ADR 0136).
    #[must_use]
    pub fn state_age_to_s(v: u8) -> u32 {
        if v < STATE_AGE_FINE_STEPS {
            u32::from(v).saturating_mul(STATE_AGE_FINE_S)
        } else {
            u32::from(v.saturating_sub(STATE_AGE_FINE_STEPS))
                .saturating_mul(STATE_AGE_COARSE_S)
                .saturating_add(STATE_AGE_COARSE_FROM_S)
        }
    }

    /// `v / div`, rounded half away from zero, saturating to i8.
    fn div_round_i8(v: i32, div: i32) -> i8 {
        let half = div.checked_div(2).unwrap_or(0);
        let biased = if v >= 0 {
            v.saturating_add(half)
        } else {
            v.saturating_sub(half)
        };
        let q = biased.checked_div(div).unwrap_or(0);
        i8::try_from(q).unwrap_or(if q < 0 { i8::MIN } else { i8::MAX })
    }

    /// RSSI in 0.1 dBm → whole dBm, saturating (RELAY `rssi_dbm`, 6.7).
    #[must_use]
    pub fn rssi_dbm_from_x10(rssi_dbm_x10: i16) -> i8 {
        div_round_i8(i32::from(rssi_dbm_x10), 10)
    }

    /// SNR in 0.1 dB → 0.25 dB units, saturating (RELAY `snr_db_x4`, 6.7).
    #[must_use]
    pub fn snr_db_x4_from_x10(snr_db_x10: i16) -> i8 {
        div_round_i8(i32::from(snr_db_x10).saturating_mul(2), 5)
    }
}

/// SEEN acknowledgement level (6.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[repr(u8)]
pub enum SeenLevel {
    /// Received (automatic).
    Received = 1,
    /// Responder coming (operator).
    ResponderComing = 2,
    /// Resolved by operator.
    Resolved = 3,
}

impl SeenLevel {
    #[must_use]
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(SeenLevel::Received),
            2 => Some(SeenLevel::ResponderComing),
            3 => Some(SeenLevel::Resolved),
            _ => None,
        }
    }
}

/// Who sent a SEEN (6.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[repr(u8)]
pub enum ResponderKind {
    Shore = 1,
    Mobile = 2,
    /// Reserved.
    RiderTag = 3,
}

impl ResponderKind {
    #[must_use]
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(ResponderKind::Shore),
            2 => Some(ResponderKind::Mobile),
            3 => Some(ResponderKind::RiderTag),
            _ => None,
        }
    }
}

/// SEEN body: raw wire values (6.3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Seen {
    pub target_id: u32,
    pub target_seq: u32,
    pub level: u8,
    pub responder_kind: u8,
}

impl Seen {
    #[must_use]
    pub fn level(&self) -> Option<SeenLevel> {
        SeenLevel::from_u8(self.level)
    }
    #[must_use]
    pub fn responder_kind(&self) -> Option<ResponderKind> {
        ResponderKind::from_u8(self.responder_kind)
    }

    fn to_bytes(self) -> [u8; SEEN_BODY_LEN] {
        let mut b = [0u8; SEEN_BODY_LEN];
        let mut t = [0u8; 3];
        geo::write_u24_le(&mut t, self.target_id);
        b[0..3].copy_from_slice(&t);
        geo::write_u24_le(&mut t, self.target_seq);
        b[3..6].copy_from_slice(&t);
        b[6] = self.level;
        b[7] = self.responder_kind;
        b
    }

    fn from_bytes(b: [u8; SEEN_BODY_LEN]) -> Self {
        Self {
            target_id: geo::read_u24_le(&[b[0], b[1], b[2]]),
            target_seq: geo::read_u24_le(&[b[3], b[4], b[5]]),
            level: b[6],
            responder_kind: b[7],
        }
    }
}

/// SHORE body (6.8, ADR 0113).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Shore {
    /// The station's conducted TX power.
    pub tx_power_dbm: i8,
    /// Seconds until the next SHORE, before jitter; never 0.
    pub period_s: u8,
}

/// RELAY body (6.7, ADR 0112): how the relayer heard the inner frame, and
/// the inner frame byte for byte.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Relay {
    /// 1 for a first relay, 2 for a second.
    pub hops: u8,
    /// RSSI at which the relayer heard the inner frame, saturating.
    pub rssi_dbm: i8,
    /// SNR in 0.25 dB units, saturating.
    pub snr_db_x4: i8,
    /// The original SOS, ALERT BEACON or SEEN, with its own header and MIC.
    pub inner: FrameBuf,
}

/// A decoded body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Body {
    Position(Position),
    Seen(Seen),
    Relay(Relay),
    Shore(Shore),
}

/// A complete decoded (or to-be-encoded) frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub header: Header,
    pub body: Body,
}

impl Frame {
    #[must_use]
    pub fn beacon(src_id: u32, seq: u32, pos: Position) -> Self {
        Self::with(MsgType::Beacon, src_id, seq, Body::Position(pos))
    }

    #[must_use]
    pub fn sos(src_id: u32, seq: u32, pos: Position) -> Self {
        Self::with(MsgType::Sos, src_id, seq, Body::Position(pos))
    }

    #[must_use]
    pub fn seen(src_id: u32, seq: u32, seen: Seen) -> Self {
        Self::with(MsgType::Seen, src_id, seq, Body::Seen(seen))
    }

    #[must_use]
    pub fn relay(src_id: u32, seq: u32, relay: Relay) -> Self {
        Self::with(MsgType::Relay, src_id, seq, Body::Relay(relay))
    }

    #[must_use]
    pub fn shore(src_id: u32, seq: u32, shore: Shore) -> Self {
        Self::with(MsgType::Shore, src_id, seq, Body::Shore(shore))
    }

    const fn with(msg_type: MsgType, src_id: u32, seq: u32, body: Body) -> Self {
        Self {
            header: Header {
                msg_type,
                src_id,
                seq,
            },
            body,
        }
    }

    #[must_use]
    pub fn position_body(&self) -> Option<&Position> {
        match &self.body {
            Body::Position(p) => Some(p),
            _ => None,
        }
    }

    #[must_use]
    pub fn seen_body(&self) -> Option<&Seen> {
        match &self.body {
            Body::Seen(s) => Some(s),
            _ => None,
        }
    }

    #[must_use]
    pub fn relay_body(&self) -> Option<&Relay> {
        match &self.body {
            Body::Relay(r) => Some(r),
            _ => None,
        }
    }

    #[must_use]
    pub fn shore_body(&self) -> Option<&Shore> {
        match &self.body {
            Body::Shore(s) => Some(s),
            _ => None,
        }
    }
}

/// Codec errors. Receivers count these as foreign or corrupt frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum FrameError {
    /// Shorter than header + MIC.
    TooShort,
    /// Length does not match the message type.
    BadLength,
    /// Protocol version other than 0.
    UnsupportedVersion,
    /// Unknown or reserved message type.
    UnknownType,
    /// MIC verification failed (foreign key or corruption).
    BadMic,
    /// Source ID is reserved (0x000000 / 0xFFFFFF) or out of u24 range.
    ReservedId,
    /// An authenticated body field outside its range: a state above 5
    /// (6.2) or a SHORE `period_s` of 0 (6.8).
    BadField,
    /// A RELAY to drop (6.7): `hops` other than 1 or 2, or an inner frame
    /// that fails its own checks, is a RELAY, or is not an SOS, an ALERT
    /// BEACON or a SEEN.
    BadRelay,
    /// A field does not fit (encode side).
    OutOfRange,
    /// Body does not match the header's message type (encode side).
    BodyMismatch,
    /// Output buffer too small.
    BufferTooSmall,
}

impl FrameError {
    /// The name the test vectors use (spec 6.6).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            FrameError::TooShort => "too_short",
            FrameError::BadLength => "bad_length",
            FrameError::UnsupportedVersion => "unsupported_version",
            FrameError::UnknownType => "unknown_type",
            FrameError::BadMic => "bad_mic",
            FrameError::ReservedId => "reserved_id",
            FrameError::BadField => "bad_field",
            FrameError::BadRelay => "bad_relay",
            FrameError::OutOfRange => "out_of_range",
            FrameError::BodyMismatch => "body_mismatch",
            FrameError::BufferTooSmall => "buffer_too_small",
        }
    }
}

/// A fixed buffer holding one encoded frame.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct FrameBuf {
    buf: [u8; MAX_FRAME_LEN],
    len: u8,
}

impl Default for FrameBuf {
    fn default() -> Self {
        Self {
            buf: [0; MAX_FRAME_LEN],
            len: 0,
        }
    }
}

impl core::fmt::Debug for FrameBuf {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "FrameBuf(")?;
        for b in self.as_slice() {
            write!(f, "{b:02x}")?;
        }
        write!(f, ")")
    }
}

impl FrameBuf {
    #[must_use]
    pub fn as_slice(&self) -> &[u8] {
        self.buf.get(..usize::from(self.len)).unwrap_or(&[])
    }

    #[must_use]
    pub fn len(&self) -> usize {
        usize::from(self.len)
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[must_use]
    pub fn from_slice(bytes: &[u8]) -> Option<Self> {
        let mut fb = FrameBuf::default();
        let dst = fb.buf.get_mut(..bytes.len())?;
        dst.copy_from_slice(bytes);
        fb.len = u8::try_from(bytes.len()).ok()?;
        Some(fb)
    }
}

/// Copies `src` to the start of `dst`.
fn put(dst: &mut [u8], src: &[u8]) -> Result<(), FrameError> {
    dst.get_mut(..src.len())
        .ok_or(FrameError::BufferTooSmall)?
        .copy_from_slice(src);
    Ok(())
}

/// Encodes `frame` into `out`, returning the frame length.
///
/// # Errors
///
/// [`FrameError::ReservedId`] for a source in the reserved ID range,
/// [`FrameError::OutOfRange`] for a sequence number or SEEN target that does not fit in 24
/// bits, a state above 5, a reason above 15, a SHORE `period_s` of 0 or RELAY `hops` other
/// than 1 or 2, [`FrameError::BadRelay`] for a RELAY whose inner frame receivers would drop,
/// [`FrameError::BodyMismatch`] when the body does not match the message type, and
/// [`FrameError::BufferTooSmall`] when `out` cannot hold the frame.
pub fn encode_into(keys: &Keys, frame: &Frame, out: &mut [u8]) -> Result<usize, FrameError> {
    let h = &frame.header;
    if IdKind::of(h.src_id) == IdKind::Reserved {
        return Err(FrameError::ReservedId);
    }
    if h.seq > U24_MAX {
        return Err(FrameError::OutOfRange);
    }
    let header = h.to_bytes();
    let mut body = [0u8; MAX_BODY_LEN];
    let body_len = match (&frame.body, h.msg_type) {
        (Body::Position(p), MsgType::Beacon | MsgType::Sos) => {
            if p.state > MAX_STATE || p.reason > MAX_REASON {
                return Err(FrameError::OutOfRange);
            }
            put(&mut body, &p.to_bytes())?;
            POSITION_BODY_LEN
        }
        (Body::Seen(s), MsgType::Seen) => {
            if s.target_id > U24_MAX || s.target_seq > U24_MAX {
                return Err(FrameError::OutOfRange);
            }
            put(&mut body, &s.to_bytes())?;
            SEEN_BODY_LEN
        }
        (Body::Shore(s), MsgType::Shore) => {
            if s.period_s == 0 {
                return Err(FrameError::OutOfRange);
            }
            put(&mut body, &[s.tx_power_dbm.to_le_bytes()[0], s.period_s])?;
            SHORE_BODY_LEN
        }
        (Body::Relay(r), MsgType::Relay) => {
            if !(1..=RELAY_MAX_HOPS).contains(&r.hops) {
                return Err(FrameError::OutOfRange);
            }
            check_inner(keys, r.inner.as_slice())?;
            let prefix = [
                r.hops,
                r.rssi_dbm.to_le_bytes()[0],
                r.snr_db_x4.to_le_bytes()[0],
            ];
            put(&mut body, &prefix)?;
            put(
                body.get_mut(RELAY_PREFIX_LEN..).unwrap_or(&mut []),
                r.inner.as_slice(),
            )?;
            RELAY_PREFIX_LEN.saturating_add(r.inner.len())
        }
        _ => return Err(FrameError::BodyMismatch),
    };
    let total = body_len.saturating_add(HEADER_LEN + MIC_LEN);
    let out = out.get_mut(..total).ok_or(FrameError::BufferTooSmall)?;
    let body = body.get_mut(..body_len).ok_or(FrameError::BadLength)?;
    keys.apply_ctr(&header, body);
    let mic = keys.mic(&header, body);
    let (o_head, rest) = out.split_at_mut(HEADER_LEN);
    let (o_body, o_mic) = rest.split_at_mut(body_len);
    o_head.copy_from_slice(&header);
    o_body.copy_from_slice(body);
    o_mic.copy_from_slice(&mic);
    Ok(total)
}

/// Encodes `frame` into a [`FrameBuf`].
///
/// # Errors
///
/// As [`encode_into`].
pub fn encode(keys: &Keys, frame: &Frame) -> Result<FrameBuf, FrameError> {
    let mut fb = FrameBuf::default();
    let n = encode_into(keys, frame, &mut fb.buf)?;
    fb.len = u8::try_from(n).map_err(|_| FrameError::BufferTooSmall)?;
    Ok(fb)
}

/// Parses the cleartext header without authenticating it. Use only for
/// statistics (for example recording the RSSI of duplicates); never trust it.
///
/// # Errors
///
/// [`FrameError::TooShort`] for fewer bytes than a header, [`FrameError::UnsupportedVersion`]
/// for another protocol version and [`FrameError::UnknownType`] for an unknown message type.
pub fn peek_header(bytes: &[u8]) -> Result<Header, FrameError> {
    let h: &[u8; HEADER_LEN] = bytes
        .get(..HEADER_LEN)
        .and_then(|s| s.try_into().ok())
        .ok_or(FrameError::TooShort)?;
    if h[0] >> 4 != PROTOCOL_VERSION {
        return Err(FrameError::UnsupportedVersion);
    }
    let msg_type = MsgType::from_u8(h[0] & 0x0F).ok_or(FrameError::UnknownType)?;
    Ok(Header {
        msg_type,
        src_id: geo::read_u24_le(&[h[1], h[2], h[3]]),
        seq: geo::read_u24_le(&[h[4], h[5], h[6]]),
    })
}

/// A verified frame and, for a RELAY, its verified inner frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Decoded {
    pub frame: Frame,
    /// The SOS, ALERT BEACON or SEEN a RELAY carries; `None` for any other type.
    pub inner: Option<Frame>,
}

/// Verifies and decodes a received frame. The MIC is checked before
/// decrypting; failures are returned as errors for the caller to count. A
/// RELAY's inner frame is verified too (6.7); [`decode_relayed`] returns it.
///
/// # Errors
///
/// As [`decode_relayed`].
pub fn decode(keys: &Keys, bytes: &[u8]) -> Result<Frame, FrameError> {
    decode_relayed(keys, bytes).map(|d| d.frame)
}

/// Verifies and decodes a received frame and, for a RELAY, its inner frame:
/// the RELAY's MIC first, then the inner frame's (6.7).
///
/// # Errors
///
/// [`FrameError::TooShort`] or [`FrameError::BadLength`] when the length does not match the
/// message type, the header errors of [`peek_header`], [`FrameError::BadMic`] when
/// authentication fails, [`FrameError::ReservedId`] for a source in the reserved ID range,
/// [`FrameError::BadField`] for a state above 5 or a SHORE `period_s` of 0, and
/// [`FrameError::BadRelay`] for a RELAY receivers drop.
pub fn decode_relayed(keys: &Keys, bytes: &[u8]) -> Result<Decoded, FrameError> {
    let frame = decode_one(keys, bytes)?;
    let inner = match &frame.body {
        Body::Relay(r) => Some(check_inner(keys, r.inner.as_slice())?),
        _ => None,
    };
    Ok(Decoded { frame, inner })
}

/// The inner frame of a RELAY, if receivers accept it (6.7).
fn check_inner(keys: &Keys, bytes: &[u8]) -> Result<Frame, FrameError> {
    let inner = decode_one(keys, bytes).map_err(|_| FrameError::BadRelay)?;
    match (inner.header.msg_type, &inner.body) {
        (MsgType::Sos | MsgType::Seen, _) => Ok(inner),
        (MsgType::Beacon, Body::Position(p)) if p.state == State::Alert as u8 => Ok(inner),
        _ => Err(FrameError::BadRelay),
    }
}

/// One frame, without looking inside a RELAY.
fn decode_one(keys: &Keys, bytes: &[u8]) -> Result<Frame, FrameError> {
    let body_len = bytes
        .len()
        .checked_sub(HEADER_LEN + MIC_LEN)
        .ok_or(FrameError::TooShort)?;
    let header = peek_header(bytes)?;
    if !header.msg_type.body_len_ok(body_len) {
        return Err(FrameError::BadLength);
    }
    let (head, rest) = bytes.split_at(HEADER_LEN);
    let (ct, mic) = rest.split_at(body_len);
    if !keys.verify_mic(head, ct, mic) {
        return Err(FrameError::BadMic);
    }
    if IdKind::of(header.src_id) == IdKind::Reserved {
        return Err(FrameError::ReservedId);
    }
    let head: &[u8; HEADER_LEN] = head.try_into().map_err(|_| FrameError::TooShort)?;
    let mut body = [0u8; MAX_BODY_LEN];
    let pt = body.get_mut(..body_len).ok_or(FrameError::BadLength)?;
    pt.copy_from_slice(ct);
    keys.apply_ctr(head, pt);
    let [
        b0,
        b1,
        b2,
        b3,
        b4,
        b5,
        b6,
        b7,
        b8,
        b9,
        b10,
        b11,
        b12,
        b13,
        ..,
    ] = body;
    let body = match header.msg_type {
        MsgType::Beacon | MsgType::Sos => Body::Position(Position::from_bytes(&[
            b0, b1, b2, b3, b4, b5, b6, b7, b8, b9, b10, b11, b12, b13,
        ])?),
        MsgType::Seen => Body::Seen(Seen::from_bytes([b0, b1, b2, b3, b4, b5, b6, b7])),
        MsgType::Shore => {
            if b1 == 0 {
                return Err(FrameError::BadField);
            }
            Body::Shore(Shore {
                tx_power_dbm: i8::from_le_bytes([b0]),
                period_s: b1,
            })
        }
        MsgType::Relay => {
            if !(1..=RELAY_MAX_HOPS).contains(&b0) {
                return Err(FrameError::BadRelay);
            }
            let inner = body
                .get(RELAY_PREFIX_LEN..body_len)
                .and_then(FrameBuf::from_slice)
                .ok_or(FrameError::BadLength)?;
            Body::Relay(Relay {
                hops: b0,
                rssi_dbm: i8::from_le_bytes([b1]),
                snr_db_x4: i8::from_le_bytes([b2]),
                inner,
            })
        }
    };
    Ok(Frame { header, body })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys() -> Keys {
        Keys::derive(&[0x42; 16])
    }

    fn pos() -> Position {
        Position {
            lat: geo::lat_to_i24(46.15),
            lon: geo::lon_to_i24(9.35),
            speed: 85,
            course: 200,
            state: 1,
            reason: 0,
            flags: Flags(Flags::FIX_VALID),
            battery: 87,
            fix_age: 0,
            h_acc: 3,
            state_age: 12,
        }
    }

    #[test]
    fn beacon_round_trip_and_length() {
        let f = Frame::beacon(0x00_0123, 77, pos());
        let fb = encode(&keys(), &f).unwrap();
        assert_eq!(fb.len(), 25);
        assert_eq!(fb.as_slice()[0], 0x01);
        assert_eq!(decode(&keys(), fb.as_slice()).unwrap(), f);
    }

    #[test]
    fn seen_round_trip_and_length() {
        let f = Frame::seen(
            0xF0_0001,
            5,
            Seen {
                target_id: 0x123,
                target_seq: 77,
                level: 2,
                responder_kind: 1,
            },
        );
        let fb = encode(&keys(), &f).unwrap();
        assert_eq!(fb.len(), 19);
        assert_eq!(decode(&keys(), fb.as_slice()).unwrap(), f);
    }

    #[test]
    fn wrong_key_is_bad_mic() {
        let fb = encode(&keys(), &Frame::sos(1, 1, pos())).unwrap();
        assert_eq!(
            decode(&Keys::derive(&[0; 16]), fb.as_slice()),
            Err(FrameError::BadMic)
        );
    }

    #[test]
    fn rejects_structural_errors() {
        let k = keys();
        let fb = encode(&k, &Frame::beacon(1, 1, pos())).unwrap();
        let b = fb.as_slice();
        assert_eq!(decode(&k, &b[..10]), Err(FrameError::TooShort));
        assert_eq!(decode(&k, &b[..24]), Err(FrameError::BadLength));
        let mut v = [0u8; 25];
        v.copy_from_slice(b);
        v[0] = 0x11;
        assert_eq!(decode(&k, &v), Err(FrameError::UnsupportedVersion));
        v[0] = 0x06;
        assert_eq!(decode(&k, &v), Err(FrameError::UnknownType));
        v[0] = 0x0F;
        assert_eq!(decode(&k, &v), Err(FrameError::UnknownType));
        // RELAY and SHORE never take a position body's length.
        v[0] = 0x04;
        assert_eq!(decode(&k, &v), Err(FrameError::BadLength));
        v[0] = 0x05;
        assert_eq!(decode(&k, &v), Err(FrameError::BadLength));
    }

    #[test]
    fn rejects_reserved_ids() {
        assert_eq!(
            encode(&keys(), &Frame::beacon(0, 1, pos())),
            Err(FrameError::ReservedId)
        );
        assert_eq!(
            encode(&keys(), &Frame::beacon(0xFF_FFFF, 1, pos())),
            Err(FrameError::ReservedId)
        );
        assert_eq!(
            encode(&keys(), &Frame::beacon(1, 1 << 24, pos())),
            Err(FrameError::OutOfRange)
        );
    }

    #[test]
    fn id_kinds() {
        assert_eq!(IdKind::of(0x00_0001), IdKind::Tag);
        assert_eq!(IdKind::of(0x0F_FFFF), IdKind::Tag);
        assert_eq!(IdKind::of(0x10_0000), IdKind::Unassigned);
        assert_eq!(IdKind::of(0xF0_0001), IdKind::Station);
        assert_eq!(IdKind::of(0xF1_0001), IdKind::Mobile);
        assert_eq!(IdKind::of(0xFF_FFFF), IdKind::Reserved);
    }

    #[test]
    fn never_fixed_frames_carry_no_position() {
        let mut p = pos();
        assert!(p.has_position());
        p.flags = Flags(0);
        assert!(
            p.has_position(),
            "a stale fix keeps its last known position"
        );
        p.lat = 0;
        p.lon = 0;
        assert!(!p.has_position(), "no fix since boot (ADR 0026)");
        p.flags = Flags(Flags::FIX_VALID);
        assert!(p.has_position(), "a real fix at 0,0 is a position");
    }

    #[test]
    fn frame_lengths_match_spec() {
        // Spec 6: 25 bytes for BEACON and SOS, 19 for SEEN, 13 for SHORE
        // (6.8), 33 and 39 for a RELAY of a SEEN and of distress (6.7).
        assert_eq!(HEADER_LEN, 7);
        assert_eq!(MIC_LEN, 4);
        assert_eq!(POSITION_FRAME_LEN, 25);
        assert_eq!(SEEN_FRAME_LEN, 19);
        assert_eq!(SHORE_FRAME_LEN, 13);
        assert_eq!(RELAY_SEEN_FRAME_LEN, 33);
        assert_eq!(RELAY_DISTRESS_FRAME_LEN, 39);
        assert_eq!(MAX_BODY_LEN, 28);
        assert_eq!(MAX_FRAME_LEN, 39);
        let seen = Frame::seen(0xF0_0001, 1, Seen::default());
        assert_eq!(encode(&keys(), &seen).unwrap().len(), SEEN_FRAME_LEN);
        let beacon = Frame::beacon(1, 1, pos());
        assert_eq!(encode(&keys(), &beacon).unwrap().len(), POSITION_FRAME_LEN);
    }

    #[test]
    fn message_types_from_low_nibble() {
        // Spec 6.1: 0x1 BEACON, 0x2 SOS, 0x3 SEEN, 0x4 RELAY, 0x5 SHORE;
        // 0x6–0xF reserved (0xF the extension, ADR 0122).
        assert_eq!(MsgType::from_u8(0x1), Some(MsgType::Beacon));
        assert_eq!(MsgType::from_u8(0x2), Some(MsgType::Sos));
        assert_eq!(MsgType::from_u8(0x3), Some(MsgType::Seen));
        assert_eq!(MsgType::from_u8(0x4), Some(MsgType::Relay));
        assert_eq!(MsgType::from_u8(0x5), Some(MsgType::Shore));
        for v in [0x0, 0x6, 0x9, 0xE, 0xF, 0x10, 0xFF] {
            assert_eq!(MsgType::from_u8(v), None, "{v:#x}");
        }
        let lens = |t: MsgType| {
            (0..=40)
                .filter(|&n| t.body_len_ok(n))
                .collect::<heapless::Vec<usize, 4>>()
        };
        assert_eq!(lens(MsgType::Beacon), [POSITION_BODY_LEN]);
        assert_eq!(lens(MsgType::Sos), [POSITION_BODY_LEN]);
        assert_eq!(lens(MsgType::Seen), [SEEN_BODY_LEN]);
        assert_eq!(lens(MsgType::Shore), [SHORE_BODY_LEN]);
        assert_eq!(lens(MsgType::Relay), [22, 28]);
    }

    #[test]
    fn peek_header_reads_any_known_type() {
        let mut v = [0u8; 25];
        v[0] = 0x04;
        v[1..4].copy_from_slice(&[0x01, 0x00, 0xF1]);
        v[4..7].copy_from_slice(&[0x09, 0x00, 0x00]);
        assert_eq!(
            peek_header(&v),
            Ok(Header {
                msg_type: MsgType::Relay,
                src_id: 0xF1_0001,
                seq: 9,
            })
        );
        v[0] = 0x06;
        assert_eq!(peek_header(&v), Err(FrameError::UnknownType));
        assert_eq!(peek_header(&v[..6]), Err(FrameError::TooShort));
    }

    #[test]
    fn ids_beyond_u24_are_reserved() {
        // A u32 above 2^24 - 1 cannot be sent: its low 24 bits would impersonate
        // another device (spec 6.1, ID ranges).
        assert_eq!(IdKind::of(0), IdKind::Reserved);
        assert_eq!(IdKind::of(U24_MAX), IdKind::Reserved);
        assert_eq!(IdKind::of(1 << 24), IdKind::Reserved);
        assert_eq!(IdKind::of(0x0100_0001), IdKind::Reserved);
        assert_eq!(IdKind::of(u32::MAX), IdKind::Reserved);
        assert_eq!(IdKind::of(0xEF_FFFF), IdKind::Unassigned);
        assert_eq!(IdKind::of(0xF0_0000), IdKind::Station);
        assert_eq!(IdKind::of(0xF0_FFFF), IdKind::Station);
        assert_eq!(IdKind::of(0xF1_0000), IdKind::Mobile);
        assert_eq!(IdKind::of(0xF1_FFFF), IdKind::Mobile);
        assert_eq!(IdKind::of(0xF2_0000), IdKind::Unassigned);
        assert_eq!(
            encode(&keys(), &Frame::beacon(0x0100_0001, 1, pos())),
            Err(FrameError::ReservedId)
        );
    }

    #[test]
    fn decode_rejects_reserved_source_ids() {
        // A frame authenticated under the key but from a reserved ID is dropped.
        let k = keys();
        for src in [0u32, U24_MAX] {
            let header = Header {
                msg_type: MsgType::Beacon,
                src_id: src,
                seq: 1,
            }
            .to_bytes();
            let mut body = pos().to_bytes();
            k.apply_ctr(&header, &mut body);
            let mic = k.mic(&header, &body);
            let mut v = [0u8; POSITION_FRAME_LEN];
            v[..HEADER_LEN].copy_from_slice(&header);
            v[HEADER_LEN..HEADER_LEN + POSITION_BODY_LEN].copy_from_slice(&body);
            v[HEADER_LEN + POSITION_BODY_LEN..].copy_from_slice(&mic);
            assert_eq!(decode(&k, &v), Err(FrameError::ReservedId), "{src:#x}");
        }
    }

    #[test]
    fn seen_target_fields_must_fit_u24() {
        let k = keys();
        let seen = |target_id, target_seq| {
            Frame::seen(
                0xF0_0001,
                1,
                Seen {
                    target_id,
                    target_seq,
                    level: 1,
                    responder_kind: 1,
                },
            )
        };
        let ok = encode(&k, &seen(U24_MAX, U24_MAX)).unwrap();
        let back = decode(&k, ok.as_slice()).unwrap();
        assert_eq!(back.seen_body().unwrap().target_id, U24_MAX);
        assert_eq!(back.seen_body().unwrap().target_seq, U24_MAX);
        for (id, seq) in [(1 << 24, 1), (1, 1 << 24), (u32::MAX, 1), (1, u32::MAX)] {
            assert_eq!(
                encode(&k, &seen(id, seq)),
                Err(FrameError::OutOfRange),
                "{id:#x} {seq:#x}"
            );
        }
    }

    #[test]
    fn seq_must_fit_u24() {
        let k = keys();
        let f = encode(&k, &Frame::beacon(1, U24_MAX, pos())).unwrap();
        assert_eq!(decode(&k, f.as_slice()).unwrap().header.seq, U24_MAX);
        assert_eq!(
            encode(&k, &Frame::beacon(1, u32::MAX, pos())),
            Err(FrameError::OutOfRange)
        );
    }

    #[test]
    fn body_must_match_message_type() {
        let k = keys();
        let mut f = Frame::seen(0xF0_0001, 1, Seen::default());
        f.header.msg_type = MsgType::Beacon;
        assert_eq!(encode(&k, &f), Err(FrameError::BodyMismatch));
        let mut f = Frame::beacon(1, 1, pos());
        f.header.msg_type = MsgType::Seen;
        assert_eq!(encode(&k, &f), Err(FrameError::BodyMismatch));
        f.header.msg_type = MsgType::Relay;
        assert_eq!(encode(&k, &f), Err(FrameError::BodyMismatch));
    }

    #[test]
    fn encode_into_needs_room_for_the_whole_frame() {
        let k = keys();
        let f = Frame::beacon(1, 1, pos());
        let mut small = [0u8; POSITION_FRAME_LEN - 1];
        assert_eq!(
            encode_into(&k, &f, &mut small),
            Err(FrameError::BufferTooSmall)
        );
        let mut big = [0xEEu8; 50];
        assert_eq!(encode_into(&k, &f, &mut big), Ok(POSITION_FRAME_LEN));
        assert_eq!(
            &big[..POSITION_FRAME_LEN],
            encode(&k, &f).unwrap().as_slice()
        );
        assert!(big[POSITION_FRAME_LEN..].iter().all(|&b| b == 0xEE));
    }

    #[test]
    fn minimum_length_is_header_plus_mic() {
        // `TooShort` means shorter than header + MIC (11 bytes); 11 bytes with a
        // valid header is a length mismatch for every v0 type.
        let k = keys();
        let fb = encode(&k, &Frame::beacon(1, 1, pos())).unwrap();
        let b = fb.as_slice();
        assert_eq!(
            decode(&k, &b[..HEADER_LEN + MIC_LEN]),
            Err(FrameError::BadLength)
        );
        assert_eq!(
            decode(&k, &b[..HEADER_LEN + MIC_LEN - 1]),
            Err(FrameError::TooShort)
        );
        assert_eq!(decode(&k, &[]), Err(FrameError::TooShort));
    }

    #[test]
    fn mic_with_equal_xor_delta_in_two_bytes_is_bad_mic() {
        let k = keys();
        let fb = encode(&k, &Frame::sos(1, 1, pos())).unwrap();
        let mut v = [0u8; POSITION_FRAME_LEN];
        v.copy_from_slice(fb.as_slice());
        v[21] ^= 0x10;
        v[24] ^= 0x10;
        assert_eq!(decode(&k, &v), Err(FrameError::BadMic));
    }

    #[test]
    fn flag_accessors_read_their_own_bit() {
        // Spec 6.2: bit0 fix_valid … bit7 sensor_fault.
        type Accessor = (u8, fn(Flags) -> bool);
        let none = Flags(0);
        assert!(!none.fix_valid());
        assert!(!none.low_battery());
        assert!(!none.impact_detected());
        assert!(!none.seen_received());
        assert!(!none.responder_coming());
        assert!(!none.test_mode());
        assert!(!none.resolved_remotely());
        assert!(!none.sensor_fault());
        let accessors: [Accessor; 8] = [
            (0x01, Flags::fix_valid),
            (0x02, Flags::low_battery),
            (0x04, Flags::impact_detected),
            (0x08, Flags::seen_received),
            (0x10, Flags::responder_coming),
            (0x20, Flags::test_mode),
            (0x40, Flags::resolved_remotely),
            (0x80, Flags::sensor_fault),
        ];
        for (bit, _) in accessors {
            let f = Flags(bit);
            for (other, get) in accessors {
                assert_eq!(get(f), bit == other, "bit {bit:#04x} vs {other:#04x}");
            }
            // Every other defined bit set, this one clear.
            let f = Flags(!bit);
            for (other, get) in accessors {
                assert_eq!(get(f), bit != other, "all but {bit:#04x}");
            }
        }
        let mut f = Flags(0);
        f.set(Flags::SEEN_RECEIVED, true);
        f.set(Flags::TEST_MODE, true);
        assert_eq!(f.0, 0x28);
        f.set(Flags::SEEN_RECEIVED, false);
        assert_eq!(f.0, 0x20);
    }

    #[test]
    fn every_flag_bit_survives_the_air() {
        // Spec 6.2: all eight bits are defined (ADR 0129).
        let k = keys();
        let mut p = pos();
        p.flags = Flags(0xFF);
        let back = decode(&k, encode(&k, &Frame::beacon(1, 1, p)).unwrap().as_slice()).unwrap();
        assert_eq!(back.position_body().unwrap().flags, Flags(0xFF));
    }

    #[test]
    fn position_unit_conversions() {
        // Spec 6.2 field encodings.
        let p = Position {
            lat: 1 << 22,
            lon: -(1 << 22),
            speed: 85,
            course: 200,
            state_age: 12,
            ..Position::default()
        };
        assert_eq!(p.lat_deg(), 45.0);
        assert_eq!(p.lon_deg(), -90.0);
        assert_eq!(p.latlon(), geo::LatLon::new(45.0, -90.0));
        assert_eq!(p.speed_mps(), 8.5);
        assert_eq!(p.course_deg(), 281.25);
        assert_eq!(p.state_age_s(), 120);
        let q = Position {
            lat: -(1 << 21),
            lon: 3 << 21,
            speed: 255,
            course: 64,
            state_age: 255,
            ..Position::default()
        };
        assert_eq!(q.lat_deg(), -22.5);
        assert_eq!(q.lon_deg(), 135.0);
        assert_eq!(q.speed_mps(), 25.5);
        assert_eq!(q.course_deg(), 90.0);
        assert_eq!(q.state_age_s(), 24_300);
    }

    #[test]
    fn state_age_has_two_steps() {
        // Spec 6.2, ADR 0136: 10 s steps to 29 min 50 s, then 5 min steps.
        use units::{state_age_from_s as enc, state_age_to_s as dec};
        let cases = [
            (0, 0),
            (9, 0),
            (125, 12),
            (1799, 179),
            (1800, 180),
            (2099, 180),
            (2100, 181),
            (7265, 198),
            (24_299, 254),
            (24_300, 255),
            (u64::MAX, 255),
        ];
        for (s, v) in cases {
            assert_eq!(enc(s), v, "{s} s");
        }
        assert_eq!(dec(179), 1790);
        assert_eq!(dec(180), 1800);
        assert_eq!(dec(198), 7200);
        assert_eq!(dec(254), 24_000);
        // Every value decodes to the start of its own step, and the scale
        // only grows, so a lower value still means a re-entered state (14.3).
        for v in 0..=u8::MAX {
            assert_eq!(enc(u64::from(dec(v))), v);
            if v > 0 {
                assert!(dec(v) > dec(v - 1));
            }
        }
    }

    #[test]
    fn a_zero_coordinate_on_one_axis_is_still_a_position() {
        // ADR 0026: only lat = lon = 0 with fix_valid = 0 carries no position.
        let mut p = pos();
        p.flags = Flags(0);
        p.lat = 0;
        assert!(p.has_position(), "on the equator");
        p.lat = geo::lat_to_i24(46.15);
        p.lon = 0;
        assert!(p.has_position(), "on the prime meridian");
        p.lat = 0;
        assert!(!p.has_position());
        p.flags = Flags(Flags::LOW_BATTERY | Flags::IMPACT_DETECTED);
        assert!(!p.has_position(), "other flags do not make a position");
    }

    #[test]
    fn seen_levels_and_responder_kinds() {
        // Spec 6.3.
        assert_eq!(SeenLevel::from_u8(0), None);
        assert_eq!(SeenLevel::from_u8(1), Some(SeenLevel::Received));
        assert_eq!(SeenLevel::from_u8(2), Some(SeenLevel::ResponderComing));
        assert_eq!(SeenLevel::from_u8(3), Some(SeenLevel::Resolved));
        assert_eq!(SeenLevel::from_u8(4), None);
        assert_eq!(ResponderKind::from_u8(0), None);
        assert_eq!(ResponderKind::from_u8(1), Some(ResponderKind::Shore));
        assert_eq!(ResponderKind::from_u8(2), Some(ResponderKind::Mobile));
        assert_eq!(ResponderKind::from_u8(3), Some(ResponderKind::RiderTag));
        assert_eq!(ResponderKind::from_u8(4), None);
        let s = Seen {
            target_id: 1,
            target_seq: 1,
            level: 1,
            responder_kind: 2,
        };
        assert_eq!(s.level(), Some(SeenLevel::Received));
        assert_eq!(s.responder_kind(), Some(ResponderKind::Mobile));
        let s = Seen {
            level: 3,
            responder_kind: 1,
            ..s
        };
        assert_eq!(s.level(), Some(SeenLevel::Resolved));
        assert_eq!(s.responder_kind(), Some(ResponderKind::Shore));
        let s = Seen {
            level: 9,
            responder_kind: 9,
            ..s
        };
        assert_eq!(s.level(), None);
        assert_eq!(s.responder_kind(), None);
    }

    #[test]
    fn body_accessors() {
        let b = Frame::beacon(1, 1, pos());
        assert_eq!(b.position_body(), Some(&pos()));
        assert_eq!(b.seen_body(), None);
        let s = Frame::seen(0xF0_0001, 1, Seen::default());
        assert_eq!(s.seen_body(), Some(&Seen::default()));
        assert_eq!(s.position_body(), None);
        assert_eq!(Frame::sos(1, 1, pos()).header.msg_type, MsgType::Sos);
    }

    #[test]
    fn frame_buf_basics() {
        let empty = FrameBuf::default();
        assert!(empty.is_empty());
        assert_eq!(empty.len(), 0);
        assert_eq!(empty.as_slice(), &[] as &[u8]);
        let fb = encode(&keys(), &Frame::beacon(1, 1, pos())).unwrap();
        assert!(!fb.is_empty());
        let copy = FrameBuf::from_slice(fb.as_slice()).unwrap();
        assert_eq!(copy, fb);
        assert_eq!(copy.as_slice(), fb.as_slice());
        let short = FrameBuf::from_slice(&[1, 2, 3]).unwrap();
        assert_eq!(short.as_slice(), &[1, 2, 3]);
        assert_eq!(short.len(), 3);
        assert!(FrameBuf::from_slice(&[0u8; MAX_FRAME_LEN + 1]).is_none());
        assert!(FrameBuf::from_slice(&[]).unwrap().is_empty());
    }

    #[test]
    fn unit_helpers() {
        assert_eq!(units::speed_from_mps(8.54), 85);
        assert_eq!(units::speed_from_mps(30.0), 255);
        assert_eq!(units::speed_from_mps(-1.0), 0);
        assert_eq!(units::speed_from_mmps(8549), 85);
        assert_eq!(units::speed_from_mmps(u32::MAX), 255);
        assert_eq!(units::course_from_deg(0.0), 0);
        assert_eq!(units::course_from_deg(359.9), 0);
        assert_eq!(units::course_from_deg(180.0), 128);
        assert_eq!(units::course_from_deg(-90.0), 192);
    }

    /// A frame built by hand, bypassing `encode`'s checks, with a valid MIC.
    fn raw(k: &Keys, msg_type: u8, src: u32, seq: u32, plain: &[u8]) -> heapless::Vec<u8, 64> {
        let mut header = [msg_type, 0, 0, 0, 0, 0, 0];
        geo::write_u24_le((&mut header[1..4]).try_into().unwrap(), src);
        geo::write_u24_le((&mut header[4..7]).try_into().unwrap(), seq);
        let mut body: heapless::Vec<u8, 64> = heapless::Vec::from_slice(plain).unwrap();
        k.apply_ctr(&header, &mut body);
        let mic = k.mic(&header, &body);
        let mut v = heapless::Vec::new();
        v.extend_from_slice(&header).unwrap();
        v.extend_from_slice(&body).unwrap();
        v.extend_from_slice(&mic).unwrap();
        v
    }

    fn alert() -> Position {
        Position {
            state: State::Alert as u8,
            reason: 2,
            ..pos()
        }
    }

    fn relay_of(inner: &[u8], hops: u8) -> Relay {
        Relay {
            hops,
            rssi_dbm: -97,
            snr_db_x4: -18,
            inner: FrameBuf::from_slice(inner).unwrap(),
        }
    }

    /// A RELAY body by hand: prefix plus inner bytes.
    fn relay_plain(hops: u8, inner: &[u8]) -> heapless::Vec<u8, 64> {
        let mut b: heapless::Vec<u8, 64> = heapless::Vec::from_slice(&[hops, 0x9F, 0xEE]).unwrap();
        b.extend_from_slice(inner).unwrap();
        b
    }

    #[test]
    fn relay_of_each_inner_kind_round_trips() {
        // Spec 6.7: an SOS, an ALERT BEACON or a SEEN, verbatim, at hops 1 or 2.
        let k = keys();
        let sos = encode(
            &k,
            &Frame::sos(
                0x123,
                40,
                Position {
                    state: 5,
                    reason: 5,
                    ..pos()
                },
            ),
        )
        .unwrap();
        let alert = encode(&k, &Frame::beacon(0x123, 41, alert())).unwrap();
        let seen = encode(
            &k,
            &Frame::seen(
                0xF0_0001,
                7,
                Seen {
                    target_id: 0x123,
                    target_seq: 41,
                    level: 1,
                    responder_kind: 1,
                },
            ),
        )
        .unwrap();
        for (inner, len) in [(sos, 39), (alert, 39), (seen, 33)] {
            for hops in [1, 2] {
                let f = Frame::relay(0x456, 900, relay_of(inner.as_slice(), hops));
                let fb = encode(&k, &f).unwrap();
                assert_eq!(fb.len(), len);
                assert_eq!(fb.as_slice()[0], 0x04);
                let d = decode_relayed(&k, fb.as_slice()).unwrap();
                assert_eq!(d.frame, f);
                assert_eq!(d.inner, Some(decode(&k, inner.as_slice()).unwrap()));
                assert_eq!(d.frame.relay_body().unwrap().inner, inner);
                // The inner frame stays the original, byte for byte.
                assert_eq!(
                    &fb.as_slice()[..7],
                    &Header {
                        msg_type: MsgType::Relay,
                        src_id: 0x456,
                        seq: 900
                    }
                    .to_bytes()
                );
            }
        }
        // Non-RELAY frames carry no inner frame.
        let d = decode_relayed(&k, alert.as_slice()).unwrap();
        assert_eq!(d.inner, None);
    }

    #[test]
    fn receivers_drop_bad_relays() {
        // Spec 6.7: hops out of range, an inner frame failing its MIC, a
        // nested RELAY, and inner frames that are not distress or SEEN.
        let k = keys();
        let alert = encode(&k, &Frame::beacon(0x123, 41, alert())).unwrap();
        let riding = encode(&k, &Frame::beacon(0x123, 42, pos())).unwrap();
        let pre = encode(
            &k,
            &Frame::beacon(
                0x123,
                43,
                Position {
                    state: 3,
                    reason: 1,
                    ..pos()
                },
            ),
        )
        .unwrap();
        let shore = encode(
            &k,
            &Frame::shore(
                0xF0_0001,
                3,
                Shore {
                    tx_power_dbm: 14,
                    period_s: 60,
                },
            ),
        )
        .unwrap();
        let mut bad_inner = alert;
        bad_inner.buf[24] ^= 1;
        let seen = Seen {
            target_id: 1,
            target_seq: 1,
            level: 1,
            responder_kind: 1,
        };
        let seen = encode(&k, &Frame::seen(0xF0_0001, 1, seen)).unwrap();
        let nested_relay =
            encode(&k, &Frame::relay(0x456, 1, relay_of(seen.as_slice(), 1))).unwrap();
        for hops in [0, 3, 0xFF] {
            let v = raw(&k, 0x04, 0x456, 1, &relay_plain(hops, alert.as_slice()));
            assert_eq!(decode(&k, &v), Err(FrameError::BadRelay), "hops {hops}");
            let f = Frame::relay(0x456, 1, relay_of(alert.as_slice(), hops));
            assert_eq!(encode(&k, &f), Err(FrameError::OutOfRange), "hops {hops}");
        }
        for inner in [bad_inner, riding, pre] {
            let v = raw(&k, 0x04, 0x456, 1, &relay_plain(1, inner.as_slice()));
            assert_eq!(decode(&k, &v), Err(FrameError::BadRelay), "{inner:?}");
            let f = Frame::relay(0x456, 1, relay_of(inner.as_slice(), 1));
            assert_eq!(encode(&k, &f), Err(FrameError::BadRelay), "{inner:?}");
        }
        // A nested RELAY (33 bytes) or a SHORE (13) never fits a RELAY body.
        let v = raw(&k, 0x04, 0x456, 1, &relay_plain(1, nested_relay.as_slice()));
        assert_eq!(decode(&k, &v), Err(FrameError::BadLength));
        let v = raw(&k, 0x04, 0x456, 1, &relay_plain(1, shore.as_slice()));
        assert_eq!(decode(&k, &v), Err(FrameError::BadLength));
        // A 19-byte inner that parses as a RELAY header is still dropped.
        let mut fake = encode(&k, &Frame::seen(0xF0_0001, 1, Seen::default())).unwrap();
        fake.buf[0] = 0x04;
        let v = raw(&k, 0x04, 0x456, 1, &relay_plain(1, fake.as_slice()));
        assert_eq!(decode(&k, &v), Err(FrameError::BadRelay));
        // The outer MIC is checked before anything inside.
        let mut v = raw(&k, 0x04, 0x456, 1, &relay_plain(0, alert.as_slice()));
        let last = v.len() - 1;
        v[last] ^= 1;
        assert_eq!(decode(&k, &v), Err(FrameError::BadMic));
    }

    #[test]
    fn shore_round_trip_and_period_zero() {
        // Spec 6.8: 13 bytes; `period_s` is never 0.
        let k = keys();
        let f = Frame::shore(
            0xF0_0001,
            12,
            Shore {
                tx_power_dbm: -9,
                period_s: 60,
            },
        );
        let fb = encode(&k, &f).unwrap();
        assert_eq!(fb.len(), SHORE_FRAME_LEN);
        assert_eq!(decode(&k, fb.as_slice()).unwrap(), f);
        assert_eq!(
            decode(&k, fb.as_slice()).unwrap().shore_body(),
            Some(&Shore {
                tx_power_dbm: -9,
                period_s: 60
            })
        );
        let zero = Frame::shore(
            0xF0_0001,
            12,
            Shore {
                tx_power_dbm: 14,
                period_s: 0,
            },
        );
        assert_eq!(encode(&k, &zero), Err(FrameError::OutOfRange));
        let v = raw(&k, 0x05, 0xF0_0001, 12, &[14, 0]);
        assert_eq!(decode(&k, &v), Err(FrameError::BadField));
        let v = raw(&k, 0x05, 0xF0_0001, 12, &[14, 1]);
        assert_eq!(decode(&k, &v).unwrap().shore_body().unwrap().period_s, 1);
    }

    #[test]
    fn reason_rides_in_the_high_nibble() {
        // ADR 0114: state byte = reason × 16 + state.
        let k = keys();
        for (state, reason, byte) in [
            (3, 1, 0x13),
            (4, 2, 0x24),
            (5, 5, 0x55),
            (4, 15, 0xF4),
            (0, 0, 0x00),
        ] {
            let p = Position {
                state,
                reason,
                ..pos()
            };
            let fb = encode(&k, &Frame::beacon(1, 1, p)).unwrap();
            let mut ct = [fb.as_slice()[15]];
            // Decrypt only the state byte: CTR is a byte-wise XOR.
            let mut plain = [0u8; POSITION_BODY_LEN];
            plain.copy_from_slice(&fb.as_slice()[7..21]);
            k.apply_ctr(fb.as_slice()[..7].try_into().unwrap(), &mut plain);
            ct[0] = plain[8];
            assert_eq!(ct[0], byte);
            assert_eq!(decode(&k, fb.as_slice()).unwrap().position_body(), Some(&p));
        }
        // A state above 5 is rejected whatever the reason; any reason is accepted.
        let mut b = pos().to_bytes();
        for byte in [0x06, 0x0F, 0x16, 0xFF] {
            b[8] = byte;
            let v = raw(&k, 0x01, 1, 1, &b);
            assert_eq!(decode(&k, &v), Err(FrameError::BadField), "{byte:#x}");
        }
        b[8] = 0xA4;
        let v = raw(&k, 0x01, 1, 1, &b);
        assert_eq!(decode(&k, &v).unwrap().position_body().unwrap().reason, 10);
        for p in [
            Position { state: 6, ..pos() },
            Position {
                reason: 16,
                ..pos()
            },
        ] {
            assert_eq!(
                encode(&k, &Frame::beacon(1, 1, p)),
                Err(FrameError::OutOfRange)
            );
        }
        assert!(alert().is_distress());
        assert!(Position { state: 5, ..pos() }.is_distress());
        assert!(!Position { state: 3, ..pos() }.is_distress());
    }

    #[test]
    fn relay_link_quality_saturates() {
        assert_eq!(units::rssi_dbm_from_x10(-974), -97);
        assert_eq!(units::rssi_dbm_from_x10(-975), -98);
        assert_eq!(units::rssi_dbm_from_x10(-1300), -128);
        assert_eq!(units::rssi_dbm_from_x10(-2000), -128);
        assert_eq!(units::rssi_dbm_from_x10(i16::MAX), 127);
        assert_eq!(units::snr_db_x4_from_x10(-45), -18);
        assert_eq!(units::snr_db_x4_from_x10(95), 38);
        assert_eq!(units::snr_db_x4_from_x10(-400), -128);
        assert_eq!(units::snr_db_x4_from_x10(0), 0);
    }

    #[test]
    fn error_names_are_distinct() {
        let all = [
            FrameError::TooShort,
            FrameError::BadLength,
            FrameError::UnsupportedVersion,
            FrameError::UnknownType,
            FrameError::BadMic,
            FrameError::ReservedId,
            FrameError::BadField,
            FrameError::BadRelay,
            FrameError::OutOfRange,
            FrameError::BodyMismatch,
            FrameError::BufferTooSmall,
        ];
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert_ne!(a.as_str(), b.as_str());
            }
        }
    }
}

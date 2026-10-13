//! Over-the-air frame codec, protocol v0 (spec section 6).
//!
//! `header (7, cleartext) ‖ AES-CTR body ‖ MIC (4)`: 25 bytes for BEACON and
//! SOS, 19 bytes for SEEN. All integers little-endian.

use crate::crypto::{Keys, MIC_LEN};
use crate::geo;

pub use crate::crypto::HEADER_LEN;

/// Protocol version carried in the high nibble of `ver_type`.
pub const PROTOCOL_VERSION: u8 = 0;
pub const POSITION_BODY_LEN: usize = 14;
pub const SEEN_BODY_LEN: usize = 8;
pub const POSITION_FRAME_LEN: usize = HEADER_LEN + POSITION_BODY_LEN + MIC_LEN; // 25
pub const SEEN_FRAME_LEN: usize = HEADER_LEN + SEEN_BODY_LEN + MIC_LEN; // 19
/// Largest frame defined by v0.
pub const MAX_FRAME_LEN: usize = POSITION_FRAME_LEN;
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
    /// Reserved for mobile responders (section 15); not specified in v0.
    Relay = 0x4,
}

impl MsgType {
    #[must_use]
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0x1 => Some(MsgType::Beacon),
            0x2 => Some(MsgType::Sos),
            0x3 => Some(MsgType::Seen),
            0x4 => Some(MsgType::Relay),
            _ => None,
        }
    }

    #[must_use]
    pub const fn body_len(self) -> Option<usize> {
        match self {
            MsgType::Beacon | MsgType::Sos => Some(POSITION_BODY_LEN),
            MsgType::Seen => Some(SEEN_BODY_LEN),
            MsgType::Relay => None,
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
    /// Bit 7 must be zero in v0.
    pub const DEFINED: u8 = 0x7F;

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
    /// Tag state (section 7), raw.
    pub state: u8,
    pub flags: Flags,
    /// Percent 0–100, 255 = unknown.
    pub battery: u8,
    /// Seconds since last valid fix, saturating.
    pub fix_age: u8,
    /// Estimated horizontal accuracy in metres, saturating.
    pub h_acc: u8,
    /// Time in current state in 10 s units, saturating.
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
    #[must_use]
    pub fn state_age_s(&self) -> u32 {
        u32::from(self.state_age) * 10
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
        b[8] = self.state;
        b[9] = self.flags.0 & Flags::DEFINED;
        b[10] = self.battery;
        b[11] = self.fix_age;
        b[12] = self.h_acc;
        b[13] = self.state_age;
        b
    }

    fn from_bytes(b: &[u8; POSITION_BODY_LEN]) -> Self {
        Self {
            lat: geo::read_i24_le(&[b[0], b[1], b[2]]),
            lon: geo::read_i24_le(&[b[3], b[4], b[5]]),
            speed: b[6],
            course: b[7],
            state: b[8],
            flags: Flags(b[9]),
            battery: b[10],
            fix_age: b[11],
            h_acc: b[12],
            state_age: b[13],
        }
    }
}

/// Encoding helpers from engineering units to wire values (6.2).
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

/// A decoded body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Body {
    Position(Position),
    Seen(Seen),
}

/// A complete decoded (or to-be-encoded) frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Frame {
    pub header: Header,
    pub body: Body,
}

impl Frame {
    #[must_use]
    pub fn beacon(src_id: u32, seq: u32, pos: Position) -> Self {
        Self::position(MsgType::Beacon, src_id, seq, pos)
    }

    #[must_use]
    pub fn sos(src_id: u32, seq: u32, pos: Position) -> Self {
        Self::position(MsgType::Sos, src_id, seq, pos)
    }

    fn position(msg_type: MsgType, src_id: u32, seq: u32, pos: Position) -> Self {
        Self {
            header: Header {
                msg_type,
                src_id,
                seq,
            },
            body: Body::Position(pos),
        }
    }

    #[must_use]
    pub fn seen(src_id: u32, seq: u32, seen: Seen) -> Self {
        Self {
            header: Header {
                msg_type: MsgType::Seen,
                src_id,
                seq,
            },
            body: Body::Seen(seen),
        }
    }

    #[must_use]
    pub fn position_body(&self) -> Option<&Position> {
        match &self.body {
            Body::Position(p) => Some(p),
            Body::Seen(_) => None,
        }
    }

    #[must_use]
    pub fn seen_body(&self) -> Option<&Seen> {
        match &self.body {
            Body::Seen(s) => Some(s),
            Body::Position(_) => None,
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
    /// Unknown or reserved message type (RELAY included until specified).
    UnknownType,
    /// MIC verification failed (foreign key or corruption).
    BadMic,
    /// Source ID is reserved (0x000000 / 0xFFFFFF) or out of u24 range.
    ReservedId,
    /// A u24 field does not fit (encode side).
    OutOfRange,
    /// Body does not match the header's message type (encode side).
    BodyMismatch,
    /// Output buffer too small.
    BufferTooSmall,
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

/// Encodes `frame` into `out`, returning the frame length.
///
/// # Errors
///
/// [`FrameError::ReservedId`] for a source in the reserved ID range,
/// [`FrameError::OutOfRange`] for a sequence number or SEEN target that does not fit in 24
/// bits, [`FrameError::BodyMismatch`] when the body does not match the message type, and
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
    let mut body = [0u8; POSITION_BODY_LEN];
    let body_len = match (&frame.body, h.msg_type) {
        (Body::Position(p), MsgType::Beacon | MsgType::Sos) => {
            body = p.to_bytes();
            POSITION_BODY_LEN
        }
        (Body::Seen(s), MsgType::Seen) => {
            if s.target_id > U24_MAX || s.target_seq > U24_MAX {
                return Err(FrameError::OutOfRange);
            }
            let sb = s.to_bytes();
            for (d, s) in body.iter_mut().zip(sb.iter()) {
                *d = *s;
            }
            SEEN_BODY_LEN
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

/// Verifies and decodes a received frame. The MIC is checked before
/// decrypting; failures are returned as errors for the caller to count.
///
/// # Errors
///
/// [`FrameError::TooShort`] or [`FrameError::BadLength`] when the length does not match the
/// message type, the header errors of [`peek_header`], [`FrameError::BadMic`] when
/// authentication fails, [`FrameError::ReservedId`] for a source in the reserved ID range and
/// [`FrameError::UnknownType`] for a RELAY frame, which this version does not decode.
pub fn decode(keys: &Keys, bytes: &[u8]) -> Result<Frame, FrameError> {
    if bytes.len() < HEADER_LEN + MIC_LEN {
        return Err(FrameError::TooShort);
    }
    let header = peek_header(bytes)?;
    let body_len = header.msg_type.body_len().ok_or(FrameError::UnknownType)?;
    if bytes.len() != body_len.saturating_add(HEADER_LEN + MIC_LEN) {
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
    let mut body = [0u8; POSITION_BODY_LEN];
    let pt = body.get_mut(..body_len).ok_or(FrameError::BadLength)?;
    pt.copy_from_slice(ct);
    keys.apply_ctr(head, pt);
    let body = match header.msg_type {
        MsgType::Beacon | MsgType::Sos => Body::Position(Position::from_bytes(&body)),
        MsgType::Seen => {
            let sb: [u8; SEEN_BODY_LEN] = [
                body[0], body[1], body[2], body[3], body[4], body[5], body[6], body[7],
            ];
            Body::Seen(Seen::from_bytes(sb))
        }
        MsgType::Relay => return Err(FrameError::UnknownType),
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
        v[0] = 0x05;
        assert_eq!(decode(&k, &v), Err(FrameError::UnknownType));
        v[0] = 0x04;
        assert_eq!(decode(&k, &v), Err(FrameError::UnknownType));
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
        // Spec 6: 25 bytes for BEACON and SOS, 19 bytes for SEEN.
        assert_eq!(HEADER_LEN, 7);
        assert_eq!(MIC_LEN, 4);
        assert_eq!(POSITION_FRAME_LEN, 25);
        assert_eq!(SEEN_FRAME_LEN, 19);
        assert_eq!(MAX_FRAME_LEN, 25);
        let seen = Frame::seen(0xF0_0001, 1, Seen::default());
        assert_eq!(encode(&keys(), &seen).unwrap().len(), SEEN_FRAME_LEN);
        let beacon = Frame::beacon(1, 1, pos());
        assert_eq!(encode(&keys(), &beacon).unwrap().len(), POSITION_FRAME_LEN);
    }

    #[test]
    fn message_types_from_low_nibble() {
        // Spec 6.1: 0x1 BEACON, 0x2 SOS, 0x3 SEEN, 0x4 RELAY (reserved), rest unknown.
        assert_eq!(MsgType::from_u8(0x1), Some(MsgType::Beacon));
        assert_eq!(MsgType::from_u8(0x2), Some(MsgType::Sos));
        assert_eq!(MsgType::from_u8(0x3), Some(MsgType::Seen));
        assert_eq!(MsgType::from_u8(0x4), Some(MsgType::Relay));
        for v in [0x0, 0x5, 0x9, 0xF, 0x10, 0xFF] {
            assert_eq!(MsgType::from_u8(v), None, "{v:#x}");
        }
        assert_eq!(MsgType::Beacon.body_len(), Some(POSITION_BODY_LEN));
        assert_eq!(MsgType::Sos.body_len(), Some(POSITION_BODY_LEN));
        assert_eq!(MsgType::Seen.body_len(), Some(SEEN_BODY_LEN));
        assert_eq!(MsgType::Relay.body_len(), None);
    }

    #[test]
    fn peek_header_reads_relay_but_decode_drops_it() {
        // RELAY is a known, reserved type: its header parses for statistics,
        // but v0 receivers drop the frame (spec 6.1).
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
        assert_eq!(decode(&keys(), &v), Err(FrameError::UnknownType));
        v[0] = 0x05;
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
        let mut big = [0xEEu8; 40];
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
        // Spec 6.2: bit0 fix_valid … bit6 resolved_remotely.
        type Accessor = (u8, fn(Flags) -> bool);
        let none = Flags(0);
        assert!(!none.fix_valid());
        assert!(!none.low_battery());
        assert!(!none.impact_detected());
        assert!(!none.seen_received());
        assert!(!none.responder_coming());
        assert!(!none.test_mode());
        assert!(!none.resolved_remotely());
        let accessors: [Accessor; 7] = [
            (0x01, Flags::fix_valid),
            (0x02, Flags::low_battery),
            (0x04, Flags::impact_detected),
            (0x08, Flags::seen_received),
            (0x10, Flags::responder_coming),
            (0x20, Flags::test_mode),
            (0x40, Flags::resolved_remotely),
        ];
        for (bit, _) in accessors {
            let f = Flags(bit);
            for (other, get) in accessors {
                assert_eq!(get(f), bit == other, "bit {bit:#04x} vs {other:#04x}");
            }
            // Every other defined bit set, this one clear.
            let f = Flags(Flags::DEFINED & !bit);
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
    fn undefined_flag_bits_are_zero_on_air() {
        // Spec 6.2: bit 7 is zero in v0.
        let k = keys();
        let mut p = pos();
        p.flags = Flags(0xFF);
        let back = decode(&k, encode(&k, &Frame::beacon(1, 1, p)).unwrap().as_slice()).unwrap();
        assert_eq!(back.position_body().unwrap().flags, Flags(Flags::DEFINED));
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
        assert_eq!(q.state_age_s(), 2550);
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
}

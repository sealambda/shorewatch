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
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0x1 => Some(MsgType::Beacon),
            0x2 => Some(MsgType::Sos),
            0x3 => Some(MsgType::Seen),
            0x4 => Some(MsgType::Relay),
            _ => None,
        }
    }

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
    pub fn ver_type(&self) -> u8 {
        (PROTOCOL_VERSION << 4) | (self.msg_type as u8)
    }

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
    /// Bits 6–7 must be zero in v0.
    pub const DEFINED: u8 = 0x3F;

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

    pub const fn fix_valid(self) -> bool {
        self.has(Self::FIX_VALID)
    }
    pub const fn low_battery(self) -> bool {
        self.has(Self::LOW_BATTERY)
    }
    pub const fn impact_detected(self) -> bool {
        self.has(Self::IMPACT_DETECTED)
    }
    pub const fn seen_received(self) -> bool {
        self.has(Self::SEEN_RECEIVED)
    }
    pub const fn responder_coming(self) -> bool {
        self.has(Self::RESPONDER_COMING)
    }
    pub const fn test_mode(self) -> bool {
        self.has(Self::TEST_MODE)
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
    pub fn lat_deg(&self) -> f64 {
        geo::i24_to_lat(self.lat)
    }
    pub fn lon_deg(&self) -> f64 {
        geo::i24_to_lon(self.lon)
    }
    pub fn latlon(&self) -> geo::LatLon {
        geo::LatLon::new(self.lat_deg(), self.lon_deg())
    }
    /// False for a tag with no fix since boot (spec 6.2, ADR 0026):
    /// `fix_valid` = 0 with lat = lon = 0 carries no position, and receivers
    /// must not plot, range or steer to 0°N 0°E.
    pub fn has_position(&self) -> bool {
        self.flags.fix_valid() || self.lat != 0 || self.lon != 0
    }
    pub fn speed_mps(&self) -> f64 {
        f64::from(self.speed) / 10.0
    }
    pub fn course_deg(&self) -> f64 {
        f64::from(self.course) * 360.0 / 256.0
    }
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
    pub fn speed_from_mps(mps: f64) -> u8 {
        (libm::round(mps * 10.0)).clamp(0.0, 255.0) as u8
    }

    /// mm/s → 0.1 m/s units, rounded, saturating.
    pub fn speed_from_mmps(mmps: u32) -> u8 {
        u8::try_from(mmps.saturating_add(50) / 100).unwrap_or(u8::MAX)
    }

    /// Degrees → degrees × 256 / 360, wrapping 360 to 0.
    pub fn course_from_deg(deg: f64) -> u8 {
        let d = crate::geo::normalize_deg(deg);
        (libm::round(d * 256.0 / 360.0) as u32 % 256) as u8
    }

    /// Saturating conversion to u8.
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
    pub fn level(&self) -> Option<SeenLevel> {
        SeenLevel::from_u8(self.level)
    }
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

    fn from_bytes(b: &[u8; SEEN_BODY_LEN]) -> Self {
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
    pub fn beacon(src_id: u32, seq: u32, pos: Position) -> Self {
        Self::position(MsgType::Beacon, src_id, seq, pos)
    }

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

    pub fn position_body(&self) -> Option<&Position> {
        match &self.body {
            Body::Position(p) => Some(p),
            Body::Seen(_) => None,
        }
    }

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
    pub fn as_slice(&self) -> &[u8] {
        self.buf.get(..usize::from(self.len)).unwrap_or(&[])
    }

    pub fn len(&self) -> usize {
        usize::from(self.len)
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn from_slice(bytes: &[u8]) -> Option<Self> {
        let mut fb = FrameBuf::default();
        let dst = fb.buf.get_mut(..bytes.len())?;
        dst.copy_from_slice(bytes);
        fb.len = u8::try_from(bytes.len()).ok()?;
        Some(fb)
    }
}

/// Encodes `frame` into `out`, returning the frame length.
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
    let total = HEADER_LEN + body_len + MIC_LEN;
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
pub fn encode(keys: &Keys, frame: &Frame) -> Result<FrameBuf, FrameError> {
    let mut fb = FrameBuf::default();
    let n = encode_into(keys, frame, &mut fb.buf)?;
    fb.len = u8::try_from(n).map_err(|_| FrameError::BufferTooSmall)?;
    Ok(fb)
}

/// Parses the cleartext header without authenticating it. Use only for
/// statistics (for example recording the RSSI of duplicates); never trust it.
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
pub fn decode(keys: &Keys, bytes: &[u8]) -> Result<Frame, FrameError> {
    if bytes.len() < HEADER_LEN + MIC_LEN {
        return Err(FrameError::TooShort);
    }
    let header = peek_header(bytes)?;
    let body_len = header.msg_type.body_len().ok_or(FrameError::UnknownType)?;
    if bytes.len() != HEADER_LEN + body_len + MIC_LEN {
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
            Body::Seen(Seen::from_bytes(&sb))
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
        let f = Frame::beacon(0x000123, 77, pos());
        let fb = encode(&keys(), &f).unwrap();
        assert_eq!(fb.len(), 25);
        assert_eq!(fb.as_slice()[0], 0x01);
        assert_eq!(decode(&keys(), fb.as_slice()).unwrap(), f);
    }

    #[test]
    fn seen_round_trip_and_length() {
        let f = Frame::seen(
            0xF00001,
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
            encode(&keys(), &Frame::beacon(0xFFFFFF, 1, pos())),
            Err(FrameError::ReservedId)
        );
        assert_eq!(
            encode(&keys(), &Frame::beacon(1, 1 << 24, pos())),
            Err(FrameError::OutOfRange)
        );
    }

    #[test]
    fn id_kinds() {
        assert_eq!(IdKind::of(0x000001), IdKind::Tag);
        assert_eq!(IdKind::of(0x0FFFFF), IdKind::Tag);
        assert_eq!(IdKind::of(0x100000), IdKind::Unassigned);
        assert_eq!(IdKind::of(0xF00001), IdKind::Station);
        assert_eq!(IdKind::of(0xF10001), IdKind::Mobile);
        assert_eq!(IdKind::of(0xFFFFFF), IdKind::Reserved);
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

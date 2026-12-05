//! Minimal u-blox UBX support (spec 9): a streaming frame parser, NAV-PVT
//! decoding and the M10 configuration interface (CFG-VALSET) for the rev B
//! board's MAX-M10S (spec 21.5). The legacy M8 configuration messages went
//! with the RAK12500 (ADR 0038).
//!
//! NAV-PVT follows the u-blox 8 / M8 Receiver Description (UBX-13003221)
//! section 32.17.14; the configuration interface follows the u-blox M10 SPG
//! 5.10 Interface Description (UBX-21035062 R03), sections 3.10.5
//! (CFG-VALSET), 4.2 (configuration items) and 6 (configuration reference).

use crate::tag::Fix;

pub const SYNC1: u8 = 0xB5;
pub const SYNC2: u8 = 0x62;
pub const CLASS_NAV: u8 = 0x01;
pub const CLASS_ACK: u8 = 0x05;
pub const CLASS_CFG: u8 = 0x06;
pub const ID_NAV_PVT: u8 = 0x07;
pub const ID_ACK_ACK: u8 = 0x01;
pub const ID_ACK_NAK: u8 = 0x00;
pub const NAV_PVT_LEN: usize = 92;

/// Largest payload the parser keeps. A longer length fails the frame at once,
/// and its bytes are rescanned (ADR 0101).
pub const MAX_PAYLOAD: usize = 100;

/// Longest frame the parser keeps: sync, class, ID, length, payload, checksum.
const MAX_FRAME: usize = MAX_PAYLOAD + 8;

/// Offset of the payload in a frame.
const HEADER: usize = 6;

/// A complete, checksum-verified UBX message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UbxMessage {
    pub class: u8,
    pub id: u8,
    len: usize,
    payload: [u8; MAX_PAYLOAD],
}

impl UbxMessage {
    #[must_use]
    pub fn payload(&self) -> &[u8] {
        self.payload.get(..self.len).unwrap_or(&[])
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum St {
    Sync1,
    Sync2,
    Class,
    Id,
    Len1,
    Len2,
    Payload,
    CkA,
    CkB,
}

/// What one byte did to the frame being read.
enum Step {
    More,
    Done(UbxMessage),
    Failed,
}

/// Byte-at-a-time UBX parser. NMEA and other bytes between frames are ignored.
///
/// It keeps the frame it is reading, from its `0xB5`. A frame that fails (bad
/// checksum, or a length above [`MAX_PAYLOAD`]) is rescanned from the byte
/// after its `0xB5`, so a false header read after lost bytes swallows no real
/// frame behind it (ADR 0101).
#[derive(Clone, Debug)]
pub struct UbxParser {
    st: St,
    class: u8,
    id: u8,
    len: usize,
    ck_a: u8,
    ck_b: u8,
    rx_ck_a: u8,
    /// `buf[..cur]` is the frame being read, from its `0xB5`; `buf[cur..end]`
    /// are bytes still to scan after a rescan or a message. One frame plus the
    /// byte just pushed always fits: bytes wait only behind a finished frame.
    buf: [u8; MAX_FRAME + 1],
    cur: usize,
    end: usize,
    /// Frames dropped for bad checksum or oversize payload.
    pub errors: u32,
}

impl Default for UbxParser {
    fn default() -> Self {
        Self {
            st: St::Sync1,
            class: 0,
            id: 0,
            len: 0,
            ck_a: 0,
            ck_b: 0,
            rx_ck_a: 0,
            buf: [0; MAX_FRAME + 1],
            cur: 0,
            end: 0,
            errors: 0,
        }
    }
}

impl UbxParser {
    fn ck(&mut self, b: u8) {
        self.ck_a = self.ck_a.wrapping_add(b);
        self.ck_b = self.ck_b.wrapping_add(self.ck_a);
    }

    /// Drops `buf[..n]`; scanning goes on from what was `buf[n]`.
    fn drop_front(&mut self, n: usize) {
        let n = n.min(self.end);
        self.buf.copy_within(n..self.end, 0);
        self.end = self.end.saturating_sub(n);
        self.cur = 0;
    }

    /// Feeds one byte; returns a message when one completes.
    ///
    /// A message found by a rescan with bytes still behind it returns at once;
    /// those bytes are scanned on the next call.
    pub fn push(&mut self, b: u8) -> Option<UbxMessage> {
        if self.end >= self.buf.len() {
            // Unreachable while the invariant on `buf` holds. Drop what is
            // kept, as lost bytes would, and go on with this byte.
            self.errors = self.errors.saturating_add(1);
            self.st = St::Sync1;
            self.drop_front(self.end);
        }
        if let Some(slot) = self.buf.get_mut(self.end) {
            *slot = b;
            self.end = self.end.saturating_add(1);
        }
        // Bounded: each pass either advances `cur` towards `end` or drops at
        // least one byte from the front (a failed frame drops its `0xB5`), so
        // `(end, end - cur)` falls strictly: at most 109 × 110 / 2 passes.
        while self.cur < self.end {
            let Some(&byte) = self.buf.get(self.cur) else {
                break;
            };
            self.cur = self.cur.saturating_add(1);
            match self.step(byte) {
                Step::More => {}
                Step::Done(msg) => {
                    self.drop_front(self.cur);
                    return Some(msg);
                }
                Step::Failed => {
                    self.errors = self.errors.saturating_add(1);
                    self.st = St::Sync1;
                    self.drop_front(1);
                }
            }
            if self.st == St::Sync1 {
                // Between frames: nothing scanned so far needs keeping.
                self.drop_front(self.cur);
            }
        }
        None
    }

    /// One byte of the frame at `buf[..cur]`; `b` is `buf[cur - 1]`.
    fn step(&mut self, b: u8) -> Step {
        match self.st {
            St::Sync1 | St::Sync2 if b == SYNC1 => {
                // The frame starts at this byte.
                self.drop_front(self.cur.saturating_sub(1));
                self.cur = 1;
                self.st = St::Sync2;
            }
            St::Sync1 => {}
            St::Sync2 => {
                self.st = if b == SYNC2 { St::Class } else { St::Sync1 };
                self.ck_a = 0;
                self.ck_b = 0;
            }
            St::Class => {
                self.class = b;
                self.ck(b);
                self.st = St::Id;
            }
            St::Id => {
                self.id = b;
                self.ck(b);
                self.st = St::Len1;
            }
            St::Len1 => {
                self.len = usize::from(b);
                self.ck(b);
                self.st = St::Len2;
            }
            St::Len2 => {
                self.len |= usize::from(b) << 8;
                self.ck(b);
                if self.len > MAX_PAYLOAD {
                    return Step::Failed;
                }
                self.st = if self.len == 0 { St::CkA } else { St::Payload };
            }
            St::Payload => {
                self.ck(b);
                if self.cur >= HEADER.saturating_add(self.len) {
                    self.st = St::CkA;
                }
            }
            St::CkA => {
                self.rx_ck_a = b;
                self.st = St::CkB;
            }
            St::CkB => {
                if self.rx_ck_a != self.ck_a || b != self.ck_b {
                    return Step::Failed;
                }
                self.st = St::Sync1;
                let mut payload = [0; MAX_PAYLOAD];
                let src = self.buf.get(HEADER..HEADER.saturating_add(self.len));
                if let (Some(dst), Some(src)) = (payload.get_mut(..self.len), src) {
                    dst.copy_from_slice(src);
                }
                return Step::Done(UbxMessage {
                    class: self.class,
                    id: self.id,
                    len: self.len,
                    payload,
                });
            }
        }
        Step::More
    }
}

/// Errors from message decoding and encoding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UbxError {
    WrongMessage,
    BadLength,
    BufferTooSmall,
    /// A configuration value's width does not match the size in its key ID.
    KeySize,
    /// More configuration items than one CFG-VALSET may carry (64).
    TooManyItems,
}

/// Decoded NAV-PVT fields the tag uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NavPvt {
    pub itow_ms: u32,
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub min: u8,
    pub sec: u8,
    pub valid: u8,
    /// 0 no fix, 1 DR, 2 2D, 3 3D, 4 GNSS+DR, 5 time only.
    pub fix_type: u8,
    pub flags: u8,
    pub num_sv: u8,
    pub lon_e7: i32,
    pub lat_e7: i32,
    pub h_msl_mm: i32,
    pub h_acc_mm: u32,
    pub v_acc_mm: u32,
    pub vel_n_mmps: i32,
    pub vel_e_mmps: i32,
    pub g_speed_mmps: i32,
    pub head_mot_e5: i32,
    pub s_acc_mmps: u32,
    pub p_dop_e2: u16,
}

fn u16_at(p: &[u8], o: usize) -> u16 {
    p.get(o..o.saturating_add(2))
        .and_then(|s| s.try_into().ok())
        .map_or(0, u16::from_le_bytes)
}

fn u32_at(p: &[u8], o: usize) -> u32 {
    p.get(o..o.saturating_add(4))
        .and_then(|s| s.try_into().ok())
        .map_or(0, u32::from_le_bytes)
}

fn i32_at(p: &[u8], o: usize) -> i32 {
    u32_at(p, o).cast_signed()
}

fn u8_at(p: &[u8], o: usize) -> u8 {
    p.get(o).copied().unwrap_or(0)
}

impl NavPvt {
    /// Decodes a NAV-PVT message.
    ///
    /// # Errors
    ///
    /// [`UbxError::WrongMessage`] for anything but NAV-PVT, and the errors of
    /// [`NavPvt::parse_payload`].
    pub fn parse(msg: &UbxMessage) -> Result<Self, UbxError> {
        if msg.class != CLASS_NAV || msg.id != ID_NAV_PVT {
            return Err(UbxError::WrongMessage);
        }
        Self::parse_payload(msg.payload())
    }

    /// Decodes a NAV-PVT payload.
    ///
    /// # Errors
    ///
    /// [`UbxError::BadLength`] unless the payload is exactly a NAV-PVT payload long.
    pub fn parse_payload(p: &[u8]) -> Result<Self, UbxError> {
        if p.len() != NAV_PVT_LEN {
            return Err(UbxError::BadLength);
        }
        Ok(Self {
            itow_ms: u32_at(p, 0),
            year: u16_at(p, 4),
            month: u8_at(p, 6),
            day: u8_at(p, 7),
            hour: u8_at(p, 8),
            min: u8_at(p, 9),
            sec: u8_at(p, 10),
            valid: u8_at(p, 11),
            fix_type: u8_at(p, 20),
            flags: u8_at(p, 21),
            num_sv: u8_at(p, 23),
            lon_e7: i32_at(p, 24),
            lat_e7: i32_at(p, 28),
            h_msl_mm: i32_at(p, 36),
            h_acc_mm: u32_at(p, 40),
            v_acc_mm: u32_at(p, 44),
            vel_n_mmps: i32_at(p, 48),
            vel_e_mmps: i32_at(p, 52),
            g_speed_mmps: i32_at(p, 60),
            head_mot_e5: i32_at(p, 64),
            s_acc_mmps: u32_at(p, 68),
            p_dop_e2: u16_at(p, 76),
        })
    }

    /// `gnssFixOK` and a 2D/3D (or GNSS+DR) fix.
    #[must_use]
    pub fn has_fix(&self) -> bool {
        self.flags & 0x01 != 0 && matches!(self.fix_type, 2..=4)
    }

    /// The tag's view of this solution, or `None` without a valid fix.
    #[must_use]
    pub fn to_fix(&self) -> Option<Fix> {
        self.has_fix().then(|| Fix {
            lat_e7: self.lat_e7,
            lon_e7: self.lon_e7,
            h_acc_mm: self.h_acc_mm,
            speed_mmps: u32::try_from(self.g_speed_mmps).unwrap_or(0),
            speed_acc_mmps: self.s_acc_mmps,
            course_e5: self.head_mot_e5,
        })
    }
}

/// Writes a UBX frame (sync, header, payload, checksum) into `out`.
///
/// # Errors
///
/// [`UbxError::BadLength`] for a payload longer than 65535 bytes and
/// [`UbxError::BufferTooSmall`] when `out` cannot hold the frame.
pub fn write_frame(class: u8, id: u8, payload: &[u8], out: &mut [u8]) -> Result<usize, UbxError> {
    let total = payload.len().saturating_add(8);
    let len = u16::try_from(payload.len()).map_err(|_| UbxError::BadLength)?;
    let out = out.get_mut(..total).ok_or(UbxError::BufferTooSmall)?;
    let (head, rest) = out.split_at_mut(6);
    let (body, ck) = rest.split_at_mut(payload.len());
    let l = len.to_le_bytes();
    head.copy_from_slice(&[SYNC1, SYNC2, class, id, l[0], l[1]]);
    body.copy_from_slice(payload);
    let (mut a, mut b) = (0u8, 0u8);
    for &x in [class, id, l[0], l[1]].iter().chain(payload.iter()) {
        a = a.wrapping_add(x);
        b = b.wrapping_add(a);
    }
    ck.copy_from_slice(&[a, b]);
    Ok(total)
}

/// Returns `Some(true)` for ACK-ACK and `Some(false)` for ACK-NAK of
/// `class`/`id`, `None` for anything else.
#[must_use]
pub fn ack_for(msg: &UbxMessage, class: u8, id: u8) -> Option<bool> {
    if msg.class != CLASS_ACK || msg.payload() != [class, id] {
        return None;
    }
    match msg.id {
        ID_ACK_ACK => Some(true),
        ID_ACK_NAK => Some(false),
        _ => None,
    }
}

// --- M10 configuration interface (UBX-21035062) -----------------------------

pub const ID_CFG_VALSET: u8 = 0x8A;
pub const CLASS_MON: u8 = 0x0A;
pub const ID_MON_VER: u8 = 0x04;

/// CFG-VALSET `layers` bits (3.10.5): RAM applies at once; BBR survives while
/// `V_BCKP` is powered. The tag configures RAM and BBR on every start.
pub const LAYER_RAM: u8 = 0x01;
pub const LAYER_BBR: u8 = 0x02;

/// One CFG-VALSET may carry at most 64 key-value pairs (3.10.5).
pub const VALSET_MAX_ITEMS: usize = 64;

/// A configuration value, typed by its storage size (4.2): L is one bit in
/// one byte, U1/E1 one byte, U2 two bytes, U4 four bytes, all little-endian.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CfgValue {
    L(bool),
    U1(u8),
    U2(u16),
    U4(u32),
}

impl CfgValue {
    /// The storage-size code that bits 30..28 of the key ID must carry (4.2).
    fn size_code(self) -> u32 {
        match self {
            CfgValue::L(_) => 0x01,
            CfgValue::U1(_) => 0x02,
            CfgValue::U2(_) => 0x03,
            CfgValue::U4(_) => 0x04,
        }
    }

    fn write(self, out: &mut [u8]) -> Option<usize> {
        let bytes: &[u8] = match self {
            CfgValue::L(b) => &[u8::from(b)],
            CfgValue::U1(v) => &[v],
            CfgValue::U2(v) => &v.to_le_bytes(),
            CfgValue::U4(v) => &v.to_le_bytes(),
        };
        out.get_mut(..bytes.len())?.copy_from_slice(bytes);
        Some(bytes.len())
    }
}

/// A configuration key ID and the value to set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CfgItem {
    pub key: u32,
    pub value: CfgValue,
}

/// Configuration key IDs used by the tag, from UBX-21035062 R03 section 6.
pub mod m10 {
    /// CFG-UART1INPROT-UBX (L): UBX accepted on UART1.
    pub const UART1INPROT_UBX: u32 = 0x1073_0001;
    /// CFG-UART1INPROT-NMEA (L).
    pub const UART1INPROT_NMEA: u32 = 0x1073_0002;
    /// CFG-UART1OUTPROT-UBX (L): UBX output on UART1.
    pub const UART1OUTPROT_UBX: u32 = 0x1074_0001;
    /// CFG-UART1OUTPROT-NMEA (L).
    pub const UART1OUTPROT_NMEA: u32 = 0x1074_0002;
    /// CFG-MSGOUT-UBX_NAV_PVT_UART1 (U1): NAV-PVT every n navigation solutions.
    pub const MSGOUT_UBX_NAV_PVT_UART1: u32 = 0x2091_0007;
    /// CFG-RATE-MEAS (U2, ms): time between measurements.
    pub const RATE_MEAS: u32 = 0x3021_0001;
    /// CFG-SIGNAL-* enables (L).
    pub const SIGNAL_GPS_ENA: u32 = 0x1031_001F;
    pub const SIGNAL_GPS_L1CA_ENA: u32 = 0x1031_0001;
    pub const SIGNAL_SBAS_ENA: u32 = 0x1031_0020;
    pub const SIGNAL_SBAS_L1CA_ENA: u32 = 0x1031_0005;
    pub const SIGNAL_GAL_ENA: u32 = 0x1031_0021;
    pub const SIGNAL_GAL_E1_ENA: u32 = 0x1031_0007;
    pub const SIGNAL_BDS_ENA: u32 = 0x1031_0022;
    pub const SIGNAL_QZSS_ENA: u32 = 0x1031_0024;
    pub const SIGNAL_QZSS_L1CA_ENA: u32 = 0x1031_0012;
    pub const SIGNAL_GLO_ENA: u32 = 0x1031_0025;
    /// The MAX-M10S module's UART1 power-up baud rate: 9600 (data sheet UBX-20035208 R08, Table 20, p. 16).
    /// Not the M10 firmware's own CFG-UART1-BAUDRATE default of 38400: "The UART baudrate in MAX-M10S is
    /// configured to 9600 baud which is different to the firmware default" (integration manual, p. 12).
    pub const UART1_DEFAULT_BAUD: u32 = 9_600;
}

/// Writes a CFG-VALSET (version 0) for `items` into `out`. Every value's
/// width is checked against the size bits of its key, so a wrong key or type
/// fails here instead of being NAKed or, worse, accepted with a different
/// meaning by the receiver.
///
/// # Errors
///
/// [`UbxError::TooManyItems`] for more than [`VALSET_MAX_ITEMS`] items, [`UbxError::KeySize`]
/// when a value's width does not match its key, and the errors of [`write_frame`].
pub fn cfg_valset(layers: u8, items: &[CfgItem], out: &mut [u8]) -> Result<usize, UbxError> {
    if items.len() > VALSET_MAX_ITEMS {
        return Err(UbxError::TooManyItems);
    }
    let mut payload = [0u8; 4 + VALSET_MAX_ITEMS * 8];
    let head = payload.get_mut(..4).ok_or(UbxError::BufferTooSmall)?;
    head.copy_from_slice(&[0x00, layers, 0, 0]);
    let mut n: usize = 4;
    for item in items {
        if (item.key >> 28) & 0x07 != item.value.size_code() {
            return Err(UbxError::KeySize);
        }
        let key = payload
            .get_mut(n..n.saturating_add(4))
            .ok_or(UbxError::BufferTooSmall)?;
        key.copy_from_slice(&item.key.to_le_bytes());
        n = n.saturating_add(4);
        let rest = payload.get_mut(n..).ok_or(UbxError::BufferTooSmall)?;
        n = n.saturating_add(item.value.write(rest).ok_or(UbxError::BufferTooSmall)?);
    }
    let body = payload.get(..n).ok_or(UbxError::BufferTooSmall)?;
    write_frame(CLASS_CFG, ID_CFG_VALSET, body, out)
}

/// MON-VER poll (empty payload); the reply carries the firmware version strings.
///
/// # Errors
///
/// [`UbxError::BufferTooSmall`] when `out` cannot hold the frame.
pub fn mon_ver_poll(out: &mut [u8]) -> Result<usize, UbxError> {
    write_frame(CLASS_MON, ID_MON_VER, &[], out)
}

/// MAX-M10S port and rate: UBX only on UART1 (NMEA off), NAV-PVT every
/// solution, 1 Hz. The same result as the M8 CFG-PRT/MSG/RATE sequence.
#[must_use]
pub fn m10_port_items() -> [CfgItem; 6] {
    [
        CfgItem {
            key: m10::UART1INPROT_UBX,
            value: CfgValue::L(true),
        },
        CfgItem {
            key: m10::UART1INPROT_NMEA,
            value: CfgValue::L(false),
        },
        CfgItem {
            key: m10::UART1OUTPROT_UBX,
            value: CfgValue::L(true),
        },
        CfgItem {
            key: m10::UART1OUTPROT_NMEA,
            value: CfgValue::L(false),
        },
        CfgItem {
            key: m10::MSGOUT_UBX_NAV_PVT_UART1,
            value: CfgValue::U1(1),
        },
        CfgItem {
            key: m10::RATE_MEAS,
            value: CfgValue::U2(1000),
        },
    ]
}

/// MAX-M10S signals for the rev B patch antenna, which covers 1575.42 MHz
/// only (spec 21.5): GPS L1C/A, Galileo E1, QZSS L1C/A and SBAS on; BeiDou
/// and GLONASS off. GPS+Galileo is a supported combination, and GPS always
/// runs with SBAS and QZSS (MAX-M10S data sheet R08, 1.3 note 5).
#[must_use]
pub fn m10_signal_items() -> [CfgItem; 10] {
    [
        CfgItem {
            key: m10::SIGNAL_GPS_ENA,
            value: CfgValue::L(true),
        },
        CfgItem {
            key: m10::SIGNAL_GPS_L1CA_ENA,
            value: CfgValue::L(true),
        },
        CfgItem {
            key: m10::SIGNAL_SBAS_ENA,
            value: CfgValue::L(true),
        },
        CfgItem {
            key: m10::SIGNAL_SBAS_L1CA_ENA,
            value: CfgValue::L(true),
        },
        CfgItem {
            key: m10::SIGNAL_QZSS_ENA,
            value: CfgValue::L(true),
        },
        CfgItem {
            key: m10::SIGNAL_QZSS_L1CA_ENA,
            value: CfgValue::L(true),
        },
        CfgItem {
            key: m10::SIGNAL_GAL_ENA,
            value: CfgValue::L(true),
        },
        CfgItem {
            key: m10::SIGNAL_GAL_E1_ENA,
            value: CfgValue::L(true),
        },
        CfgItem {
            key: m10::SIGNAL_BDS_ENA,
            value: CfgValue::L(false),
        },
        CfgItem {
            key: m10::SIGNAL_GLO_ENA,
            value: CfgValue::L(false),
        },
    ]
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use std::vec;
    use std::vec::Vec;

    fn feed(p: &mut UbxParser, bytes: &[u8]) -> Option<UbxMessage> {
        bytes.iter().filter_map(|b| p.push(*b)).last()
    }

    #[test]
    fn parser_round_trips_and_skips_noise() {
        let mut payload = [0u8; NAV_PVT_LEN];
        payload[20] = 3; // 3D fix
        payload[21] = 1; // gnssFixOK
        payload[24..28].copy_from_slice(&93_500_000i32.to_le_bytes());
        payload[28..32].copy_from_slice(&461_500_000i32.to_le_bytes());
        payload[40..44].copy_from_slice(&2500u32.to_le_bytes());
        payload[60..64].copy_from_slice(&8200i32.to_le_bytes());
        payload[64..68].copy_from_slice(&(12_345_000i32).to_le_bytes());
        payload[68..72].copy_from_slice(&300u32.to_le_bytes());
        let mut frame = [0u8; 128];
        let n = write_frame(CLASS_NAV, ID_NAV_PVT, &payload, &mut frame).unwrap();
        let mut p = UbxParser::default();
        let mut stream = [0u8; 160];
        let noise = b"$GPGGA,junk*00\r\n\xB5";
        stream[..noise.len()].copy_from_slice(noise);
        stream[noise.len()..noise.len() + n].copy_from_slice(&frame[..n]);
        let msg = feed(&mut p, &stream[..noise.len() + n]).unwrap();
        let pvt = NavPvt::parse(&msg).unwrap();
        let fix = pvt.to_fix().unwrap();
        assert_eq!(fix.lat_e7, 461_500_000);
        assert_eq!(fix.lon_e7, 93_500_000);
        assert_eq!(fix.speed_mmps, 8200);
        assert_eq!(fix.speed_acc_mmps, 300);
        assert_eq!(fix.h_acc_mm, 2500);
        assert_eq!(fix.course_e5, 12_345_000);
        // Corrupt checksum is rejected and counted.
        frame[n - 1] ^= 0xFF;
        assert!(feed(&mut p, &frame[..n]).is_none());
        assert_eq!(p.errors, 1);
    }

    #[test]
    fn no_fix_without_gnss_fix_ok() {
        let mut payload = [0u8; NAV_PVT_LEN];
        payload[20] = 3;
        assert!(NavPvt::parse_payload(&payload).unwrap().to_fix().is_none());
    }

    #[test]
    fn nav_pvt_field_offsets() {
        // UBX-13003221 32.17.14: every field the tag reads, at its offset.
        let mut p = [0u8; NAV_PVT_LEN];
        p[0..4].copy_from_slice(&123_456_789u32.to_le_bytes());
        p[4..6].copy_from_slice(&2026u16.to_le_bytes());
        p[6..12].copy_from_slice(&[10, 6, 13, 45, 59, 0x37]);
        p[20] = 3;
        p[21] = 0x81;
        p[23] = 17;
        p[24..28].copy_from_slice(&(-93_500_000i32).to_le_bytes());
        p[28..32].copy_from_slice(&(-461_500_000i32).to_le_bytes());
        p[36..40].copy_from_slice(&(-12_345i32).to_le_bytes());
        p[40..44].copy_from_slice(&2_500u32.to_le_bytes());
        p[44..48].copy_from_slice(&4_100u32.to_le_bytes());
        p[48..52].copy_from_slice(&(-1_234i32).to_le_bytes());
        p[52..56].copy_from_slice(&5_678i32.to_le_bytes());
        p[60..64].copy_from_slice(&8_200i32.to_le_bytes());
        p[64..68].copy_from_slice(&(-9_000_000i32).to_le_bytes());
        p[68..72].copy_from_slice(&300u32.to_le_bytes());
        p[76..78].copy_from_slice(&157u16.to_le_bytes());
        assert_eq!(
            NavPvt::parse_payload(&p),
            Ok(NavPvt {
                itow_ms: 123_456_789,
                year: 2026,
                month: 10,
                day: 6,
                hour: 13,
                min: 45,
                sec: 59,
                valid: 0x37,
                fix_type: 3,
                flags: 0x81,
                num_sv: 17,
                lon_e7: -93_500_000,
                lat_e7: -461_500_000,
                h_msl_mm: -12_345,
                h_acc_mm: 2_500,
                v_acc_mm: 4_100,
                vel_n_mmps: -1_234,
                vel_e_mmps: 5_678,
                g_speed_mmps: 8_200,
                head_mot_e5: -9_000_000,
                s_acc_mmps: 300,
                p_dop_e2: 157,
            })
        );
        assert_eq!(
            NavPvt::parse_payload(&p[..NAV_PVT_LEN - 1]),
            Err(UbxError::BadLength)
        );
        let mut long = [0u8; NAV_PVT_LEN + 1];
        long[..NAV_PVT_LEN].copy_from_slice(&p);
        assert_eq!(NavPvt::parse_payload(&long), Err(UbxError::BadLength));
    }

    #[test]
    fn fix_needs_gnss_fix_ok_and_a_2d_3d_or_gnss_dr_solution() {
        for (fix_type, ok) in [
            (0, false),
            (1, false),
            (2, true),
            (3, true),
            (4, true),
            (5, false),
        ] {
            let pvt = NavPvt {
                fix_type,
                flags: 0x01,
                ..NavPvt::default()
            };
            assert_eq!(pvt.has_fix(), ok, "fix type {fix_type}");
            assert_eq!(pvt.to_fix().is_some(), ok);
            let no_ok = NavPvt { flags: 0xFE, ..pvt };
            assert!(!no_ok.has_fix());
        }
        // A negative ground speed never becomes a huge u32.
        let pvt = NavPvt {
            fix_type: 3,
            flags: 1,
            g_speed_mmps: -5,
            ..NavPvt::default()
        };
        assert_eq!(pvt.to_fix().unwrap().speed_mmps, 0);
    }

    #[test]
    fn parse_rejects_other_messages() {
        let mut out = [0u8; 128];
        let payload = [0u8; NAV_PVT_LEN];
        let mut p = UbxParser::default();
        for (class, id) in [(CLASS_NAV, 0x03), (CLASS_CFG, ID_NAV_PVT)] {
            let n = write_frame(class, id, &payload, &mut out).unwrap();
            let msg = feed(&mut p, &out[..n]).unwrap();
            assert_eq!(NavPvt::parse(&msg), Err(UbxError::WrongMessage));
        }
    }

    #[test]
    fn parser_handles_repeated_sync_and_empty_payloads() {
        let mut out = [0u8; 16];
        let n = write_frame(CLASS_CFG, ID_CFG_VALSET, &[], &mut out).unwrap();
        assert_eq!(n, 8);
        let mut p = UbxParser::default();
        // A stray 0xB5 right before the real sync pair.
        let mut stream = [0u8; 9];
        stream[0] = SYNC1;
        stream[1..].copy_from_slice(&out[..n]);
        let msg = feed(&mut p, &stream).unwrap();
        assert_eq!((msg.class, msg.id), (CLASS_CFG, ID_CFG_VALSET));
        assert_eq!(msg.payload(), &[] as &[u8]);
        assert_eq!(p.errors, 0);
        // Messages back to back, checksums reset between them.
        let mut two = [0u8; 16];
        two[..n].copy_from_slice(&out[..n]);
        two[n..2 * n].copy_from_slice(&out[..n]);
        let count = two[..2 * n].iter().filter_map(|b| p.push(*b)).count();
        assert_eq!(count, 2);
        assert_eq!(p.errors, 0);
    }

    #[test]
    fn oversized_payloads_are_skipped_and_counted() {
        let big = [0x11u8; MAX_PAYLOAD + 1];
        let mut out = [0u8; MAX_PAYLOAD + 16];
        let n = write_frame(CLASS_NAV, 0x35, &big, &mut out).unwrap();
        let mut p = UbxParser::default();
        assert!(feed(&mut p, &out[..n]).is_none());
        assert_eq!(p.errors, 1);
        // The parser recovers for the next message.
        let ok = [0x22u8; MAX_PAYLOAD];
        let n = write_frame(CLASS_NAV, 0x35, &ok, &mut out).unwrap();
        let msg = feed(&mut p, &out[..n]).unwrap();
        assert_eq!(msg.payload(), &ok[..]);
        // Bad CK_A alone is rejected too.
        out[n - 2] ^= 0x01;
        assert!(feed(&mut p, &out[..n]).is_none());
        assert_eq!(p.errors, 2);
    }

    #[test]
    fn a_long_message_is_scanned_not_skipped() {
        // A 300-byte message (for example NAV-SAT) is longer than the parser
        // keeps: its header fails at once and its bytes are scanned (ADR 0101).
        // A frame inside it decodes only because its own checksum holds.
        let mut ack = [0u8; 10];
        let n_ack =
            write_frame(CLASS_ACK, ID_ACK_ACK, &[CLASS_CFG, ID_CFG_VALSET], &mut ack).unwrap();
        let mut big = [0x11u8; 300];
        big[100..100 + n_ack].copy_from_slice(&ack[..n_ack]);
        let mut out = [0u8; 320];
        let n = write_frame(CLASS_NAV, 0x35, &big, &mut out).unwrap();
        assert_eq!(&out[4..6], &[0x2C, 0x01]);
        let mut p = UbxParser::default();
        let msgs: Vec<_> = out[..n].iter().filter_map(|b| p.push(*b)).collect();
        assert_eq!(msgs.len(), 1);
        assert_eq!(ack_for(&msgs[0], CLASS_CFG, ID_CFG_VALSET), Some(true));
        assert_eq!(p.errors, 1, "too long to keep");
        // In sync for what follows.
        let msg = feed(&mut p, &ack[..n_ack]).unwrap();
        assert_eq!(ack_for(&msg, CLASS_CFG, ID_CFG_VALSET), Some(true));
        assert_eq!(p.errors, 1);
    }

    /// Ten NAV-PVT frames with distinct latitudes, back to back.
    fn ten_fixes() -> (Vec<u8>, Vec<i32>) {
        let mut stream = Vec::new();
        let mut lats = Vec::new();
        let mut out = [0u8; MAX_FRAME];
        for lat in 461_500_000..461_500_010_i32 {
            let mut payload = [0u8; NAV_PVT_LEN];
            payload[20] = 3;
            payload[21] = 1;
            payload[28..32].copy_from_slice(&lat.to_le_bytes());
            let n = write_frame(CLASS_NAV, ID_NAV_PVT, &payload, &mut out).unwrap();
            stream.extend_from_slice(&out[..n]);
            lats.push(lat);
        }
        (stream, lats)
    }

    #[test]
    fn a_false_header_loses_no_frame_behind_it() {
        // ADR 0101: lost bytes leave `B5 62 01 07 len` in front of real frames.
        // Whatever the length, every NAV-PVT after it decodes.
        let (real, lats) = ten_fixes();
        for len in (0..=600u16).chain([0x7FFF, 0xFFFF]) {
            let mut stream = vec![SYNC1, SYNC2, CLASS_NAV, ID_NAV_PVT];
            stream.extend_from_slice(&len.to_le_bytes());
            stream.extend_from_slice(&real);
            let mut p = UbxParser::default();
            let got: Vec<i32> = stream
                .iter()
                .filter_map(|b| p.push(*b))
                .filter_map(|m| NavPvt::parse(&m).ok())
                .map(|pvt| pvt.lat_e7)
                .collect();
            assert_eq!(got, lats, "false length {len}");
            assert_eq!(p.errors, 1, "false length {len}");
        }
    }

    #[test]
    fn a_frame_inside_an_unfinished_false_frame_waits_for_the_next_bytes() {
        // ADR 0101: a false length of 99 needs 107 bytes; one real NAV-PVT is
        // 100. Nothing comes out until the false frame fails on later bytes
        // (the next epoch), then the real one does.
        let (real, lats) = ten_fixes();
        let mut stream = vec![SYNC1, SYNC2, CLASS_NAV, ID_NAV_PVT, 99, 0];
        stream.extend_from_slice(&real[..MAX_FRAME - 8]);
        let mut p = UbxParser::default();
        assert!(feed(&mut p, &stream).is_none());
        let later = [0u8; 7];
        let msg = feed(&mut p, &later).expect("released by the next bytes");
        assert_eq!(NavPvt::parse(&msg).unwrap().lat_e7, lats[0]);
        assert_eq!(p.errors, 1);
    }

    #[test]
    fn the_parser_keeps_one_frame() {
        // ADR 0101: one whole frame plus the byte just pushed, nothing more.
        assert_eq!(MAX_FRAME, 108);
        assert!(core::mem::size_of::<UbxParser>() <= MAX_FRAME + 48);
    }

    #[test]
    fn a_rescan_with_two_frames_returns_the_second_on_the_next_byte() {
        // A false header of length 20 swallows two empty frames (8 bytes each).
        let mut out = [0u8; 16];
        let n = write_frame(CLASS_CFG, ID_CFG_VALSET, &[], &mut out).unwrap();
        let mut stream = vec![SYNC1, SYNC2, CLASS_NAV, ID_NAV_PVT, 20, 0];
        stream.extend_from_slice(&out[..n]);
        stream.extend_from_slice(&out[..n]);
        stream.extend_from_slice(&[0x00; 12]);
        let mut p = UbxParser::default();
        let at: Vec<usize> = stream
            .iter()
            .enumerate()
            .filter_map(|(i, b)| p.push(*b).map(|_| i))
            .collect();
        // The checksum fails on the last byte of the false frame (index 27);
        // the rescan returns the first frame there and the second one byte later.
        assert_eq!(at, vec![27, 28]);
        assert_eq!(p.errors, 1);
    }

    #[test]
    fn a_false_header_with_an_impossible_length_resyncs_at_once() {
        // `B5 62` inside a payload after lost bytes, read as a header whose
        // length is 0xFFFF. The next real message must still decode, not 64 KiB later.
        let mut ack = [0u8; 10];
        let n_ack =
            write_frame(CLASS_ACK, ID_ACK_ACK, &[CLASS_CFG, ID_CFG_VALSET], &mut ack).unwrap();
        let mut p = UbxParser::default();
        assert!(feed(&mut p, &[SYNC1, SYNC2, CLASS_NAV, 0x07, 0xFF, 0xFF]).is_none());
        assert_eq!(p.errors, 1);
        let msg = feed(&mut p, &ack[..n_ack]).expect("in sync again");
        assert_eq!(ack_for(&msg, CLASS_CFG, ID_CFG_VALSET), Some(true));
        // The high length byte can itself start the real header.
        let mut p = UbxParser::default();
        assert!(feed(&mut p, &[SYNC1, SYNC2, CLASS_NAV, 0x07, 0x00, SYNC1]).is_none());
        let msg = feed(&mut p, &ack[1..n_ack]).expect("0xB5 began the next header");
        assert_eq!(ack_for(&msg, CLASS_CFG, ID_CFG_VALSET), Some(true));
    }

    #[test]
    fn write_frame_checks_lengths() {
        let mut out = [0u8; 10];
        assert_eq!(
            write_frame(CLASS_CFG, ID_CFG_VALSET, &[1, 2, 3], &mut out[..10]),
            Err(UbxError::BufferTooSmall)
        );
        assert_eq!(
            write_frame(CLASS_CFG, ID_CFG_VALSET, &[1, 2], &mut out),
            Ok(10)
        );
    }

    #[test]
    fn ack_detection() {
        let mut out = [0u8; 16];
        let n = write_frame(CLASS_ACK, ID_ACK_ACK, &[CLASS_CFG, ID_CFG_VALSET], &mut out).unwrap();
        let mut p = UbxParser::default();
        let msg = feed(&mut p, &out[..n]).unwrap();
        assert_eq!(ack_for(&msg, CLASS_CFG, ID_CFG_VALSET), Some(true));
        assert_eq!(ack_for(&msg, CLASS_CFG, ID_CFG_VALSET ^ 1), None);
        let n = write_frame(CLASS_ACK, ID_ACK_NAK, &[CLASS_CFG, ID_CFG_VALSET], &mut out).unwrap();
        let msg = feed(&mut p, &out[..n]).unwrap();
        assert_eq!(ack_for(&msg, CLASS_CFG, ID_CFG_VALSET), Some(false));
        // Same payload under another class or ID is not an acknowledgement.
        let n = write_frame(CLASS_ACK, 0x02, &[CLASS_CFG, ID_CFG_VALSET], &mut out).unwrap();
        let msg = feed(&mut p, &out[..n]).unwrap();
        assert_eq!(ack_for(&msg, CLASS_CFG, ID_CFG_VALSET), None);
        let n = write_frame(CLASS_CFG, ID_ACK_ACK, &[CLASS_CFG, ID_CFG_VALSET], &mut out).unwrap();
        let msg = feed(&mut p, &out[..n]).unwrap();
        assert_eq!(ack_for(&msg, CLASS_CFG, ID_CFG_VALSET), None);
    }

    #[test]
    fn valset_frames_parse_back_with_the_layout_of_3_10_5() {
        let mut buf = [0u8; 128];
        let n = cfg_valset(LAYER_RAM | LAYER_BBR, &m10_port_items(), &mut buf).unwrap();
        let msg = feed(&mut UbxParser::default(), &buf[..n]).unwrap();
        assert_eq!((msg.class, msg.id), (CLASS_CFG, ID_CFG_VALSET));
        let p = msg.payload();
        assert_eq!(&p[..4], &[0x00, 0x03, 0x00, 0x00]);
        // First item: CFG-UART1INPROT-UBX = true (key little-endian, one byte value).
        assert_eq!(&p[4..9], &[0x01, 0x00, 0x73, 0x10, 0x01]);
        // Four L items (5 bytes), one U1 (5 bytes), one U2 (6 bytes).
        assert_eq!(p.len(), 4 + 4 * 5 + 5 + 6);
        // CFG-RATE-MEAS = 1000 ms at the end.
        assert_eq!(&p[p.len() - 6..], &[0x01, 0x00, 0x21, 0x30, 0xE8, 0x03]);
    }

    #[test]
    fn every_tag_item_matches_its_key_size() {
        let mut buf = [0u8; 128];
        assert!(cfg_valset(LAYER_RAM, &m10_port_items(), &mut buf).is_ok());
        assert!(cfg_valset(LAYER_RAM, &m10_signal_items(), &mut buf).is_ok());
    }

    #[test]
    fn a_value_of_the_wrong_width_is_refused() {
        let mut buf = [0u8; 64];
        let wrong = [CfgItem {
            key: m10::RATE_MEAS,
            value: CfgValue::U1(1),
        }];
        assert_eq!(
            cfg_valset(LAYER_RAM, &wrong, &mut buf),
            Err(UbxError::KeySize)
        );
        let wrong = [CfgItem {
            key: m10::SIGNAL_GPS_ENA,
            value: CfgValue::U4(1),
        }];
        assert_eq!(
            cfg_valset(LAYER_RAM, &wrong, &mut buf),
            Err(UbxError::KeySize)
        );
    }

    #[test]
    fn valset_limits_and_small_buffers_are_errors_not_panics() {
        let item = CfgItem {
            key: m10::SIGNAL_GPS_ENA,
            value: CfgValue::L(true),
        };
        let mut buf = [0u8; 1024];
        assert_eq!(
            cfg_valset(LAYER_RAM, &[item; 65], &mut buf),
            Err(UbxError::TooManyItems)
        );
        assert!(cfg_valset(LAYER_RAM, &[item; 64], &mut buf).is_ok());
        let mut tiny = [0u8; 10];
        assert_eq!(
            cfg_valset(LAYER_RAM, &[item], &mut tiny),
            Err(UbxError::BufferTooSmall)
        );
    }

    #[test]
    fn signal_set_leaves_out_beidou_and_glonass() {
        let items = m10_signal_items();
        let mut off = items
            .iter()
            .filter(|i| i.value == CfgValue::L(false))
            .map(|i| i.key);
        assert_eq!(off.next(), Some(m10::SIGNAL_BDS_ENA));
        assert_eq!(off.next(), Some(m10::SIGNAL_GLO_ENA));
        assert_eq!(off.next(), None);
    }

    #[test]
    fn mon_ver_poll_is_an_empty_mon_message() {
        let mut buf = [0u8; 16];
        let n = mon_ver_poll(&mut buf).unwrap();
        assert_eq!(&buf[..n], &[0xB5, 0x62, 0x0A, 0x04, 0x00, 0x00, 0x0E, 0x34]);
    }
}

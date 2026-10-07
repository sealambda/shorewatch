//! Minimal u-blox UBX support (spec 9): a streaming frame parser, NAV-PVT
//! decoding, the legacy M8 configuration messages (CFG-PRT, CFG-MSG,
//! CFG-RATE) used to set the ZOE-M8Q to NAV-PVT at 1 Hz, and the M10
//! configuration interface (CFG-VALSET) for the rev A board's MAX-M10S (spec 21.5).
//!
//! Message layouts follow the u-blox 8 / M8 Receiver Description
//! (UBX-13003221), sections 32.10.24 (CFG-PRT), 32.10.18 (CFG-MSG),
//! 32.10.27 (CFG-RATE) and 32.17.14 (NAV-PVT), and the u-blox M10 SPG 5.10
//! Interface Description (UBX-21035062 R03), sections 3.10.5 (CFG-VALSET),
//! 4.2 (configuration items) and 6 (configuration reference).

use crate::tag::Fix;

pub const SYNC1: u8 = 0xB5;
pub const SYNC2: u8 = 0x62;
pub const CLASS_NAV: u8 = 0x01;
pub const CLASS_ACK: u8 = 0x05;
pub const CLASS_CFG: u8 = 0x06;
pub const ID_NAV_PVT: u8 = 0x07;
pub const ID_CFG_PRT: u8 = 0x00;
pub const ID_CFG_MSG: u8 = 0x01;
pub const ID_CFG_RATE: u8 = 0x08;
pub const ID_ACK_ACK: u8 = 0x01;
pub const ID_ACK_NAK: u8 = 0x00;
pub const NAV_PVT_LEN: usize = 92;

/// Largest payload the parser keeps; longer messages are skipped.
pub const MAX_PAYLOAD: usize = 100;

/// Longest UBX payload the parser follows. Longer genuine messages than
/// [`MAX_PAYLOAD`] (NAV-SAT, MON-VER) are skipped whole up to this. A length
/// above it means the parser locked onto a false header, a `B5 62` inside a
/// payload after lost bytes, and it resyncs at once. Following a random 16-bit
/// length would swallow up to 64 KiB, about 11 minutes of 1 Hz NAV-PVT, so the
/// tag would see no fix while the rider is riding (spec 7.4).
pub const MAX_SKIP_LEN: usize = 512;

/// A complete, checksum-verified UBX message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UbxMessage {
    pub class: u8,
    pub id: u8,
    len: usize,
    payload: [u8; MAX_PAYLOAD],
}

impl UbxMessage {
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

/// Byte-at-a-time UBX parser. NMEA and other bytes between frames are ignored.
#[derive(Clone, Debug)]
pub struct UbxParser {
    st: St,
    class: u8,
    id: u8,
    len: usize,
    idx: usize,
    ck_a: u8,
    ck_b: u8,
    rx_ck_a: u8,
    payload: [u8; MAX_PAYLOAD],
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
            idx: 0,
            ck_a: 0,
            ck_b: 0,
            rx_ck_a: 0,
            payload: [0; MAX_PAYLOAD],
            errors: 0,
        }
    }
}

impl UbxParser {
    fn ck(&mut self, b: u8) {
        self.ck_a = self.ck_a.wrapping_add(b);
        self.ck_b = self.ck_b.wrapping_add(self.ck_a);
    }

    /// Feeds one byte; returns a message when one completes.
    pub fn push(&mut self, b: u8) -> Option<UbxMessage> {
        match self.st {
            St::Sync1 => {
                if b == SYNC1 {
                    self.st = St::Sync2;
                }
            }
            St::Sync2 => {
                self.st = if b == SYNC2 {
                    St::Class
                } else if b == SYNC1 {
                    St::Sync2
                } else {
                    St::Sync1
                };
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
                self.idx = 0;
                self.st = if self.len > MAX_SKIP_LEN {
                    // A false header: drop it, and let this byte start a real one.
                    self.errors = self.errors.saturating_add(1);
                    if b == SYNC1 { St::Sync2 } else { St::Sync1 }
                } else if self.len == 0 {
                    St::CkA
                } else {
                    St::Payload
                };
            }
            St::Payload => {
                if let Some(slot) = self.payload.get_mut(self.idx) {
                    *slot = b;
                }
                self.ck(b);
                self.idx += 1;
                if self.idx >= self.len {
                    self.st = St::CkA;
                }
            }
            St::CkA => {
                self.rx_ck_a = b;
                self.st = St::CkB;
            }
            St::CkB => {
                self.st = St::Sync1;
                if self.rx_ck_a == self.ck_a && b == self.ck_b && self.len <= MAX_PAYLOAD {
                    return Some(UbxMessage {
                        class: self.class,
                        id: self.id,
                        len: self.len,
                        payload: self.payload,
                    });
                }
                self.errors = self.errors.saturating_add(1);
            }
        }
        None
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
    match p.get(o..o + 2) {
        Some(&[a, b]) => u16::from_le_bytes([a, b]),
        _ => 0,
    }
}

fn u32_at(p: &[u8], o: usize) -> u32 {
    match p.get(o..o + 4) {
        Some(&[a, b, c, d]) => u32::from_le_bytes([a, b, c, d]),
        _ => 0,
    }
}

fn i32_at(p: &[u8], o: usize) -> i32 {
    u32_at(p, o) as i32
}

fn u8_at(p: &[u8], o: usize) -> u8 {
    p.get(o).copied().unwrap_or(0)
}

impl NavPvt {
    pub fn parse(msg: &UbxMessage) -> Result<Self, UbxError> {
        if msg.class != CLASS_NAV || msg.id != ID_NAV_PVT {
            return Err(UbxError::WrongMessage);
        }
        Self::parse_payload(msg.payload())
    }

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
    pub fn has_fix(&self) -> bool {
        self.flags & 0x01 != 0 && matches!(self.fix_type, 2..=4)
    }

    /// The tag's view of this solution, or `None` without a valid fix.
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
pub fn write_frame(class: u8, id: u8, payload: &[u8], out: &mut [u8]) -> Result<usize, UbxError> {
    let total = 8 + payload.len();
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

/// Port selector for CFG-PRT.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Port {
    /// DDC (I²C) at the default address 0x42; RAK12500 uses I²C.
    I2c,
    /// UART1 at the given baud rate, 8N1.
    Uart1 { baud: u32 },
}

/// CFG-PRT: UBX in and out only (no NMEA) on `port`.
pub fn cfg_prt(port: Port, out: &mut [u8]) -> Result<usize, UbxError> {
    let mut p = [0u8; 20];
    let proto_ubx = 0x0001u16.to_le_bytes();
    match port {
        Port::I2c => {
            p[0] = 0; // portID: DDC
            p[4..8].copy_from_slice(&(u32::from(0x42u8) << 1).to_le_bytes()); // slaveAddr
        }
        Port::Uart1 { baud } => {
            p[0] = 1;
            p[4..8].copy_from_slice(&0x0000_08D0u32.to_le_bytes()); // 8N1
            p[8..12].copy_from_slice(&baud.to_le_bytes());
        }
    }
    p[12..14].copy_from_slice(&proto_ubx); // inProtoMask
    p[14..16].copy_from_slice(&proto_ubx); // outProtoMask
    write_frame(CLASS_CFG, ID_CFG_PRT, &p, out)
}

/// CFG-MSG: output `class`/`id` every `rate` navigation solutions on the
/// current port.
pub fn cfg_msg(class: u8, id: u8, rate: u8, out: &mut [u8]) -> Result<usize, UbxError> {
    write_frame(CLASS_CFG, ID_CFG_MSG, &[class, id, rate], out)
}

/// CFG-RATE: measurement period `meas_ms`, one solution per measurement,
/// GPS time reference.
pub fn cfg_rate(meas_ms: u16, out: &mut [u8]) -> Result<usize, UbxError> {
    let m = meas_ms.to_le_bytes();
    write_frame(CLASS_CFG, ID_CFG_RATE, &[m[0], m[1], 1, 0, 1, 0], out)
}

/// Returns `Some(true)` for ACK-ACK and `Some(false)` for ACK-NAK of
/// `class`/`id`, `None` for anything else.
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
/// V_BCKP is powered. The tag configures RAM and BBR on every start.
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
    /// UART1 default baud rate (CFG-UART1-BAUDRATE default, section 6 defaults table).
    pub const UART1_DEFAULT_BAUD: u32 = 38_400;
}

/// Writes a CFG-VALSET (version 0) for `items` into `out`. Every value's
/// width is checked against the size bits of its key, so a wrong key or type
/// fails here instead of being NAKed or, worse, accepted with a different
/// meaning by the receiver.
pub fn cfg_valset(layers: u8, items: &[CfgItem], out: &mut [u8]) -> Result<usize, UbxError> {
    if items.len() > VALSET_MAX_ITEMS {
        return Err(UbxError::TooManyItems);
    }
    let mut payload = [0u8; 4 + VALSET_MAX_ITEMS * 8];
    let head = payload.get_mut(..4).ok_or(UbxError::BufferTooSmall)?;
    head.copy_from_slice(&[0x00, layers, 0, 0]);
    let mut n = 4;
    for item in items {
        if (item.key >> 28) & 0x07 != item.value.size_code() {
            return Err(UbxError::KeySize);
        }
        let key = payload.get_mut(n..n + 4).ok_or(UbxError::BufferTooSmall)?;
        key.copy_from_slice(&item.key.to_le_bytes());
        n += 4;
        let rest = payload.get_mut(n..).ok_or(UbxError::BufferTooSmall)?;
        n += item.value.write(rest).ok_or(UbxError::BufferTooSmall)?;
    }
    let body = payload.get(..n).ok_or(UbxError::BufferTooSmall)?;
    write_frame(CLASS_CFG, ID_CFG_VALSET, body, out)
}

/// MON-VER poll (empty payload); the reply carries the firmware version strings.
pub fn mon_ver_poll(out: &mut [u8]) -> Result<usize, UbxError> {
    write_frame(CLASS_MON, ID_MON_VER, &[], out)
}

/// MAX-M10S port and rate: UBX only on UART1 (NMEA off), NAV-PVT every
/// solution, 1 Hz. The same result as the M8 CFG-PRT/MSG/RATE sequence.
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

/// MAX-M10S signals for the rev A patch antenna, which covers 1575.42 MHz
/// only (spec 21.5): GPS L1C/A, Galileo E1, QZSS L1C/A and SBAS on; BeiDou
/// and GLONASS off. GPS+Galileo is a supported combination, and GPS always
/// runs with SBAS and QZSS (MAX-M10S data sheet R08, 1.3 note 5).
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
    use super::*;

    fn feed(p: &mut UbxParser, bytes: &[u8]) -> Option<UbxMessage> {
        bytes.iter().filter_map(|b| p.push(*b)).last()
    }

    #[test]
    fn cfg_rate_matches_known_bytes() {
        // Widely published CFG-RATE 1 Hz command.
        let mut out = [0u8; 16];
        let n = cfg_rate(1000, &mut out).unwrap();
        assert_eq!(
            &out[..n],
            &[
                0xB5, 0x62, 0x06, 0x08, 0x06, 0x00, 0xE8, 0x03, 0x01, 0x00, 0x01, 0x00, 0x01, 0x39
            ]
        );
    }

    #[test]
    fn cfg_msg_nav_pvt_matches_known_bytes() {
        let mut out = [0u8; 16];
        let n = cfg_msg(CLASS_NAV, ID_NAV_PVT, 1, &mut out).unwrap();
        assert_eq!(
            &out[..n],
            &[
                0xB5, 0x62, 0x06, 0x01, 0x03, 0x00, 0x01, 0x07, 0x01, 0x13, 0x51
            ]
        );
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
    fn cfg_prt_matches_known_bytes() {
        // Widely published CFG-PRT: UART1, 9600 8N1, UBX in and out only.
        let mut out = [0u8; 32];
        let n = cfg_prt(Port::Uart1 { baud: 9600 }, &mut out).unwrap();
        assert_eq!(
            &out[..n],
            &[
                0xB5, 0x62, 0x06, 0x00, 0x14, 0x00, 0x01, 0x00, 0x00, 0x00, 0xD0, 0x08, 0x00, 0x00,
                0x80, 0x25, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x9A, 0x79
            ]
        );
        // DDC (I²C): portID 0, slave address 0x42 in mode bits 7..1.
        let n = cfg_prt(Port::I2c, &mut out).unwrap();
        assert_eq!(
            &out[..n],
            &[
                0xB5, 0x62, 0x06, 0x00, 0x14, 0x00, 0x00, 0x00, 0x00, 0x00, 0x84, 0x00, 0x00, 0x00,
                0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0xA0, 0x96
            ]
        );
        let mut small = [0u8; 27];
        assert_eq!(
            cfg_prt(Port::I2c, &mut small),
            Err(UbxError::BufferTooSmall)
        );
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
        let n = write_frame(CLASS_CFG, ID_CFG_RATE, &[], &mut out).unwrap();
        assert_eq!(n, 8);
        let mut p = UbxParser::default();
        // A stray 0xB5 right before the real sync pair.
        let mut stream = [0u8; 9];
        stream[0] = SYNC1;
        stream[1..].copy_from_slice(&out[..n]);
        let msg = feed(&mut p, &stream).unwrap();
        assert_eq!((msg.class, msg.id), (CLASS_CFG, ID_CFG_RATE));
        assert!(msg.payload().is_empty());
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
    fn long_payload_is_skipped_whole() {
        // The length is u16 little-endian: a 300-byte message (for example
        // NAV-SAT) is consumed entirely, even if its payload looks like a frame.
        let mut ack = [0u8; 10];
        let n_ack =
            write_frame(CLASS_ACK, ID_ACK_ACK, &[CLASS_CFG, ID_CFG_RATE], &mut ack).unwrap();
        let mut big = [0x11u8; 300];
        big[100..100 + n_ack].copy_from_slice(&ack[..n_ack]);
        let mut out = [0u8; 320];
        let n = write_frame(CLASS_NAV, 0x35, &big, &mut out).unwrap();
        assert_eq!(&out[4..6], &[0x2C, 0x01]);
        let mut p = UbxParser::default();
        assert_eq!(out[..n].iter().filter_map(|b| p.push(*b)).count(), 0);
        assert_eq!(p.errors, 1, "too long to keep");
        // In sync for what follows.
        let msg = feed(&mut p, &ack[..n_ack]).unwrap();
        assert_eq!(ack_for(&msg, CLASS_CFG, ID_CFG_RATE), Some(true));
        assert_eq!(p.errors, 1);
    }

    #[test]
    fn a_false_header_with_an_impossible_length_resyncs_at_once() {
        // `B5 62` inside a payload after lost bytes, read as a header whose
        // length is 0xFFFF. The next real message must still decode, not 64 KiB later.
        let mut ack = [0u8; 10];
        let n_ack =
            write_frame(CLASS_ACK, ID_ACK_ACK, &[CLASS_CFG, ID_CFG_RATE], &mut ack).unwrap();
        let mut p = UbxParser::default();
        assert!(feed(&mut p, &[SYNC1, SYNC2, CLASS_NAV, 0x07, 0xFF, 0xFF]).is_none());
        assert_eq!(p.errors, 1);
        let msg = feed(&mut p, &ack[..n_ack]).expect("in sync again");
        assert_eq!(ack_for(&msg, CLASS_CFG, ID_CFG_RATE), Some(true));
        // The high length byte can itself start the real header.
        let mut p = UbxParser::default();
        assert!(feed(&mut p, &[SYNC1, SYNC2, CLASS_NAV, 0x07, 0x00, SYNC1]).is_none());
        let msg = feed(&mut p, &ack[1..n_ack]).expect("0xB5 began the next header");
        assert_eq!(ack_for(&msg, CLASS_CFG, ID_CFG_RATE), Some(true));
    }

    #[test]
    fn a_length_at_the_skip_limit_is_still_followed() {
        let big = [0x11u8; MAX_SKIP_LEN];
        let mut out = [0u8; MAX_SKIP_LEN + 8];
        let n = write_frame(CLASS_NAV, 0x35, &big, &mut out).unwrap();
        let mut p = UbxParser::default();
        assert!(feed(&mut p, &out[..n]).is_none());
        assert_eq!(p.errors, 1, "skipped whole: too long to keep");
    }

    #[test]
    fn write_frame_checks_lengths() {
        let mut out = [0u8; 10];
        assert_eq!(
            write_frame(CLASS_CFG, ID_CFG_MSG, &[1, 2, 3], &mut out[..10]),
            Err(UbxError::BufferTooSmall)
        );
        assert_eq!(
            write_frame(CLASS_CFG, ID_CFG_MSG, &[1, 2], &mut out),
            Ok(10)
        );
    }

    #[test]
    fn ack_detection() {
        let mut out = [0u8; 16];
        let n = write_frame(CLASS_ACK, ID_ACK_ACK, &[CLASS_CFG, ID_CFG_RATE], &mut out).unwrap();
        let mut p = UbxParser::default();
        let msg = feed(&mut p, &out[..n]).unwrap();
        assert_eq!(ack_for(&msg, CLASS_CFG, ID_CFG_RATE), Some(true));
        assert_eq!(ack_for(&msg, CLASS_CFG, ID_CFG_MSG), None);
        let n = write_frame(CLASS_ACK, ID_ACK_NAK, &[CLASS_CFG, ID_CFG_RATE], &mut out).unwrap();
        let msg = feed(&mut p, &out[..n]).unwrap();
        assert_eq!(ack_for(&msg, CLASS_CFG, ID_CFG_RATE), Some(false));
        // Same payload under another class or ID is not an acknowledgement.
        let n = write_frame(CLASS_ACK, 0x02, &[CLASS_CFG, ID_CFG_RATE], &mut out).unwrap();
        let msg = feed(&mut p, &out[..n]).unwrap();
        assert_eq!(ack_for(&msg, CLASS_CFG, ID_CFG_RATE), None);
        let n = write_frame(CLASS_CFG, ID_ACK_ACK, &[CLASS_CFG, ID_CFG_RATE], &mut out).unwrap();
        let msg = feed(&mut p, &out[..n]).unwrap();
        assert_eq!(ack_for(&msg, CLASS_CFG, ID_CFG_RATE), None);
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

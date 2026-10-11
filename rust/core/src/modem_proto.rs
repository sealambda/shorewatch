//! Radio modem serial protocol (spec section 8).
//!
//! Each message is `msg_type (u8) ‖ payload ‖ crc16 (LE)`, CRC-16/CCITT-FALSE
//! over type and payload, COBS-encoded and terminated by 0x00. The same
//! framing runs over USB CDC-ACM, a pseudo-terminal in the twin and (later)
//! a BLE serial service.

use crate::params::RadioConfig;

/// Modem protocol version reported in HELLO.
pub const PROTOCOL_VERSION: u8 = 0;
/// Largest LoRa frame the protocol carries.
pub const MAX_LORA_FRAME: usize = 255;
/// Largest LOG text carried.
pub const MAX_LOG_TEXT: usize = 200;
/// Largest raw (un-COBS'd) message, RX with a full frame: type 1 + `rx_done_us` 8 +
/// rssi and snr 2 each + len 1 + frame + CRC 2. (`2 + 2` would leave cargo-mutants an
/// equivalent `2 * 2`.)
pub const MAX_RAW: usize = 1 + 8 + 4 + 1 + MAX_LORA_FRAME + 2;
/// Largest encoded message including COBS overhead and the 0x00 delimiter.
pub const MAX_ENCODED: usize = MAX_RAW + MAX_RAW / 254 + 2;

pub const T_CONFIG: u8 = 0x01;
pub const T_TX: u8 = 0x02;
pub const T_PING: u8 = 0x03;
pub const T_GET_STATUS: u8 = 0x04;
pub const T_RX: u8 = 0x81;
pub const T_TX_DONE: u8 = 0x82;
pub const T_TX_REJECTED: u8 = 0x83;
pub const T_PONG: u8 = 0x84;
pub const T_STATUS: u8 = 0x85;
pub const T_LOG: u8 = 0x86;
pub const T_HELLO: u8 = 0x87;

/// Protocol errors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ProtoError {
    BufferTooSmall,
    Cobs,
    Crc,
    Truncated,
    UnknownType,
    TooLong,
    BadValue,
}

// ---------------------------------------------------------------- CRC & COBS

/// CRC-16/CCITT-FALSE: poly 0x1021, init 0xFFFF, no reflection, no xorout.
#[must_use]
pub fn crc16_ccitt_false(data: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &b in data {
        crc ^= u16::from(b) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc
}

/// COBS-encodes `src` into `dst` (no trailing delimiter). Returns the length.
///
/// # Errors
///
/// [`ProtoError::BufferTooSmall`] when `dst` cannot hold the encoding.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "out grows by 1 only after a write into dst succeeds, and code is reset before 0xFF + 1"
)]
pub fn cobs_encode(src: &[u8], dst: &mut [u8]) -> Result<usize, ProtoError> {
    let mut code_idx = 0usize;
    let mut out = 1usize;
    let mut code: u8 = 1;
    for &b in src {
        if b == 0 {
            *dst.get_mut(code_idx).ok_or(ProtoError::BufferTooSmall)? = code;
            code_idx = out;
            out += 1;
            code = 1;
        } else {
            *dst.get_mut(out).ok_or(ProtoError::BufferTooSmall)? = b;
            out += 1;
            code += 1;
            if code == 0xFF {
                *dst.get_mut(code_idx).ok_or(ProtoError::BufferTooSmall)? = code;
                code_idx = out;
                out += 1;
                code = 1;
            }
        }
    }
    *dst.get_mut(code_idx).ok_or(ProtoError::BufferTooSmall)? = code;
    Ok(out)
}

/// Decodes one COBS block (without the 0x00 delimiter) into `dst`.
///
/// # Errors
///
/// [`ProtoError::Cobs`] for a malformed block (a zero byte or a code that runs past the end)
/// and [`ProtoError::BufferTooSmall`] when `dst` cannot hold the decoding.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "i and out grow by 1 only after a read of src or a write into dst succeeds"
)]
pub fn cobs_decode(src: &[u8], dst: &mut [u8]) -> Result<usize, ProtoError> {
    let mut i = 0usize;
    let mut out = 0usize;
    while i < src.len() {
        let code = *src.get(i).ok_or(ProtoError::Cobs)?;
        if code == 0 {
            return Err(ProtoError::Cobs);
        }
        i += 1;
        for _ in 1..code {
            let b = *src.get(i).ok_or(ProtoError::Cobs)?;
            if b == 0 {
                return Err(ProtoError::Cobs);
            }
            *dst.get_mut(out).ok_or(ProtoError::BufferTooSmall)? = b;
            out += 1;
            i += 1;
        }
        if code != 0xFF && i < src.len() {
            *dst.get_mut(out).ok_or(ProtoError::BufferTooSmall)? = 0;
            out += 1;
        }
    }
    Ok(out)
}

// ------------------------------------------------------------------ messages

/// Reasons for `TX_REJECTED`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[repr(u8)]
pub enum RejectReason {
    DutyCycle = 1,
    TooLate = 2,
    Busy = 3,
    BadConfig = 4,
}

impl RejectReason {
    #[must_use]
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Self::DutyCycle),
            2 => Some(Self::TooLate),
            3 => Some(Self::Busy),
            4 => Some(Self::BadConfig),
            _ => None,
        }
    }
}

/// Host → modem messages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostMsg<'a> {
    Config(RadioConfig),
    /// `tx_at_us` on the modem clock; 0 = as soon as possible.
    Tx {
        tx_at_us: u64,
        frame: &'a [u8],
    },
    Ping {
        token: u32,
    },
    GetStatus,
}

/// STATUS payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Status {
    pub fw_version: u32,
    pub uptime_s: u32,
    pub duty_used_ms_last_hour: u32,
    pub rx_count: u32,
    pub crc_error_count: u32,
    pub config: RadioConfig,
}

/// Modem → host messages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModemMsg<'a> {
    Rx {
        rx_done_us: u64,
        rssi_dbm_x10: i16,
        snr_db_x10: i16,
        frame: &'a [u8],
    },
    TxDone {
        tx_end_us: u64,
        airtime_us: u32,
    },
    TxRejected {
        reason: RejectReason,
    },
    Pong {
        token: u32,
        modem_now_us: u64,
    },
    Status(Status),
    Log {
        level: u8,
        text: &'a str,
    },
    Hello {
        protocol_version: u8,
        fw_version: u32,
        radio_chip: u8,
    },
}

/// Radio chip identifiers for HELLO.
pub const RADIO_SX1262: u8 = 1;
/// Simulated radio (digital twin).
pub const RADIO_SIM: u8 = 0xF0;

struct W<'a> {
    buf: &'a mut [u8],
    n: usize,
}

impl<'a> W<'a> {
    fn new(buf: &'a mut [u8]) -> Self {
        Self { buf, n: 0 }
    }
    fn put(&mut self, bytes: &[u8]) -> Result<(), ProtoError> {
        let dst = self
            .buf
            .get_mut(self.n..self.n.saturating_add(bytes.len()))
            .ok_or(ProtoError::BufferTooSmall)?;
        dst.copy_from_slice(bytes);
        self.n = self.n.saturating_add(bytes.len());
        Ok(())
    }
    fn u8(&mut self, v: u8) -> Result<(), ProtoError> {
        self.put(&[v])
    }
    fn len_prefixed(&mut self, bytes: &[u8], max: usize) -> Result<(), ProtoError> {
        if bytes.len() > max {
            return Err(ProtoError::TooLong);
        }
        self.u8(u8::try_from(bytes.len()).map_err(|_| ProtoError::TooLong)?)?;
        self.put(bytes)
    }
    fn config(&mut self, c: &RadioConfig) -> Result<(), ProtoError> {
        self.put(&c.freq_hz.to_le_bytes())?;
        self.u8(c.sf)?;
        self.put(&c.bw_khz.to_le_bytes())?;
        self.u8(c.cr)?;
        self.put(&c.preamble.to_le_bytes())?;
        self.u8(c.sync_word)?;
        self.put(&c.tx_power_dbm.to_le_bytes())
    }
}

struct R<'a> {
    buf: &'a [u8],
    i: usize,
}

impl<'a> R<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], ProtoError> {
        let s = self
            .buf
            .get(self.i..self.i.saturating_add(n))
            .ok_or(ProtoError::Truncated)?;
        self.i = self.i.saturating_add(n);
        Ok(s)
    }
    fn arr<const N: usize>(&mut self) -> Result<[u8; N], ProtoError> {
        self.take(N)?.try_into().map_err(|_| ProtoError::Truncated)
    }
    fn u8(&mut self) -> Result<u8, ProtoError> {
        Ok(self.arr::<1>()?[0])
    }
    fn u16(&mut self) -> Result<u16, ProtoError> {
        Ok(u16::from_le_bytes(self.arr()?))
    }
    fn i16(&mut self) -> Result<i16, ProtoError> {
        Ok(i16::from_le_bytes(self.arr()?))
    }
    fn u32(&mut self) -> Result<u32, ProtoError> {
        Ok(u32::from_le_bytes(self.arr()?))
    }
    fn u64(&mut self) -> Result<u64, ProtoError> {
        Ok(u64::from_le_bytes(self.arr()?))
    }
    fn len_prefixed(&mut self) -> Result<&'a [u8], ProtoError> {
        let n = usize::from(self.u8()?);
        self.take(n)
    }
    fn rest(&mut self) -> &'a [u8] {
        let s = self.buf.get(self.i..).unwrap_or(&[]);
        self.i = self.buf.len();
        s
    }
    fn config(&mut self) -> Result<RadioConfig, ProtoError> {
        Ok(RadioConfig {
            freq_hz: self.u32()?,
            sf: self.u8()?,
            bw_khz: self.u16()?,
            cr: self.u8()?,
            preamble: self.u16()?,
            sync_word: self.u8()?,
            tx_power_dbm: i8::from_le_bytes(self.arr()?),
        })
    }
    fn done(&self) -> Result<(), ProtoError> {
        if self.i == self.buf.len() {
            Ok(())
        } else {
            Err(ProtoError::TooLong)
        }
    }
}

impl HostMsg<'_> {
    /// Writes `type ‖ payload` (no CRC, no COBS).
    ///
    /// # Errors
    ///
    /// [`ProtoError::BufferTooSmall`] when `out` cannot hold the message and
    /// [`ProtoError::TooLong`] for a frame longer than [`MAX_LORA_FRAME`].
    pub fn write_raw(&self, out: &mut [u8]) -> Result<usize, ProtoError> {
        let mut w = W::new(out);
        match self {
            HostMsg::Config(c) => {
                w.u8(T_CONFIG)?;
                w.config(c)?;
            }
            HostMsg::Tx { tx_at_us, frame } => {
                w.u8(T_TX)?;
                w.put(&tx_at_us.to_le_bytes())?;
                w.len_prefixed(frame, MAX_LORA_FRAME)?;
            }
            HostMsg::Ping { token } => {
                w.u8(T_PING)?;
                w.put(&token.to_le_bytes())?;
            }
            HostMsg::GetStatus => w.u8(T_GET_STATUS)?,
        }
        Ok(w.n)
    }

    /// Parses `type ‖ payload` (CRC already checked and stripped).
    ///
    /// # Errors
    ///
    /// [`ProtoError::UnknownType`] for an unknown type, [`ProtoError::Truncated`]
    /// when the payload ends early and [`ProtoError::TooLong`] when bytes are
    /// left over.
    pub fn parse_raw(raw: &[u8]) -> Result<HostMsg<'_>, ProtoError> {
        let mut r = R { buf: raw, i: 0 };
        let msg = match r.u8()? {
            T_CONFIG => HostMsg::Config(r.config()?),
            T_TX => HostMsg::Tx {
                tx_at_us: r.u64()?,
                frame: r.len_prefixed()?,
            },
            T_PING => HostMsg::Ping { token: r.u32()? },
            T_GET_STATUS => HostMsg::GetStatus,
            _ => return Err(ProtoError::UnknownType),
        };
        r.done()?;
        Ok(msg)
    }

    /// Full wire encoding: COBS(type ‖ payload ‖ crc16) ‖ 0x00.
    ///
    /// # Errors
    ///
    /// As `write_raw` and [`frame_raw`].
    pub fn encode(&self, out: &mut [u8]) -> Result<usize, ProtoError> {
        let mut raw = [0u8; MAX_RAW];
        let n = self.write_raw(&mut raw)?;
        frame_raw(&mut raw, n, out)
    }
}

impl ModemMsg<'_> {
    /// Writes `type ‖ payload` (no CRC, no COBS).
    ///
    /// # Errors
    ///
    /// [`ProtoError::BufferTooSmall`] when `out` cannot hold the message and
    /// [`ProtoError::TooLong`] for a frame longer than [`MAX_LORA_FRAME`].
    pub fn write_raw(&self, out: &mut [u8]) -> Result<usize, ProtoError> {
        let mut w = W::new(out);
        match self {
            ModemMsg::Rx {
                rx_done_us,
                rssi_dbm_x10,
                snr_db_x10,
                frame,
            } => {
                w.u8(T_RX)?;
                w.put(&rx_done_us.to_le_bytes())?;
                w.put(&rssi_dbm_x10.to_le_bytes())?;
                w.put(&snr_db_x10.to_le_bytes())?;
                w.len_prefixed(frame, MAX_LORA_FRAME)?;
            }
            ModemMsg::TxDone {
                tx_end_us,
                airtime_us,
            } => {
                w.u8(T_TX_DONE)?;
                w.put(&tx_end_us.to_le_bytes())?;
                w.put(&airtime_us.to_le_bytes())?;
            }
            ModemMsg::TxRejected { reason } => {
                w.u8(T_TX_REJECTED)?;
                w.u8(*reason as u8)?;
            }
            ModemMsg::Pong {
                token,
                modem_now_us,
            } => {
                w.u8(T_PONG)?;
                w.put(&token.to_le_bytes())?;
                w.put(&modem_now_us.to_le_bytes())?;
            }
            ModemMsg::Status(s) => {
                w.u8(T_STATUS)?;
                for v in [
                    s.fw_version,
                    s.uptime_s,
                    s.duty_used_ms_last_hour,
                    s.rx_count,
                    s.crc_error_count,
                ] {
                    w.put(&v.to_le_bytes())?;
                }
                w.config(&s.config)?;
            }
            ModemMsg::Log { level, text } => {
                w.u8(T_LOG)?;
                w.u8(*level)?;
                let bytes = text.as_bytes();
                // Truncate on a char boundary so the text stays valid UTF-8.
                let mut cut = bytes.len().min(MAX_LOG_TEXT);
                while cut > 0 && !text.is_char_boundary(cut) {
                    cut = cut.saturating_sub(1);
                }
                w.put(bytes.get(..cut).unwrap_or(&[]))?;
            }
            ModemMsg::Hello {
                protocol_version,
                fw_version,
                radio_chip,
            } => {
                w.u8(T_HELLO)?;
                w.u8(*protocol_version)?;
                w.put(&fw_version.to_le_bytes())?;
                w.u8(*radio_chip)?;
            }
        }
        Ok(w.n)
    }

    /// Parses `type ‖ payload` (CRC already checked and stripped).
    ///
    /// # Errors
    ///
    /// [`ProtoError::UnknownType`] for an unknown type, [`ProtoError::Truncated`]
    /// when the payload ends early, [`ProtoError::TooLong`] when bytes are left
    /// over, and [`ProtoError::BadValue`] for an unknown reject reason or a log
    /// text that is not UTF-8.
    pub fn parse_raw(raw: &[u8]) -> Result<ModemMsg<'_>, ProtoError> {
        let mut r = R { buf: raw, i: 0 };
        let msg = match r.u8()? {
            T_RX => ModemMsg::Rx {
                rx_done_us: r.u64()?,
                rssi_dbm_x10: r.i16()?,
                snr_db_x10: r.i16()?,
                frame: r.len_prefixed()?,
            },
            T_TX_DONE => ModemMsg::TxDone {
                tx_end_us: r.u64()?,
                airtime_us: r.u32()?,
            },
            T_TX_REJECTED => ModemMsg::TxRejected {
                reason: RejectReason::from_u8(r.u8()?).ok_or(ProtoError::BadValue)?,
            },
            T_PONG => ModemMsg::Pong {
                token: r.u32()?,
                modem_now_us: r.u64()?,
            },
            T_STATUS => ModemMsg::Status(Status {
                fw_version: r.u32()?,
                uptime_s: r.u32()?,
                duty_used_ms_last_hour: r.u32()?,
                rx_count: r.u32()?,
                crc_error_count: r.u32()?,
                config: r.config()?,
            }),
            T_LOG => ModemMsg::Log {
                level: r.u8()?,
                text: core::str::from_utf8(r.rest()).map_err(|_| ProtoError::BadValue)?,
            },
            T_HELLO => ModemMsg::Hello {
                protocol_version: r.u8()?,
                fw_version: r.u32()?,
                radio_chip: r.u8()?,
            },
            _ => return Err(ProtoError::UnknownType),
        };
        r.done()?;
        Ok(msg)
    }

    /// Full wire encoding: COBS(type ‖ payload ‖ crc16) ‖ 0x00.
    ///
    /// # Errors
    ///
    /// As `write_raw` and [`frame_raw`].
    pub fn encode(&self, out: &mut [u8]) -> Result<usize, ProtoError> {
        let mut raw = [0u8; MAX_RAW];
        let n = self.write_raw(&mut raw)?;
        frame_raw(&mut raw, n, out)
    }
}

/// Appends the CRC to `raw[..n]`, COBS-encodes it into `out` and terminates
/// with 0x00.
///
/// # Errors
///
/// [`ProtoError::BufferTooSmall`] when `raw` has no room for the CRC after `n` bytes or `out`
/// cannot hold the encoding.
pub fn frame_raw(raw: &mut [u8], n: usize, out: &mut [u8]) -> Result<usize, ProtoError> {
    let body = raw.get(..n).ok_or(ProtoError::BufferTooSmall)?;
    let crc = crc16_ccitt_false(body).to_le_bytes();
    raw.get_mut(n..n.saturating_add(2))
        .ok_or(ProtoError::BufferTooSmall)?
        .copy_from_slice(&crc);
    let src = raw
        .get(..n.saturating_add(2))
        .ok_or(ProtoError::BufferTooSmall)?;
    let m = cobs_encode(src, out)?;
    *out.get_mut(m).ok_or(ProtoError::BufferTooSmall)? = 0;
    Ok(m.saturating_add(1))
}

/// Decodes one COBS block (delimiter stripped) into `scratch` and verifies
/// the CRC. Returns `type ‖ payload`.
///
/// # Errors
///
/// [`ProtoError::Cobs`] for a malformed block, [`ProtoError::BufferTooSmall`] when `scratch`
/// is too small, [`ProtoError::Truncated`] for fewer than three bytes and [`ProtoError::Crc`]
/// when the CRC does not match.
pub fn unframe<'s>(block: &[u8], scratch: &'s mut [u8]) -> Result<&'s [u8], ProtoError> {
    let n = cobs_decode(block, scratch)?;
    if n < 3 {
        return Err(ProtoError::Truncated);
    }
    let raw = scratch.get(..n).ok_or(ProtoError::Truncated)?;
    let (body, crc) = raw.split_at(n.saturating_sub(2));
    let got = u16::from_le_bytes([
        *crc.first().ok_or(ProtoError::Truncated)?,
        *crc.get(1).ok_or(ProtoError::Truncated)?,
    ]);
    if crc16_ccitt_false(body) != got {
        return Err(ProtoError::Crc);
    }
    Ok(body)
}

/// Accumulates bytes from a serial stream and yields complete COBS blocks.
#[derive(Clone, Debug)]
pub struct Deframer<const N: usize = MAX_ENCODED> {
    buf: [u8; N],
    len: usize,
    overflow: bool,
    /// Blocks dropped because they exceeded the buffer.
    pub overflows: u32,
}

impl<const N: usize> Default for Deframer<N> {
    fn default() -> Self {
        Self {
            buf: [0; N],
            len: 0,
            overflow: false,
            overflows: 0,
        }
    }
}

impl<const N: usize> Deframer<N> {
    /// Feeds one byte. On a delimiter, returns the completed (non-empty)
    /// block; the slice is valid until the next call.
    pub fn push(&mut self, b: u8) -> Option<&[u8]> {
        if b == 0 {
            let len = self.len;
            let overflow = self.overflow;
            self.len = 0;
            self.overflow = false;
            if overflow {
                self.overflows = self.overflows.saturating_add(1);
                return None;
            }
            if len == 0 {
                return None;
            }
            return self.buf.get(..len);
        }
        match self.buf.get_mut(self.len) {
            Some(slot) => {
                *slot = b;
                self.len = self.len.saturating_add(1);
            }
            None => self.overflow = true,
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_check_value() {
        assert_eq!(crc16_ccitt_false(b"123456789"), 0x29B1);
    }

    #[test]
    fn cobs_wikipedia_examples() {
        let cases: &[(&[u8], &[u8])] = &[
            (&[0x00], &[0x01, 0x01]),
            (&[0x00, 0x00], &[0x01, 0x01, 0x01]),
            (&[0x00, 0x11, 0x00], &[0x01, 0x02, 0x11, 0x01]),
            (&[0x11, 0x22, 0x00, 0x33], &[0x03, 0x11, 0x22, 0x02, 0x33]),
            (&[0x11, 0x22, 0x33, 0x44], &[0x05, 0x11, 0x22, 0x33, 0x44]),
            (&[0x11, 0x00, 0x00, 0x00], &[0x02, 0x11, 0x01, 0x01, 0x01]),
        ];
        for (raw, enc) in cases {
            let mut out = [0u8; 16];
            let n = cobs_encode(raw, &mut out).unwrap();
            assert_eq!(&out[..n], *enc);
            let mut back = [0u8; 16];
            let m = cobs_decode(enc, &mut back).unwrap();
            assert_eq!(&back[..m], *raw);
        }
    }

    #[test]
    fn cobs_long_runs() {
        let raw: [u8; 600] = core::array::from_fn(|i| (i % 255) as u8 + 1);
        let mut enc = [0u8; 610];
        let n = cobs_encode(&raw, &mut enc).unwrap();
        assert!(!enc[..n].contains(&0));
        let mut back = [0u8; 600];
        assert_eq!(cobs_decode(&enc[..n], &mut back).unwrap(), 600);
        assert_eq!(back, raw);
    }

    #[test]
    fn cobs_254_tail_both_forms_decode() {
        // Spec 8, ADR 0100: 254 non-zero bytes at the end. We write a trailing
        // 0x01 group (256 bytes); canonical COBS stops at 255. Both decode.
        let raw: [u8; 254] = core::array::from_fn(|i| (i % 255) as u8 + 1);
        let mut enc = [0u8; 260];
        let n = cobs_encode(&raw, &mut enc).unwrap();
        assert_eq!(n, 256);
        assert_eq!((enc[0], enc[255]), (0xFF, 0x01));
        let mut back = [0u8; 254];
        for form in [&enc[..256], &enc[..255]] {
            assert_eq!(cobs_decode(form, &mut back).unwrap(), 254);
            assert_eq!(back, raw);
        }
    }

    #[test]
    fn host_and_modem_messages_round_trip() {
        let frame = [0xAAu8; 25];
        let mut scratch = [0u8; MAX_RAW + 8];
        let mut wire = [0u8; MAX_ENCODED];
        let hosts = [
            HostMsg::Config(RadioConfig::station_v0()),
            HostMsg::Tx {
                tx_at_us: 123_456_789,
                frame: &frame,
            },
            HostMsg::Ping { token: 0xDEAD_BEEF },
            HostMsg::GetStatus,
        ];
        for m in hosts {
            let n = m.encode(&mut wire).unwrap();
            assert_eq!(wire[n - 1], 0);
            assert!(!wire[..n - 1].contains(&0));
            let raw = unframe(&wire[..n - 1], &mut scratch).unwrap();
            assert_eq!(HostMsg::parse_raw(raw).unwrap(), m);
        }
        let modems = [
            ModemMsg::Rx {
                rx_done_us: 42,
                rssi_dbm_x10: -1105,
                snr_db_x10: -75,
                frame: &frame,
            },
            ModemMsg::TxDone {
                tx_end_us: 99,
                airtime_us: 51_456,
            },
            ModemMsg::TxRejected {
                reason: RejectReason::TooLate,
            },
            ModemMsg::Pong {
                token: 7,
                modem_now_us: u64::MAX,
            },
            ModemMsg::Status(Status {
                fw_version: 0x0001_0000,
                uptime_s: 3600,
                duty_used_ms_last_hour: 1234,
                rx_count: 10,
                crc_error_count: 1,
                config: RadioConfig::tag_v0(),
            }),
            ModemMsg::Log {
                level: 2,
                text: "radio ok",
            },
            ModemMsg::Hello {
                protocol_version: PROTOCOL_VERSION,
                fw_version: 1,
                radio_chip: RADIO_SX1262,
            },
        ];
        for m in modems {
            let n = m.encode(&mut wire).unwrap();
            let raw = unframe(&wire[..n - 1], &mut scratch).unwrap();
            assert_eq!(ModemMsg::parse_raw(raw).unwrap(), m);
        }
    }

    #[test]
    fn largest_message_sizes() {
        // Spec 8: the largest message is RX with a 255-byte frame:
        // type 1 + `rx_done_us` 8 + rssi 2 + snr 2 + len 1 + frame 255 + crc 2.
        assert_eq!(MAX_RAW, 271);
        // COBS adds one byte per 254, plus the leading code and the delimiter.
        assert_eq!(MAX_ENCODED, 274);
        let frame = [0xAAu8; MAX_LORA_FRAME];
        let m = ModemMsg::Rx {
            rx_done_us: u64::MAX,
            rssi_dbm_x10: -1,
            snr_db_x10: -1,
            frame: &frame,
        };
        let mut raw = [0u8; MAX_RAW];
        assert_eq!(m.write_raw(&mut raw), Ok(MAX_RAW - 2));
        let mut wire = [0u8; MAX_ENCODED];
        // No zero bytes anywhere: the worst case for COBS.
        assert_eq!(m.encode(&mut wire), Ok(MAX_ENCODED));
        let mut scratch = [0u8; MAX_RAW];
        let raw = unframe(&wire[..MAX_ENCODED - 1], &mut scratch).unwrap();
        assert_eq!(ModemMsg::parse_raw(raw).unwrap(), m);
        let mut short = [0u8; MAX_ENCODED - 1];
        assert_eq!(m.encode(&mut short), Err(ProtoError::BufferTooSmall));
        let too_long = [0xAAu8; MAX_LORA_FRAME + 1];
        let tx = HostMsg::Tx {
            tx_at_us: 0,
            frame: &too_long,
        };
        assert_eq!(tx.encode(&mut wire), Err(ProtoError::TooLong));
    }

    #[test]
    fn reject_reasons() {
        // Spec 8: 1 duty cycle, 2 too late, 3 busy, 4 bad config.
        let all = [
            (1, RejectReason::DutyCycle),
            (2, RejectReason::TooLate),
            (3, RejectReason::Busy),
            (4, RejectReason::BadConfig),
        ];
        for (v, r) in all {
            assert_eq!(RejectReason::from_u8(v), Some(r));
            assert_eq!(r as u8, v);
            assert_eq!(
                ModemMsg::parse_raw(&[T_TX_REJECTED, v]),
                Ok(ModemMsg::TxRejected { reason: r })
            );
        }
        for v in [0, 5, 0xFF] {
            assert_eq!(RejectReason::from_u8(v), None);
            assert_eq!(
                ModemMsg::parse_raw(&[T_TX_REJECTED, v]),
                Err(ProtoError::BadValue)
            );
        }
    }

    #[test]
    fn trailing_bytes_are_rejected() {
        let mut raw = [0u8; 64];
        let n = HostMsg::Ping { token: 7 }.write_raw(&mut raw).unwrap();
        assert_eq!(n, 5);
        assert!(HostMsg::parse_raw(&raw[..n]).is_ok());
        assert_eq!(HostMsg::parse_raw(&raw[..=n]), Err(ProtoError::TooLong));
        assert_eq!(
            HostMsg::parse_raw(&raw[..n - 1]),
            Err(ProtoError::Truncated)
        );
        assert_eq!(
            HostMsg::parse_raw(&[T_GET_STATUS, 0]),
            Err(ProtoError::TooLong)
        );
        let n = ModemMsg::TxDone {
            tx_end_us: 1,
            airtime_us: 2,
        }
        .write_raw(&mut raw)
        .unwrap();
        assert_eq!(n, 13);
        assert_eq!(ModemMsg::parse_raw(&raw[..=n]), Err(ProtoError::TooLong));
        assert_eq!(
            ModemMsg::parse_raw(&[T_TX_REJECTED, 1, 0]),
            Err(ProtoError::TooLong)
        );
        assert_eq!(HostMsg::parse_raw(&[0x7F]), Err(ProtoError::UnknownType));
        assert_eq!(ModemMsg::parse_raw(&[0x7F]), Err(ProtoError::UnknownType));
        assert_eq!(HostMsg::parse_raw(&[]), Err(ProtoError::Truncated));
    }

    #[test]
    fn log_text_is_truncated_on_a_char_boundary() {
        let mut wire = [0u8; MAX_ENCODED];
        let mut scratch = [0u8; MAX_RAW];
        let long = [b'a'; 250];
        let text = core::str::from_utf8(&long).unwrap();
        let n = ModemMsg::Log { level: 1, text }.encode(&mut wire).unwrap();
        let raw = unframe(&wire[..n - 1], &mut scratch).unwrap();
        assert_eq!(
            ModemMsg::parse_raw(raw).unwrap(),
            ModemMsg::Log {
                level: 1,
                text: &text[..MAX_LOG_TEXT]
            }
        );
        // 'é' occupies bytes 199 and 200: cutting at 200 would split it.
        let mut buf = [b'a'; 210];
        buf[199..201].copy_from_slice("é".as_bytes());
        let text = core::str::from_utf8(&buf).unwrap();
        let n = ModemMsg::Log { level: 3, text }.encode(&mut wire).unwrap();
        let raw = unframe(&wire[..n - 1], &mut scratch).unwrap();
        assert_eq!(raw.len(), 2 + 199);
        assert_eq!(
            ModemMsg::parse_raw(raw).unwrap(),
            ModemMsg::Log {
                level: 3,
                text: &text[..199]
            }
        );
        // Invalid UTF-8 from the wire is a bad value.
        assert_eq!(
            ModemMsg::parse_raw(&[T_LOG, 1, 0xC3]),
            Err(ProtoError::BadValue)
        );
    }

    #[test]
    fn crc_errors_detected() {
        let mut wire = [0u8; 64];
        let n = HostMsg::Ping { token: 1 }.encode(&mut wire).unwrap();
        wire[2] ^= 0x80; // stays non-zero, so COBS decodes and the CRC catches it
        let mut scratch = [0u8; 64];
        assert_eq!(unframe(&wire[..n - 1], &mut scratch), Err(ProtoError::Crc));
    }

    #[test]
    fn deframer_splits_stream() {
        let mut wire = [0u8; 128];
        let a = HostMsg::Ping { token: 1 }.encode(&mut wire).unwrap();
        let b = HostMsg::GetStatus.encode(&mut wire[a..]).unwrap();
        let mut d: Deframer = Deframer::default();
        let mut got = 0;
        let mut scratch = [0u8; 64];
        for &byte in &wire[..a + b] {
            if let Some(block) = d.push(byte) {
                let mut copy = [0u8; 64];
                copy[..block.len()].copy_from_slice(block);
                let len = block.len();
                let raw = unframe(&copy[..len], &mut scratch).unwrap();
                HostMsg::parse_raw(raw).unwrap();
                got += 1;
            }
        }
        assert_eq!(got, 2);
    }

    #[test]
    fn deframer_drops_oversized_blocks() {
        let mut d: Deframer<4> = Deframer::default();
        for b in [1, 2, 3, 4, 5, 6] {
            assert!(d.push(b).is_none());
        }
        assert!(d.push(0).is_none());
        assert_eq!(d.overflows, 1);
        d.push(9);
        assert_eq!(d.push(0), Some(&[9u8][..]));
    }
}

//! u-blox DDC (I²C) access and the GNSS start-up sequence (spec 10.1 `gnss`).
//!
//! u-blox 8 / M8 Receiver Description (UBX-13003221) §11.5 "DDC Port":
//! registers 0xFD/0xFE hold the number of bytes available (big-endian),
//! register 0xFF is the data stream; writes go straight to the device.
//! <https://www.u-blox.com/en/docs/UBX-13003221>

use beacon_core::ubx::{self, Port};

pub const REG_BYTES_AVAILABLE: u8 = 0xFD;
pub const REG_DATA_STREAM: u8 = 0xFF;

/// Bytes available from the 0xFD/0xFE register pair. 0xFFFF means "not ready".
pub fn bytes_available(regs: [u8; 2]) -> u16 {
    match u16::from_be_bytes(regs) {
        0xFFFF => 0,
        n => n,
    }
}

/// One configuration message and the (class, id) it must be ACKed for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConfigMsg {
    pub bytes: [u8; 28],
    pub len: usize,
    pub class: u8,
    pub id: u8,
}

impl ConfigMsg {
    pub fn as_slice(&self) -> &[u8] {
        self.bytes.get(..self.len).unwrap_or(&[])
    }
}

/// The start-up sequence: UBX-only on DDC, NAV-PVT every solution, 1 Hz.
pub fn startup_sequence() -> [ConfigMsg; 3] {
    let mut out = [ConfigMsg {
        bytes: [0; 28],
        len: 0,
        class: ubx::CLASS_CFG,
        id: 0,
    }; 3];
    let [prt, msg, rate] = &mut out;
    prt.len = ubx::cfg_prt(Port::I2c, &mut prt.bytes).unwrap_or(0);
    prt.id = ubx::ID_CFG_PRT;
    msg.len = ubx::cfg_msg(ubx::CLASS_NAV, ubx::ID_NAV_PVT, 1, &mut msg.bytes).unwrap_or(0);
    msg.id = ubx::ID_CFG_MSG;
    rate.len = ubx::cfg_rate(1000, &mut rate.bytes).unwrap_or(0);
    rate.id = ubx::ID_CFG_RATE;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn available_register() {
        assert_eq!(bytes_available([0x01, 0x02]), 258);
        assert_eq!(bytes_available([0xFF, 0xFF]), 0);
    }

    #[test]
    fn startup_messages_are_well_formed() {
        let seq = startup_sequence();
        assert_eq!(seq[0].len, 28); // CFG-PRT: 8 + 20
        assert_eq!(seq[1].len, 11);
        assert_eq!(seq[2].len, 14);
        for m in &seq {
            let mut p = ubx::UbxParser::default();
            let got = m
                .as_slice()
                .iter()
                .filter_map(|b| p.push(*b))
                .last()
                .unwrap();
            assert_eq!((got.class, got.id), (m.class, m.id));
        }
    }
}

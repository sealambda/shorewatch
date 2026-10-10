//! Hardware-independent modem logic (spec 8, 10.2): CONFIG validation, TX
//! admission, and SX1262 status decoding.

use beacon_core::duty::DutyLedger;
use beacon_core::modem_proto::{MAX_LORA_FRAME, RejectReason};
use beacon_core::params::RadioConfig;

use crate::rak4631::SX1262_MAX_DBM;

/// SX126x opcodes and IRQ bits (Semtech SX1261/2 datasheet §13; same values
/// as lora-phy 3.0.1 `sx126x/radio_kind_params.rs`).
pub const OP_GET_IRQ_STATUS: u8 = 0x12;
pub const OP_GET_PACKET_STATUS: u8 = 0x14;
pub const IRQ_RX_DONE: u16 = 0x0002;
pub const IRQ_HEADER_ERR: u16 = 0x0020;
pub const IRQ_CRC_ERR: u16 = 0x0040;

/// Private LoRa sync word (spec 5); lora-phy writes register value 0x1424.
pub const SYNC_WORD_PRIVATE: u8 = 0x12;
/// Public (LoRaWAN) sync word, register value 0x3444.
pub const SYNC_WORD_PUBLIC: u8 = 0x34;

/// Furthest ahead a `TX.tx_at_us` may be scheduled (ADR 0031).
pub const MAX_SCHEDULE_AHEAD_US: u64 = 5_000_000;

/// Whether a CONFIG can be applied. lora-phy fixes the sync word when the
/// radio is constructed and only knows 0x12 and 0x34, so v0 firmware accepts
/// only the private 0x12 of spec 5 (ADR 0031).
#[must_use]
pub fn config_ok(c: &RadioConfig) -> bool {
    c.is_valid()
        && c.sync_word == SYNC_WORD_PRIVATE
        && c.tx_power_dbm <= SX1262_MAX_DBM
        && c.tx_power_dbm >= -9
}

/// How many scheduled transmissions the modem holds at once.
pub const TX_QUEUE: usize = 4;
/// Minimum gap kept between two scheduled transmissions.
pub const TX_GUARD_US: u64 = 10_000;

/// A transmission already accepted: `(start_us, airtime_us)`.
pub type Scheduled = (u64, u32);

/// True when `[start, start + airtime + guard)` overlaps any scheduled TX.
#[must_use]
pub fn conflicts(start_us: u64, airtime_us: u32, scheduled: &[Option<Scheduled>]) -> bool {
    let end = start_us + u64::from(airtime_us) + TX_GUARD_US;
    scheduled.iter().flatten().any(|&(s, a)| {
        let e = s + u64::from(a) + TX_GUARD_US;
        start_us < e && s < end
    })
}

/// Decides whether a TX request is accepted and when it starts (µs, modem
/// clock). `scheduled` are the transmissions already queued; their airtime
/// counts against the duty-cycle budget too.
///
/// # Errors
///
/// The [`RejectReason`] for `TX_REJECTED`: `BadConfig` without a valid radio
/// configuration, for an empty or oversized frame or a start too far ahead;
/// `TooLate` for a start in the past; `Busy` when the queue is full or the
/// slot overlaps a queued transmission; `DutyCycle` when the budget is spent.
pub fn admit_tx<const N: usize>(
    now_us: u64,
    tx_at_us: u64,
    frame_len: usize,
    airtime_us: u32,
    scheduled: &[Option<Scheduled>],
    config_valid: bool,
    ledger: &DutyLedger<N>,
) -> Result<u64, RejectReason> {
    if !config_valid || frame_len == 0 || frame_len > MAX_LORA_FRAME {
        return Err(RejectReason::BadConfig);
    }
    let start = if tx_at_us == 0 { now_us } else { tx_at_us };
    if start < now_us {
        return Err(RejectReason::TooLate);
    }
    if start - now_us > MAX_SCHEDULE_AHEAD_US {
        return Err(RejectReason::BadConfig);
    }
    let full = scheduled.iter().all(Option::is_some);
    if full || conflicts(start, airtime_us, scheduled) {
        return Err(RejectReason::Busy);
    }
    let queued: u64 = scheduled.iter().flatten().map(|&(_, a)| u64::from(a)).sum();
    if !ledger.can_transmit(start, u64::from(airtime_us) + queued) {
        return Err(RejectReason::DutyCycle);
    }
    Ok(start)
}

/// What the modem learnt from SX1262 SPI responses during one reception.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RadioSnoop {
    /// OR of every IRQ status read since the last `reset`.
    pub irq: u16,
    /// The latest IRQ status read that carried `RxDone`: the verdict on the
    /// frame lora-phy just returned. A header error from an earlier, aborted
    /// reception (`HeaderErr` without `RxDone`) must not condemn it.
    pub rx_done_irq: Option<u16>,
    /// Packet RSSI ×10 dBm from the last `GetPacketStatus`.
    pub rssi_x10: i16,
    /// Packet SNR ×10 dB from the last `GetPacketStatus`.
    pub snr_x10: i16,
    pub have_packet_status: bool,
}

impl RadioSnoop {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Observes the data bytes returned for `opcode` (after the status byte).
    pub fn observe(&mut self, opcode: u8, data: &[u8]) {
        match (opcode, data) {
            (OP_GET_IRQ_STATUS, [hi, lo, ..]) => {
                let word = u16::from_be_bytes([*hi, *lo]);
                self.irq |= word;
                if word & IRQ_RX_DONE != 0 {
                    self.rx_done_irq = Some(word);
                }
            }
            // RssiPkt = -raw/2 dBm, SnrPkt = (raw as i8)/4 dB (datasheet §13.5.3).
            (OP_GET_PACKET_STATUS, [rssi, snr, ..]) => {
                self.rssi_x10 = -(i16::from(*rssi) * 5);
                let s = i16::from(snr.cast_signed()) * 10;
                self.snr_x10 = (s + if s >= 0 { 2 } else { -2 }) / 4;
                self.have_packet_status = true;
            }
            _ => {}
        }
    }

    /// The last reception completed with a valid CRC and header. Judged on
    /// the `RxDone` read when one was seen, else on every read (conservative).
    #[must_use]
    pub fn crc_ok(&self) -> bool {
        self.rx_done_irq.unwrap_or(self.irq) & (IRQ_CRC_ERR | IRQ_HEADER_ERR) == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ledger() -> DutyLedger {
        DutyLedger::hourly(100)
    }

    #[test]
    fn config_validation() {
        assert!(config_ok(&RadioConfig::station_v0()));
        let mut c = RadioConfig::station_v0();
        c.sync_word = 0x2B; // Meshtastic
        assert!(!config_ok(&c));
        c.sync_word = SYNC_WORD_PUBLIC; // LoRaWAN: not switchable at runtime
        assert!(!config_ok(&c));
        c = RadioConfig::station_v0();
        c.freq_hz = 868_100_000;
        assert!(!config_ok(&c));
        c = RadioConfig::station_v0();
        c.tx_power_dbm = 23;
        assert!(!config_ok(&c));
    }

    #[test]
    fn tx_admission_reasons() {
        let l = ledger();
        let none = [None; TX_QUEUE];
        let admit =
            |at, len, valid, l: &DutyLedger| admit_tx(1000, at, len, 51_456, &none, valid, l);
        assert_eq!(admit(0, 19, true, &l), Ok(1000));
        assert_eq!(admit(401_000, 19, true, &l), Ok(401_000));
        assert_eq!(admit(999, 19, true, &l), Err(RejectReason::TooLate));
        assert_eq!(admit(0, 19, false, &l), Err(RejectReason::BadConfig));
        assert_eq!(admit(0, 0, true, &l), Err(RejectReason::BadConfig));
        assert_eq!(admit(6_000_000, 19, true, &l), Err(RejectReason::BadConfig));
        let mut full = ledger();
        full.record(0, 360_000_000);
        assert_eq!(admit(0, 19, true, &full), Err(RejectReason::DutyCycle));
    }

    #[test]
    fn several_scheduled_seens_fit_unless_they_overlap() {
        let l = ledger();
        let mut q: [Option<Scheduled>; TX_QUEUE] = [None; TX_QUEUE];
        q[0] = Some((400_000, 51_456));
        // A second SEEN 200 ms later, for another tag, is fine.
        assert_eq!(admit_tx(0, 600_000, 19, 51_456, &q, true, &l), Ok(600_000));
        // Overlapping the first one is Busy.
        assert_eq!(
            admit_tx(0, 430_000, 19, 51_456, &q, true, &l),
            Err(RejectReason::Busy)
        );
        assert_eq!(
            admit_tx(0, 360_000, 19, 51_456, &q, true, &l),
            Err(RejectReason::Busy)
        );
        // A full queue is Busy.
        let full = [
            Some((1_000_000, 1)),
            Some((2_000_000, 1)),
            Some((3_000_000, 1)),
            Some((4_000_000, 1)),
        ];
        assert_eq!(
            admit_tx(0, 100_000, 19, 51_456, &full, true, &l),
            Err(RejectReason::Busy)
        );
        // Queued airtime counts towards the duty cycle.
        let mut nearly = ledger();
        nearly.record(0, 360_000_000 - 60_000);
        assert_eq!(
            admit_tx(0, 600_000, 19, 51_456, &[None; TX_QUEUE], true, &nearly),
            Ok(600_000)
        );
        assert_eq!(
            admit_tx(0, 600_000, 19, 51_456, &q, true, &nearly),
            Err(RejectReason::DutyCycle)
        );
    }

    #[test]
    fn snoop_decodes_status() {
        let mut s = RadioSnoop::default();
        s.observe(OP_GET_IRQ_STATUS, &[0x00, 0x02]);
        assert!(s.crc_ok());
        s.observe(OP_GET_IRQ_STATUS, &[0x00, 0x42]);
        assert!(!s.crc_ok());
        s.observe(OP_GET_PACKET_STATUS, &[221, (-30i8) as u8, 200]);
        assert_eq!(s.rssi_x10, -1105);
        assert_eq!(s.snr_x10, -75);
        s.reset();
        assert!(s.crc_ok() && !s.have_packet_status);
        s.observe(OP_GET_PACKET_STATUS, &[100, 37, 0]);
        assert_eq!((s.rssi_x10, s.snr_x10), (-500, 93));
    }

    #[test]
    fn header_error_does_not_condemn_the_next_frame() {
        // Continuous RX: a noise false-detect raises HeaderErr alone, lora-phy
        // clears it and keeps waiting, then a good frame raises RxDone.
        let mut s = RadioSnoop::default();
        s.observe(OP_GET_IRQ_STATUS, &[0x00, 0x20]);
        assert!(!s.crc_ok(), "no RxDone yet: judge every read");
        s.observe(OP_GET_IRQ_STATUS, &[0x00, 0x02]);
        assert!(s.crc_ok());
        // A CRC error arrives together with RxDone.
        s.reset();
        s.observe(OP_GET_IRQ_STATUS, &[0x00, 0x20]);
        s.observe(OP_GET_IRQ_STATUS, &[0x00, 0x42]);
        assert!(!s.crc_ok());
    }
}

//! An `SpiDevice` for the SX1262 that also records IRQ and packet status.
//!
//! lora-phy 3.0.1 logs `CRCError` but still returns the frame as received
//! (`sx126x/mod.rs`, `process_irq_event`), and reports RSSI/SNR rounded to
//! whole dB. The modem must forward only CRC-valid frames with RSSI/SNR ×10
//! (spec 8), so this device snoops the `GetIrqStatus` (0x12) and
//! `GetPacketStatus` (0x14) responses that lora-phy reads anyway (ADR 0031).
//! lora-phy issues them as `[Write(opcode), Read(status), Read(data)]`
//! (`interface.rs`, `read_with_status`).

use core::cell::Cell;

use embedded_hal::digital::OutputPin;
use embedded_hal::spi::{ErrorKind, ErrorType, Operation};
use embedded_hal_async::delay::DelayNs;
use embedded_hal_async::spi::{SpiBus, SpiDevice};

use crate::modem::RadioSnoop;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnoopError {
    Bus,
    ChipSelect,
}

impl embedded_hal::spi::Error for SnoopError {
    fn kind(&self) -> ErrorKind {
        ErrorKind::Other
    }
}

/// Exclusive SPI device with manual chip select, snooping into `snoop`.
pub struct SnoopSpi<'a, B, CS, D> {
    bus: B,
    cs: CS,
    delay: D,
    snoop: &'a Cell<RadioSnoop>,
    /// Set while a transaction runs. Still set at the start of the next one
    /// means the previous future was dropped mid-way (e.g. an RX cancelled by
    /// a scheduled TX), so NSS is first released to end that command.
    in_txn: bool,
}

impl<'a, B, CS, D> SnoopSpi<'a, B, CS, D> {
    pub fn new(bus: B, cs: CS, delay: D, snoop: &'a Cell<RadioSnoop>) -> Self {
        Self {
            bus,
            cs,
            delay,
            snoop,
            in_txn: false,
        }
    }
}

impl<B, CS, D> ErrorType for SnoopSpi<'_, B, CS, D> {
    type Error = SnoopError;
}

impl<B: SpiBus, CS: OutputPin, D: DelayNs> SpiDevice for SnoopSpi<'_, B, CS, D> {
    async fn transaction(&mut self, ops: &mut [Operation<'_, u8>]) -> Result<(), SnoopError> {
        if self.in_txn {
            self.cs.set_high().map_err(|_| SnoopError::ChipSelect)?;
            self.delay.delay_us(1).await;
        }
        self.in_txn = true;
        self.cs.set_low().map_err(|_| SnoopError::ChipSelect)?;
        let mut result = Ok(());
        for op in ops.iter_mut() {
            let r = match op {
                Operation::Read(buf) => self.bus.read(buf).await,
                Operation::Write(buf) => self.bus.write(buf).await,
                Operation::Transfer(r, w) => self.bus.transfer(r, w).await,
                Operation::TransferInPlace(buf) => self.bus.transfer_in_place(buf).await,
                Operation::DelayNs(ns) => match self.bus.flush().await {
                    Ok(()) => {
                        self.delay.delay_ns(*ns).await;
                        Ok(())
                    }
                    Err(e) => Err(e),
                },
            };
            if r.is_err() {
                result = Err(SnoopError::Bus);
                break;
            }
        }
        let flushed = self.bus.flush().await;
        self.cs.set_high().map_err(|_| SnoopError::ChipSelect)?;
        self.in_txn = false;
        result?;
        flushed.map_err(|_| SnoopError::Bus)?;
        if let [
            Operation::Write(w),
            Operation::Read(_status),
            Operation::Read(data),
        ] = ops
            && let Some(opcode) = w.first()
        {
            let mut s = self.snoop.get();
            s.observe(*opcode, data);
            self.snoop.set(s);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modem::{OP_GET_IRQ_STATUS, OP_GET_PACKET_STATUS};
    use core::convert::Infallible;

    /// Fake bus answering reads from a script.
    struct FakeBus {
        answers: Vec<u8>,
        writes: Vec<u8>,
    }

    impl ErrorType for FakeBus {
        type Error = Infallible;
    }

    #[expect(
        clippy::unused_async_trait_impl,
        reason = "SpiBus fixes these methods as async; the fake has nothing to await"
    )]
    impl SpiBus for FakeBus {
        async fn read(&mut self, words: &mut [u8]) -> Result<(), Infallible> {
            for w in words {
                *w = self.answers.remove(0);
            }
            Ok(())
        }
        async fn write(&mut self, words: &[u8]) -> Result<(), Infallible> {
            self.writes.extend_from_slice(words);
            Ok(())
        }
        async fn transfer(&mut self, r: &mut [u8], w: &[u8]) -> Result<(), Infallible> {
            self.write(w).await?;
            self.read(r).await
        }
        async fn transfer_in_place(&mut self, w: &mut [u8]) -> Result<(), Infallible> {
            self.read(w).await
        }
        async fn flush(&mut self) -> Result<(), Infallible> {
            Ok(())
        }
    }

    struct Pin(Vec<bool>);
    impl embedded_hal::digital::ErrorType for Pin {
        type Error = Infallible;
    }
    impl OutputPin for Pin {
        fn set_low(&mut self) -> Result<(), Infallible> {
            self.0.push(false);
            Ok(())
        }
        fn set_high(&mut self) -> Result<(), Infallible> {
            self.0.push(true);
            Ok(())
        }
    }

    struct NoDelay;
    impl DelayNs for NoDelay {
        async fn delay_ns(&mut self, _ns: u32) {}
    }

    #[test]
    fn snoops_irq_and_packet_status() {
        let cell = Cell::new(RadioSnoop::default());
        let bus = FakeBus {
            // status, irq hi, irq lo | status, rssi, snr, signal rssi
            answers: vec![0xA2, 0x00, 0x42, 0xA2, 221, (-30i8) as u8, 200],
            writes: vec![],
        };
        let mut dev = SnoopSpi::new(bus, Pin(vec![]), NoDelay, &cell);
        let mut status = [0u8];
        let mut irq = [0u8; 2];
        embassy_futures::block_on(dev.transaction(&mut [
            Operation::Write(&[OP_GET_IRQ_STATUS]),
            Operation::Read(&mut status),
            Operation::Read(&mut irq),
        ]))
        .unwrap();
        assert_eq!(irq, [0x00, 0x42]);
        let mut pkt = [0u8; 3];
        embassy_futures::block_on(dev.transaction(&mut [
            Operation::Write(&[OP_GET_PACKET_STATUS]),
            Operation::Read(&mut status),
            Operation::Read(&mut pkt),
        ]))
        .unwrap();
        let s = cell.get();
        assert!(!s.crc_ok(), "CRC error bit seen");
        assert_eq!((s.rssi_x10, s.snr_x10), (-1105, -75));
        assert_eq!(dev.cs.0, vec![false, true, false, true]);
    }
}

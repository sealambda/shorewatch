//! USB CDC-ACM transport for the spec 8 protocol.

use core::sync::atomic::Ordering;

use beacon_core::modem_proto::{
    self, Deframer, HostMsg, MAX_ENCODED, MAX_LORA_FRAME, MAX_RAW, ModemMsg, PROTOCOL_VERSION,
    RADIO_SX1262, RejectReason, Status,
};
use embassy_nrf::usb::Driver;
use embassy_nrf::usb::vbus_detect::HardwareVbusDetect;
use embassy_usb::UsbDevice;
use embassy_usb::class::cdc_acm::{ControlChanged, Receiver, Sender};
use fw_board::FW_VERSION;

use crate::shared::{self, CONFIG, OUT, RADIO_CMD, RadioCmd};

pub type UsbDriver = Driver<'static, HardwareVbusDetect>;

/// Full-speed bulk packet size.
pub const PACKET: usize = 64;

#[embassy_executor::task]
pub async fn usb_device(mut dev: UsbDevice<'static, UsbDriver>) -> ! {
    dev.run().await
}

/// Sends HELLO each time the host opens the port (DTR rises), so the host
/// re-sends CONFIG (spec 8, ADR 0031). USB enumeration alone is not an open:
/// the endpoint is enabled once per enumeration, while a host can close and
/// re-open the port many times. Output queued while the port was closed is
/// stale (old RX frames) and is dropped.
#[embassy_executor::task]
pub async fn usb_control(ctrl: ControlChanged<'static>) -> ! {
    let mut open = false;
    // p10: allow R2 -- embassy task: runs for the firmware's life; the watchdog bounds a stall
    loop {
        ctrl.control_changed().await;
        let dtr = ctrl.dtr();
        if dtr && !open {
            defmt::info!("host opened the port");
            OUT.clear();
            shared::send(&ModemMsg::Hello {
                protocol_version: PROTOCOL_VERSION,
                fw_version: FW_VERSION,
                radio_chip: RADIO_SX1262,
            });
        } else if !dtr && open {
            defmt::info!("host closed the port");
        }
        open = dtr;
    }
}

/// Reads host messages, answers `PING/GET_STATUS` directly and forwards
/// CONFIG/TX to the radio task.
#[embassy_executor::task]
pub async fn usb_reader(mut rx: Receiver<'static, UsbDriver>) -> ! {
    let mut pkt = [0u8; PACKET];
    // p10: allow R2 -- embassy task: runs for the firmware's life; the watchdog bounds a stall
    loop {
        rx.wait_connection().await;
        defmt::info!("usb configured");
        let mut deframer: Deframer = Deframer::default();
        // p10: allow R2 -- one USB connection; ends when the endpoint closes
        loop {
            let Ok(n) = rx.read_packet(&mut pkt).await else {
                break;
            };
            for &b in pkt.iter().take(n) {
                if let Some(block) = deframer.push(b) {
                    let mut copy = [0u8; MAX_ENCODED];
                    let len = block.len().min(MAX_ENCODED);
                    if let (Some(dst), Some(src)) = (copy.get_mut(..len), block.get(..len)) {
                        dst.copy_from_slice(src);
                        handle_block(dst);
                    }
                }
            }
        }
        defmt::info!("host disconnected");
    }
}

fn handle_block(block: &[u8]) {
    let mut scratch = [0u8; MAX_RAW + 4];
    let raw = match modem_proto::unframe(block, &mut scratch) {
        Ok(r) => r,
        Err(e) => {
            defmt::warn!("bad host frame: {}", defmt::Debug2Format(&e));
            shared::log(2, "bad host frame");
            return;
        }
    };
    match HostMsg::parse_raw(raw) {
        Ok(HostMsg::Ping { token }) => shared::send(&ModemMsg::Pong {
            token,
            modem_now_us: shared::now_us(),
        }),
        Ok(HostMsg::GetStatus) => shared::send(&ModemMsg::Status(Status {
            fw_version: FW_VERSION,
            uptime_s: shared::uptime_s(),
            duty_used_ms_last_hour: shared::DUTY_USED_MS.load(Ordering::Relaxed),
            rx_count: shared::RX_COUNT.load(Ordering::Relaxed),
            crc_error_count: shared::CRC_ERRORS.load(Ordering::Relaxed),
            config: CONFIG.lock(core::cell::Cell::get),
        })),
        Ok(HostMsg::Config(c)) => {
            if RADIO_CMD.try_send(RadioCmd::Config(c)).is_err() {
                shared::log(2, "radio busy, CONFIG dropped");
            }
        }
        Ok(HostMsg::Tx { tx_at_us, frame }) => {
            let mut buf = [0u8; MAX_LORA_FRAME];
            let len = frame.len().min(MAX_LORA_FRAME);
            if let (Some(dst), Some(src)) = (buf.get_mut(..len), frame.get(..len)) {
                dst.copy_from_slice(src);
            }
            let cmd = RadioCmd::Tx {
                tx_at_us,
                len,
                frame: buf,
            };
            if RADIO_CMD.try_send(cmd).is_err() {
                shared::send(&ModemMsg::TxRejected {
                    reason: RejectReason::Busy,
                });
            }
        }
        Err(e) => {
            defmt::warn!("bad host message: {}", defmt::Debug2Format(&e));
            shared::log(2, "bad host message");
        }
    }
}

/// Writes queued messages to the host in 64-byte packets.
#[embassy_executor::task]
pub async fn usb_writer(mut tx: Sender<'static, UsbDriver>) -> ! {
    // p10: allow R2 -- embassy task: runs for the firmware's life; the watchdog bounds a stall
    loop {
        tx.wait_connection().await;
        // p10: allow R2 -- one USB connection; ends when the endpoint closes
        loop {
            let w = OUT.receive().await;
            let bytes = w.buf.get(..w.len).unwrap_or(&[]);
            let mut failed = false;
            for chunk in bytes.chunks(PACKET) {
                if tx.write_packet(chunk).await.is_err() {
                    failed = true;
                    break;
                }
            }
            // A transfer that is an exact multiple of the packet size needs a
            // zero-length packet so the host sees its end.
            if !failed && !bytes.is_empty() && bytes.len().is_multiple_of(PACKET) {
                failed = tx.write_packet(&[]).await.is_err();
            }
            if failed {
                shared::DROPPED_OUT.fetch_add(1, Ordering::Relaxed);
                break;
            }
        }
    }
}

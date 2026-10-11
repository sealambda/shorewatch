//! USB provisioning console (spec 10.1, grammar in spec 10.3). Active only
//! while USB is connected: the USB peripheral is powered down without VBUS.

use core::fmt::Write;

use embassy_nrf::usb::Driver;
use embassy_nrf::usb::vbus_detect::HardwareVbusDetect;
use embassy_usb::UsbDevice;
use embassy_usb::class::cdc_acm::CdcAcmClass;
use fw_board::FW_VERSION;
use fw_board::console::{self, Command, HELP, Line, LineBuf, Outcome};
use fw_board::text::TextBuf;

use crate::shared::{RELOAD, STORAGE};
use crate::storage::StorageError;

pub type UsbDriver = Driver<'static, HardwareVbusDetect>;

#[embassy_executor::task]
pub async fn usb_device(mut dev: UsbDevice<'static, UsbDriver>) -> ! {
    dev.run().await
}

#[embassy_executor::task]
pub async fn console_task(mut class: CdcAcmClass<'static, UsbDriver>) -> ! {
    let mut pkt = [0u8; 64];
    // p10: allow R2 -- embassy task: runs for the firmware's life; the watchdog bounds a stall
    loop {
        class.wait_connection().await;
        let _ = write_all(&mut class, b"beacon tag console. Type help.\r\n").await;
        let mut lines = LineBuf::default();
        // p10: allow R2 -- one USB connection; ends when the host disconnects
        'conn: loop {
            let Ok(n) = class.read_packet(&mut pkt).await else {
                break 'conn;
            };
            for &b in pkt.iter().take(n) {
                let mut reply: TextBuf<640> = TextBuf::default();
                match lines.push(b) {
                    None => continue,
                    Some(Line::Invalid) => {
                        let _ = reply.write_str("err line too long or not UTF-8\r\n");
                    }
                    Some(Line::Text(text)) => handle_line(text, &mut reply).await,
                }
                if write_all(&mut class, reply.as_bytes()).await.is_err() {
                    break 'conn;
                }
            }
        }
    }
}

async fn handle_line(text: &str, reply: &mut TextBuf<640>) {
    let cmd = match console::parse_line(text) {
        Ok(c) => c,
        Err(e) => {
            let _ = write!(reply, "err {}\r\n", e.as_str());
            return;
        }
    };
    if cmd == Command::Off {
        // Soft off (ADR 0057). The console runs over USB, so the tag is docked.
        #[cfg(feature = "board-rev-a")]
        {
            let _ = reply.write_str("ok off\r\n");
            crate::power::SHUTDOWN.signal(());
        }
        #[cfg(feature = "board-wisblock")]
        let _ = reply.write_str("err soft off needs the rev A board\r\n");
        return;
    }
    if cmd == Command::Help {
        let _ = reply.write_str(HELP);
        let _ = reply.write_str("ok\r\n");
        return;
    }
    let mut guard = STORAGE.lock().await;
    let Some(storage) = guard.as_mut() else {
        let _ = reply.write_str("err storage unavailable\r\n");
        return;
    };
    // A corrupt or newer-version config record must not lock the console:
    // start from an unprovisioned config so re-provisioning over USB can
    // overwrite it (the alternative is an SWD chip erase). The separate
    // `seq_reserved` record is untouched (ADR 0033).
    let (mut cfg, unreadable) = match storage.load_config().await {
        Ok(c) => (c, false),
        Err(StorageError::Corrupt) => (fw_board::config::Provisioned::default(), true),
        Err(_) => {
            let _ = reply.write_str("err flash read failed\r\n");
            return;
        }
    };
    if unreadable {
        let _ = reply
            .write_str("warn stored config UNREADABLE: set id, key, profile and zones again\r\n");
    }
    let old_key = cfg.key;
    match console::apply(cmd, &mut cfg) {
        Outcome::Unchanged => {
            let seq = storage.load_seq_reserved().await.ok();
            let _ = console::write_show(reply, &cfg, seq, FW_VERSION);
            if seq.is_none() {
                let _ = reply.write_str("seq_reserved UNREADABLE (tag stays silent)\r\n");
            }
            let _ = reply.write_str("ok\r\n");
        }
        Outcome::Rejected(why) => {
            let _ = write!(reply, "err {why}\r\n");
        }
        Outcome::Changed => match storage.save_config(&cfg).await {
            Ok(()) => {
                // A new key starts a new sequence space (6.5: "never reused
                // under one key"). Only an unreadable record is reset, so
                // re-entering a key never rewinds a working counter (ADR 0033).
                if cfg.key != old_key && storage.load_seq_reserved().await.is_err() {
                    if storage.save_seq_reserved(0).await.is_ok() {
                        let _ = reply.write_str("seq_reserved reset for the new key\r\n");
                    } else {
                        let _ = reply.write_str("err flash write failed\r\n");
                        return;
                    }
                }
                drop(guard);
                RELOAD.signal(());
                let _ = reply.write_str("ok\r\n");
            }
            Err(_) => {
                let _ = reply.write_str("err flash write failed\r\n");
            }
        },
    }
}

async fn write_all(
    class: &mut CdcAcmClass<'static, UsbDriver>,
    bytes: &[u8],
) -> Result<(), embassy_usb::driver::EndpointError> {
    for chunk in bytes.chunks(64) {
        class.write_packet(chunk).await?;
    }
    if !bytes.is_empty() && bytes.len().is_multiple_of(64) {
        class.write_packet(&[]).await?;
    }
    Ok(())
}

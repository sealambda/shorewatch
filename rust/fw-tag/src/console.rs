//! USB provisioning console (spec 10.1, grammar in spec 10.3). Active only
//! while USB is connected: the USB peripheral is powered down without VBUS.

use core::fmt::Write;

use embassy_futures::select::{Either, Either3, select, select3};
use embassy_nrf::usb::Driver;
use embassy_nrf::usb::vbus_detect::HardwareVbusDetect;
use embassy_time::{Duration, Instant, Timer};
use embassy_usb::UsbDevice;
use embassy_usb::class::cdc_acm::{CdcAcmClass, ControlChanged, Sender};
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

const BANNER: &[u8] = b"beacon tag console. Type help.\r\n";

/// Wait after the host opens the port before sending the banner. Until the
/// program sets raw mode, the host tty echoes what it receives, and an echoed
/// banner arrives as the start of the next command line (ADR 0126).
const BANNER_DELAY: Duration = Duration::from_millis(100);

/// One console session per port open (spec 10.3, ADR 0126). DTR rising or
/// falling starts a fresh line, so bytes from an earlier program never prefix
/// the next command. A host that never asserts DTR still gets answers, only
/// no banner.
#[embassy_executor::task]
pub async fn console_task(class: CdcAcmClass<'static, UsbDriver>) -> ! {
    let (mut tx, mut rx, ctl) = class.split_with_control();
    let mut pkt = [0u8; 64];
    // p10: allow R2 -- embassy task: runs for the firmware's life; the watchdog bounds a stall
    loop {
        rx.wait_connection().await;
        let mut lines = LineBuf::default();
        let mut open = ctl.dtr();
        let mut banner_at = open.then(|| Instant::now() + BANNER_DELAY);
        // p10: allow R2 -- one USB connection; ends when the host disconnects
        'conn: loop {
            let banner = async {
                match banner_at {
                    Some(at) => Timer::at(at).await,
                    None => core::future::pending().await,
                }
            };
            match select3(rx.read_packet(&mut pkt), ctl.control_changed(), banner).await {
                Either3::First(Err(_)) => break 'conn,
                Either3::First(Ok(n)) => {
                    // The host spoke first, as a script does: no banner.
                    banner_at = None;
                    for &b in pkt.iter().take(n) {
                        let mut reply: TextBuf<640> = TextBuf::default();
                        match lines.push(b) {
                            None => continue,
                            Some(Line::Invalid) => {
                                let _ = reply.write_str("err line too long or not UTF-8\r\n");
                            }
                            Some(Line::Text(text)) => handle_line(text, &mut reply).await,
                        }
                        match send(&mut tx, &ctl, open, reply.as_bytes()).await {
                            Sent::Done => {}
                            Sent::Closed => {
                                open = false;
                                lines = LineBuf::default();
                                break;
                            }
                            Sent::Disconnected => break 'conn,
                        }
                    }
                }
                Either3::Second(()) => {
                    let dtr = ctl.dtr();
                    if dtr != open {
                        open = dtr;
                        lines = LineBuf::default();
                        banner_at = open.then(|| Instant::now() + BANNER_DELAY);
                    }
                }
                Either3::Third(()) => {
                    banner_at = None;
                    match send(&mut tx, &ctl, open, BANNER).await {
                        Sent::Done => {}
                        Sent::Closed => open = false,
                        Sent::Disconnected => break 'conn,
                    }
                }
            }
        }
    }
}

enum Sent {
    Done,
    /// The host closed the port mid-write and the rest was dropped.
    Closed,
    Disconnected,
}

/// Writes `bytes`, dropping them if the host closes an open port meanwhile.
/// Nothing reads a closed port, so the write would otherwise wait for the next
/// program to open it, which would then get a stale reply first.
async fn send(
    tx: &mut Sender<'static, UsbDriver>,
    ctl: &ControlChanged<'static>,
    open: bool,
    bytes: &[u8],
) -> Sent {
    let closed = async {
        if !open {
            return core::future::pending().await;
        }
        // p10: allow R2 -- ends when DTR falls; the select drops it with the write
        loop {
            ctl.control_changed().await;
            if !ctl.dtr() {
                return;
            }
        }
    };
    match select(write_all(tx, bytes), closed).await {
        Either::First(Ok(())) => Sent::Done,
        Either::First(Err(_)) => Sent::Disconnected,
        Either::Second(()) => Sent::Closed,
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
        #[cfg(feature = "board-rev-b")]
        {
            let _ = reply.write_str("ok off\r\n");
            crate::power::SHUTDOWN.signal(());
        }
        #[cfg(feature = "board-wisblock")]
        let _ = reply.write_str("err soft off needs the rev B board\r\n");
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
    tx: &mut Sender<'static, UsbDriver>,
    bytes: &[u8],
) -> Result<(), embassy_usb::driver::EndpointError> {
    for chunk in bytes.chunks(64) {
        tx.write_packet(chunk).await?;
    }
    if !bytes.is_empty() && bytes.len().is_multiple_of(64) {
        tx.write_packet(&[]).await?;
    }
    Ok(())
}

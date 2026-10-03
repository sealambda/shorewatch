//! Queues and shared state between the tag tasks.

use core::sync::atomic::{AtomicU32, Ordering};

use beacon_core::frame::FrameBuf;
use beacon_core::state::{Pattern, Press};
use beacon_core::tag::Fix;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_sync::mutex::Mutex;
use embassy_sync::signal::Signal;

use crate::storage::Storage;

/// Largest received frame handed to `TagApp` (SEEN is 19 bytes).
pub const MAX_RX: usize = 32;

/// Hardware events for the application task (owned form of `tag::Event`).
pub enum AppEvent {
    Fix(Fix),
    NoFix,
    Impact {
        g: u8,
    },
    Button(Press),
    Battery {
        percent: u8,
    },
    Rx {
        len: usize,
        buf: [u8; MAX_RX],
        rssi_dbm_x10: i16,
        snr_db_x10: i16,
    },
    TxDone {
        end_ms: u64,
    },
}

pub static APP_EVENTS: Channel<CriticalSectionRawMutex, AppEvent, 16> = Channel::new();

/// Commands for the radio task.
pub enum RadioCmd {
    Transmit { frame: FrameBuf },
    OpenRx { from_ms: u64, until_ms: u64 },
}

pub static RADIO_CMD: Channel<CriticalSectionRawMutex, RadioCmd, 4> = Channel::new();

pub static BUZZ: Channel<CriticalSectionRawMutex, Pattern, 4> = Channel::new();

/// The console changed the provisioned configuration: reload `TagApp`.
pub static RELOAD: Signal<CriticalSectionRawMutex, ()> = Signal::new();

/// Impact threshold (g) for the IMU task, set from the sport profile.
pub static IMU_THRESHOLD: Signal<CriticalSectionRawMutex, u8> = Signal::new();

/// Flash storage, shared by the application and the console.
pub static STORAGE: Mutex<CriticalSectionRawMutex, Option<Storage>> = Mutex::new(None);

/// Posts an event, dropping it (with a log) if the application is behind.
pub fn post(ev: AppEvent) {
    if APP_EVENTS.try_send(ev).is_err() {
        defmt::warn!("app event queue full, event dropped");
    }
}

/// Current time on the `beacon_core` millisecond time base.
pub fn now_ms() -> u64 {
    embassy_time::Instant::now().as_millis()
}

/// Uptime second of the application loop's last iteration; the watchdog is
/// fed only while this stays fresh.
pub static APP_ALIVE_S: AtomicU32 = AtomicU32::new(0);

pub fn uptime_s() -> u32 {
    u32::try_from(embassy_time::Instant::now().as_secs()).unwrap_or(u32::MAX)
}

pub fn app_alive() {
    APP_ALIVE_S.store(uptime_s(), Ordering::Relaxed);
}

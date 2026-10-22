//! Queues and shared state between the tag tasks.

use core::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};

use beacon_core::frame::FrameBuf;
use beacon_core::state::{Pattern, Press};
use beacon_core::tag::Fix;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_sync::mutex::Mutex;
use embassy_sync::signal::Signal;

use crate::storage::Storage;

/// Largest received frame handed to `TagApp`: a RELAY of distress, 39
/// bytes (6.7). Anything longer is not a v0 frame.
pub const MAX_RX: usize = beacon_core::frame::MAX_FRAME_LEN;

/// Hardware events for the application task (owned form of `tag::Event`).
pub enum AppEvent {
    Fix(Fix),
    NoFix,
    Impact {
        g: u8,
    },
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

/// SOS button presses, kept apart from `APP_EVENTS`: a press is emitted once
/// (`Hold3s` raises SOS), so it must not be dropped behind GNSS or IMU traffic,
/// and the app reads this queue first. The button task never blocks on it, so a
/// late sample cannot merge two presses into one long hold (ADR 0039 #3).
pub static BUTTON: Channel<CriticalSectionRawMutex, Press, 4> = Channel::new();

/// Commands for the radio task.
pub enum RadioCmd {
    /// `fix`: the tag's own `fix_valid` when the frame was built, for the
    /// status LED (spec 10.8).
    Transmit {
        frame: FrameBuf,
        fix: bool,
    },
    OpenRx {
        from_ms: u64,
        until_ms: u64,
    },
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

/// Posts a button press. Four presses queue while the application is behind.
pub fn post_press(p: Press) {
    if BUTTON.try_send(p).is_err() {
        defmt::error!("button queue full, press dropped");
    }
}

/// Current time on the `beacon_core` millisecond time base.
pub fn now_ms() -> u64 {
    embassy_time::Instant::now().as_millis()
}

/// Uptime in milliseconds, wrapping every 49.7 days: ages are taken with
/// `wrapping_sub`, so they stay right across the wrap.
fn now_ms_u32() -> u32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "deliberate wrap; only differences are used"
    )]
    let t = now_ms() as u32;
    t
}

/// When the application loop last iterated; the watchdog is fed only while
/// this stays fresh (spec 10.6).
static APP_ALIVE_MS: AtomicU32 = AtomicU32::new(0);

/// The application loop has iterated at least once since boot. `APP_ALIVE_MS`
/// starts at 0, so its age alone looks fresh for the first seconds.
static APP_ITERATED: AtomicBool = AtomicBool::new(false);

pub fn app_alive() {
    APP_ALIVE_MS.store(now_ms_u32(), Ordering::Relaxed);
    APP_ITERATED.store(true, Ordering::Relaxed);
}

/// The application loop has iterated in the last `limit_ms` (and at all).
pub fn app_iterated_within(limit_ms: u32) -> bool {
    APP_ITERATED.load(Ordering::Relaxed) && app_alive_age_ms() < limit_ms
}

/// Milliseconds since the application loop last iterated.
pub fn app_alive_age_ms() -> u32 {
    now_ms_u32().wrapping_sub(APP_ALIVE_MS.load(Ordering::Relaxed))
}

/// A sensor the profile needs is missing or stalled (ADR 0129).
#[derive(Clone, Copy, defmt::Format)]
#[repr(u8)]
pub enum Sensor {
    Accelerometer = 1 << 0,
    /// Silent through a re-configuration (10.6).
    Gnss = 1 << 1,
}

/// One bit per `Sensor`: while any is set, frames carry `sensor_fault` and
/// the status LED shows the fault pattern.
static SENSOR_FAULTS: AtomicU8 = AtomicU8::new(0);

pub fn set_sensor_fault(sensor: Sensor, on: bool) {
    let bit = sensor as u8;
    let old = if on {
        SENSOR_FAULTS.fetch_or(bit, Ordering::Relaxed)
    } else {
        SENSOR_FAULTS.fetch_and(!bit, Ordering::Relaxed)
    };
    if (old & bit != 0) != on {
        defmt::warn!("sensor fault {}: {}", sensor, on);
    }
    crate::led::set_fault(crate::led::Fault::Sensor, sensor_fault());
}

pub fn sensor_fault() -> bool {
    SENSOR_FAULTS.load(Ordering::Relaxed) != 0
}

/// The SX1262 has initialised once since boot: a trial image needs it
/// before it confirms itself (spec 10.7).
static RADIO_READY: AtomicBool = AtomicBool::new(false);

pub fn set_radio_ready() {
    RADIO_READY.store(true, Ordering::Relaxed);
}

pub fn radio_ready() -> bool {
    RADIO_READY.load(Ordering::Relaxed)
}

/// When a task started its current operation, and whether it has one.
pub struct Busy {
    busy: AtomicBool,
    since_ms: AtomicU32,
}

impl Busy {
    const fn new() -> Self {
        Self {
            busy: AtomicBool::new(false),
            since_ms: AtomicU32::new(0),
        }
    }

    pub fn start(&self) {
        self.since_ms.store(now_ms_u32(), Ordering::Relaxed);
        self.busy.store(true, Ordering::Relaxed);
    }

    pub fn end(&self) {
        self.busy.store(false, Ordering::Relaxed);
    }

    /// Milliseconds the current operation has run; `None` while idle.
    pub fn age_ms(&self) -> Option<u32> {
        self.busy
            .load(Ordering::Relaxed)
            .then(|| now_ms_u32().wrapping_sub(self.since_ms.load(Ordering::Relaxed)))
    }
}

/// The radio's current operation (spec 10.6, ADR 0039 #2). Waiting for a
/// command is idle, not stalled.
pub static RADIO_OP: Busy = Busy::new();

/// The accelerometer's current I2C transaction. A stall is logged, never
/// reset: the watchdog does not cover the I2C sensors (spec 10.6, ADR 0034).
/// Waiting for INT1 is idle.
pub static IMU_OP: Busy = Busy::new();

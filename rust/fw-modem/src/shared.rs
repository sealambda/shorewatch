//! State and queues shared between the modem tasks.

use core::cell::Cell;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use beacon_core::modem_proto::{MAX_ENCODED, MAX_LORA_FRAME, ModemMsg};
use beacon_core::params::RadioConfig;
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_time::Instant;

/// One encoded modem → host message (COBS block plus 0x00).
pub struct Wire {
    pub buf: [u8; MAX_ENCODED],
    pub len: usize,
}

/// Messages waiting for the USB writer.
pub static OUT: Channel<CriticalSectionRawMutex, Wire, 8> = Channel::new();

/// Requests from the host for the radio task. The TX variant carries the
/// frame inline: no allocator, and the queue holds only four.
#[allow(clippy::large_enum_variant)]
pub enum RadioCmd {
    Config(RadioConfig),
    Tx {
        tx_at_us: u64,
        len: usize,
        frame: [u8; MAX_LORA_FRAME],
    },
}

pub static RADIO_CMD: Channel<CriticalSectionRawMutex, RadioCmd, 4> = Channel::new();

/// LED activity requests.
#[derive(Clone, Copy, defmt::Format)]
pub enum Led {
    Rx,
    TxStart,
    TxEnd,
}

pub static LED: Channel<CriticalSectionRawMutex, Led, 4> = Channel::new();

pub static RX_COUNT: AtomicU32 = AtomicU32::new(0);
pub static CRC_ERRORS: AtomicU32 = AtomicU32::new(0);
pub static DUTY_USED_MS: AtomicU32 = AtomicU32::new(0);
pub static DROPPED_OUT: AtomicU32 = AtomicU32::new(0);
/// Uptime second of the radio task's last proof of life (watchdog).
pub static HEARTBEAT_S: AtomicU32 = AtomicU32::new(0);

/// The configuration the radio currently runs.
pub static CONFIG: Mutex<CriticalSectionRawMutex, Cell<RadioConfig>> =
    Mutex::new(Cell::new(RadioConfig::station_v0()));

/// Modem clock: µs since boot (spec 8).
pub fn now_us() -> u64 {
    Instant::now().as_micros()
}

pub fn uptime_s() -> u32 {
    u32::try_from(Instant::now().as_secs()).unwrap_or(u32::MAX)
}

/// The radio has shown progress once since boot: a trial image needs it
/// before it confirms itself (spec 10.7).
pub static RADIO_ALIVE: AtomicBool = AtomicBool::new(false);

pub fn heartbeat() {
    HEARTBEAT_S.store(uptime_s(), Ordering::Relaxed);
    RADIO_ALIVE.store(true, Ordering::Relaxed);
}

/// Encodes and queues a message for the host; drops it if the queue is
/// full (host not reading) and counts the drop.
pub fn send(msg: &ModemMsg<'_>) {
    let mut w = Wire {
        buf: [0; MAX_ENCODED],
        len: 0,
    };
    match msg.encode(&mut w.buf) {
        Ok(n) => {
            w.len = n;
            if OUT.try_send(w).is_err() {
                DROPPED_OUT.fetch_add(1, Ordering::Relaxed);
            }
        }
        Err(e) => defmt::warn!("encode failed: {}", defmt::Debug2Format(&e)),
    }
}

/// Sends a LOG message to the host (level 0 debug … 3 error).
pub fn log(level: u8, text: &str) {
    send(&ModemMsg::Log { level, text });
}

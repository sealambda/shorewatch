//! Status LED and, on the kit, the blue debug LED (spec 10.8, ADR 0127).
//! What to show is decided by `fw_board::led`; this module owns the pins.
//! Every signal here is non-blocking: a full queue drops the flash, never
//! the caller's work.

use core::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use beacon_core::params::FirmwareParams;
use embassy_futures::select::{Either, select};
use embassy_nrf::gpio::Output;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_sync::signal::Signal;
use embassy_time::Timer;
use fw_board::led::{self, Hold, Request};

use crate::board::LED_ACTIVE_LOW;

/// A reason the tag cannot do its job; any one holds the fault pattern.
#[derive(Clone, Copy)]
#[repr(u8)]
pub enum Fault {
    /// Not provisioned, or its storage is unreadable (7.5, 10.6).
    NotReady = 1 << 0,
    /// No solution from the receiver for `GNSS_SILENCE` (10.1).
    GnssSilent = 1 << 1,
    /// The SX1262 failed; the watchdog resets the tag shortly (10.6).
    Radio = 1 << 2,
    /// A sensor the profile needs is missing or stalled, the GNSS included
    /// (10.6, ADR 0129).
    Sensor = 1 << 3,
}

static FAULTS: AtomicU8 = AtomicU8::new(0);
static CHARGING: AtomicBool = AtomicBool::new(false);
static TEST_MODE: AtomicBool = AtomicBool::new(false);

static STATUS: Channel<CriticalSectionRawMutex, Request, 4> = Channel::new();
/// The hold changed: the status task re-reads it at once.
static CHANGED: Signal<CriticalSectionRawMutex, ()> = Signal::new();

pub fn set_fault(f: Fault, on: bool) {
    let bit = f as u8;
    let old = if on {
        FAULTS.fetch_or(bit, Ordering::Relaxed)
    } else {
        FAULTS.fetch_and(!bit, Ordering::Relaxed)
    };
    if (old & bit != 0) != on {
        CHANGED.signal(());
    }
}

/// Rev B: CHG says charging.
#[cfg_attr(feature = "board-wisblock", allow(dead_code))]
pub fn set_charging(on: bool) {
    if CHARGING.swap(on, Ordering::Relaxed) != on {
        CHANGED.signal(());
    }
}

pub fn set_test_mode(on: bool) {
    TEST_MODE.store(on, Ordering::Relaxed);
}

fn hold() -> Hold {
    Hold {
        fault: FAULTS.load(Ordering::Relaxed) != 0,
        charging: CHARGING.load(Ordering::Relaxed),
        // The kit shows heard packets on its blue LED instead.
        show_heard: cfg!(feature = "board-rev-b") && TEST_MODE.load(Ordering::Relaxed),
    }
}

/// A frame left the radio; `fix` is the tag's own `fix_valid`.
pub fn frame_sent(fix: bool) {
    let _ = STATUS.try_send(Request::Frame { fix });
}

/// A CRC-valid packet was heard.
pub fn heard() {
    #[cfg(feature = "board-wisblock")]
    let _ = DEBUG.try_send(DebugLed::Heard);
    #[cfg(feature = "board-rev-b")]
    let _ = STATUS.try_send(Request::Heard);
}

/// The SX1262 starts (`true`) or ends a transmission. Kit only.
pub fn transmitting(on: bool) {
    #[cfg(feature = "board-wisblock")]
    let _ = DEBUG.try_send(DebugLed::Tx(on));
    #[cfg(feature = "board-rev-b")]
    let _ = on;
}

fn set(pin: &mut Output<'static>, on: bool) {
    if on == LED_ACTIVE_LOW {
        pin.set_low();
    } else {
        pin.set_high();
    }
}

/// `n` flashes, each followed by a gap, so back-to-back patterns stay apart.
async fn flash(pin: &mut Output<'static>, n: u8, p: &FirmwareParams) {
    for _ in 0..n {
        set(pin, true);
        Timer::after_millis(p.led_flash.as_millis()).await;
        set(pin, false);
        Timer::after_millis(p.led_gap.as_millis()).await;
    }
}

/// The status LED: rev B's LED, the kit's green.
#[embassy_executor::task]
pub async fn status_task(mut pin: Output<'static>) -> ! {
    let p = FirmwareParams::v0();
    // p10: allow R2 -- embassy task: runs for the firmware's life; the watchdog bounds a stall
    loop {
        let h = hold();
        if h.fault {
            flash(&mut pin, p.led_fault_flashes, &p).await;
            let _ = select(
                Timer::after_millis(p.led_fault_period.as_millis()),
                CHANGED.wait(),
            )
            .await;
            // Frames sent meanwhile are not shown (spec 10.8).
            while STATUS.try_receive().is_ok() {}
            continue;
        }
        set(&mut pin, h.steady_on());
        if let Either::First(req) = select(STATUS.receive(), CHANGED.wait()).await {
            flash(&mut pin, led::flashes(req, hold()), &p).await;
        }
    }
}

#[cfg(feature = "board-wisblock")]
enum DebugLed {
    Tx(bool),
    Heard,
}

#[cfg(feature = "board-wisblock")]
static DEBUG: Channel<CriticalSectionRawMutex, DebugLed, 8> = Channel::new();

/// The kit's blue LED: on while transmitting, a flash per packet heard, as
/// the modem's LEDs (10.2).
#[cfg(feature = "board-wisblock")]
#[embassy_executor::task]
pub async fn debug_task(mut pin: Output<'static>) -> ! {
    let p = FirmwareParams::v0();
    // p10: allow R2 -- embassy task: runs for the firmware's life; the watchdog bounds a stall
    loop {
        match DEBUG.receive().await {
            DebugLed::Tx(on) => set(&mut pin, on),
            DebugLed::Heard => flash(&mut pin, 1, &p).await,
        }
    }
}

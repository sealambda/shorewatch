//! The firmwares' half of the bootloader ABI (spec 10.7, ADR 0102): the
//! hand-off, the trial's confirmation, the DFU runtime interface and the
//! shared watchdog configuration. `fw-boot` is the other half.

use core::sync::atomic::{AtomicBool, Ordering};

use beacon_core::fwimage::{self, handoff};
use embassy_nrf::pac;
use embassy_nrf::wdt::{self, HaltConfig, SleepConfig};
use embassy_time::{Duration, Timer};
use embassy_usb::class::dfu::app_mode::{self, DfuState};
use embassy_usb::class::dfu::consts::DfuAttributes;
use embassy_usb::driver::Driver;
use embassy_usb::{Builder, Handler};
use embedded_storage::nor_flash::NorFlash;

use crate::rak4631::{WDT_PAUSE_ON_DEBUG_HALT, WDT_RUN_IN_SLEEP, WDT_TIMEOUT_TICKS};

/// What the bootloader said about this boot.
#[derive(Clone, Copy, Debug, defmt::Format)]
pub struct Handoff {
    /// Just installed and not confirmed: any reset before the confirmation
    /// reverts to the previous image.
    pub trial: bool,
    /// The previous trial did not confirm and was reverted.
    pub rolled_back: bool,
}

/// Reads the bootloader's GPREGRET code and clears it. Call once, early.
#[must_use]
pub fn take_handoff() -> Handoff {
    let v = pac::POWER.gpregret().read().gpregret();
    pac::POWER.gpregret().write(|w| w.set_gpregret(0));
    Handoff {
        trial: v == handoff::TRIAL,
        rolled_back: v == handoff::ROLLED_BACK,
    }
}

/// VBUS is present: the unit is docked.
#[must_use]
pub fn vbus() -> bool {
    pac::POWER.usbregstatus().read().vbusdetect()
}

/// The watchdog configuration the bootloader started (`rak4631::WDT_*`).
/// `Watchdog::try_new` must be given exactly this.
#[must_use]
pub fn watchdog_config() -> wdt::Config {
    let mut c = wdt::Config::default();
    c.timeout_ticks = WDT_TIMEOUT_TICKS;
    c.action_during_debug_halt = if WDT_PAUSE_ON_DEBUG_HALT {
        HaltConfig::Pause
    } else {
        HaltConfig::Run
    };
    c.action_during_sleep = if WDT_RUN_IN_SLEEP {
        SleepConfig::Run
    } else {
        SleepConfig::Pause
    };
    c
}

/// Set while this image is on trial; a trial refuses DFU detach.
pub static TRIAL_PENDING: AtomicBool = AtomicBool::new(false);
/// A USB host has configured the device.
pub static USB_CONFIGURED: AtomicBool = AtomicBool::new(false);

/// Tracks whether a host has configured the device.
pub struct UsbState;

impl Handler for UsbState {
    fn configured(&mut self, configured: bool) {
        USB_CONFIGURED.store(configured, Ordering::Relaxed);
    }
    fn reset(&mut self) {
        USB_CONFIGURED.store(false, Ordering::Relaxed);
    }
}

/// `DFU_DETACH` from the host: ask the bootloader for DFU mode (GPREGRET) and
/// reset, unless this image is still on trial.
pub struct Detach;

impl app_mode::Handler for Detach {
    fn enter_dfu(&mut self) {
        if TRIAL_PENDING.load(Ordering::Relaxed) {
            defmt::warn!("DFU detach refused: this image is on trial");
            return;
        }
        defmt::info!("DFU detach: resetting into the bootloader");
        pac::POWER
            .gpregret()
            .write(|w| w.set_gpregret(handoff::ENTER_DFU));
        cortex_m::peripheral::SCB::sys_reset();
    }
}

/// The state of the DFU runtime interface: will-detach, so the device resets
/// itself on `DFU_DETACH`.
#[must_use]
pub fn dfu_runtime_state() -> DfuState<Detach> {
    DfuState::new(
        Detach,
        DfuAttributes::CAN_DOWNLOAD | DfuAttributes::WILL_DETACH,
        Duration::from_millis(1000),
    )
}

/// Adds the DFU runtime interface (spec 10.7) and the configured-state
/// tracking to a firmware's USB device. The device must be composite with
/// IADs (`composite_with_iads`, class EF/02/01), next to its CDC port.
pub fn add_usb<'d, D: Driver<'d>>(
    builder: &mut Builder<'d, D>,
    dfu: &'d mut DfuState<Detach>,
    usb_state: &'d mut UsbState,
) {
    app_mode::usb_dfu(builder, dfu, |_| {});
    builder.handler(usb_state);
}

/// Writes the confirmation token for `version` to the CONFIRM page.
///
/// # Errors
///
/// The flash erase or write failed.
pub fn write_confirmation<F: NorFlash>(confirm: &mut F, version: u32) -> Result<(), F::Error> {
    confirm.erase(0, fwimage::layout::PAGE)?;
    confirm.write(0, &fwimage::confirm_token(version))
}

/// Spec 10.7, confirmation: on a trial, writes the token once `healthy()`
/// holds and, if the unit was docked at boot, a host has configured USB.
/// Checks once a second; returns when there is nothing (left) to do.
pub async fn supervise_trial<F: NorFlash>(
    mut confirm: F,
    version: u32,
    handoff: Handoff,
    docked_at_boot: bool,
    healthy: impl Fn() -> bool,
) {
    if handoff.rolled_back {
        defmt::warn!("the last update did not confirm and was rolled back");
    }
    if !handoff.trial {
        return;
    }
    TRIAL_PENDING.store(true, Ordering::Relaxed);
    defmt::info!(
        "image on trial (docked {}): confirming once healthy",
        docked_at_boot
    );
    // p10: allow R2 -- ends at the confirmation; until then a reset reverts the image
    loop {
        Timer::after_secs(1).await;
        let usb_ok = !docked_at_boot || USB_CONFIGURED.load(Ordering::Relaxed);
        if healthy() && usb_ok {
            match write_confirmation(&mut confirm, version) {
                Ok(()) => {
                    TRIAL_PENDING.store(false, Ordering::Relaxed);
                    defmt::info!("image confirmed");
                    return;
                }
                Err(e) => defmt::error!("confirmation write failed: {}", defmt::Debug2Format(&e)),
            }
        }
    }
}

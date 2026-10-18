//! Each board's way into DFU mode without the application (spec 10.7). The
//! gestures are frozen once units ship.

use beacon_core::params::BootParams;

use crate::hw::{self, ResetReason};

/// Tag: SOS held while USB is plugged in (a power-on or a wake from soft off
/// by VBUS), for `BootParams::recovery_hold`. A wake by the button (ADR
/// 0057) never qualifies, so the rider's 3 s wake hold is not delayed.
#[cfg(any(feature = "target-tag-wisblock", feature = "target-tag-rev-b"))]
pub fn requested(
    reason: ResetReason,
    button: embassy_nrf::Peri<'static, embassy_nrf::peripherals::P0_31>,
) -> bool {
    use embassy_nrf::gpio::{Input, Pull};
    if !(reason.power_on() || reason.vbus) || !hw::vbus_settled() {
        return false;
    }
    // SOS: P0.31 to ground, pulled up (fw_board::rak4631::SOS_BUTTON, rev B
    // the same pin). Dropping the input disconnects the pin again.
    let sos = Input::new(button, Pull::Up);
    hw::delay_ms(5);
    let hold_ms = BootParams::v0().recovery_hold.as_millis();
    let mut elapsed_ms = 0u64;
    // p10: allow R2 -- bounded by the hold time
    while elapsed_ms < hold_ms {
        if sos.is_high() {
            return false;
        }
        hw::delay_ms(10);
        elapsed_ms = elapsed_ms.saturating_add(10);
    }
    defmt::info!("SOS held while plugged in: DFU mode");
    true
}

/// Modem: RESET pressed twice within `BootParams::double_tap_window`. The
/// first press leaves a marker in a RAM word only the bootloader uses; RAM
/// keeps it through a pin reset (procedure 11 checks it).
#[cfg(feature = "target-modem")]
pub fn requested(reason: ResetReason) -> bool {
    const ARMED: u32 = 0xB007_DF00;
    let armed = tap_marker() == ARMED;
    set_tap_marker(0);
    if !reason.pin {
        return false;
    }
    if armed {
        defmt::info!("RESET pressed twice: DFU mode");
        return true;
    }
    set_tap_marker(ARMED);
    hw::delay_ms(BootParams::v0().double_tap_window.as_millis());
    set_tap_marker(0);
    false
}

#[cfg(feature = "target-modem")]
#[expect(
    unsafe_code,
    reason = "a RAM word that cortex-m-rt leaves uninitialised"
)]
#[unsafe(link_section = ".uninit.DOUBLE_TAP")]
static mut DOUBLE_TAP: core::mem::MaybeUninit<u32> = core::mem::MaybeUninit::uninit();

#[cfg(feature = "target-modem")]
#[expect(unsafe_code, reason = "a RAM word that survives a pin reset")]
fn tap_marker() -> u32 {
    // SAFETY: single-threaded bootloader; any bit pattern is a valid u32.
    unsafe {
        core::ptr::addr_of!(DOUBLE_TAP)
            .cast::<u32>()
            .read_volatile()
    }
}

#[cfg(feature = "target-modem")]
#[expect(unsafe_code, reason = "a RAM word that survives a pin reset")]
fn set_tap_marker(v: u32) {
    // SAFETY: single-threaded bootloader.
    unsafe {
        core::ptr::addr_of_mut!(DOUBLE_TAP)
            .cast::<u32>()
            .write_volatile(v);
    }
}

//! The few registers the bootloader touches (spec 10.7, ADR 0102). Nothing
//! here starts a clock or enables an interrupt: the application's `init`
//! must find the chip as a reset leaves it, apart from the watchdog.
//!
//! [NRF-PS]: nRF52840 Product Specification v1.8
//! (<https://docs.nordicsemi.com/bundle/ps_nrf52840/page/keyfeatures_html5.html>).

use embassy_nrf::nvmc::Nvmc;
use embassy_nrf::pac;
use embassy_nrf::wdt::{self, HaltConfig, SleepConfig, Watchdog, WatchdogHandle};
use embassy_nrf::{Peri, peripherals};
use embedded_storage::nor_flash::{ErrorType, NorFlash, ReadNorFlash};
use fw_board::rak4631::{
    WDT_HANDLES, WDT_PAUSE_ON_DEBUG_HALT, WDT_RUN_IN_SLEEP, WDT_TIMEOUT_TICKS,
};

/// POWER.RESETREAS ([NRF-PS] 5.3.7.11). Read, never cleared here: the
/// application reads and clears it (spec 10.6), and the bits accumulate
/// until then.
#[derive(Clone, Copy, defmt::Format)]
pub struct ResetReason {
    pub raw: u32,
    /// The RESET pin.
    #[cfg_attr(not(feature = "target-modem"), allow(dead_code))]
    pub pin: bool,
    /// Woken from System OFF by VBUS rising.
    #[cfg_attr(feature = "target-modem", allow(dead_code))]
    pub vbus: bool,
}

impl ResetReason {
    /// No bit set: a power-on or a brownout.
    #[cfg(any(feature = "target-tag-wisblock", feature = "target-tag-rev-b"))]
    pub fn power_on(self) -> bool {
        self.raw == 0
    }
}

pub fn reset_reason() -> ResetReason {
    let r = pac::POWER.resetreas().read();
    ResetReason {
        raw: r.0,
        pin: r.resetpin(),
        vbus: r.vbus(),
    }
}

/// Reads GPREGRET, then clears it. GPREGRET survives a soft reset ([NRF-PS]
/// POWER, retained registers): a firmware's DFU request arrives here.
pub fn take_gpregret() -> u8 {
    let v = pac::POWER.gpregret().read().gpregret();
    set_gpregret(0);
    v
}

/// The hand-off to the application (`beacon_core::fwimage::handoff`).
pub fn set_gpregret(v: u8) {
    pac::POWER.gpregret().write(|w| w.set_gpregret(v));
}

/// VBUS is present (POWER.USBREGSTATUS.VBUSDETECT).
pub fn vbus() -> bool {
    pac::POWER.usbregstatus().read().vbusdetect()
}

/// VBUS is present, giving VBUSDETECT `BootParams::vbus_settle` to settle
/// after a reset (spec 10.7 step 7): read at once, it can miss a plugged-in
/// USB. Waits only while VBUS is not detected.
pub fn vbus_settled() -> bool {
    let settle_ms = beacon_core::params::BootParams::v0()
        .vbus_settle
        .as_millis();
    let mut waited_ms = 0u64;
    // p10: allow R2 -- bounded by `vbus_settle`
    loop {
        if vbus() {
            if waited_ms > 0 {
                defmt::info!("VBUS detected after {=u64} ms", waited_ms);
            }
            return true;
        }
        if waited_ms >= settle_ms {
            return false;
        }
        delay_ms(1);
        waited_ms = waited_ms.saturating_add(1);
    }
}

/// UICR words and APPROTECT.DISABLE ([NRF-PS] 4.5 UICR, 6.1 APPROTECT), with
/// the addresses and values embassy-nrf 0.11 uses (`lib.rs`, `consts`).
const UICR_APPROTECT: *mut u32 = 0x1000_1208 as *mut u32;
const UICR_PSELRESET1: *mut u32 = 0x1000_1200 as *mut u32;
const UICR_PSELRESET2: *mut u32 = 0x1000_1204 as *mut u32;
#[cfg(feature = "target-tag-wisblock")]
const UICR_NFCPINS: *mut u32 = 0x1000_120C as *mut u32;
const UICR_REGOUT0: *mut u32 = 0x1000_1304 as *mut u32;
const APPROTECT_DISABLE: *mut u32 = 0x4000_0558 as *mut u32;
#[cfg(not(feature = "debug-lock"))]
const HW_DISABLED: u32 = 0x5A;
#[cfg(feature = "debug-lock")]
const ENABLED: u32 = 0;
/// REGOUT0 = 3.3 V (`Reg0Voltage::_3V3`, ADR 0035), in its low 3 bits.
const REGOUT0_3V3: u32 = 5;
/// The RESET pin, P0.18 (embassy-nrf `chip::RESET_PIN`; both firmwares keep it).
const RESET_PIN: u32 = 18;
/// From build code F, APPROTECT is also enabled by hardware after every reset
/// until firmware writes APPROTECT.DISABLE ([NRF-PS] "hardware and software
/// controlled access port protection").
const SW_APPROTECT_FROM_BUILD: u8 = b'F';

/// The build-code letter of FICR.INFO.VARIANT, e.g. `F` in "AAF0".
pub fn build_code() -> u8 {
    let [_, code, _, _] = pac::FICR.info().variant().read().to_le_bytes();
    code
}

/// APPROTECT.DISABLE = `SwDisabled`: the debug port opens until the next reset.
#[cfg(not(feature = "debug-lock"))]
#[expect(unsafe_code, reason = "APPROTECT.DISABLE is a valid register")]
fn sw_unlock() {
    // SAFETY: a word-aligned peripheral register; writing 0x5A only unlocks
    // the debug port until the next reset.
    unsafe { APPROTECT_DISABLE.write_volatile(0x5A) }
}

/// Writes `value` (under `mask`) to a UICR word; true if it was written.
#[expect(
    unsafe_code,
    reason = "every caller passes one of the UICR words above"
)]
fn uicr(address: *mut u32, value: u32, mask: u32) -> bool {
    // SAFETY: `address` is a UICR register (the constants above).
    match unsafe { embassy_nrf::uicr_write_masked(address, value, mask) } {
        embassy_nrf::WriteResult::Written => true,
        embassy_nrf::WriteResult::Noop => false,
        embassy_nrf::WriteResult::Failed => {
            defmt::warn!(
                "UICR word at {=u32:x} holds another value: only an ERASEALL changes it",
                address as u32
            );
            false
        }
    }
}

/// Spec 10.7 step 2: the bootloader writes every UICR word the firmwares'
/// `init` would, so `init` never resets a trial image before it confirms
/// (a reset during the trial reverts it). A UICR write takes effect after a
/// reset, so the bootloader resets once if it wrote anything.
pub fn apply_uicr() {
    let mut written = false;
    written |= uicr(UICR_REGOUT0, REGOUT0_3V3, 0b111);
    written |= uicr(UICR_PSELRESET1, RESET_PIN, 0xFFFF_FFFF);
    written |= uicr(UICR_PSELRESET2, RESET_PIN, 0xFFFF_FFFF);
    // The reference kit's buzzer is on P0.09 (NFC1); rev B keeps the
    // default (`fw-tag` feature `board-wisblock`, spec 21.7).
    #[cfg(feature = "target-tag-wisblock")]
    {
        written |= uicr(UICR_NFCPINS, 0, 1);
    }
    #[cfg(not(feature = "debug-lock"))]
    {
        if build_code() >= SW_APPROTECT_FROM_BUILD {
            written |= uicr(UICR_APPROTECT, HW_DISABLED, 0xFFFF_FFFF);
            sw_unlock();
        }
    }
    #[cfg(feature = "debug-lock")]
    {
        let _ = (APPROTECT_DISABLE, SW_APPROTECT_FROM_BUILD);
        written |= uicr(UICR_APPROTECT, ENABLED, 0xFFFF_FFFF);
    }
    if written {
        defmt::info!("UICR written: reset");
        cortex_m::peripheral::SCB::sys_reset();
    }
}

/// Spec 10.7 step 3: the firmwares' watchdog configuration
/// (`fw_board::rak4631::WDT_*`). A watchdog already running with another
/// configuration cannot be changed: wait for it to reset the chip.
pub fn start_watchdog(wdt: Peri<'static, peripherals::WDT>) {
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
    if Watchdog::try_new::<_, WDT_HANDLES>(wdt, c).is_err() {
        defmt::warn!("watchdog running with another configuration: waiting for its reset");
        // p10: allow R2 -- ends when the running watchdog resets the chip
        loop {
            cortex_m::asm::wfe();
        }
    }
}

/// Feeds the watchdog's reload register 0.
pub fn pet() {
    #[expect(unsafe_code, reason = "the watchdog runs with one reload register")]
    // SAFETY: a write to RR[0]; the watchdog was started with one handle and
    // nothing else uses it.
    let mut h = unsafe { WatchdogHandle::steal::<peripherals::WDT>(0) };
    h.pet();
}

/// Busy-waits `ms` milliseconds on the 64 MHz HFINT clock, feeding the
/// watchdog every millisecond.
pub fn delay_ms(ms: u64) {
    // p10: allow R2 -- bounded by `ms`
    for _ in 0..ms {
        pet();
        cortex_m::asm::delay(64_000);
    }
}

/// The internal flash, feeding the watchdog on every operation and on every
/// page of an erase: a swap runs for seconds.
pub struct PettingFlash(pub Nvmc<'static>);

impl ErrorType for PettingFlash {
    type Error = <Nvmc<'static> as ErrorType>::Error;
}

impl ReadNorFlash for PettingFlash {
    const READ_SIZE: usize = <Nvmc<'static> as ReadNorFlash>::READ_SIZE;
    fn read(&mut self, offset: u32, bytes: &mut [u8]) -> Result<(), Self::Error> {
        pet();
        self.0.read(offset, bytes)
    }
    fn capacity(&self) -> usize {
        self.0.capacity()
    }
}

impl NorFlash for PettingFlash {
    const WRITE_SIZE: usize = <Nvmc<'static> as NorFlash>::WRITE_SIZE;
    const ERASE_SIZE: usize = <Nvmc<'static> as NorFlash>::ERASE_SIZE;
    fn erase(&mut self, from: u32, to: u32) -> Result<(), Self::Error> {
        let mut page = from;
        // p10: allow R2 -- bounded: one page per pass up to `to`
        while page < to {
            pet();
            let next = page
                .saturating_add(beacon_core::fwimage::layout::PAGE)
                .min(to);
            self.0.erase(page, next)?;
            page = next;
        }
        Ok(())
    }
    fn write(&mut self, offset: u32, bytes: &[u8]) -> Result<(), Self::Error> {
        pet();
        self.0.write(offset, bytes)
    }
}

/// Spec 10.7: block writes and erases to BOOT, STATE and ACTIVE until the
/// next reset (ACL region 0, [NRF-PS] 6.2 ACL).
pub fn protect_flash() {
    use pac::acl::vals::{Read, Write};
    let r = pac::ACL.acl(0);
    r.addr()
        .write_value(beacon_core::fwimage::layout::BOOT_START);
    r.size()
        .write_value(beacon_core::fwimage::layout::PROTECTED_END);
    r.perm().write(|w| {
        w.set_write(Write::Disable);
        w.set_read(Read::Enable);
    });
}

/// Starts HFXO, which USB needs; DFU mode only (it ends in a reset).
pub fn start_hfxo() {
    let c = pac::CLOCK;
    c.events_hfclkstarted().write_value(0);
    c.tasks_hfclkstart().write_value(1);
    // p10: allow R2 -- the crystal starts in about 0.36 ms ([NRF-PS] CLOCK); the watchdog bounds it
    while c.events_hfclkstarted().read() == 0 {}
}

/// System OFF: the chip wakes, through a reset, when VBUS rises ([NRF-PS]
/// POWER, System OFF mode).
pub fn system_off() -> ! {
    pac::POWER.systemoff().write(|w| w.set_systemoff(true));
    // Under a debugger System OFF is only emulated; the watchdog resets.
    // p10: allow R2 -- never reached on hardware without a debugger
    loop {
        cortex_m::asm::wfe();
    }
}

/// Runs the application at `addr`: VTOR, stack pointer, reset vector.
#[expect(unsafe_code, reason = "hands the core to the application")]
pub fn jump(addr: u32) -> ! {
    // SAFETY: `addr` holds a vector table that passed `vectors_ok`; no
    // interrupt is enabled and nothing here runs after the jump.
    unsafe {
        let p = cortex_m::Peripherals::steal();
        p.SCB.vtor.write(addr);
        cortex_m::asm::bootload(addr as *const u32)
    }
}

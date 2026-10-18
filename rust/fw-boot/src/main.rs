//! `fw-boot`: the bootloader in front of `fw-tag` and `fw-modem` (spec 10.7,
//! ADR 0102).
//!
//! Boot sequence (spec 10.7):
//! 1. read RESETREAS (kept) and GPREGRET (cleared);
//! 2. UICR: the firmwares' REGOUT0, PSELRESET and NFCPINS, and debug access,
//!    open (dev) or locked (`debug-lock`);
//! 3. the watchdog, with the firmwares' configuration;
//! 4. a trial's confirmation token turns into a confirmed STATE;
//! 5. a DFU request: the firmware's, or the board's gesture;
//! 6. swap or revert (embassy-boot);
//! 7. DFU mode, if requested with VBUS and no trial pending, or if ACTIVE
//!    holds no valid image;
//! 8. hand-off in GPREGRET, writes to BOOT, STATE and ACTIVE blocked, jump.
#![no_std]
#![no_main]

#[cfg(not(any(
    all(
        feature = "target-tag-wisblock",
        not(feature = "target-tag-rev-b"),
        not(feature = "target-modem")
    ),
    all(
        feature = "target-tag-rev-b",
        not(feature = "target-tag-wisblock"),
        not(feature = "target-modem")
    ),
    all(
        feature = "target-modem",
        not(feature = "target-tag-wisblock"),
        not(feature = "target-tag-rev-b")
    ),
)))]
compile_error!("select exactly one target: target-tag-wisblock, target-tag-rev-b or target-modem");

mod dfu;
mod hw;
mod recovery;

use core::cell::RefCell;

use beacon_core::fwimage::{self, ImageInfo, Target, handoff, layout};
use defmt_rtt as _;
use embassy_boot::{AlignedBuffer, BlockingFirmwareState, BootLoader, BootLoaderConfig, State};
use embassy_embedded_hal::flash::partition::BlockingPartition;
use embassy_nrf::nvmc::Nvmc;
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::NoopRawMutex;
use embedded_storage::nor_flash::{NorFlash, ReadNorFlash};

include!(concat!(env!("OUT_DIR"), "/keys.rs"));

#[cfg(feature = "target-tag-wisblock")]
const TARGET: Target = Target::TagWisblock;
#[cfg(feature = "target-tag-rev-b")]
const TARGET: Target = Target::TagRevB;
#[cfg(feature = "target-modem")]
const TARGET: Target = Target::Modem;

type Flash = Mutex<NoopRawMutex, RefCell<hw::PettingFlash>>;
type Part<'a> = BlockingPartition<'a, NoopRawMutex, hw::PettingFlash>;

fn part(flash: &Flash, start: u32, end: u32) -> Part<'_> {
    BlockingPartition::new(flash, start, end.saturating_sub(start))
}

fn read<const N: usize>(flash: &Flash, addr: u32) -> Option<[u8; N]> {
    let mut b = [0u8; N];
    flash.lock(|f| f.borrow_mut().read(addr, &mut b)).ok()?;
    Some(b)
}

/// The image info in ACTIVE, if it is one of this target's images.
fn installed(flash: &Flash) -> Option<ImageInfo> {
    let info = ImageInfo::parse(&read(
        flash,
        layout::ACTIVE_START.saturating_add(fwimage::INFO_OFFSET),
    )?)
    .ok()?;
    (info.target == TARGET).then_some(info)
}

/// ACTIVE starts with a plausible vector table.
fn active_runnable(flash: &Flash) -> bool {
    read::<8>(flash, layout::ACTIVE_START).is_some_and(|[s0, s1, s2, s3, r0, r1, r2, r3]| {
        fwimage::vectors_ok(
            u32::from_le_bytes([s0, s1, s2, s3]),
            u32::from_le_bytes([r0, r1, r2, r3]),
            layout::ACTIVE_LEN,
        )
    })
}

/// Step 4: a trial that wrote `RBOK` ‖ its version to CONFIRM becomes the
/// confirmed image. Any other content of CONFIRM is erased.
fn apply_confirmation(flash: &Flash) {
    let Some(token) = read::<{ fwimage::CONFIRM_LEN }>(flash, layout::CONFIRM_START) else {
        return;
    };
    if token == [0xFF; fwimage::CONFIRM_LEN] {
        return;
    }
    let mut aligned = AlignedBuffer([0u8; 4]);
    let mut state = BlockingFirmwareState::new(
        part(flash, layout::STATE_START, layout::STATE_END),
        &mut aligned.0,
    );
    let trial = matches!(state.get_state(), Ok(State::Swap));
    let version = installed(flash).map(|i| i.version);
    if trial && version.is_some_and(|v| token == fwimage::confirm_token(v)) {
        match state.mark_booted() {
            Ok(()) => defmt::info!("trial confirmed"),
            Err(e) => defmt::error!("confirm: {}", e),
        }
    }
    let erased = flash.lock(|f| {
        f.borrow_mut()
            .erase(layout::CONFIRM_START, layout::CONFIRM_END)
    });
    if erased.is_err() {
        defmt::error!("CONFIRM erase failed");
    }
}

#[cortex_m_rt::entry]
fn main() -> ! {
    #[expect(
        unsafe_code,
        reason = "the bootloader takes the peripherals without `init`"
    )]
    // SAFETY: nothing else runs; `init` is avoided on purpose so the jump
    // leaves clocks, UICR and interrupts as a reset does (ADR 0102).
    let p = unsafe { embassy_nrf::Peripherals::steal() };
    let reason = hw::reset_reason();
    let request = hw::take_gpregret();
    defmt::info!(
        "fw-boot {} build {=u8:a} reason {=u32:x} gpregret {=u8:x}",
        TARGET.name(),
        hw::build_code(),
        reason.raw,
        request
    );
    hw::apply_uicr();
    hw::start_watchdog(p.WDT);

    let flash: Flash = Mutex::new(RefCell::new(hw::PettingFlash(Nvmc::new(p.NVMC))));
    apply_confirmation(&flash);

    #[cfg(any(feature = "target-tag-wisblock", feature = "target-tag-rev-b"))]
    let gesture = recovery::requested(reason, p.P0_31);
    #[cfg(feature = "target-modem")]
    let gesture = recovery::requested(reason);
    let dfu_requested = request == handoff::ENTER_DFU || gesture;

    let mut buf = AlignedBuffer([0u8; layout::PAGE as usize]);
    let mut boot = BootLoader::new(BootLoaderConfig {
        active: part(&flash, layout::ACTIVE_START, layout::ACTIVE_END),
        dfu: part(&flash, layout::DFU_START, layout::DFU_END),
        state: part(&flash, layout::STATE_START, layout::STATE_END),
    });
    let before = boot.read_state(&mut buf.0).unwrap_or(State::Boot);
    if let Err(e) = boot.prepare_boot(&mut buf.0) {
        // A swap resumes at the next boot; meanwhile run what ACTIVE holds.
        defmt::error!("swap failed: {}", e);
    }
    let after = boot.read_state(&mut buf.0).unwrap_or(State::Boot);
    let trial = before == State::Swap && after == State::Swap;
    let rolled_back = before == State::Swap && after == State::Revert;
    if trial {
        defmt::info!("new image on trial");
    }
    if rolled_back {
        defmt::warn!("trial did not confirm: rolled back");
    }

    let runnable = active_runnable(&flash);
    if ((dfu_requested && !trial) || !runnable) && hw::vbus_settled() {
        let min_version = installed(&flash).map_or(0, |i| i.version);
        dfu::run(&flash, p.USBD, p.TIMER0, min_version);
    }
    if !runnable {
        defmt::error!("no valid image: off until USB is plugged in");
        hw::system_off();
    }

    hw::set_gpregret(if trial {
        handoff::TRIAL
    } else if rolled_back {
        handoff::ROLLED_BACK
    } else {
        0
    });
    hw::protect_flash();
    hw::jump(layout::ACTIVE_START)
}

/// Logs and resets: every path through the bootloader is safe to restart.
#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    defmt::error!("panic: {}", defmt::Display2Format(info));
    cortex_m::peripheral::SCB::sys_reset()
}

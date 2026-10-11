//! DFU mode (spec 10.7): USB DFU 1.1, download only. Blocks go to DFU; the
//! finished file is checked in full before STATE is marked for a swap. The
//! mode always ends in a reset, never a jump, so it may start HFXO and enable
//! the USB interrupts.

use core::sync::atomic::{AtomicBool, Ordering};

use beacon_core::fwimage::{self, Expect, ImageError, ReadError, Source, layout};
use beacon_core::params::BootParams;
use embassy_boot::{
    AlignedBuffer, BlockingFirmwareUpdater, FirmwareUpdaterConfig, FirmwareUpdaterError,
};
use embassy_futures::select::{Either, select};
use embassy_nrf::timer::{Frequency, Timer};
use embassy_nrf::usb::Driver;
use embassy_nrf::usb::vbus_detect::HardwareVbusDetect;
use embassy_nrf::{Peri, bind_interrupts, peripherals, usb as nrf_usb};
use embassy_usb::class::dfu::consts::{DfuAttributes, Status};
use embassy_usb::class::dfu::dfu_mode::{self, DfuState, Handler};
use embassy_usb::{Builder, Config};
use embedded_storage::nor_flash::NorFlash;

use crate::hw;
use crate::{Flash, Part, TARGET, TRUSTED_KEYS};

bind_interrupts!(struct Irqs {
    USBD => nrf_usb::InterruptHandler<peripherals::USBD>;
    CLOCK_POWER => nrf_usb::vbus_detect::InterruptHandler;
});

/// The firmwares' VID:PID (ADR 0031), so `dfu-util -d 1209:0001` finds both modes.
const USB_VID: u16 = 0x1209;
const USB_PID: u16 = 0x0001;
/// `wTransferSize`: one flash page per block.
const BLOCK: usize = 4096;

/// Set on every DFU request the handler sees; the idle timeout restarts.
static ACTIVITY: AtomicBool = AtomicBool::new(false);

struct Download<'a> {
    updater: BlockingFirmwareUpdater<'a, Part<'a>, Part<'a>>,
    confirm: Part<'a>,
    expect: Expect,
    len: u32,
    pad: AlignedBuffer<BLOCK>,
}

/// Reads the downloaded file back from DFU.
struct DfuSource<'u, 'a>(&'u mut BlockingFirmwareUpdater<'a, Part<'a>, Part<'a>>);

impl Source for DfuSource<'_, '_> {
    fn read(&mut self, offset: u32, buf: &mut [u8]) -> Result<(), ReadError> {
        self.0.read_dfu(offset, buf).map_err(|_| ReadError)
    }
}

fn write_status(e: &FirmwareUpdaterError) -> Status {
    defmt::error!("DFU write: {}", e);
    Status::ErrWrite
}

impl Handler for Download<'_> {
    fn start(&mut self) -> Result<(), Status> {
        ACTIVITY.store(true, Ordering::Relaxed);
        defmt::info!("download started");
        self.len = 0;
        Ok(())
    }

    fn write(&mut self, data: &[u8]) -> Result<(), Status> {
        ACTIVITY.store(true, Ordering::Relaxed);
        let n = u32::try_from(data.len()).map_err(|_| Status::ErrAddress)?;
        let end = self.len.checked_add(n).ok_or(Status::ErrAddress)?;
        // The DFU partition's last page is the swap's scratch page: a file
        // may fill ACTIVE, no more.
        if end > layout::ACTIVE_LEN {
            return Err(Status::ErrAddress);
        }
        // Only the last block may be short; pad it to the flash write size.
        let padded = data.len().next_multiple_of(4);
        let buf = self.pad.0.get_mut(..padded).ok_or(Status::ErrAddress)?;
        buf.fill(0xFF);
        buf.get_mut(..data.len())
            .ok_or(Status::ErrAddress)?
            .copy_from_slice(data);
        let at = usize::try_from(self.len).map_err(|_| Status::ErrAddress)?;
        self.updater
            .write_firmware(at, buf)
            .map_err(|e| write_status(&e))?;
        self.len = end;
        Ok(())
    }

    fn finish(&mut self) -> Result<(), Status> {
        ACTIVITY.store(true, Ordering::Relaxed);
        let info = fwimage::verify(
            &mut DfuSource(&mut self.updater),
            self.len,
            self.expect,
            &TRUSTED_KEYS,
        )
        .map_err(|e| {
            defmt::error!("image refused: {}", e.as_str());
            match e {
                ImageError::Target => Status::ErrTarget,
                ImageError::Read => Status::ErrWrite,
                _ => Status::ErrFile,
            }
        })?;
        // A token left from an older image must not confirm the new trial.
        self.confirm
            .erase(0, layout::PAGE)
            .map_err(|_| Status::ErrWrite)?;
        self.updater.mark_updated().map_err(|e| write_status(&e))?;
        defmt::info!(
            "accepted {} {:x}: swapping at the reset",
            info.target.name(),
            info.version
        );
        Ok(())
    }

    fn system_reset(&mut self) {
        cortex_m::peripheral::SCB::sys_reset();
    }
}

/// Why DFU mode ended without a download.
#[derive(defmt::Format)]
enum Exit {
    Unplugged,
    Idle,
}

async fn supervise(timer: &Timer<'_>) -> Exit {
    let idle_limit_us = BootParams::v0()
        .dfu_idle_timeout
        .as_millis()
        .saturating_mul(1000);
    let mut idle_us = 0u64;
    let mut last = timer.cc(0).capture();
    // p10: allow R2 -- ends on unplug or the idle timeout; the watchdog is fed here
    loop {
        hw::pet();
        if !hw::vbus() {
            return Exit::Unplugged;
        }
        let now = timer.cc(0).capture();
        idle_us = idle_us.saturating_add(u64::from(now.wrapping_sub(last)));
        last = now;
        if ACTIVITY.swap(false, Ordering::Relaxed) {
            idle_us = 0;
        }
        if idle_us > idle_limit_us {
            return Exit::Idle;
        }
        embassy_futures::yield_now().await;
    }
}

/// Runs DFU mode until a download is accepted (the handler resets), VBUS
/// goes, or the idle timeout; then resets.
pub fn run(
    flash: &Flash,
    usbd: Peri<'static, peripherals::USBD>,
    timer0: Peri<'static, peripherals::TIMER0>,
    min_version: u32,
) -> ! {
    defmt::info!("DFU mode, installed version {:x}", min_version);
    hw::start_hfxo();
    let timer = Timer::new(timer0);
    timer.set_frequency(Frequency::F1MHz);
    timer.start();

    let mut aligned = AlignedBuffer([0u8; 4]);
    let updater = BlockingFirmwareUpdater::new(
        FirmwareUpdaterConfig {
            dfu: crate::part(flash, layout::DFU_START, layout::DFU_END),
            state: crate::part(flash, layout::STATE_START, layout::STATE_END),
        },
        &mut aligned.0,
    );
    let download = Download {
        updater,
        confirm: crate::part(flash, layout::CONFIRM_START, layout::CONFIRM_END),
        expect: Expect {
            target: TARGET,
            min_version,
        },
        len: 0,
        pad: AlignedBuffer([0; BLOCK]),
    };

    // Declared before the builder, which borrows it for its whole life.
    let mut state = DfuState::new(
        download,
        DfuAttributes::CAN_DOWNLOAD | DfuAttributes::WILL_DETACH,
    );
    let driver = Driver::new(usbd, Irqs, HardwareVbusDetect::new(Irqs));
    let mut config = Config::new(USB_VID, USB_PID);
    config.manufacturer = Some("beacon");
    config.product = Some(match TARGET {
        fwimage::Target::Modem => "beacon modem bootloader",
        _ => "beacon tag bootloader",
    });
    config.serial_number = Some(TARGET.name());
    config.max_power = 100;
    let mut config_desc = [0u8; 256];
    let mut bos_desc = [0u8; 256];
    let mut msos_desc = [0u8; 0];
    let mut control_buf = [0u8; BLOCK];
    let mut builder = Builder::new(
        driver,
        config,
        &mut config_desc,
        &mut bos_desc,
        &mut msos_desc,
        &mut control_buf,
    );
    dfu_mode::usb_dfu(&mut builder, &mut state, BLOCK, |_| {});
    let mut usb = builder.build();

    match embassy_futures::block_on(select(usb.run(), supervise(&timer))) {
        Either::First(never) => never,
        Either::Second(exit) => {
            defmt::info!("DFU mode ends: {}", exit);
            cortex_m::peripheral::SCB::sys_reset()
        }
    }
}

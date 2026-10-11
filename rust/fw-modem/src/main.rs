//! Dumb LoRa modem for the RAK4631 (spec 8, 10.2).
//!
//! USB CDC-ACM to the host, continuous RX forwarding every CRC-valid frame
//! with RSSI/SNR, scheduled TX against the µs modem clock, a 10% rolling-hour
//! duty-cycle ledger, a status LED and a hardware watchdog. Pins and their
//! sources: `fw_board::rak4631`.
#![no_std]
#![no_main]

mod radio;
mod shared;
mod usb;

use core::sync::atomic::Ordering;

use core::cell::RefCell;
use embassy_executor::Spawner;
use embassy_nrf::config::{Config, Debug, HfclkSource, LfclkSource, Reg0Voltage};
use embassy_nrf::gpio::{Input, Level, Output, OutputDrive, Pull};
use embassy_nrf::usb::Driver;
use embassy_nrf::usb::vbus_detect::HardwareVbusDetect;

use beacon_core::fwimage::{ImageInfo, Target, layout};
use embassy_embedded_hal::flash::partition::BlockingPartition;
use embassy_nrf::nvmc::Nvmc;
use embassy_nrf::wdt::{Watchdog, WatchdogHandle};
use embassy_nrf::{bind_interrupts, peripherals, spim, usb as nrf_usb};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_time::Timer;
use embassy_usb::class::cdc_acm::{CdcAcmClass, State};
use embassy_usb::class::dfu::app_mode::DfuState;
use embassy_usb::{Builder, Config as UsbConfig};
use fw_board::boot::{self, Detach, UsbState};
use static_cell::StaticCell;
use {defmt_rtt as _, panic_probe as _};

use crate::radio::RadioHw;
use crate::shared::{LED, Led};

/// Spawns a task, logging (not panicking) if its pool is exhausted.
macro_rules! spawn {
    ($spawner:expr, $task:expr) => {
        match $task {
            Ok(token) => $spawner.spawn(token),
            Err(_) => defmt::error!("spawn failed: {}", stringify!($task)),
        }
    };
}

bind_interrupts!(struct Irqs {
    USBD => nrf_usb::InterruptHandler<peripherals::USBD>;
    CLOCK_POWER => nrf_usb::vbus_detect::InterruptHandler;
    SPI2 => spim::InterruptHandler<peripherals::SPI2>;
});

/// Image info (spec 10.7), linked at image offset 0x100 by `build.rs`.
#[expect(unsafe_code, reason = "placed at a fixed offset for the bootloader")]
#[unsafe(link_section = ".image_info")]
#[used]
static IMAGE_INFO: [u8; 16] = ImageInfo {
    target: Target::Modem,
    version: if cfg!(feature = "boot-test-old") {
        fw_board::FW_VERSION - 1
    } else {
        fw_board::FW_VERSION
    },
}
.to_bytes();

/// The internal flash; the modem writes only the CONFIRM page.
type Nvm = embassy_sync::blocking_mutex::Mutex<CriticalSectionRawMutex, RefCell<Nvmc<'static>>>;
type ConfirmPage = BlockingPartition<'static, CriticalSectionRawMutex, Nvmc<'static>>;

/// pid.codes test VID/PID (<https://pid.codes/1209/0001/>); a real PID is
/// needed before any units leave the lab (ADR 0031).
const USB_VID: u16 = 0x1209;
const USB_PID: u16 = 0x0001;

/// Heartbeat older than this stops the watchdog from being fed.
const HEARTBEAT_MAX_AGE_S: u32 = 45;

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let mut cfg = Config::default();
    // HFXO for USB and the radio's reference; 32 kHz crystal on the RAK4631
    // ([RAK-BSP] `USE_LFXO`).
    cfg.hfclk_source = HfclkSource::ExternalXtal;
    cfg.lfclk_source = LfclkSource::ExternalXtal;
    // VDD = 3.3 V from REG0 (high-voltage mode), matching the SX1262 I/O and
    // sensor rail. Written to UICR.REGOUT0 once, then reset (rak4631::REG0_VDD_MV).
    cfg.dcdc.reg0_voltage = Some(Reg0Voltage::_3V3);
    // The bootloader owns SWD access (spec 10.7, ADR 0102).
    cfg.debug = Debug::NotConfigured;
    let p = embassy_nrf::init(cfg);
    defmt::info!("fw-modem {:x}", fw_board::FW_VERSION);
    let handoff = boot::take_handoff();
    let docked_at_boot = boot::vbus();
    defmt::info!("boot {}", handoff);

    if cfg!(feature = "boot-test-hang") {
        defmt::warn!("boot-test-hang: hanging; the bootloader's watchdog resets");
        // p10: allow R2 -- test image: ends in the watchdog reset
        loop {
            cortex_m::asm::wfe();
        }
    }

    // The bootloader started the watchdog: take the handle with the same
    // configuration (spec 10.7). A hang during bring-up also resets the modem.
    let handle = if let Ok((_wdt, [h])) = Watchdog::try_new::<_, 1>(p.WDT, boot::watchdog_config())
    {
        Some(h)
    } else {
        defmt::warn!("watchdog already running with another config");
        None
    };

    static NVM: StaticCell<Nvm> = StaticCell::new();
    let nvm: &'static Nvm = NVM.init(embassy_sync::blocking_mutex::Mutex::new(RefCell::new(
        Nvmc::new(p.NVMC),
    )));
    let confirm = BlockingPartition::new(nvm, layout::CONFIRM_START, layout::PAGE);
    #[cfg(feature = "boot-test-acl")]
    {
        use embedded_storage::nor_flash::NorFlash;
        let mut active =
            BlockingPartition::new(nvm, layout::ACTIVE_END - layout::PAGE, layout::PAGE);
        defmt::warn!("boot-test-acl: erasing the last ACTIVE page; the ACL must block it");
        let r = active.erase(0, layout::PAGE);
        defmt::warn!("boot-test-acl: erase returned {}", defmt::Debug2Format(&r));
    }

    // SX1262 on SPIM2: SCK P1.11, MISO P1.13, MOSI P1.12, NSS P1.10,
    // NRESET P1.06, BUSY P1.14, DIO1 P1.15, RF-switch power P1.05.
    // Sources: RAK4631 datasheet pin table and Meshtastic variant.h
    // (see fw_board::rak4631). P1.07 is deliberately left untouched.
    let mut spi_cfg = spim::Config::default();
    spi_cfg.frequency = spim::Frequency::M8;
    // SPIM2, not SPIM3: nRF52840 erratum 198 (SPIM3 TX data can be corrupted
    // when another bus master uses the same RAM block) has no workaround in
    // embassy-nrf. SPIM0–2 also run at 8 MHz.
    let spim = spim::Spim::new(p.SPI2, Irqs, p.P1_11, p.P1_13, p.P1_12, spi_cfg);
    let hw = RadioHw {
        spim,
        nss: Output::new(p.P1_10, Level::High, OutputDrive::Standard),
        reset: Output::new(p.P1_06, Level::High, OutputDrive::Standard),
        dio1: Input::new(p.P1_15, Pull::Down),
        busy: Input::new(p.P1_14, Pull::None),
        ant_power: Output::new(p.P1_05, Level::High, OutputDrive::Standard),
    };

    // LEDs: green P1.03 (RX), blue P1.04 (TX), active high ([RAK-BSP]).
    let green = Output::new(p.P1_03, Level::Low, OutputDrive::Standard);
    let blue = Output::new(p.P1_04, Level::Low, OutputDrive::Standard);

    // USB CDC-ACM.
    let driver = Driver::new(p.USBD, Irqs, HardwareVbusDetect::new(Irqs));
    let mut usb_cfg = UsbConfig::new(USB_VID, USB_PID);
    // CDC port plus the DFU runtime interface: a composite device with IADs
    // (class EF/02/01), so hosts still bind the CDC port.
    usb_cfg.composite_with_iads = true;
    usb_cfg.device_class = 0xEF;
    usb_cfg.device_sub_class = 0x02;
    usb_cfg.device_protocol = 0x01;
    usb_cfg.manufacturer = Some("beacon");
    usb_cfg.product = Some("beacon LoRa modem");
    usb_cfg.serial_number = Some("modem");
    usb_cfg.max_power = 100;
    usb_cfg.max_packet_size_0 = 64;

    static CONFIG_DESC: StaticCell<[u8; 256]> = StaticCell::new();
    static BOS_DESC: StaticCell<[u8; 256]> = StaticCell::new();
    static MSOS_DESC: StaticCell<[u8; 128]> = StaticCell::new();
    static CONTROL_BUF: StaticCell<[u8; 128]> = StaticCell::new();
    static CDC_STATE: StaticCell<State> = StaticCell::new();
    let mut builder = Builder::new(
        driver,
        usb_cfg,
        CONFIG_DESC.init([0; 256]),
        BOS_DESC.init([0; 256]),
        MSOS_DESC.init([0; 128]),
        CONTROL_BUF.init([0; 128]),
    );
    let class = CdcAcmClass::new(&mut builder, CDC_STATE.init(State::new()), 64);
    let (tx, rx, ctrl) = class.split_with_control();
    static DFU_STATE: StaticCell<DfuState<Detach>> = StaticCell::new();
    static USB_STATE: StaticCell<UsbState> = StaticCell::new();
    boot::add_usb(
        &mut builder,
        DFU_STATE.init(boot::dfu_runtime_state()),
        USB_STATE.init(UsbState),
    );
    let device = builder.build();

    spawn!(spawner, usb::usb_device(device));
    spawn!(spawner, usb::usb_reader(rx));
    spawn!(spawner, usb::usb_writer(tx));
    spawn!(spawner, usb::usb_control(ctrl));
    spawn!(spawner, radio::radio_task(hw));
    spawn!(spawner, leds(green, blue));
    spawn!(spawner, watchdog(handle));
    spawn!(spawner, trial(confirm, handoff, docked_at_boot));
}

/// Confirms a trial image once the radio has shown progress and a USB host
/// has configured the modem (spec 10.7).
#[embassy_executor::task]
async fn trial(confirm: ConfirmPage, handoff: boot::Handoff, docked_at_boot: bool) {
    if cfg!(feature = "boot-test-no-confirm") && handoff.trial {
        defmt::warn!("boot-test-no-confirm: this trial never confirms");
        boot::TRIAL_PENDING.store(true, Ordering::Relaxed);
        return;
    }
    boot::supervise_trial(
        confirm,
        fw_board::FW_VERSION,
        handoff,
        docked_at_boot,
        || shared::RADIO_ALIVE.load(Ordering::Relaxed),
    )
    .await;
}

#[embassy_executor::task]
async fn leds(mut green: Output<'static>, mut blue: Output<'static>) -> ! {
    // p10: allow R2 -- embassy task: runs for the firmware's life; the watchdog bounds a stall
    loop {
        match LED.receive().await {
            Led::Rx => {
                green.set_high();
                Timer::after_millis(30).await;
                green.set_low();
            }
            Led::TxStart => blue.set_high(),
            Led::TxEnd => blue.set_low(),
        }
    }
}

/// Feeds the hardware watchdog only while the radio task shows signs of life.
#[embassy_executor::task]
async fn watchdog(mut handle: Option<WatchdogHandle>) -> ! {
    // p10: allow R2 -- embassy task: runs for the firmware's life; the watchdog bounds a stall
    loop {
        Timer::after_secs(1).await;
        let age = shared::uptime_s().saturating_sub(shared::HEARTBEAT_S.load(Ordering::Relaxed));
        if age < HEARTBEAT_MAX_AGE_S
            && let Some(h) = handle.as_mut()
        {
            h.pet();
        }
    }
}

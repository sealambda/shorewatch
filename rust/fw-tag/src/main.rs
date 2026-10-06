//! Rider tag firmware for the RAK4631 (spec 7, 10.1).
//!
//! Slot plan on the RAK19007 base board (ADR 0032): RAK1904 accelerometer in
//! slot A, RAK12500 GNSS in slot C, RAK18001 buzzer in slot D, SOS button on
//! header J11 `AIN1`. Pins and their sources: `fw_board::rak4631`.
#![no_std]
#![no_main]

mod app;
mod console;
mod io;
mod radio;
mod sensors;
mod shared;
mod storage;

use embassy_embedded_hal::shared_bus::asynch::i2c::I2cDevice;
use embassy_executor::Spawner;
use embassy_nrf::config::{Config, HfclkSource, LfclkSource, Reg0Voltage};
use embassy_nrf::gpio::{Input, Level, Output, OutputDrive, Pull};
use embassy_nrf::nvmc::Nvmc;
use embassy_nrf::pwm::{Prescaler, SimpleConfig, SimplePwm};
use embassy_nrf::rng::Rng;
use embassy_nrf::saadc::{self, ChannelConfig, Saadc};
use embassy_nrf::twim::{self, Twim};
use embassy_nrf::usb::Driver;
use embassy_nrf::usb::vbus_detect::HardwareVbusDetect;
use embassy_nrf::wdt::{self, Watchdog, WatchdogHandle};
use embassy_nrf::{bind_interrupts, peripherals, spim, usb as nrf_usb};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::mutex::Mutex;
use embassy_time::Timer;
use embassy_usb::class::cdc_acm::{CdcAcmClass, State};
use embassy_usb::{Builder, Config as UsbConfig};
use fw_board::rak4631::BUZZER_FREQ_HZ;
use static_cell::StaticCell;
use {defmt_rtt as _, panic_probe as _};

use crate::radio::RadioHw;
use crate::shared::STORAGE;
use crate::storage::Storage;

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
    TWISPI0 => twim::InterruptHandler<peripherals::TWISPI0>;
    SAADC => saadc::InterruptHandler;
});

/// pid.codes test VID/PID (<https://pid.codes/1209/0001/>), ADR 0031.
const USB_VID: u16 = 0x1209;
const USB_PID: u16 = 0x0001;

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let mut cfg = Config::default();
    cfg.hfclk_source = HfclkSource::ExternalXtal;
    // 32 kHz crystal on the RAK4631 ([RAK-BSP] `USE_LFXO`).
    cfg.lfclk_source = LfclkSource::ExternalXtal;
    // VDD = 3.3 V from REG0 (high-voltage mode), matching the SX1262 I/O and
    // sensor rail. Written to UICR.REGOUT0 once, then reset (rak4631::REG0_VDD_MV).
    cfg.dcdc.reg0_voltage = Some(Reg0Voltage::_3V3);
    let p = embassy_nrf::init(cfg);
    defmt::info!("fw-tag {:x}", fw_board::FW_VERSION);

    let mut wdt_cfg = wdt::Config::default();
    wdt_cfg.timeout_ticks = 10 * 32_768;
    // Pause while the debugger halts the core: with embassy-nrf's default
    // (Run) a breakpoint or a probe-rs re-flash over a running image resets
    // the board mid-session.
    wdt_cfg.action_during_debug_halt = wdt::HaltConfig::Pause;
    let wdt_handle = match Watchdog::try_new::<_, 1>(p.WDT, wdt_cfg) {
        Ok((_wdt, [h])) => Some(h),
        Err(_) => None,
    };

    // Seed for TagApp's jitter from the hardware RNG.
    let mut seed = [0u8; 8];
    Rng::new_blocking(p.RNG).blocking_fill_bytes(&mut seed);

    // Storage in the last 32 KiB of internal flash.
    match Storage::new(Nvmc::new(p.NVMC)) {
        Ok(s) => *STORAGE.lock().await = Some(s),
        Err(e) => defmt::error!("storage init: {}", e),
    }

    // SX1262 (see fw-modem/src/main.rs and fw_board::rak4631 for sources),
    // on SPIM2 because of nRF52840 erratum 198 (see fw-modem/src/main.rs).
    let mut spi_cfg = spim::Config::default();
    spi_cfg.frequency = spim::Frequency::M8;
    let radio_hw = RadioHw {
        spim: spim::Spim::new(p.SPI2, Irqs, p.P1_11, p.P1_13, p.P1_12, spi_cfg),
        nss: Output::new(p.P1_10, Level::High, OutputDrive::Standard),
        reset: Output::new(p.P1_06, Level::High, OutputDrive::Standard),
        dio1: Input::new(p.P1_15, Pull::Down),
        busy: Input::new(p.P1_14, Pull::None),
        ant_power: Output::new(p.P1_05, Level::High, OutputDrive::Standard),
    };

    // I2C1: SDA P0.13, SCL P0.14 ([RAK-BSP] WB_I2C1_*), shared by GNSS and IMU.
    static TWIM_BUF: StaticCell<[u8; 32]> = StaticCell::new();
    static I2C_BUS: StaticCell<Mutex<CriticalSectionRawMutex, Twim<'static>>> = StaticCell::new();
    let mut twim_cfg = twim::Config::default();
    twim_cfg.frequency = twim::Frequency::K400;
    let twim = Twim::new(
        p.TWISPI0,
        Irqs,
        p.P0_13,
        p.P0_14,
        twim_cfg,
        TWIM_BUF.init([0; 32]),
    );
    let bus = I2C_BUS.init(Mutex::new(twim));

    // RAK12500 power: 3V3_S switched by WB_IO2 = P1.02 ([RAK19007-DS]).
    let gnss_power = Output::new(p.P1_02, Level::Low, OutputDrive::Standard);
    // RAK1904 INT1 in slot A → WB_IO1 = P0.17 ([RAK1904-DS]).
    let imu_int = Input::new(p.P0_17, Pull::None);
    // SOS button on J11 AIN1 = P0.31, pulled up, active low (ADR 0032).
    let button = Input::new(p.P0_31, Pull::Up);

    // Battery: AIN3 (P0.05), internal 0.6 V reference, gain 1/5 → 3.0 V
    // range, 12-bit ([RAK-BAT]); 40 µs acquisition for the high-impedance divider.
    let mut ch = ChannelConfig::single_ended(p.P0_05);
    ch.reference = saadc::Reference::Internal;
    ch.gain = saadc::Gain::Gain1_5;
    ch.time = saadc::Time::_40US;
    let mut adc_cfg = saadc::Config::default();
    adc_cfg.resolution = saadc::Resolution::_12bit;
    let adc = Saadc::new(p.SAADC, Irqs, adc_cfg, [ch]);

    // Buzzer: RAK18001 in slot D → WB_IO5 = P0.09 (NFC1, freed by the
    // `nfc-pins-as-gpio` feature), PWM at 4 kHz: 16 MHz / 16 / 250.
    let mut pwm_cfg = SimpleConfig::default();
    pwm_cfg.prescaler = Prescaler::Div16;
    pwm_cfg.max_duty = u16::try_from(1_000_000 / BUZZER_FREQ_HZ).unwrap_or(250);
    let pwm = SimplePwm::new_1ch(p.PWM0, p.P0_09, &pwm_cfg);
    pwm.disable();

    // USB CDC-ACM provisioning console.
    let driver = Driver::new(p.USBD, Irqs, HardwareVbusDetect::new(Irqs));
    let mut usb_cfg = UsbConfig::new(USB_VID, USB_PID);
    usb_cfg.manufacturer = Some("beacon");
    usb_cfg.product = Some("beacon rider tag");
    usb_cfg.serial_number = Some("tag");
    usb_cfg.max_power = 100;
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
    let usb = builder.build();

    spawn!(spawner, console::usb_device(usb));
    spawn!(spawner, console::console_task(class));
    spawn!(spawner, radio::radio_task(radio_hw));
    spawn!(spawner, sensors::gnss_task(I2cDevice::new(bus), gnss_power));
    spawn!(spawner, sensors::imu_task(I2cDevice::new(bus), imu_int));
    spawn!(spawner, io::button_task(button));
    spawn!(spawner, io::battery_task(adc));
    spawn!(spawner, io::buzzer_task(pwm));
    spawn!(spawner, app::app_task(u64::from_le_bytes(seed)));
    spawn!(spawner, watchdog(wdt_handle));
}

/// Application loop silent for this long stops the watchdog feed.
const APP_ALIVE_MAX_AGE_S: u32 = 30;

/// Feeds the watchdog only while the application loop keeps iterating
/// (it runs at least once a second), so a wedged task resets the tag.
#[embassy_executor::task]
async fn watchdog(mut handle: Option<WatchdogHandle>) -> ! {
    loop {
        Timer::after_secs(1).await;
        let age = shared::uptime_s()
            .saturating_sub(shared::APP_ALIVE_S.load(core::sync::atomic::Ordering::Relaxed));
        if age < APP_ALIVE_MAX_AGE_S
            && let Some(h) = handle.as_mut()
        {
            h.pet();
        }
    }
}

//! Rider tag firmware (spec 7, 10.1) for two boards, selected by feature (spec 21.7),
//! each with its GNSS receiver selected by a second feature (ADR 0038):
//!
//! - `board-wisblock` + `gnss-l76k` (default): RAK4631 on a RAK19007. Slot plan
//!   (ADR 0032, 0038): RAK12501 GNSS in slot A, RAK1904 accelerometer in slot C,
//!   RAK18001 buzzer in slot D, SOS button on header J11 `AIN1`. Pins:
//!   `fw_board::rak4631`.
//! - `board-rev-b` + `gnss-m10`: the custom tag board. Pins generated from its
//!   netlist into `fw_board::tag_rev_b`; other facts in `fw_board::rev_b`.
#![no_std]
#![no_main]

mod app;
mod board;
mod console;
mod io;
mod led;
#[cfg(feature = "board-rev-b")]
mod power;
mod radio;
mod sensors;
mod shared;
mod storage;
#[cfg(feature = "timing")]
mod timing;

use defmt_rtt as _;
use embassy_embedded_hal::shared_bus::asynch::i2c::I2cDevice;
use embassy_executor::Spawner;
use embassy_nrf::config::{Config, Debug, HfclkSource, LfclkSource, Reg0Voltage};
use embassy_nrf::gpio::{Input, Level, Output, OutputDrive, Pull};
use embassy_nrf::nvmc::Nvmc;
use embassy_nrf::pwm::{Prescaler, SimpleConfig, SimplePwm};
use embassy_nrf::rng::Rng;
use embassy_nrf::saadc::{self, ChannelConfig, Saadc};
use embassy_nrf::twim::{self, Twim};
use embassy_nrf::usb::Driver;
use embassy_nrf::usb::vbus_detect::HardwareVbusDetect;
use embassy_nrf::wdt::{Watchdog, WatchdogHandle};
use embassy_nrf::{bind_interrupts, peripherals, spim, usb as nrf_usb};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::mutex::Mutex;
use embassy_time::Timer;
use embassy_usb::class::cdc_acm::{CdcAcmClass, State};
use embassy_usb::class::dfu::app_mode::DfuState;
use embassy_usb::{Builder, Config as UsbConfig};
use static_cell::StaticCell;

use crate::board::BUZZER_FREQ_HZ;
use crate::radio::RadioHw;
use crate::shared::STORAGE;
use crate::storage::{Nvm, Storage};
use beacon_core::fwimage::{ImageInfo, Target, layout};
use core::cell::RefCell;
use fw_board::boot::{self, Detach, UsbState};

/// Spawns a task, logging (not panicking) if its pool is exhausted.
macro_rules! spawn {
    ($spawner:expr, $task:expr) => {
        match $task {
            Ok(token) => $spawner.spawn(token),
            Err(_) => defmt::error!("spawn failed: {}", stringify!($task)),
        }
    };
}

#[cfg(feature = "board-wisblock")]
bind_interrupts!(struct Irqs {
    USBD => nrf_usb::InterruptHandler<peripherals::USBD>;
    CLOCK_POWER => nrf_usb::vbus_detect::InterruptHandler;
    SPI2 => spim::InterruptHandler<peripherals::SPI2>;
    TWISPI0 => twim::InterruptHandler<peripherals::TWISPI0>;
    SAADC => saadc::InterruptHandler;
    UARTE0 => embassy_nrf::buffered_uarte::InterruptHandler<peripherals::UARTE0>;
});

#[cfg(feature = "board-rev-b")]
bind_interrupts!(struct Irqs {
    USBD => nrf_usb::InterruptHandler<peripherals::USBD>;
    CLOCK_POWER => nrf_usb::vbus_detect::InterruptHandler;
    SPI2 => spim::InterruptHandler<peripherals::SPI2>;
    TWISPI0 => twim::InterruptHandler<peripherals::TWISPI0>;
    SAADC => saadc::InterruptHandler;
    UARTE0 => embassy_nrf::buffered_uarte::InterruptHandler<peripherals::UARTE0>;
    QSPI => embassy_nrf::qspi::InterruptHandler<peripherals::QSPI>;
});

#[cfg(feature = "board-wisblock")]
const TARGET: Target = Target::TagWisblock;
#[cfg(feature = "board-rev-b")]
const TARGET: Target = Target::TagRevB;

/// Image info (spec 10.7), linked at image offset 0x100 by `build.rs`. The
/// signer and the bootloader read the target and the version from here.
#[expect(unsafe_code, reason = "placed at a fixed offset for the bootloader")]
#[unsafe(link_section = ".image_info")]
#[used]
static IMAGE_INFO: [u8; 16] = ImageInfo {
    target: TARGET,
    version: fw_board::FW_VERSION,
}
.to_bytes();

/// pid.codes test VID/PID (<https://pid.codes/1209/0001/>), ADR 0031.
const USB_VID: u16 = 0x1209;
const USB_PID: u16 = 0x0001;

// p10: allow R4 -- board bring-up: one linear sequence of peripheral constructions, each
// moving fields out of `p` and split by board feature; helpers would only thread the pins through
#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let mut cfg = Config::default();
    cfg.hfclk_source = HfclkSource::ExternalXtal;
    // 32 kHz crystal on the RAK4630 module ([RAK-BSP] `USE_LFXO`).
    cfg.lfclk_source = LfclkSource::ExternalXtal;
    // VDD = 3.3 V from REG0 (high-voltage mode), matching the SX1262 I/O and
    // sensor rail. Written to UICR.REGOUT0 once, then reset (rak4631::REG0_VDD_MV).
    cfg.dcdc.reg0_voltage = Some(Reg0Voltage::_3V3);
    // The bootloader owns SWD access (spec 10.7, ADR 0102).
    cfg.debug = Debug::NotConfigured;
    let p = embassy_nrf::init(cfg);
    defmt::info!("fw-tag {:x} board {}", fw_board::FW_VERSION, board::NAME);
    let reason = board::start_reason();
    let handoff = boot::take_handoff();
    let docked_at_boot = boot::vbus();
    defmt::info!("start reason {} boot {}", reason, handoff);

    // The bootloader started the watchdog (spec 10.7): take its handle now
    // and feed it through the bring-up below, which waits up to a few
    // seconds. The feed task takes over at the end of `main`.
    let mut wdt_handle =
        if let Ok((_wdt, [h])) = Watchdog::try_new::<_, 1>(p.WDT, boot::watchdog_config()) {
            Some(h)
        } else {
            // Started by an image with another config: it cannot be fed, so
            // expect a reset (ADR 0039 #7, 0102).
            defmt::error!("watchdog already running with another config");
            None
        };
    let mut pet = || {
        if let Some(h) = wdt_handle.as_mut() {
            h.pet();
        }
    };
    #[cfg(feature = "timing")]
    {
        timing::bench_encode();
        pet();
    }

    // SOS button, pulled up, active low: J11 AIN1 on the WisBlock (ADR 0032),
    // the button pads on rev B; P0.31 on both.
    let button = Input::new(p.P0_31, Pull::Up);

    // Rev B: a wake from soft off by the button needs the full 3 s hold, or the
    // tag goes back to sleep (ADR 0057). Then the 3V3 rail comes up; it stays
    // off until here, after REGOUT0 has made VDD 3.3 V (ADR 0035).
    #[cfg(feature = "board-rev-b")]
    let woke_by_button = {
        if reason.button && !power::held_for(&button, fw_board::rev_b::WAKE_HOLD_MS).await {
            defmt::info!("short press while off: back to soft off");
            power::system_off();
        }
        pet();
        reason.button
    };
    #[cfg(feature = "board-wisblock")]
    let woke_by_button = false;
    // Rev B: the 3V3 domain stays unpowered unless VDD is 3.3 V. A UICR left
    // at another REGOUT0 needs an erase (procedure 07 step 3).
    #[cfg(feature = "board-rev-b")]
    if !power::vdd_is_3v3() {
        defmt::error!("VDD is not 3.3 V (UICR.REGOUT0): erase UICR; 3V3 stays off, soft off");
        power::system_off();
    }
    // Rev B: the GNSS switch is held off before the 3V3 rail rises, or it
    // turns itself half on while the rail ramps (rev_b::GNSS_GATE_SETTLE_MS).
    #[cfg(feature = "board-rev-b")]
    let gnss_power_n = {
        let off = Output::new(p.P1_02, Level::High, OutputDrive::Standard);
        Timer::after_millis(fw_board::rev_b::GNSS_GATE_SETTLE_MS).await;
        off
    };
    #[cfg(feature = "board-rev-b")]
    let rail_3v3 = {
        let en = Output::new(p.P0_20, Level::High, OutputDrive::Standard);
        Timer::after_millis(fw_board::rev_b::RAIL_3V3_SETTLE_MS).await;
        en
    };
    pet();

    // Seed for TagApp's jitter from the hardware RNG.
    let mut seed = [0u8; 8];
    Rng::new_blocking(p.RNG).blocking_fill_bytes(&mut seed);

    // The internal flash: the storage in its last 32 KiB, and the CONFIRM
    // page for a trial image (spec 10.7).
    static NVM: StaticCell<Nvm> = StaticCell::new();
    let nvm: &'static Nvm = NVM.init(embassy_sync::blocking_mutex::Mutex::new(RefCell::new(
        Nvmc::new(p.NVMC),
    )));
    match Storage::new(nvm) {
        Ok(s) => *STORAGE.lock().await = Some(s),
        Err(e) => defmt::error!("storage init: {}", e),
    }
    let confirm = storage::region(nvm, layout::CONFIRM_START, layout::CONFIRM_END);

    // SX1262, wired inside the RAK4630 module (see fw-modem/src/main.rs and
    // fw_board::rak4631 for sources), on SPIM2 because of nRF52840 erratum 198.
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

    // I2C1: SDA P0.13, SCL P0.14 on both boards. WisBlock: the accelerometer;
    // rev B: the accelerometer, the IMU and the barometer.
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

    // Accelerometer INT1. WisBlock: RAK1904 in slot C, WB_IO3 = P0.21 (ADR 0038;
    // P0.17 is now the RAK12501's PPS, left unconfigured). Rev B: LIS2DH12 INT1, P0.17.
    #[cfg(feature = "board-wisblock")]
    let imu_int = Input::new(p.P0_21, Pull::None);
    #[cfg(feature = "board-rev-b")]
    let imu_int = Input::new(p.P0_17, Pull::None);

    // Battery. WisBlock: AIN3 (P0.05) behind the RAK19007 divider, 3.0 V range
    // ([RAK-BAT]), 40 µs acquisition for the high-impedance divider. Rev B: the
    // internal VDDH/5 input (no divider), 1.2 V range (fw_board::rev_b).
    #[cfg(feature = "board-wisblock")]
    let mut adc_ch = {
        let mut ch = ChannelConfig::single_ended(p.P0_05);
        ch.gain = saadc::Gain::Gain1_5;
        ch.time = saadc::Time::_40US;
        ch
    };
    #[cfg(feature = "board-rev-b")]
    let mut adc_ch = {
        let mut ch = ChannelConfig::single_ended(saadc::VddhDiv5Input);
        ch.gain = saadc::Gain::Gain1_2;
        ch.time = saadc::Time::_10US;
        ch
    };
    adc_ch.reference = saadc::Reference::Internal;
    let mut adc_cfg = saadc::Config::default();
    adc_cfg.resolution = saadc::Resolution::_12bit;
    let adc = Saadc::new(p.SAADC, Irqs, adc_cfg, [adc_ch]);

    // Buzzer PWM: 16 MHz / 16 = 1 MHz counter, top = 1 MHz / f. WisBlock:
    // RAK18001 on WB_IO5 = P0.09 (NFC1, freed by `nfc-pins-as-gpio`) at 4 kHz.
    // Rev B: the MLT-8540H driver gate on P0.04 at 2.7 kHz.
    let mut pwm_cfg = SimpleConfig::default();
    pwm_cfg.prescaler = Prescaler::Div16;
    pwm_cfg.max_duty = u16::try_from(1_000_000 / BUZZER_FREQ_HZ).unwrap_or(250);
    #[cfg(feature = "board-wisblock")]
    let pwm = SimplePwm::new_1ch(p.PWM0, p.P0_09, &pwm_cfg);
    #[cfg(feature = "board-rev-b")]
    let pwm = SimplePwm::new_1ch(p.PWM0, p.P0_04, &pwm_cfg);
    pwm.disable();

    // USB CDC-ACM provisioning console.
    let driver = Driver::new(p.USBD, Irqs, HardwareVbusDetect::new(Irqs));
    let mut usb_cfg = UsbConfig::new(USB_VID, USB_PID);
    // CDC console plus the DFU runtime interface: a composite device with
    // IADs (class EF/02/01), so hosts still bind the CDC port.
    usb_cfg.composite_with_iads = true;
    usb_cfg.device_class = 0xEF;
    usb_cfg.device_sub_class = 0x02;
    usb_cfg.device_protocol = 0x01;
    usb_cfg.manufacturer = Some("beacon");
    usb_cfg.product = Some("beacon rider tag");
    usb_cfg.serial_number = Some("tag");
    // Rev B charges in the BQ24073's USB500 mode (EN1 tied to VBUS, ADR 0059),
    // up to 500 mA from VBUS; the descriptor declares it.
    #[cfg(feature = "board-rev-b")]
    {
        usb_cfg.max_power = 500;
    }
    #[cfg(feature = "board-wisblock")]
    {
        usb_cfg.max_power = 100;
    }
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
    static DFU_STATE: StaticCell<DfuState<Detach>> = StaticCell::new();
    static USB_STATE: StaticCell<UsbState> = StaticCell::new();
    boot::add_usb(
        &mut builder,
        DFU_STATE.init(boot::dfu_runtime_state()),
        USB_STATE.init(UsbState),
    );
    let usb = builder.build();

    // GNSS on UARTE0, nRF RX P0.15 and TX P0.16 on both boards. WisBlock: the
    // RAK12501 on `Serial1`, powered through 3V3_S by WB_IO2 = P1.02, active
    // high ([RAK19007-DS]). Rev B: the MAX-M10S, powered by the soft-start
    // switch on P1.02, active low. The UART is built inside the task, only once
    // the receiver is powered: an idle TX line would otherwise drive the
    // unpowered receiver's RXD (spec 21.7).
    #[cfg(feature = "board-wisblock")]
    let gnss_power = Output::new(p.P1_02, Level::Low, OutputDrive::Standard);
    #[cfg(feature = "board-rev-b")]
    let gnss_power = gnss_power_n;
    let gnss_uart = sensors::GnssUartHw {
        uarte: p.UARTE0,
        timer: p.TIMER1,
        ppi_ch1: p.PPI_CH0,
        ppi_ch2: p.PPI_CH1,
        ppi_group: p.PPI_GROUP0,
        rxd: p.P0_15,
        txd: p.P0_16,
    };
    spawn!(spawner, sensors::gnss_task(gnss_uart, gnss_power));
    #[cfg(feature = "board-rev-b")]
    {
        // QSPI flash, for the self-test only in v0 (pins from tag_rev_b).
        let flash = power::FlashHw {
            qspi: p.QSPI,
            sck: p.P0_03,
            csn: p.P0_26,
            io0: p.P0_30,
            io1: p.P0_29,
            io2: p.P0_28,
            io3: p.P0_02,
        };
        let chg_n = Input::new(p.P0_24, Pull::Up);
        let pgood_n = Input::new(p.P0_25, Pull::Up);
        spawn!(spawner, power::power_task(rail_3v3));
        spawn!(spawner, power::charger_task(chg_n, pgood_n));
        spawn!(spawner, power::selftest_task(I2cDevice::new(bus), flash));
    }

    spawn!(spawner, console::usb_device(usb));
    spawn!(spawner, console::console_task(class));
    spawn!(spawner, radio::radio_task(radio_hw));
    spawn!(spawner, sensors::imu_task(I2cDevice::new(bus), imu_int));
    spawn!(spawner, io::button_task(button, woke_by_button));
    spawn!(spawner, io::battery_task(adc));
    spawn!(spawner, io::buzzer_task(pwm));
    // Status LED, dark until the application starts (spec 10.8): the kit's
    // green P1.03 and blue P1.04, active high; rev B's LED_K on P1.03, active low.
    #[cfg(feature = "board-wisblock")]
    {
        spawn!(
            spawner,
            led::status_task(Output::new(p.P1_03, Level::Low, OutputDrive::Standard))
        );
        spawn!(
            spawner,
            led::debug_task(Output::new(p.P1_04, Level::Low, OutputDrive::Standard))
        );
    }
    #[cfg(feature = "board-rev-b")]
    spawn!(
        spawner,
        led::status_task(Output::new(p.P1_03, Level::High, OutputDrive::Standard))
    );
    spawn!(
        spawner,
        // A trial boot follows an update on the dock: it resumes nothing
        // (spec 7.8, 10.6).
        app::app_task(
            u64::from_le_bytes(seed),
            if handoff.trial {
                beacon_core::state::Start::Docked
            } else {
                reason.start()
            }
        )
    );
    pet();
    spawn!(spawner, watchdog(wdt_handle));
    spawn!(spawner, trial(confirm, handoff, docked_at_boot));
}

/// Confirms a trial image once the application loop runs and the radio has
/// initialised, plus a USB host if it booted on the dock (spec 10.7).
#[embassy_executor::task]
async fn trial(confirm: storage::Region, handoff: boot::Handoff, docked_at_boot: bool) {
    let limit = beacon_core::params::FirmwareParams::v0()
        .stall_limit
        .as_millis();
    let limit_ms = u32::try_from(limit).unwrap_or(u32::MAX);
    boot::supervise_trial(
        confirm,
        fw_board::FW_VERSION,
        handoff,
        docked_at_boot,
        || shared::radio_ready() && shared::app_iterated_within(limit_ms),
    )
    .await;
}

/// Feeds the watchdog only while the application loop keeps iterating (it
/// runs at least once a second) and the radio is idle or within the stall
/// limit of its current operation (spec 10.6, ADR 0039 #2, #7), so a wedged
/// task or a hung radio resets the tag, and the boot resumes its state. A
/// stalled accelerometer is reported as a sensor fault instead (ADR 0034, 0129).
#[embassy_executor::task]
async fn watchdog(mut handle: Option<WatchdogHandle>) -> ! {
    let limit = beacon_core::params::FirmwareParams::v0()
        .stall_limit
        .as_millis();
    let limit_ms = u32::try_from(limit).unwrap_or(u32::MAX);
    let mut imu_stalled = false;
    // p10: allow R2 -- embassy task: runs for the firmware's life; the watchdog bounds a stall
    loop {
        Timer::after_secs(1).await;
        let app_ok = shared::app_alive_age_ms() < limit_ms;
        let radio_ok = shared::RADIO_OP.age_ms().is_none_or(|age| age < limit_ms);
        if !radio_ok {
            defmt::error!("radio stalled: letting the watchdog reset");
        }
        // Logged once per stall, never a reset: a wedged sensor would hang
        // the next boot too (spec 10.6, ADR 0034).
        let imu_ok = shared::IMU_OP.age_ms().is_none_or(|age| age < limit_ms);
        if imu_ok == imu_stalled {
            if imu_stalled {
                defmt::info!("accelerometer answering again");
            } else {
                defmt::error!("accelerometer stalled: impact detection is off");
            }
            shared::set_sensor_fault(shared::Sensor::Accelerometer, !imu_ok);
        }
        imu_stalled = !imu_ok;
        if app_ok
            && radio_ok
            && let Some(h) = handle.as_mut()
        {
            h.pet();
        }
    }
}

/// Logs and resets at once: the retained state is already in flash, and a
/// soft reset resumes it (spec 10.6). The message may not reach the RTT host
/// before the reset.
#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    // A panic while logging the first one resets without logging again.
    static PANICKED: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
    if !PANICKED.swap(true, core::sync::atomic::Ordering::Relaxed) {
        defmt::error!("panic: {}", defmt::Display2Format(info));
    }
    cortex_m::peripheral::SCB::sys_reset()
}

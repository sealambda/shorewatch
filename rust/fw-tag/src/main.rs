//! Rider tag firmware (spec 7, 10.1). The board is a module selected by feature
//! (`board`, spec 10.9): `board-wisblock`, the RAK4631 reference kit and the
//! default, or `board-rev-b`, the custom tag board. The GNSS receiver is found
//! at boot (ADR 0038).
#![no_std]
#![no_main]

/// Spawns a task, logging (not panicking) if its pool is exhausted.
macro_rules! spawn {
    ($spawner:expr, $task:expr) => {
        match $task {
            Ok(token) => $spawner.spawn(token),
            Err(_) => defmt::error!("spawn failed: {}", stringify!($task)),
        }
    };
}

mod app;
mod board;
mod console;
mod io;
mod led;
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
use embassy_nrf::nvmc::Nvmc;
use embassy_nrf::rng::Rng;
use embassy_nrf::usb::Driver;
use embassy_nrf::usb::vbus_detect::HardwareVbusDetect;
use embassy_nrf::wdt::WatchdogHandle;
use embassy_time::Timer;
use embassy_usb::class::cdc_acm::{CdcAcmClass, State};
use embassy_usb::class::dfu::app_mode::DfuState;
use embassy_usb::{Builder, Config as UsbConfig};
use static_cell::StaticCell;

use crate::board::Irqs;
use crate::shared::STORAGE;
use crate::storage::{Nvm, Storage};
use beacon_core::fwimage::{ImageInfo, layout};
use core::cell::RefCell;
use fw_board::boot::{self, Detach, UsbState};

/// Image info (spec 10.7), linked at image offset 0x100 by `build.rs`. The
/// signer and the bootloader read the target and the version from here.
#[expect(unsafe_code, reason = "placed at a fixed offset for the bootloader")]
#[unsafe(link_section = ".image_info")]
#[used]
static IMAGE_INFO: [u8; 16] = ImageInfo {
    target: board::TARGET,
    version: fw_board::FW_VERSION,
}
.to_bytes();

/// pid.codes test VID/PID (<https://pid.codes/1209/0001/>), ADR 0031.
const USB_VID: u16 = 0x1209;
const USB_PID: u16 = 0x0001;

// p10: allow R4 -- start-up: one linear sequence, the USB descriptors then a spawn per task;
// helpers would only thread `b` through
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

    // The board powers itself up and builds its peripherals (spec 10.9). It
    // takes the bootloader's watchdog first and feeds it through its own
    // waits; the feed task takes over at the end of `main`.
    let mut b = board::init(p, spawner, reason).await;
    board::pet(&mut b.wdt);
    #[cfg(feature = "timing")]
    {
        timing::bench_encode();
        board::pet(&mut b.wdt);
    }

    // Seed for TagApp's jitter from the hardware RNG.
    let mut seed = [0u8; 8];
    Rng::new_blocking(b.rng).blocking_fill_bytes(&mut seed);

    // The internal flash: the storage in its last 32 KiB, and the CONFIRM
    // page for a trial image (spec 10.7).
    static NVM: StaticCell<Nvm> = StaticCell::new();
    let nvm: &'static Nvm = NVM.init(embassy_sync::blocking_mutex::Mutex::new(RefCell::new(
        Nvmc::new(b.nvmc),
    )));
    match Storage::new(nvm) {
        Ok(s) => *STORAGE.lock().await = Some(s),
        Err(e) => defmt::error!("storage init: {}", e),
    }
    let confirm = storage::region(nvm, layout::CONFIRM_START, layout::CONFIRM_END);

    // USB CDC-ACM provisioning console.
    let driver = Driver::new(b.usbd, Irqs, HardwareVbusDetect::new(Irqs));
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
    usb_cfg.max_power = board::USB_MAX_POWER_MA;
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

    // The GNSS UART is built inside its task, only once the receiver is
    // powered: an idle TX line would otherwise drive the unpowered receiver's
    // RXD (spec 21.7).
    spawn!(spawner, sensors::gnss_task(b.gnss_uart, b.gnss_power));
    spawn!(spawner, console::usb_device(usb));
    spawn!(spawner, console::console_task(class));
    spawn!(spawner, radio::radio_task(b.radio));
    spawn!(spawner, sensors::imu_task(I2cDevice::new(b.i2c), b.imu_int));
    spawn!(spawner, io::button_task(b.button, b.woke_by_button));
    spawn!(spawner, io::battery_task(b.battery));
    spawn!(spawner, io::buzzer_task(b.buzzer));
    // Status LED, dark until the application starts (spec 10.8), and the
    // debug LED of a board that has one.
    spawn!(spawner, led::status_task(b.status_led));
    if board::DEBUG_LED
        && let Some(pin) = b.debug_led
    {
        spawn!(spawner, led::debug_task(pin));
    }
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
    board::pet(&mut b.wdt);
    spawn!(spawner, watchdog(b.wdt));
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

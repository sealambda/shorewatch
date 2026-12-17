//! Tag boards (spec 10.9, ADR 0144). One module per board, selected by feature:
//! `board-wisblock`, the RAK4631 reference kit and the default, or
//! `board-rev-b`, the custom tag board. This is the only file that names a
//! board feature; the rest of the crate uses what the selected module exports:
//!
//! - `init`, which powers the board up and returns a [`Board`];
//! - `gnss_power_on` and `soft_off`;
//! - `NAME`, `TARGET`, `USB_MAX_POWER_MA`, `LED_ACTIVE_LOW`, `DEBUG_LED`,
//!   `BUZZER_FREQ_HZ`, `IMU_I2C_ADDR`, the impact sensor's register plan
//!   `accel`, `battery_mv` and `Irqs`.

#[cfg(all(feature = "board-wisblock", feature = "board-rev-b"))]
compile_error!("select one board feature: board-wisblock or board-rev-b");
#[cfg(not(any(feature = "board-wisblock", feature = "board-rev-b")))]
compile_error!("select a board feature: board-wisblock or board-rev-b");

use beacon_core::state::Start;
use embassy_nrf::gpio::{Input, Output, Pin};
use embassy_nrf::pwm::{Prescaler, SimpleConfig, SimplePwm};
use embassy_nrf::saadc::{self, ChannelConfig, Saadc};
use embassy_nrf::twim::{self, Twim};
use embassy_nrf::wdt::{Watchdog, WatchdogHandle};
use embassy_nrf::{Peri, pac, peripherals};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::mutex::Mutex;
use fw_board::boot;
use static_cell::StaticCell;

use crate::radio::RadioHw;
use crate::sensors::GnssUartHw;

/// The SX1262 inside the RAK4630 module, for every board built on it. Pins and
/// their sources: `fw_board::rak4631`. On SPIM2 because of nRF52840 erratum 198.
macro_rules! rak4630_radio {
    ($p:ident) => {{
        use embassy_nrf::gpio::{Input, Level, Output, OutputDrive, Pull};
        use embassy_nrf::spim;
        let mut cfg = spim::Config::default();
        cfg.frequency = spim::Frequency::M8;
        $crate::radio::RadioHw {
            spim: spim::Spim::new(
                $p.SPI2,
                $crate::board::Irqs,
                $p.P1_11,
                $p.P1_13,
                $p.P1_12,
                cfg,
            ),
            nss: Output::new($p.P1_10, Level::High, OutputDrive::Standard),
            reset: Output::new($p.P1_06, Level::High, OutputDrive::Standard),
            dio1: Input::new($p.P1_15, Pull::Down),
            busy: Input::new($p.P1_14, Pull::None),
            ant_power: Output::new($p.P1_05, Level::High, OutputDrive::Standard),
        }
    }};
}

#[cfg(feature = "board-wisblock")]
mod wisblock;
#[cfg(feature = "board-wisblock")]
pub use wisblock::*;
#[cfg(feature = "board-rev-b")]
mod rev_b;
#[cfg(feature = "board-rev-b")]
pub use rev_b::*;

pub type I2cBus = Mutex<CriticalSectionRawMutex, Twim<'static>>;

/// What a board hands to `main`: every peripheral the tasks need, built, with
/// the board powered.
pub struct Board {
    /// The watchdog the bootloader started (spec 10.7), fed through the
    /// bring-up; `None` if it runs with another configuration.
    pub wdt: Option<WatchdogHandle>,
    pub rng: Peri<'static, peripherals::RNG>,
    pub nvmc: Peri<'static, peripherals::NVMC>,
    pub usbd: Peri<'static, peripherals::USBD>,
    /// SOS button, active low.
    pub button: Input<'static>,
    /// The button woke the tag from soft off: that press is no command (ADR 0057).
    pub woke_by_button: bool,
    pub radio: RadioHw,
    /// The sensors' bus.
    pub i2c: &'static I2cBus,
    /// The impact sensor's interrupt, active high.
    pub imu_int: Input<'static>,
    pub battery: Saadc<'static, 1>,
    pub buzzer: SimplePwm<'static>,
    pub gnss_uart: GnssUartHw,
    /// The receiver's supply, off until `gnss_power_on`.
    pub gnss_power: Output<'static>,
    /// Off, whichever level that is (`LED_ACTIVE_LOW`).
    pub status_led: Output<'static>,
    /// Where `DEBUG_LED`.
    pub debug_led: Option<Output<'static>>,
}

/// Takes the handle of the watchdog the bootloader started (spec 10.7), so the
/// bring-up, which waits up to a few seconds, can feed it.
fn watchdog(wdt: Peri<'static, peripherals::WDT>) -> Option<WatchdogHandle> {
    if let Ok((_wdt, [h])) = Watchdog::try_new::<_, 1>(wdt, boot::watchdog_config()) {
        Some(h)
    } else {
        // Started by an image with another config: it cannot be fed, so
        // expect a reset (ADR 0039 #7, 0102).
        defmt::error!("watchdog already running with another config");
        None
    }
}

pub fn pet(wdt: &mut Option<WatchdogHandle>) {
    if let Some(h) = wdt.as_mut() {
        h.pet();
    }
}

/// The sensors' I2C bus at 400 kHz, shared between tasks.
fn i2c_bus(
    twi: Peri<'static, peripherals::TWISPI0>,
    sda: Peri<'static, impl Pin>,
    scl: Peri<'static, impl Pin>,
) -> &'static I2cBus {
    static TWIM_BUF: StaticCell<[u8; 32]> = StaticCell::new();
    static I2C_BUS: StaticCell<I2cBus> = StaticCell::new();
    let mut cfg = twim::Config::default();
    cfg.frequency = twim::Frequency::K400;
    I2C_BUS.init(Mutex::new(Twim::new(
        twi,
        Irqs,
        sda,
        scl,
        cfg,
        TWIM_BUF.init([0; 32]),
    )))
}

/// The battery's SAADC channel: internal reference, 12-bit.
fn battery(
    adc: Peri<'static, peripherals::SAADC>,
    mut ch: ChannelConfig<'static>,
) -> Saadc<'static, 1> {
    ch.reference = saadc::Reference::Internal;
    let mut cfg = saadc::Config::default();
    cfg.resolution = saadc::Resolution::_12bit;
    Saadc::new(adc, Irqs, cfg, [ch])
}

/// The buzzer's PWM at `BUZZER_FREQ_HZ`, disabled: 16 MHz / 16 = 1 MHz counter,
/// top = 1 MHz / f.
fn buzzer(
    pwm: Peri<'static, peripherals::PWM0>,
    pin: Peri<'static, impl Pin>,
) -> SimplePwm<'static> {
    let mut cfg = SimpleConfig::default();
    cfg.prescaler = Prescaler::Div16;
    cfg.max_duty = u16::try_from(1_000_000 / BUZZER_FREQ_HZ).unwrap_or(250);
    let pwm = SimplePwm::new_1ch(pwm, pin, &cfg);
    pwm.disable();
    pwm
}

/// Why the nRF52840 started (POWER.RESETREAS, nRF52840 PS v1.8 5.3.7.11).
#[derive(Clone, Copy, Debug, defmt::Format)]
pub struct StartReason {
    /// Woken from System OFF by the GPIO DETECT signal: the SOS button.
    pub button: bool,
    /// Woken from System OFF by VBUS rising: docked.
    pub vbus: bool,
    /// Watchdog, lockup or soft reset (`SCB::sys_reset`, the panic handler).
    pub fault: bool,
    pub raw: u32,
}

impl StartReason {
    /// What the retained state may resume after this start (spec 10.6). No
    /// bit set is a power-on or a brownout, which cannot be told apart; a
    /// RESET pin press counts as a power-on.
    pub fn start(self) -> Start {
        if self.vbus {
            Start::Docked
        } else if self.fault {
            Start::Fault
        } else {
            Start::PowerOn
        }
    }
}

/// Reads RESETREAS and clears it (a bit clears when 1 is written to it), so
/// the next start reports its own reason. Call once, early in `main`.
pub fn start_reason() -> StartReason {
    let r = pac::POWER.resetreas().read();
    pac::POWER.resetreas().write_value(r);
    StartReason {
        button: r.off(),
        vbus: r.vbus(),
        fault: r.dog() || r.lockup() || r.sreq(),
        raw: r.0,
    }
}

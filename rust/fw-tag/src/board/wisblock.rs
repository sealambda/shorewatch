//! The reference kit: a RAK4631 on a RAK19007 (spec 10.4). Slot plan (ADR
//! 0032, 0038): RAK12501 GNSS in slot A, RAK1904 accelerometer in slot C,
//! RAK18001 buzzer in slot D, SOS button on header J11 `AIN1`. Every pin and
//! its source: `fw_board::rak4631`.

use beacon_core::fwimage::Target;
use embassy_executor::Spawner;
use embassy_nrf::gpio::{Input, Level, Output, OutputDrive, Pull};
use embassy_nrf::saadc::{self, ChannelConfig};
use embassy_nrf::{Peripherals, bind_interrupts, peripherals, spim, twim, usb as nrf_usb};
use embassy_time::Timer;
use fw_board::rak4631::GNSS_POWER_CYCLE_MS;

use super::{Board, StartReason};
use crate::sensors::GnssUartHw;

pub use fw_board::battery::mv_from_raw as battery_mv;
/// The impact sensor's register plan: the RAK1904's LIS3DH.
pub use fw_board::lis3dh as accel;
pub use fw_board::rak4631::{BUZZER_FREQ_HZ, IMU_I2C_ADDR};

pub const NAME: &str = "wisblock";
pub const TARGET: Target = Target::TagWisblock;
/// The RAK19007 LEDs are active high ([RAK-BSP] `LED_STATE_ON 1`).
pub const LED_ACTIVE_LOW: bool = false;
/// The blue LED shows the radio (spec 10.8).
pub const DEBUG_LED: bool = true;
pub const USB_MAX_POWER_MA: u16 = 100;

bind_interrupts!(pub struct Irqs {
    USBD => nrf_usb::InterruptHandler<peripherals::USBD>;
    CLOCK_POWER => nrf_usb::vbus_detect::InterruptHandler;
    SPI2 => spim::InterruptHandler<peripherals::SPI2>;
    TWISPI0 => twim::InterruptHandler<peripherals::TWISPI0>;
    SAADC => saadc::InterruptHandler;
    UARTE0 => embassy_nrf::buffered_uarte::InterruptHandler<peripherals::UARTE0>;
});

#[allow(
    clippy::unused_async,
    reason = "one signature for every board: rev B's waits for its rails"
)]
pub async fn init(p: Peripherals, _spawner: Spawner, _reason: StartReason) -> Board {
    let wdt = super::watchdog(p.WDT);
    // Battery on AIN3 (P0.05) behind the RAK19007 divider: 3.0 V range
    // ([RAK-BAT]), 40 µs acquisition for the high-impedance divider.
    let mut battery = ChannelConfig::single_ended(p.P0_05);
    battery.gain = saadc::Gain::Gain1_5;
    battery.time = saadc::Time::_40US;
    Board {
        wdt,
        rng: p.RNG,
        nvmc: p.NVMC,
        usbd: p.USBD,
        // J11 AIN1 (ADR 0032), pulled up.
        button: Input::new(p.P0_31, Pull::Up),
        woke_by_button: false,
        radio: rak4630_radio!(p),
        // I2C1.
        i2c: super::i2c_bus(p.TWISPI0, p.P0_13, p.P0_14),
        // RAK1904 INT1 in slot C, WB_IO3 (ADR 0038; P0.17 is now the
        // RAK12501's PPS, left unconfigured).
        imu_int: Input::new(p.P0_21, Pull::None),
        battery: super::battery(p.SAADC, battery),
        // RAK18001 on WB_IO5 = P0.09 (NFC1, freed by `nfc-pins-as-gpio`).
        buzzer: super::buzzer(p.PWM0, p.P0_09),
        // The RAK12501 on `Serial1`: nRF RX P0.15, TX P0.16.
        gnss_uart: GnssUartHw {
            uarte: p.UARTE0,
            timer: p.TIMER1,
            ppi_ch1: p.PPI_CH0,
            ppi_ch2: p.PPI_CH1,
            ppi_group: p.PPI_GROUP0,
            rxd: p.P0_15.into(),
            txd: p.P0_16.into(),
        },
        // 3V3_S through WB_IO2, active high ([RAK19007-DS]).
        gnss_power: Output::new(p.P1_02, Level::Low, OutputDrive::Standard),
        // Green.
        status_led: Output::new(p.P1_03, Level::Low, OutputDrive::Standard),
        // Blue.
        debug_led: Some(Output::new(p.P1_04, Level::Low, OutputDrive::Standard)),
    }
}

/// Power-cycles `3V3_S` through `WB_IO2` (also the RAK12501's RESET), as RAK's
/// example does (`rak4631::GNSS_POWER_CYCLE_MS`).
pub async fn gnss_power_on(power: &mut Output<'static>) {
    power.set_low();
    Timer::after_millis(GNSS_POWER_CYCLE_MS).await;
    power.set_high();
    Timer::after_millis(GNSS_POWER_CYCLE_MS).await;
}

/// No soft off (ADR 0057): the kit has no switched 3V3 rail.
pub fn soft_off() -> bool {
    false
}

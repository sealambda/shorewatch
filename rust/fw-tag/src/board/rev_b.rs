//! The custom tag board, rev B (spec 21.4, 21.7). Pins by net, through the
//! macro `just hw-pins` generates from the netlist (`fw_board::tag_rev_b`);
//! the other facts, each with its source, in `fw_board::rev_b`.

mod power;

use beacon_core::fwimage::Target;
use embassy_embedded_hal::shared_bus::asynch::i2c::I2cDevice;
use embassy_executor::Spawner;
use embassy_nrf::gpio::{Input, Level, Output, OutputDrive, Pull};
use embassy_nrf::saadc::{self, ChannelConfig};
use embassy_nrf::{Peripherals, bind_interrupts, peripherals, spim, twim, usb as nrf_usb};
use embassy_time::Timer;
use fw_board::rev_b;
use fw_board::tag_rev_b_pin as pin;

use super::{Board, StartReason};
use crate::sensors::GnssUartHw;

/// The impact sensor's register plan: the LSM6DSVETR's wake-up function (ADR 0139).
pub use fw_board::lsm6dsv as accel;
pub use fw_board::rev_b::vddh_mv_from_raw as battery_mv;
pub use fw_board::tag_rev_b::{BUZZER_FREQ_HZ, IMU_I2C_ADDR, LED_ACTIVE_LOW};

pub const NAME: &str = "rev-b";
pub const TARGET: Target = Target::TagRevB;
/// One LED: in test mode it shows the packets heard too (spec 10.8).
pub const DEBUG_LED: bool = false;
/// The BQ24073 charges in USB500 mode (EN1 tied to VBUS, ADR 0059), up to
/// 500 mA from VBUS; the descriptor declares it.
pub const USB_MAX_POWER_MA: u16 = 500;

bind_interrupts!(pub struct Irqs {
    USBD => nrf_usb::InterruptHandler<peripherals::USBD>;
    CLOCK_POWER => nrf_usb::vbus_detect::InterruptHandler;
    SPI2 => spim::InterruptHandler<peripherals::SPI2>;
    TWISPI0 => twim::InterruptHandler<peripherals::TWISPI0>;
    SAADC => saadc::InterruptHandler;
    UARTE0 => embassy_nrf::buffered_uarte::InterruptHandler<peripherals::UARTE0>;
    QSPI => embassy_nrf::qspi::InterruptHandler<peripherals::QSPI>;
});

// p10: allow R4 -- board bring-up: one linear sequence of peripheral constructions, each
// moving a pin out of `p`; helpers would only thread the pins through
pub async fn init(p: Peripherals, spawner: Spawner, reason: StartReason) -> Board {
    let mut wdt = super::watchdog(p.WDT);
    let button = Input::new(pin!(p, SOS_BTN), Pull::Up);

    // A wake from soft off by the button needs the full 3 s hold, or the tag
    // goes back to sleep (ADR 0057).
    if reason.button && !power::held_for(&button, rev_b::WAKE_HOLD_MS).await {
        defmt::info!("short press while off: back to soft off");
        power::system_off();
    }
    super::pet(&mut wdt);
    // The 3V3 domain stays unpowered unless VDD is 3.3 V. A UICR left at
    // another REGOUT0 needs an erase (procedure 07 step 3).
    if !power::vdd_is_3v3() {
        defmt::error!("VDD is not 3.3 V (UICR.REGOUT0): erase UICR; 3V3 stays off, soft off");
        power::system_off();
    }
    // The GNSS switch is held off before the 3V3 rail rises, or it turns
    // itself half on while the rail ramps (rev_b::GNSS_GATE_SETTLE_MS).
    let gnss_power = Output::new(pin!(p, GNSS_EN_N), Level::High, OutputDrive::Standard);
    Timer::after_millis(rev_b::GNSS_GATE_SETTLE_MS).await;
    // The rail comes up only here, after REGOUT0 has made VDD 3.3 V (ADR
    // 0035), and before anything touches the SX1262 or the sensors.
    let rail_3v3 = Output::new(pin!(p, EN_3V3), Level::High, OutputDrive::Standard);
    Timer::after_millis(rev_b::RAIL_3V3_SETTLE_MS).await;

    let i2c = super::i2c_bus(p.TWISPI0, pin!(p, I2C_SDA), pin!(p, I2C_SCL));
    spawn!(spawner, power::power_task(rail_3v3));
    spawn!(
        spawner,
        power::charger_task(
            Input::new(pin!(p, CHG_N), Pull::Up),
            Input::new(pin!(p, PGOOD_N), Pull::Up),
        )
    );
    // The log flash, for the self-test only in v0.
    let flash = power::FlashHw {
        qspi: p.QSPI,
        sck: pin!(p, QSPI_SCK).into(),
        csn: pin!(p, QSPI_CS).into(),
        io0: pin!(p, QSPI_IO0).into(),
        io1: pin!(p, QSPI_IO1).into(),
        io2: pin!(p, QSPI_IO2).into(),
        io3: pin!(p, QSPI_IO3).into(),
    };
    spawn!(spawner, power::selftest_task(I2cDevice::new(i2c), flash));

    // Battery on the internal VDDH/5 input, no divider: 1.2 V range
    // (`rev_b::vddh_mv_from_raw`).
    let mut battery = ChannelConfig::single_ended(saadc::VddhDiv5Input);
    battery.gain = saadc::Gain::Gain1_2;
    battery.time = saadc::Time::_10US;
    Board {
        wdt,
        rng: p.RNG,
        nvmc: p.NVMC,
        usbd: p.USBD,
        button,
        woke_by_button: reason.button,
        radio: rak4630_radio!(p),
        i2c,
        // The LSM6DSVETR's INT1 (ADR 0139).
        imu_int: Input::new(pin!(p, IMU_INT1), Pull::None),
        battery: super::battery(p.SAADC, battery),
        // The MLT-8540H driver's gate.
        buzzer: super::buzzer(p.PWM0, pin!(p, BUZZER_DRV)),
        // The MAX-M10S: the nRF receives on the receiver's TXD.
        gnss_uart: GnssUartHw {
            uarte: p.UARTE0,
            timer: p.TIMER1,
            ppi_ch1: p.PPI_CH0,
            ppi_ch2: p.PPI_CH1,
            ppi_group: p.PPI_GROUP0,
            rxd: pin!(p, GNSS_TXD).into(),
            txd: pin!(p, GNSS_RXD_MCU).into(),
        },
        gnss_power,
        status_led: Output::new(pin!(p, LED_K), Level::High, OutputDrive::Standard),
        debug_led: None,
    }
}

/// Switches `GNSS_3V3` on through the soft start (spec 21.3; the switch's gate
/// pull-up keeps it off until here) and waits for the ROM boot.
pub async fn gnss_power_on(power_n: &mut Output<'static>) {
    power_n.set_low();
    Timer::after_millis(rev_b::GNSS_BOOT_MS).await;
}

/// Soft off (ADR 0057). The console asks for it, so only while docked.
pub fn soft_off() -> bool {
    power::SHUTDOWN.signal(());
    true
}

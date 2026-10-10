//! Rev A power (spec 21.4, 21.7): the wake check, the 3V3 rail, soft off
//! (ADR 0057), charger status and the bring-up self-test (procedure 07).

use embassy_embedded_hal::shared_bus::asynch::i2c::I2cDevice;
use embassy_futures::select::select;
use embassy_nrf::gpio::{Input, Level, Output, OutputDrive, Pull as GpioPull};
use embassy_nrf::pac::gpio::vals::{Dir, Input as InBuf, Pull, Sense};
use embassy_nrf::qspi::{self, Qspi};
use embassy_nrf::twim::Twim;
use embassy_nrf::{Peri, pac, peripherals};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Instant, Timer};
use embedded_hal_async::i2c::I2c;
use fw_board::rev_a;
use fw_board::tag_rev_a::{ACCEL_I2C_ADDR, BARO_I2C_ADDR, IMU_I2C_ADDR, SOS_BTN};

/// Raised by the console's `off` command (only reachable while docked).
pub static SHUTDOWN: Signal<CriticalSectionRawMutex, ()> = Signal::new();

/// Why the nRF52840 started (POWER.RESETREAS, nRF52840 PS).
#[derive(Clone, Copy, Debug, defmt::Format)]
pub struct StartReason {
    /// Woken from System OFF by the GPIO DETECT signal: the SOS button.
    pub button: bool,
    /// Woken from System OFF by VBUS rising: docked.
    pub vbus: bool,
    pub raw: u32,
}

/// Reads RESETREAS and clears it (a bit clears when 1 is written to it), so
/// the next start reports its own reason.
pub fn start_reason() -> StartReason {
    let r = pac::POWER.resetreas().read();
    pac::POWER.resetreas().write_value(r);
    StartReason {
        button: r.off(),
        vbus: r.vbus(),
        raw: r.0,
    }
}

/// Whether VDD is 3.3 V, which the 3V3 domain needs before it is powered
/// (spec 21.7, ADR 0035): its I/O reaches the nRF's pins, rated VDD + 0.3 V.
/// In high-voltage mode VDD comes from REG0 at UICR.REGOUT0. `embassy_nrf::init`
/// programs 3.3 V there, but only warns when another value is already set,
/// because UICR bits only clear without an erase.
pub fn vdd_is_3v3() -> bool {
    use pac::power::vals::Mainregstatus;
    use pac::uicr::vals::Vout;
    let high_voltage = pac::POWER.mainregstatus().read().mainregstatus() == Mainregstatus::High;
    !high_voltage || pac::UICR.regout0().read().vout() == Vout::_3v3
}

/// Whether the SOS button (active low) stays pressed for `ms`.
pub async fn held_for(button: &Input<'_>, ms: u64) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(ms) {
        if button.is_high() {
            return false;
        }
        Timer::after_millis(20).await;
    }
    true
}

/// Soft off (ADR 0057).
///
/// 1. Every EasyDMA peripheral is stopped and disabled: the nRF52840 PS
///    (POWER, System OFF mode) asks that EasyDMA transfers have ended before
///    System OFF, and the GNSS UART's receive and the USB are always running.
/// 2. Every GPIO is disconnected, so nothing drives the unpowered 3V3 domain
///    (the LDO enable and the GNSS switch fall back to their off pulls).
/// 3. The SOS button gets a pull-up and SENSE low, the DETECT signal that
///    wakes System OFF; VBUS rising wakes it too.
///
/// Never returns.
pub fn system_off() -> ! {
    stop_dma_peripherals();
    for pin in 0..32 {
        disconnect(pac::P0, pin);
    }
    for pin in 0..16 {
        disconnect(pac::P1, pin);
    }
    let port = if SOS_BTN.port == 0 { pac::P0 } else { pac::P1 };
    port.pin_cnf(usize::from(SOS_BTN.pin)).write(|w| {
        w.set_dir(Dir::Input);
        w.set_input(InBuf::Connect);
        w.set_pull(Pull::Pullup);
        w.set_sense(Sense::Low);
    });
    embassy_nrf::power::set_system_off();
    // Under a debugger System OFF is only emulated; park here.
    loop {
        cortex_m::asm::wfe();
    }
}

/// Stop tasks, a short wait for the stops to complete, then ENABLE = 0, for
/// every EasyDMA peripheral the tag uses: UARTE0 (GNSS), TWIM0 (sensors),
/// SPIM2 (SX1262), QSPI (flash), SAADC (battery), PWM0 (buzzer) and USBD.
fn stop_dma_peripherals() {
    pac::UARTE0.tasks_dma().rx().stop().write_value(1);
    pac::UARTE0.tasks_dma().tx().stop().write_value(1);
    pac::TWIM0.tasks_stop().write_value(1);
    pac::SPIM2.tasks_stop().write_value(1);
    pac::QSPI.tasks_deactivate().write_value(1);
    pac::SAADC.tasks_stop().write_value(1);
    pac::PWM0.tasks_stop().write_value(1);
    pac::USBD
        .usbpullup()
        .write_value(pac::usbd::regs::Usbpullup(0));
    // About 1 ms at 64 MHz: far longer than any of the stops take.
    cortex_m::asm::delay(64_000);
    pac::UARTE0
        .enable()
        .write_value(pac::uarte::regs::Enable(0));
    pac::TWIM0.enable().write_value(pac::twim::regs::Enable(0));
    pac::SPIM2.enable().write_value(pac::spim::regs::Enable(0));
    pac::QSPI.enable().write_value(pac::qspi::regs::Enable(0));
    pac::SAADC.enable().write_value(pac::saadc::regs::Enable(0));
    pac::PWM0.enable().write_value(pac::pwm::regs::Enable(0));
    pac::USBD.enable().write_value(pac::usbd::regs::Enable(0));
}

fn disconnect(port: pac::gpio::Gpio, pin: usize) {
    port.pin_cnf(pin).write(|w| {
        w.set_dir(Dir::Input);
        w.set_input(InBuf::Disconnect);
        w.set_pull(Pull::Disabled);
        w.set_sense(Sense::Disabled);
    });
}

/// Holds the 3V3 rail enable for the life of the program (dropping an
/// `Output` would release the pin and switch the rail off), and enters soft
/// off when the console asks for it.
#[embassy_executor::task]
pub async fn power_task(rail_3v3: Output<'static>) -> ! {
    let _rail_3v3 = rail_3v3;
    SHUTDOWN.wait().await;
    defmt::info!("soft off");
    // Let the console's reply leave before USB goes down.
    Timer::after_millis(200).await;
    system_off()
}

/// Logs the charger's open-drain status lines (BQ24073 CHG and PGOOD, active low).
#[embassy_executor::task]
pub async fn charger_task(mut chg_n: Input<'static>, mut pgood_n: Input<'static>) -> ! {
    loop {
        defmt::info!(
            "charger input {} charging {}",
            if pgood_n.is_low() { "ok" } else { "none" },
            if chg_n.is_low() { "yes" } else { "no" }
        );
        select(chg_n.wait_for_any_edge(), pgood_n.wait_for_any_edge()).await;
        Timer::after_millis(50).await;
    }
}

pub type Bus = I2cDevice<'static, CriticalSectionRawMutex, Twim<'static>>;

/// The session-log flash's QSPI peripheral and pins (`fw_board::tag_rev_a`:
/// SCK P0.03, CS P0.26, IO0 P0.30, IO1 P0.29, IO2 P0.28, IO3 P0.02).
pub struct FlashHw {
    pub qspi: Peri<'static, peripherals::QSPI>,
    pub sck: Peri<'static, peripherals::P0_03>,
    pub csn: Peri<'static, peripherals::P0_26>,
    pub io0: Peri<'static, peripherals::P0_30>,
    pub io1: Peri<'static, peripherals::P0_29>,
    pub io2: Peri<'static, peripherals::P0_28>,
    pub io3: Peri<'static, peripherals::P0_02>,
}

/// Bring-up self-test (procedure 07): the three I2C sensors answer with
/// their IDs, the QSPI flash answers RDID, then the flash is parked in deep
/// power-down. Logs one line per part and a summary.
///
/// The flash then idles for the program's life with its inputs held at the
/// rails: its 0.3 µA deep power-down figure assumes no input floats (P25Q32SH
/// data sheet, IDPD), and dropping the QSPI driver leaves SCK and IO0–IO3
/// floating (embassy-nrf deconfigures them; it keeps CS driven high).
#[embassy_executor::task]
pub async fn selftest_task(mut i2c: Bus, mut flash: FlashHw) -> ! {
    let mut ok = true;
    ok &= id_check(
        &mut i2c,
        "accel LIS2DH12",
        ACCEL_I2C_ADDR,
        0x0F,
        0xFF,
        rev_a::ACCEL_WHO_AM_I,
    )
    .await;
    ok &= id_check(
        &mut i2c,
        "imu LSM6DSV32X",
        IMU_I2C_ADDR,
        rev_a::IMU_WHO_AM_I_REG,
        0xFF,
        rev_a::IMU_WHO_AM_I,
    )
    .await;
    ok &= id_check(
        &mut i2c,
        "baro SPA06-003",
        BARO_I2C_ADDR,
        rev_a::BARO_ID_REG,
        0x0F,
        rev_a::BARO_PROD_ID,
    )
    .await;
    let mut qcfg = qspi::Config::default();
    qcfg.capacity = 4 * 1024 * 1024;
    let mut qspi = Qspi::new(
        flash.qspi.reborrow(),
        crate::Irqs,
        flash.sck.reborrow(),
        flash.csn.reborrow(),
        flash.io0.reborrow(),
        flash.io1.reborrow(),
        flash.io2.reborrow(),
        flash.io3.reborrow(),
        qcfg,
    );
    let mut id = [0u8; 3];
    match qspi
        .custom_instruction(rev_a::FLASH_RDID, &[], &mut id)
        .await
    {
        Ok(()) if id != [0x00; 3] && id != [0xFF; 3] => {
            defmt::info!(
                "selftest flash RDID {:02x} {:02x} {:02x} ok",
                id[0],
                id[1],
                id[2]
            );
        }
        Ok(()) => {
            defmt::error!(
                "selftest flash RDID {:02x} {:02x} {:02x}: no answer",
                id[0],
                id[1],
                id[2]
            );
            ok = false;
        }
        Err(e) => {
            defmt::error!("selftest flash: {}", e);
            ok = false;
        }
    }
    if qspi
        .custom_instruction(rev_a::FLASH_DEEP_POWER_DOWN, &[], &mut [])
        .await
        .is_err()
    {
        defmt::warn!("flash deep power-down failed");
    }
    drop(qspi);
    // CS high (it also has a 100 kΩ pull-up), SCK and IO0–IO1 low, IO2 (WP#)
    // and IO3 (HOLD#) high. Soft off disconnects them with every other pin.
    let _parked = (
        Output::new(flash.csn, Level::High, OutputDrive::Standard),
        Input::new(flash.sck, GpioPull::Down),
        Input::new(flash.io0, GpioPull::Down),
        Input::new(flash.io1, GpioPull::Down),
        Input::new(flash.io2, GpioPull::Up),
        Input::new(flash.io3, GpioPull::Up),
    );
    if ok {
        defmt::info!("selftest pass");
    } else {
        defmt::error!("selftest FAIL");
    }
    core::future::pending().await
}

async fn id_check(i2c: &mut Bus, name: &str, addr: u8, reg: u8, mask: u8, want: u8) -> bool {
    let mut got = [0u8];
    match i2c.write_read(addr, &[reg], &mut got).await {
        Ok(()) if got[0] & mask == want => {
            defmt::info!("selftest {} @{:02x} id {:02x} ok", name, addr, got[0]);
            true
        }
        Ok(()) => {
            defmt::error!(
                "selftest {} @{:02x} id {:02x}, want {:02x}",
                name,
                addr,
                got[0],
                want
            );
            false
        }
        Err(_) => {
            defmt::error!("selftest {} @{:02x}: no answer", name, addr);
            false
        }
    }
}

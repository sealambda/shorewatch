//! GNSS and the impact accelerometer.
//!
//! - GNSS: one UART task for whichever receiver is fitted, found at boot (spec
//!   10.1, ADR 0038): an L76K (the WisBlock's RAK12501, a rev B variant) or
//!   rev B's MAX-M10S, on UARTE0. The board decides its pins and how to power it.
//! - Accelerometer: WisBlock RAK1904 (LIS3DH) or rev B LSM6DSVETR (ADR 0139),
//!   each through its register plan (`board::accel`), on the shared I2C1 bus.

use embassy_embedded_hal::shared_bus::asynch::i2c::I2cDevice;
use embassy_nrf::buffered_uarte::BufferedUarte;
use embassy_nrf::gpio::{AnyPin, Input, Output};
use embassy_nrf::twim::Twim;
use embassy_nrf::uarte;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_time::{Duration, Instant, Timer, with_timeout};
use embedded_hal_async::i2c::I2c;
use fw_board::gnss::{self, After, Fitted, L76k, M10, Receiver};
use static_cell::StaticCell;

use crate::board::{self, IMU_I2C_ADDR, accel};
use crate::led::{self, Fault};
use crate::shared::{self, AppEvent, IMU_THRESHOLD, Sensor};

pub type Bus = I2cDevice<'static, CriticalSectionRawMutex, Twim<'static>>;
type Uart = BufferedUarte<'static>;

/// No solution for this long → report `NoFix` and restart the decoder.
const GNSS_SILENCE: Duration = Duration::from_millis(2500);

/// `gnss::BAUD` as a UARTE setting; an unsupported rate fails the build.
#[allow(
    clippy::panic,
    reason = "const evaluation: a compile error, never a runtime panic"
)]
const GNSS_BAUD: uarte::Baudrate = match gnss::BAUD {
    9600 => uarte::Baudrate::Baud9600,
    _ => panic!("add the GNSS baud rate to sensors::GNSS_BAUD"),
};

/// The peripherals the GNSS UART is built from, handed to the task so the UART
/// exists only while the receiver is powered: an idle TX line would otherwise
/// drive an unpowered receiver's RXD (rev B: "in hardware backup mode, PIOs
/// must not be driven", MAX-M10S data sheet 3.2; spec 21.7).
pub struct GnssUartHw {
    pub uarte: embassy_nrf::Peri<'static, embassy_nrf::peripherals::UARTE0>,
    pub timer: embassy_nrf::Peri<'static, embassy_nrf::peripherals::TIMER1>,
    pub ppi_ch1: embassy_nrf::Peri<'static, embassy_nrf::peripherals::PPI_CH0>,
    pub ppi_ch2: embassy_nrf::Peri<'static, embassy_nrf::peripherals::PPI_CH1>,
    pub ppi_group: embassy_nrf::Peri<'static, embassy_nrf::peripherals::PPI_GROUP0>,
    /// The nRF's RX, from the receiver's TXD.
    pub rxd: embassy_nrf::Peri<'static, AnyPin>,
    pub txd: embassy_nrf::Peri<'static, AnyPin>,
}

/// Powers the receiver, builds the UART, finds and configures the receiver,
/// then forwards every solution as `Fix` / `NoFix`.
#[embassy_executor::task]
pub async fn gnss_task(hw: GnssUartHw, mut power: Output<'static>) -> ! {
    static GNSS_RX: StaticCell<[u8; 512]> = StaticCell::new();
    static GNSS_TX: StaticCell<[u8; 128]> = StaticCell::new();
    board::gnss_power_on(&mut power).await;

    let mut uart_cfg = uarte::Config::default();
    uart_cfg.baudrate = GNSS_BAUD;
    let mut uart = BufferedUarte::new(
        hw.uarte,
        hw.timer,
        hw.ppi_ch1,
        hw.ppi_ch2,
        hw.ppi_group,
        hw.rxd,
        hw.txd,
        crate::Irqs,
        uart_cfg,
        GNSS_RX.init([0; 512]),
        GNSS_TX.init([0; 128]),
    );
    defmt::info!("gnss at {} baud", gnss::BAUD);

    let mut rx = Fitted::default();
    let mut is_m10 = configure(&mut uart, &mut rx).await;
    let mut check_from = Instant::now() + Duration::from_millis(gnss::CONFIG_SETTLE_MS);
    // A receiver taken for an L76K is asked again once, not for ever (spec 10.1).
    let mut asked_again = false;
    let mut flagged = false;
    // Logged on each change, so a bring-up can tell a silent receiver from
    // one that has no fix yet.
    let mut receiving = None;

    let mut last_solution = Instant::now();
    let mut silences: u8 = 0;
    let reconfigure_after =
        beacon_core::params::FirmwareParams::v0().gnss_reconfigure_after_silences;
    let mut buf = [0u8; 64];
    // p10: allow R2 -- embassy task: runs for the firmware's life; the watchdog bounds a stall
    loop {
        if let Ok(Ok(n)) = with_timeout(GNSS_SILENCE, uart.read(&mut buf)).await {
            for &b in buf.get(..n).unwrap_or(&[]) {
                match rx.push(b) {
                    Some(gnss::Output::Solution(fix)) => {
                        last_solution = Instant::now();
                        silences = 0;
                        if receiving != Some(true) {
                            receiving = Some(true);
                            defmt::info!("gnss receiving");
                            led::set_fault(Fault::GnssSilent, false);
                            shared::set_sensor_fault(Sensor::Gnss, false);
                        }
                        shared::post(match fix {
                            Some(fix) => AppEvent::Fix(fix),
                            None => AppEvent::NoFix,
                        });
                    }
                    // An M10 that reset and forgot its configuration (ADR 0039
                    // #8), or one that missed the first question. Its sentences
                    // give fixes, so no silence would ever ask it again.
                    Some(gnss::Output::Unexpected(what))
                        if (is_m10 || !asked_again) && Instant::now() >= check_from =>
                    {
                        defmt::warn!(
                            "gnss: {=[u8]:a} still arriving: asking the receiver again",
                            what
                        );
                        asked_again = !is_m10;
                        is_m10 = configure(&mut uart, &mut rx).await;
                        check_from = Instant::now() + Duration::from_millis(gnss::CONFIG_SETTLE_MS);
                    }
                    Some(gnss::Output::Unexpected(what))
                        if !flagged && Instant::now() >= check_from =>
                    {
                        flagged = true;
                        defmt::warn!("gnss config not applied: {=[u8]:a} still arriving", what);
                    }
                    _ => {}
                }
            }
        }
        if last_solution.elapsed() > GNSS_SILENCE {
            last_solution = Instant::now();
            if receiving != Some(false) {
                receiving = Some(false);
                defmt::warn!("gnss silent");
                led::set_fault(Fault::GnssSilent, true);
            }
            // Start the next sentence or frame from scratch: whatever the
            // decoder was in the middle of has not produced a fix (ADR 0037).
            rx = Fitted::default();
            shared::post(AppEvent::NoFix);
            // A receiver that reset without its backup supply forgot the
            // configuration and may speak another protocol: send it again
            // (ADR 0039 #8).
            silences = silences.saturating_add(1);
            if silences >= reconfigure_after {
                silences = 0;
                defmt::warn!(
                    "gnss silent {} times: re-sending the configuration",
                    reconfigure_after
                );
                // Cleared at the next solution (ADR 0129).
                shared::set_sensor_fault(Sensor::Gnss, true);
                is_m10 = configure(&mut uart, &mut rx).await;
                check_from = Instant::now() + Duration::from_millis(gnss::CONFIG_SETTLE_MS);
                asked_again = false;
                rx = Fitted::default();
                last_solution = Instant::now();
            }
        }
    }
}

/// Finds the fitted receiver and configures it (spec 10.1, ADR 0038). An M10
/// answers its first message; an L76K answers nothing to UBX and acknowledges
/// nothing of its own, so it is the receiver when no answer comes. A wrong
/// guess costs only the configuration: `Fitted` decodes both, and `gnss_task`
/// asks again on silence or on sentences the configuration switches off.
/// Returns whether an M10 answered.
async fn configure(uart: &mut Uart, rx: &mut Fitted) -> bool {
    let is_m10 = send_config::<M10>(uart, rx).await;
    if !is_m10 {
        defmt::info!("gnss: no answer to UBX");
        send_config::<L76k>(uart, rx).await;
    }
    defmt::info!(
        "gnss receiver {}",
        if is_m10 { M10::NAME } else { L76k::NAME }
    );
    is_m10
}

/// Sends `R`'s configuration messages. A message the receiver acknowledges is
/// retried up to three times on silence; one it does not is followed by a
/// pause. `false` if the first acknowledged message got no answer: no such
/// receiver listens, and the rest is not sent. Other failures are logged;
/// decoding continues regardless.
async fn send_config<R: Receiver>(uart: &mut Uart, rx: &mut Fitted) -> bool {
    let mut frame = [0u8; gnss::CONFIG_MAX];
    let mut answered = false;
    for step in 0..R::CONFIG_STEPS {
        let Some(msg) = R::config(step, &mut frame) else {
            defmt::error!("gnss config step {} does not fit", step);
            continue;
        };
        let bytes = frame.get(..msg.len).unwrap_or(&[]);
        match msg.after {
            After::PauseMs(ms) => {
                if let Ok(()) = uart_write(uart, bytes).await {
                    defmt::info!("gnss cfg {} sent", msg.name);
                } else {
                    defmt::warn!("gnss cfg {} write failed", msg.name);
                }
                Timer::after_millis(ms).await;
            }
            After::Ack => {
                let mut acked = None;
                for _attempt in 0..3 {
                    if uart_write(uart, bytes).await.is_err() {
                        Timer::after_millis(100).await;
                        continue;
                    }
                    acked = with_timeout(Duration::from_millis(1500), wait_ack(uart, rx))
                        .await
                        .ok();
                    if acked.is_some() {
                        break;
                    }
                }
                match acked {
                    Some(true) => defmt::info!("gnss cfg {} acked", msg.name),
                    Some(false) => defmt::warn!("gnss cfg {} NAKed", msg.name),
                    None if answered => defmt::warn!("gnss cfg {} no ack", msg.name),
                    None => return false,
                }
                answered = true;
            }
        }
    }
    true
}

async fn uart_write(uart: &mut Uart, mut bytes: &[u8]) -> Result<(), ()> {
    while !bytes.is_empty() {
        let n = uart.write(bytes).await.map_err(|_| ())?;
        bytes = bytes.get(n..).unwrap_or(&[]);
    }
    uart.flush().await.map_err(|_| ())
}

async fn wait_ack(uart: &mut Uart, rx: &mut Fitted) -> bool {
    let mut buf = [0u8; 64];
    // p10: allow R2 -- bounded by the caller's with_timeout
    loop {
        let Ok(n) = uart.read(&mut buf).await else {
            continue;
        };
        for &b in buf.get(..n).unwrap_or(&[]) {
            match rx.push(b) {
                Some(gnss::Output::Ack(ok)) => return ok,
                // An L76K, or an M10 that lost its configuration, keeps
                // reporting while it is asked: no fix waits for the answer.
                Some(gnss::Output::Solution(fix)) => {
                    shared::post(fix.map_or(AppEvent::NoFix, AppEvent::Fix));
                }
                _ => {}
            }
        }
    }
}

/// Consecutive failed interrupt-source reads before the accelerometer is reconfigured.
/// Initial guess: three reads span 600 ms, longer than an I2C glitch.
const INT1_SRC_READ_ATTEMPTS: u8 = 3;

#[embassy_executor::task]
pub async fn imu_task(mut i2c: Bus, mut int1: Input<'static>) -> ! {
    let mut threshold = IMU_THRESHOLD.wait().await;
    let refractory = beacon_core::params::FirmwareParams::v0()
        .impact_refractory
        .as_millis();
    // p10: allow R2 -- embassy task: runs for the firmware's life; the watchdog bounds a stall
    loop {
        let configured = configure_imu(&mut i2c, threshold).await.is_ok();
        shared::set_sensor_fault(Sensor::Accelerometer, !configured);
        if !configured {
            defmt::error!("accelerometer not responding; retrying in 10 s");
            Timer::after_secs(10).await;
            continue;
        }
        defmt::info!("accelerometer impact interrupt at {} g", threshold);
        let mut failed_reads: u8 = 0;
        // p10: allow R2 -- ends on reconfigure (break) or a new threshold
        loop {
            match embassy_futures::select::select(int1.wait_for_high(), IMU_THRESHOLD.wait()).await
            {
                embassy_futures::select::Either::First(()) => {
                    // Reading the source releases the latched interrupt. A failed read
                    // leaves it latched, so the impact waits there: retry, and
                    // reconfigure (which clears the latch) only when the reads keep
                    // failing. Never post without IA (ADR 0039 #6).
                    let mut src = [0u8];
                    if read_reg(&mut i2c, accel::INT_SRC, &mut src).await.is_err() {
                        failed_reads = failed_reads.saturating_add(1);
                        defmt::error!("accelerometer source read failed ({})", failed_reads);
                        Timer::after_millis(200).await;
                        if failed_reads >= INT1_SRC_READ_ATTEMPTS {
                            // Cleared again if the reconfiguration works.
                            shared::set_sensor_fault(Sensor::Accelerometer, true);
                            break;
                        }
                        continue;
                    }
                    failed_reads = 0;
                    if !accel::impact_fired(src[0]) {
                        defmt::warn!("INT1 high without an interrupt (src {:02x})", src[0]);
                        Timer::after_millis(200).await;
                        continue;
                    }
                    let mut raw = [0u8; 6];
                    let peak = match read_reg(&mut i2c, accel::OUT_XYZ, &mut raw).await {
                        Ok(()) => accel::peak_g(&raw),
                        Err(()) => 0,
                    };
                    // The interrupt guarantees ≥ threshold at the time it
                    // fired; the later sample may already be lower.
                    let g = peak.max(threshold);
                    defmt::info!("impact {} g (src {:02x})", g, src[0]);
                    shared::post(AppEvent::Impact { g });
                    // A knock that rings re-latches the interrupt meanwhile:
                    // clear it, so the ring is not a second impact (spec 10.1).
                    // A failed read leaves it latched, and it posts late.
                    Timer::after_millis(refractory).await;
                    let _ = read_reg(&mut i2c, accel::INT_SRC, &mut src).await;
                }
                embassy_futures::select::Either::Second(t) => {
                    threshold = t;
                    break;
                }
            }
        }
    }
}

/// One register read, marked busy for the watchdog task's stall log (10.6).
async fn read_reg(i2c: &mut Bus, reg: u8, buf: &mut [u8]) -> Result<(), ()> {
    shared::IMU_OP.start();
    let r = i2c
        .write_read(IMU_I2C_ADDR, &[reg], buf)
        .await
        .map_err(|_| ());
    shared::IMU_OP.end();
    r
}

async fn configure_imu(i2c: &mut Bus, g: u8) -> Result<(), ()> {
    shared::IMU_OP.start();
    let r = configure_imu_regs(i2c, g).await;
    shared::IMU_OP.end();
    r
}

async fn configure_imu_regs(i2c: &mut Bus, g: u8) -> Result<(), ()> {
    let mut who = [0u8];
    i2c.write_read(IMU_I2C_ADDR, &[accel::WHO_AM_I], &mut who)
        .await
        .map_err(|_| ())?;
    if who[0] != accel::WHO_AM_I_VALUE {
        defmt::error!("unexpected accelerometer WHO_AM_I {:02x}", who[0]);
        return Err(());
    }
    for (reg, val) in accel::impact_config(g) {
        i2c.write(IMU_I2C_ADDR, &[reg, val]).await.map_err(|_| ())?;
    }
    let mut src = [0u8];
    let _ = i2c
        .write_read(IMU_I2C_ADDR, &[accel::INT_SRC], &mut src)
        .await;
    Ok(())
}

//! GNSS (RAK12500, u-blox ZOE-M8Q) and accelerometer (RAK1904, LIS3DH) on
//! the shared I2C1 bus. Sources for addresses and pins: `fw_board::rak4631`.

use beacon_core::ubx::{self, NavPvt, UbxParser};
use embassy_embedded_hal::shared_bus::asynch::i2c::I2cDevice;
use embassy_nrf::gpio::{Input, Output};
use embassy_nrf::twim::Twim;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_time::{Duration, Instant, Timer, with_timeout};
use embedded_hal_async::i2c::I2c;
use fw_board::lis3dh;
use fw_board::rak4631::{GNSS_I2C_ADDR, GNSS_POWER_CYCLE_MS, IMU_I2C_ADDR};
use fw_board::ubx_ddc::{self, REG_BYTES_AVAILABLE, REG_DATA_STREAM};

use crate::shared::{self, AppEvent, IMU_THRESHOLD};

pub type Bus = I2cDevice<'static, CriticalSectionRawMutex, Twim<'static>>;

/// Poll period for the DDC stream; NAV-PVT arrives at 1 Hz.
const GNSS_POLL: Duration = Duration::from_millis(200);
/// No NAV-PVT for this long → report `NoFix`.
const GNSS_SILENCE: Duration = Duration::from_millis(2500);
const GNSS_CHUNK: usize = 128;

#[embassy_executor::task]
pub async fn gnss_task(mut i2c: Bus, mut power: Output<'static>) -> ! {
    // Power-cycle the module through 3V3_S (WB_IO2), as the RAK12500
    // example does; there is no dedicated reset line ([RAK12500-EX]).
    power.set_low();
    Timer::after_millis(GNSS_POWER_CYCLE_MS).await;
    power.set_high();
    Timer::after_millis(GNSS_POWER_CYCLE_MS).await;

    let mut parser = UbxParser::default();
    configure(&mut i2c, &mut parser).await;

    let mut last_pvt = Instant::now();
    let mut chunk = [0u8; GNSS_CHUNK];
    loop {
        Timer::after(GNSS_POLL).await;
        let mut avail = [0u8; 2];
        let n = match i2c
            .write_read(GNSS_I2C_ADDR, &[REG_BYTES_AVAILABLE], &mut avail)
            .await
        {
            Ok(()) => usize::from(ubx_ddc::bytes_available(avail)).min(GNSS_CHUNK),
            Err(_) => {
                defmt::warn!("gnss i2c error");
                0
            }
        };
        if n > 0 {
            let Some(dst) = chunk.get_mut(..n) else {
                continue;
            };
            if i2c
                .write_read(GNSS_I2C_ADDR, &[REG_DATA_STREAM], dst)
                .await
                .is_ok()
            {
                for &b in dst.iter() {
                    if let Some(msg) = parser.push(b)
                        && let Ok(pvt) = NavPvt::parse(&msg)
                    {
                        last_pvt = Instant::now();
                        shared::post(match pvt.to_fix() {
                            Some(fix) => AppEvent::Fix(fix),
                            None => AppEvent::NoFix,
                        });
                    }
                }
            }
        }
        if last_pvt.elapsed() > GNSS_SILENCE {
            last_pvt = Instant::now();
            shared::post(AppEvent::NoFix);
        }
    }
}

/// Sends CFG-PRT (UBX only on DDC), CFG-MSG (NAV-PVT each solution) and
/// CFG-RATE (1 Hz), waiting for each ACK. Failures are logged; NAV-PVT
/// polling continues regardless.
async fn configure(i2c: &mut Bus, parser: &mut UbxParser) {
    for msg in ubx_ddc::startup_sequence() {
        let mut acked = None;
        for _attempt in 0..3 {
            if i2c.write(GNSS_I2C_ADDR, msg.as_slice()).await.is_err() {
                Timer::after_millis(100).await;
                continue;
            }
            acked = with_timeout(
                Duration::from_millis(1000),
                wait_ack(i2c, parser, msg.class, msg.id),
            )
            .await
            .ok();
            if acked.is_some() {
                break;
            }
        }
        match acked {
            Some(true) => defmt::info!("gnss cfg {:02x}/{:02x} acked", msg.class, msg.id),
            Some(false) => defmt::warn!("gnss cfg {:02x}/{:02x} NAKed", msg.class, msg.id),
            None => defmt::warn!("gnss cfg {:02x}/{:02x} no ack", msg.class, msg.id),
        }
    }
}

async fn wait_ack(i2c: &mut Bus, parser: &mut UbxParser, class: u8, id: u8) -> bool {
    let mut chunk = [0u8; GNSS_CHUNK];
    loop {
        Timer::after_millis(50).await;
        let mut avail = [0u8; 2];
        if i2c
            .write_read(GNSS_I2C_ADDR, &[REG_BYTES_AVAILABLE], &mut avail)
            .await
            .is_err()
        {
            continue;
        }
        let n = usize::from(ubx_ddc::bytes_available(avail)).min(GNSS_CHUNK);
        let Some(dst) = chunk.get_mut(..n) else {
            continue;
        };
        if n == 0
            || i2c
                .write_read(GNSS_I2C_ADDR, &[REG_DATA_STREAM], dst)
                .await
                .is_err()
        {
            continue;
        }
        for &b in dst.iter() {
            if let Some(msg) = parser.push(b)
                && let Some(ack) = ubx::ack_for(&msg, class, id)
            {
                return ack;
            }
        }
    }
}

#[embassy_executor::task]
pub async fn imu_task(mut i2c: Bus, mut int1: Input<'static>) -> ! {
    let mut threshold = IMU_THRESHOLD.wait().await;
    loop {
        if configure_imu(&mut i2c, threshold).await.is_err() {
            defmt::error!("LIS3DH not responding; retrying in 10 s");
            Timer::after_secs(10).await;
            continue;
        }
        defmt::info!("LIS3DH impact interrupt at {} g", threshold);
        loop {
            match embassy_futures::select::select(int1.wait_for_high(), IMU_THRESHOLD.wait()).await
            {
                embassy_futures::select::Either::First(()) => {
                    // Reading INT1_SRC releases the latched interrupt.
                    let mut src = [0u8];
                    let _ = i2c
                        .write_read(IMU_I2C_ADDR, &[lis3dh::INT1_SRC], &mut src)
                        .await;
                    let mut raw = [0u8; 6];
                    let peak = match i2c
                        .write_read(IMU_I2C_ADDR, &[lis3dh::OUT_XYZ_AUTOINC], &mut raw)
                        .await
                    {
                        Ok(()) => lis3dh::peak_g(&raw),
                        Err(_) => 0,
                    };
                    // The interrupt guarantees ≥ threshold at the time it
                    // fired; the later sample may already be lower.
                    let g = peak.max(threshold);
                    defmt::info!("impact {} g (src {:02x})", g, src[0]);
                    shared::post(AppEvent::Impact { g });
                    Timer::after_millis(200).await;
                }
                embassy_futures::select::Either::Second(t) => {
                    threshold = t;
                    break;
                }
            }
        }
    }
}

async fn configure_imu(i2c: &mut Bus, g: u8) -> Result<(), ()> {
    let mut who = [0u8];
    i2c.write_read(IMU_I2C_ADDR, &[lis3dh::WHO_AM_I], &mut who)
        .await
        .map_err(|_| ())?;
    if who[0] != lis3dh::WHO_AM_I_VALUE {
        defmt::error!("unexpected LIS3DH WHO_AM_I {:02x}", who[0]);
        return Err(());
    }
    for (reg, val) in lis3dh::impact_config(g) {
        i2c.write(IMU_I2C_ADDR, &[reg, val]).await.map_err(|_| ())?;
    }
    let mut src = [0u8];
    let _ = i2c
        .write_read(IMU_I2C_ADDR, &[lis3dh::INT1_SRC], &mut src)
        .await;
    Ok(())
}

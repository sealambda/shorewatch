//! Tag radio task: transmit frames and listen in RX windows (spec 7.6).
//! The SX1262 sleeps between operations.

use core::cell::Cell;

use beacon_core::frame::MAX_FRAME_LEN;
use beacon_core::params::FirmwareParams;
use beacon_core::params::RadioConfig;
use embassy_futures::select::{Either3, select3};
use embassy_nrf::gpio::{Input, Output};
use embassy_nrf::spim::Spim;
use embassy_time::{Delay, Duration, Instant, TimeoutError, Timer, with_timeout};
use fw_board::modem::RadioSnoop;
use fw_board::radio::{self as lora_cfg, PUBLIC_NETWORK};
use fw_board::snoop_spi::SnoopSpi;
use lora_phy::iv::GenericSx126xInterfaceVariant;
use lora_phy::mod_params::{ModulationParams, PacketParams, RadioError};
use lora_phy::sx126x::{Sx126x, Sx1262};
use lora_phy::{LoRa, RxMode};

use crate::led::{self, Fault};
use crate::shared::{self, AppEvent, MAX_RX, RADIO_CMD, RadioCmd};

pub struct RadioHw {
    pub spim: Spim<'static>,
    pub nss: Output<'static>,
    pub reset: Output<'static>,
    pub dio1: Input<'static>,
    pub busy: Input<'static>,
    /// P1.05 antenna-switch power ([RAK4631-DS] `ANT_SW`), held high.
    pub ant_power: Output<'static>,
}

type Radio<'a> = LoRa<
    Sx126x<
        SnoopSpi<'a, Spim<'static>, Output<'static>, Delay>,
        GenericSx126xInterfaceVariant<Output<'static>, Input<'static>>,
        Sx1262,
    >,
    Delay,
>;

struct Params {
    cfg: RadioConfig,
    modulation: ModulationParams,
    rx: PacketParams,
    fw: FirmwareParams,
    tx_timeout: Duration,
}

#[embassy_executor::task]
pub async fn radio_task(hw: RadioHw) -> ! {
    let _ant_power = hw.ant_power;
    let snoop = Cell::new(RadioSnoop::default());
    let spi = SnoopSpi::new(hw.spim, hw.nss, Delay, &snoop);
    let iv = match GenericSx126xInterfaceVariant::new(hw.reset, hw.dio1, hw.busy, None, None) {
        Ok(iv) => iv,
        Err(e) => fatal("radio interface", e).await,
    };
    let kind = Sx126x::new(
        spi,
        iv,
        lora_cfg::sx1262_config(FirmwareParams::v0().rx_boost),
    );
    shared::RADIO_OP.start();
    let mut lora: Radio<'_> = match LoRa::new(kind, PUBLIC_NETWORK, Delay).await {
        Ok(l) => l,
        Err(e) => fatal("radio init", e).await,
    };
    let cfg = RadioConfig::tag_v0();
    let p = match lora_cfg::modulation(&mut lora, &cfg)
        .and_then(|m| lora_cfg::rx_packet(&mut lora, &cfg, &m).map(|rx| (m, rx)))
    {
        Ok((modulation, rx)) => Params {
            cfg,
            modulation,
            rx,
            fw: FirmwareParams::v0(),
            tx_timeout: tx_timeout(&cfg),
        },
        Err(e) => fatal("radio params", e).await,
    };
    sleep(&mut lora).await;
    shared::RADIO_OP.end();
    defmt::info!("SX1262 ready");
    shared::set_radio_ready();

    let mut next: Option<RadioCmd> = None;
    let mut errors: u8 = 0;
    // p10: allow R2 -- embassy task: runs for the firmware's life; the watchdog bounds a stall
    loop {
        let cmd = match next.take() {
            Some(c) => c,
            None => RADIO_CMD.receive().await,
        };
        shared::RADIO_OP.start();
        let ok = match cmd {
            RadioCmd::Transmit { frame, fix } => {
                transmit(&mut lora, &p, frame.as_slice(), fix).await
            }
            RadioCmd::OpenRx { from_ms, until_ms } => {
                let (ok, cmd) = rx_window(&mut lora, &p, &snoop, from_ms, until_ms).await;
                next = cmd;
                ok
            }
        };
        sleep(&mut lora).await;
        errors = if ok { 0 } else { errors.saturating_add(1) };
        if errors >= p.fw.radio_reinit_after_errors {
            // Reset and re-initialise the SX1262 (ADR 0039 #2). If that fails
            // too, stay busy: the watchdog resets the tag.
            defmt::error!("radio: {} errors in a row, re-initialising", errors);
            if let Err(e) = lora.init().await {
                fatal("radio re-init", e).await;
            }
            sleep(&mut lora).await;
            errors = 0;
        }
        shared::RADIO_OP.end();
    }
}

/// The TX limit: twice the airtime of the longest frame, a RELAY of
/// distress (6.7), plus the margin.
fn tx_timeout(cfg: &RadioConfig) -> Duration {
    let airtime = beacon_core::airtime::airtime_us(&cfg.modulation(), MAX_FRAME_LEN);
    let limit = FirmwareParams::v0().tx_timeout(airtime);
    Duration::from_millis(limit.as_millis())
}

/// Transmits one frame; false on an error or a timeout. The status LED shows
/// it with `fix`, the tag's own `fix_valid` (spec 10.8).
async fn transmit(lora: &mut Radio<'_>, p: &Params, frame: &[u8], fix: bool) -> bool {
    let mut tx = match lora_cfg::tx_packet(lora, &p.cfg, &p.modulation) {
        Ok(tx) => tx,
        Err(e) => {
            defmt::error!("tx params: {}", e);
            return false;
        }
    };
    let power = i32::from(p.cfg.tx_power_dbm);
    let prepare = Duration::from_millis(p.fw.radio_prepare_timeout.as_millis());
    match with_timeout(
        prepare,
        lora.prepare_for_tx(&p.modulation, &mut tx, power, frame),
    )
    .await
    {
        Ok(Ok(())) => {}
        Ok(Err(e)) => {
            defmt::error!("prepare_for_tx: {}", e);
            return false;
        }
        Err(TimeoutError) => {
            defmt::error!("prepare_for_tx: timeout");
            return false;
        }
    }
    led::transmitting(true);
    let done = with_timeout(p.tx_timeout, lora.tx()).await;
    led::transmitting(false);
    match done {
        Ok(Ok(())) => {
            led::frame_sent(fix);
            shared::post(AppEvent::TxDone {
                end_ms: shared::now_ms(),
            });
            true
        }
        Ok(Err(e)) => {
            defmt::error!("tx: {}", e);
            false
        }
        Err(TimeoutError) => {
            defmt::error!("tx: no TX_DONE within {} ms", p.tx_timeout.as_millis());
            false
        }
    }
}

/// Listens from `from_ms` to `until_ms`, posting every CRC-valid frame.
/// Returns whether the radio worked, and a command that arrived meanwhile (it
/// ends the window early).
async fn rx_window(
    lora: &mut Radio<'_>,
    p: &Params,
    snoop: &Cell<RadioSnoop>,
    from_ms: u64,
    until_ms: u64,
) -> (bool, Option<RadioCmd>) {
    Timer::at(Instant::from_millis(from_ms)).await;
    let until = Instant::from_millis(until_ms);
    let mut buf = [0u8; 255];
    let mut prepared = false;
    while Instant::now() < until {
        if !prepared {
            snoop.set(RadioSnoop::default());
            let prepare = Duration::from_millis(p.fw.radio_prepare_timeout.as_millis());
            match with_timeout(
                prepare,
                lora.prepare_for_rx(RxMode::Continuous, &p.modulation, &p.rx),
            )
            .await
            {
                Ok(Ok(())) => {}
                Ok(Err(e)) => {
                    defmt::error!("prepare_for_rx: {}", e);
                    return (false, None);
                }
                Err(TimeoutError) => {
                    defmt::error!("prepare_for_rx: timeout");
                    return (false, None);
                }
            }
            prepared = true;
        }
        match select3(
            lora.rx(&p.rx, &mut buf),
            Timer::at(until),
            RADIO_CMD.receive(),
        )
        .await
        {
            Either3::First(Ok((len, _))) => {
                let s = snoop.get();
                snoop.set(RadioSnoop::default());
                let n = usize::from(len);
                if !s.crc_ok() || n > MAX_RX {
                    continue;
                }
                let mut frame = [0u8; MAX_RX];
                if let (Some(dst), Some(src)) = (frame.get_mut(..n), buf.get(..n)) {
                    dst.copy_from_slice(src);
                }
                shared::post(AppEvent::Rx {
                    len: n,
                    buf: frame,
                    rssi_dbm_x10: s.rssi_x10,
                    snr_db_x10: s.snr_x10,
                });
                led::heard();
            }
            Either3::First(Err(e)) => {
                defmt::warn!("rx: {}", e);
                prepared = false;
            }
            Either3::Second(()) => return (true, None),
            Either3::Third(cmd) => return (true, Some(cmd)),
        }
    }
    (true, None)
}

/// `SetSleep` is only valid from STDBY (SX1262 datasheet §13.1.1), and after an
/// RX window the chip is still receiving, so go through standby first
/// (Meshtastic does the same).
async fn sleep(lora: &mut Radio<'_>) {
    if let Err(e) = lora.enter_standby().await {
        defmt::warn!("radio standby: {}", e);
    }
    if let Err(e) = lora.sleep(true).await {
        defmt::warn!("radio sleep: {}", e);
    }
}

/// Parks the radio task marked busy, so the watchdog resets the tag and the
/// boot resumes its state (spec 10.6, ADR 0039 #2).
async fn fatal(what: &str, e: RadioError) -> ! {
    defmt::error!("{}: {}; waiting for the watchdog", what, e);
    led::set_fault(Fault::Radio, true);
    shared::RADIO_OP.start();
    // p10: allow R2 -- parks marked busy until the watchdog resets
    loop {
        Timer::after_secs(3600).await;
    }
}

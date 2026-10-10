//! Tag radio task: transmit frames and listen in RX windows (spec 7.6).
//! The SX1262 sleeps between operations.

use core::cell::Cell;

use beacon_core::params::RadioConfig;
use embassy_futures::select::{Either3, select3};
use embassy_nrf::gpio::{Input, Output};
use embassy_nrf::spim::Spim;
use embassy_time::{Delay, Instant, Timer};
use fw_board::modem::RadioSnoop;
use fw_board::radio::{self as lora_cfg, PUBLIC_NETWORK};
use fw_board::snoop_spi::SnoopSpi;
use lora_phy::iv::GenericSx126xInterfaceVariant;
use lora_phy::mod_params::{ModulationParams, PacketParams, RadioError};
use lora_phy::sx126x::{Sx126x, Sx1262};
use lora_phy::{LoRa, RxMode};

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
}

#[embassy_executor::task]
pub async fn radio_task(hw: RadioHw) {
    let _ant_power = hw.ant_power;
    let snoop = Cell::new(RadioSnoop::default());
    let spi = SnoopSpi::new(hw.spim, hw.nss, Delay, &snoop);
    let iv = match GenericSx126xInterfaceVariant::new(hw.reset, hw.dio1, hw.busy, None, None) {
        Ok(iv) => iv,
        Err(e) => return fatal("radio interface", e).await,
    };
    let kind = Sx126x::new(spi, iv, lora_cfg::sx1262_config(false));
    let mut lora: Radio<'_> = match LoRa::new(kind, PUBLIC_NETWORK, Delay).await {
        Ok(l) => l,
        Err(e) => return fatal("radio init", e).await,
    };
    let cfg = RadioConfig::tag_v0();
    let p = match lora_cfg::modulation(&mut lora, &cfg)
        .and_then(|m| lora_cfg::rx_packet(&mut lora, &cfg, &m).map(|rx| (m, rx)))
    {
        Ok((modulation, rx)) => Params {
            cfg,
            modulation,
            rx,
        },
        Err(e) => return fatal("radio params", e).await,
    };
    sleep(&mut lora).await;
    defmt::info!("SX1262 ready");

    let mut next: Option<RadioCmd> = None;
    loop {
        let cmd = match next.take() {
            Some(c) => c,
            None => RADIO_CMD.receive().await,
        };
        match cmd {
            RadioCmd::Transmit { frame } => {
                transmit(&mut lora, &p, frame.as_slice()).await;
                sleep(&mut lora).await;
            }
            RadioCmd::OpenRx { from_ms, until_ms } => {
                next = rx_window(&mut lora, &p, &snoop, from_ms, until_ms).await;
                sleep(&mut lora).await;
            }
        }
    }
}

async fn transmit(lora: &mut Radio<'_>, p: &Params, frame: &[u8]) {
    let mut tx = match lora_cfg::tx_packet(lora, &p.cfg, &p.modulation) {
        Ok(tx) => tx,
        Err(e) => {
            defmt::error!("tx params: {}", e);
            return;
        }
    };
    let power = i32::from(p.cfg.tx_power_dbm);
    if let Err(e) = lora
        .prepare_for_tx(&p.modulation, &mut tx, power, frame)
        .await
    {
        defmt::error!("prepare_for_tx: {}", e);
        return;
    }
    match lora.tx().await {
        Ok(()) => shared::post(AppEvent::TxDone {
            end_ms: shared::now_ms(),
        }),
        Err(e) => defmt::error!("tx: {}", e),
    }
}

/// Listens from `from_ms` to `until_ms`, posting every CRC-valid frame.
/// Returns a command that arrived meanwhile (it ends the window early).
async fn rx_window(
    lora: &mut Radio<'_>,
    p: &Params,
    snoop: &Cell<RadioSnoop>,
    from_ms: u64,
    until_ms: u64,
) -> Option<RadioCmd> {
    Timer::at(Instant::from_millis(from_ms)).await;
    let until = Instant::from_millis(until_ms);
    let mut buf = [0u8; 255];
    let mut prepared = false;
    while Instant::now() < until {
        if !prepared {
            snoop.set(RadioSnoop::default());
            if let Err(e) = lora
                .prepare_for_rx(RxMode::Continuous, &p.modulation, &p.rx)
                .await
            {
                defmt::error!("prepare_for_rx: {}", e);
                return None;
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
            }
            Either3::First(Err(e)) => {
                defmt::warn!("rx: {}", e);
                prepared = false;
            }
            Either3::Second(()) => return None,
            Either3::Third(cmd) => return Some(cmd),
        }
    }
    None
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

async fn fatal(what: &str, e: RadioError) {
    defmt::error!("{}: {}", what, e);
    loop {
        Timer::after_secs(3600).await;
    }
}

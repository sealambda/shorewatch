//! The radio task: continuous RX, scheduled TX, duty-cycle ledger (spec 8, 10.2).
//!
//! The modem never decodes application frames and never holds the key.

use core::cell::Cell;
use core::sync::atomic::Ordering;

use beacon_core::airtime;
use beacon_core::duty::DutyLedger;
use beacon_core::modem_proto::RejectReason;
use beacon_core::modem_proto::{MAX_LORA_FRAME, ModemMsg};
use beacon_core::params::RadioConfig;
use embassy_futures::select::{Either3, select3};
use embassy_nrf::gpio::{Input, Output};
use embassy_nrf::spim::Spim;
use embassy_time::{Delay, Duration, Instant, Timer};
use fw_board::modem::{RadioSnoop, Scheduled, TX_QUEUE, admit_tx, config_ok};
use fw_board::radio::{self as lora_cfg, PUBLIC_NETWORK};
use fw_board::snoop_spi::SnoopSpi;
use lora_phy::iv::GenericSx126xInterfaceVariant;
use lora_phy::mod_params::{ModulationParams, PacketParams, RadioError};
use lora_phy::sx126x::{Sx126x, Sx1262};
use lora_phy::{LoRa, RxMode};

use crate::shared::{self, CONFIG, LED, Led, RADIO_CMD, RadioCmd};

/// Pins and bus for the SX1262 (sources in `fw_board::rak4631`).
pub struct RadioHw {
    pub spim: Spim<'static>,
    pub nss: Output<'static>,
    pub reset: Output<'static>,
    pub dio1: Input<'static>,
    pub busy: Input<'static>,
    /// P1.05 antenna-switch power, held high for the task's lifetime.
    pub ant_power: Output<'static>,
}

/// Restart RX after this long without any radio activity, so a hung SX1262
/// shows up as a missing heartbeat and the watchdog resets the modem.
const IDLE_RESTART: Duration = Duration::from_secs(30);
/// Wake this early before a scheduled TX to load the payload.
const TX_PREPARE_LEAD: Duration = Duration::from_millis(5);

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

fn params(lora: &mut Radio<'_>, cfg: RadioConfig) -> Result<Params, RadioError> {
    let modulation = lora_cfg::modulation(lora, &cfg)?;
    let rx = lora_cfg::rx_packet(lora, &cfg, &modulation)?;
    Ok(Params {
        cfg,
        modulation,
        rx,
    })
}

struct PendingTx {
    start_us: u64,
    airtime_us: u32,
    len: usize,
    frame: [u8; MAX_LORA_FRAME],
}

/// Scheduled transmissions, at most [`TX_QUEUE`], never overlapping.
struct TxQueue {
    slots: [Option<PendingTx>; TX_QUEUE],
}

impl TxQueue {
    fn new() -> Self {
        Self {
            slots: core::array::from_fn(|_| None),
        }
    }

    fn scheduled(&self) -> [Option<Scheduled>; TX_QUEUE] {
        core::array::from_fn(|i| {
            self.slots
                .get(i)
                .and_then(|s| s.as_ref().map(|t| (t.start_us, t.airtime_us)))
        })
    }

    fn insert(&mut self, t: PendingTx) {
        if let Some(slot) = self.slots.iter_mut().find(|s| s.is_none()) {
            *slot = Some(t);
        }
    }

    /// Start time of the earliest scheduled transmission.
    fn next_start(&self) -> Option<u64> {
        self.slots.iter().flatten().map(|t| t.start_us).min()
    }

    fn take_earliest(&mut self) -> Option<PendingTx> {
        let start = self.next_start()?;
        self.slots
            .iter_mut()
            .find(|s| s.as_ref().is_some_and(|t| t.start_us == start))
            .and_then(Option::take)
    }
}

fn instant_us(us: u64) -> Instant {
    Instant::from_micros(us)
}

#[embassy_executor::task]
pub async fn radio_task(hw: RadioHw) -> ! {
    run(hw).await
}

// p10: allow R4 -- 74 lines: the select loop over the radio's local state; each arm is one call
async fn run(hw: RadioHw) -> ! {
    let snoop = Cell::new(RadioSnoop::default());
    let (_ant_power, mut lora, mut p) = bring_up(hw, &snoop).await;
    defmt::info!("SX1262 ready");

    let mut config_valid = true;
    let mut ledger: DutyLedger = DutyLedger::hourly(100);
    let mut queue = TxQueue::new();
    let mut rx_ready = false;
    let mut last_activity = Instant::now();
    let mut buf = [0u8; MAX_LORA_FRAME];
    let mut rx_errors: u8 = 0;

    // p10: allow R2 -- embassy task: runs for the firmware's life; the watchdog bounds a stall
    loop {
        shared::DUTY_USED_MS.store(
            u32::try_from(ledger.used_us(shared::now_us()) / 1000).unwrap_or(u32::MAX),
            Ordering::Relaxed,
        );
        if !rx_ready {
            rx_ready = setup_rx(&mut lora, &mut p, &snoop, &mut rx_errors).await;
            if !rx_ready {
                Timer::after_millis(100).await;
                continue;
            }
        }
        let deadline = match queue.next_start() {
            Some(start) => instant_us(start)
                .checked_sub(TX_PREPARE_LEAD)
                .unwrap_or(Instant::now()),
            None => last_activity + IDLE_RESTART,
        };
        let ev = select3(
            lora.rx(&p.rx, &mut buf),
            RADIO_CMD.receive(),
            Timer::at(deadline),
        )
        .await;
        match ev {
            Either3::First(Ok((len, _status))) => {
                // A packet proves the RX path; under steady traffic RX is
                // never set up again, so this is the usual heartbeat.
                shared::heartbeat();
                last_activity = Instant::now();
                forward_rx(&snoop, len, &buf);
            }
            Either3::First(Err(e)) => {
                defmt::warn!("rx: {}", e);
                rx_ready = false;
            }
            Either3::Second(RadioCmd::Config(c)) => {
                config_valid = apply_config(&mut lora, c, &mut p);
                // An applied config needs RX set up again; a refused one
                // leaves RX running on the last good config.
                rx_ready = rx_ready && !config_valid;
            }
            Either3::Second(RadioCmd::Tx {
                tx_at_us,
                len,
                frame,
            }) => {
                let admitted = queue_tx(&mut queue, &p, &ledger, config_valid, tx_at_us, len);
                match admitted {
                    Ok(t) => queue.insert(PendingTx { frame, ..t }),
                    Err(reason) => shared::send(&ModemMsg::TxRejected { reason }),
                }
            }
            Either3::Third(()) => {
                rx_ready = false;
                last_activity = Instant::now();
                if let Some(t) = queue.take_earliest() {
                    transmit(&mut lora, &p, &t, &mut ledger).await;
                }
            }
        }
    }
}

/// Builds the SX1262 driver on `RadioConfig::station_v0()`. Returns the
/// antenna-switch power pin, which must stay held for the radio's life.
async fn bring_up(hw: RadioHw, snoop: &Cell<RadioSnoop>) -> (Output<'static>, Radio<'_>, Params) {
    let spi = SnoopSpi::new(hw.spim, hw.nss, Delay, snoop);
    let iv = match GenericSx126xInterfaceVariant::new(hw.reset, hw.dio1, hw.busy, None, None) {
        Ok(iv) => iv,
        Err(e) => fatal("radio interface", e).await,
    };
    let kind = Sx126x::new(spi, iv, lora_cfg::sx1262_config(true));
    let mut lora: Radio<'_> = match LoRa::new(kind, PUBLIC_NETWORK, Delay).await {
        Ok(l) => l,
        Err(e) => fatal("radio init", e).await,
    };
    let p = match params(&mut lora, RadioConfig::station_v0()) {
        Ok(p) => p,
        Err(e) => fatal("radio params", e).await,
    };
    (hw.ant_power, lora, p)
}

/// Sets RX up; true when it is ready. The heartbeat proves the radio answers,
/// not only that the loop runs (ADR 0039 #10): it comes from a successful RX
/// set-up, a received packet or a completed TX. A quiet channel restarts RX
/// every `IDLE_RESTART`, so one of them happens at least that often. After `radio_reinit_after_errors` failures in
/// a row the SX1262 is reset and re-initialised; if that fails, the task parks
/// with a stale heartbeat and the watchdog resets the modem.
async fn setup_rx(
    lora: &mut Radio<'_>,
    p: &mut Params,
    snoop: &Cell<RadioSnoop>,
    errors: &mut u8,
) -> bool {
    snoop.set(RadioSnoop::default());
    match lora
        .prepare_for_rx(RxMode::Continuous, &p.modulation, &p.rx)
        .await
    {
        Ok(()) => {
            *errors = 0;
            shared::heartbeat();
            return true;
        }
        Err(e) => {
            defmt::error!("prepare_for_rx: {}", e);
            shared::log(3, "radio rx setup failed");
        }
    }
    *errors = errors.saturating_add(1);
    if *errors >= beacon_core::params::FirmwareParams::v0().radio_reinit_after_errors {
        *errors = 0;
        shared::log(3, "radio re-init");
        if let Err(e) = lora.init().await {
            fatal("radio re-init", e).await;
        }
        match params(lora, p.cfg) {
            Ok(np) => *p = np,
            Err(e) => fatal("radio params", e).await,
        }
    }
    false
}

/// Admits a TX request against the queue, the config and the duty ledger
/// (spec 10.5); the caller adds the frame.
fn queue_tx(
    queue: &mut TxQueue,
    p: &Params,
    ledger: &DutyLedger,
    config_valid: bool,
    tx_at_us: u64,
    len: usize,
) -> Result<PendingTx, RejectReason> {
    let airtime_us = airtime::airtime_us(&p.cfg.modulation(), len);
    let start_us = admit_tx(
        shared::now_us(),
        tx_at_us,
        len,
        airtime_us,
        &queue.scheduled(),
        config_valid,
        ledger,
    )?;
    Ok(PendingTx {
        start_us,
        airtime_us,
        len,
        frame: [0; MAX_LORA_FRAME],
    })
}

/// Forwards a received frame to the host if its CRC is good.
fn forward_rx(snoop: &Cell<RadioSnoop>, len: u8, buf: &[u8; MAX_LORA_FRAME]) {
    let rx_done_us = shared::now_us();
    let s = snoop.get();
    snoop.set(RadioSnoop::default());
    if s.crc_ok() {
        shared::RX_COUNT.fetch_add(1, Ordering::Relaxed);
        let _ = LED.try_send(Led::Rx);
        let n = usize::from(len).min(MAX_LORA_FRAME);
        shared::send(&ModemMsg::Rx {
            rx_done_us,
            rssi_dbm_x10: s.rssi_x10,
            snr_db_x10: s.snr_x10,
            frame: buf.get(..n).unwrap_or(&[]),
        });
    } else {
        shared::CRC_ERRORS.fetch_add(1, Ordering::Relaxed);
    }
}

/// Applies a CONFIG; returns whether TX is allowed. An invalid one keeps RX on
/// the last good config and refuses TX until a valid CONFIG arrives
/// (`TX_REJECTED` reason 4, ADR 0031).
fn apply_config(lora: &mut Radio<'_>, c: RadioConfig, p: &mut Params) -> bool {
    if !config_ok(&c) {
        shared::log(
            3,
            "CONFIG rejected: outside sub-band, bad SF/BW/CR, power or sync word",
        );
        return false;
    }
    match params(lora, c) {
        Ok(np) => {
            *p = np;
            CONFIG.lock(|cell| cell.set(c));
            defmt::info!("CONFIG applied: {} Hz SF{}", c.freq_hz, c.sf);
            true
        }
        Err(e) => {
            defmt::error!("CONFIG params: {}", e);
            false
        }
    }
}

async fn transmit(lora: &mut Radio<'_>, p: &Params, t: &PendingTx, ledger: &mut DutyLedger) {
    let frame = t.frame.get(..t.len).unwrap_or(&[]);
    let mut tx = match lora_cfg::tx_packet(lora, &p.cfg, &p.modulation) {
        Ok(tx) => tx,
        Err(e) => {
            defmt::error!("tx params: {}", e);
            return;
        }
    };
    if let Err(e) = lora
        .prepare_for_tx(&p.modulation, &mut tx, i32::from(p.cfg.tx_power_dbm), frame)
        .await
    {
        defmt::error!("prepare_for_tx: {}", e);
        shared::log(3, "radio tx setup failed");
        return;
    }
    Timer::at(instant_us(t.start_us)).await;
    let _ = LED.try_send(Led::TxStart);
    // Charge the ledger before transmitting so a failure cannot under-count.
    ledger.record(t.start_us, u64::from(t.airtime_us));
    let result = lora.tx().await;
    let _ = LED.try_send(Led::TxEnd);
    match result {
        Ok(()) => {
            shared::heartbeat();
            shared::send(&ModemMsg::TxDone {
                tx_end_us: shared::now_us(),
                airtime_us: t.airtime_us,
            });
        }
        Err(e) => {
            defmt::error!("tx: {}", e);
            shared::log(3, "radio tx failed");
        }
    }
}

/// Unrecoverable radio failure: report it and stop the heartbeat, so the
/// watchdog resets the modem.
async fn fatal(what: &str, e: RadioError) -> ! {
    defmt::error!("{}: {}", what, e);
    shared::log(3, what);
    // p10: allow R2 -- parks with a stale heartbeat until the watchdog resets
    loop {
        Timer::after_secs(3600).await;
    }
}

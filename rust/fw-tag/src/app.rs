//! The application task: owns `TagApp`, maps hardware events to
//! `tag::Event` and executes every `Action` in order (spec 9, 10.1).

use beacon_core::crypto::Keys;
use beacon_core::state::Pattern;
use beacon_core::tag::{Action, ActionBuf, Event, RxFrame, SeqReserve, TagApp};
use beacon_core::{CoreError, Instant as CoreInstant};
use embassy_futures::select::{Either4, select4};
use embassy_time::{Instant, Timer};
use fw_board::rng::SplitMix64;

use crate::shared::{
    self, APP_EVENTS, AppEvent, BUTTON, BUZZ, IMU_THRESHOLD, RADIO_CMD, RELOAD, RadioCmd, STORAGE,
};

/// How often `handle` runs without other events (ADR 0005: at least 1 Hz).
const TICK_MS: u64 = 1000;
/// Flash writes of `seq_reserved` are retried this many times.
const PERSIST_ATTEMPTS: u8 = 3;

// One short-lived value on the app task's stack; no allocator to box it.
#[allow(clippy::large_enum_variant)]
enum Loaded {
    Ready(TagApp),
    /// Not provisioned yet (or storage unusable): wait for the console.
    Idle,
}

async fn load() -> Loaded {
    let mut guard = STORAGE.lock().await;
    let Some(storage) = guard.as_mut() else {
        defmt::error!("no storage: tag cannot transmit");
        return Loaded::Idle;
    };
    let cfg = match storage.load_config().await {
        Ok(c) => c,
        Err(e) => {
            defmt::error!("config unreadable: {}", e);
            return Loaded::Idle;
        }
    };
    // A corrupt seq record could lead to reusing sequence numbers under the
    // same key, so the tag stays silent until re-provisioned (ADR 0033).
    let seq_reserved = match storage.load_seq_reserved().await {
        Ok(v) => v,
        Err(e) => {
            defmt::error!("seq_reserved unreadable: {}", e);
            return Loaded::Idle;
        }
    };
    let (Some(tag_cfg), Some(key)) = (cfg.tag_config(), cfg.key) else {
        defmt::warn!("not provisioned: use the USB console (id, key, show)");
        return Loaded::Idle;
    };
    IMU_THRESHOLD.signal(tag_cfg.params.g_impact);
    match TagApp::new(tag_cfg, Keys::derive(&key), seq_reserved) {
        Ok(app) => {
            defmt::info!(
                "tag {:06x} ready, seq {}, test mode {}",
                tag_cfg.id,
                seq_reserved,
                tag_cfg.test_mode
            );
            Loaded::Ready(app)
        }
        Err(e) => {
            defmt::error!("TagApp: {}", defmt::Debug2Format(&e));
            Loaded::Idle
        }
    }
}

#[embassy_executor::task]
pub async fn app_task(seed: u64) -> ! {
    let mut rng = SplitMix64::new(seed);
    loop {
        match load().await {
            Loaded::Idle => {
                // Drain hardware events while unprovisioned; wait for the console.
                loop {
                    shared::app_alive();
                    let tick = Timer::after_millis(TICK_MS);
                    if let Either4::Fourth(()) =
                        select4(BUTTON.receive(), APP_EVENTS.receive(), tick, RELOAD.wait()).await
                    {
                        break;
                    }
                }
            }
            Loaded::Ready(app) => run(app, &mut rng).await,
        }
    }
}

/// Runs until the console asks for a reload.
async fn run(mut app: TagApp, rng: &mut SplitMix64) {
    let mut out = ActionBuf::new();
    loop {
        shared::app_alive();
        let now = shared::now_ms();
        let next = app
            .next_tx_at()
            .map_or(now + TICK_MS, |t| t.as_millis().min(now + TICK_MS));
        // `select4` polls in order: a press goes before queued sensor events.
        let ev = select4(
            BUTTON.receive(),
            APP_EVENTS.receive(),
            Timer::at(Instant::from_millis(next)),
            RELOAD.wait(),
        )
        .await;
        let now = CoreInstant::from_millis(shared::now_ms());
        out.clear();
        let result = match &ev {
            Either4::First(p) => app.handle(now, Event::Button(*p), rng, &mut out),
            Either4::Second(e) => app.handle(now, to_event(e), rng, &mut out),
            Either4::Third(()) => app.handle(now, Event::Tick, rng, &mut out),
            Either4::Fourth(()) => {
                defmt::info!("reloading configuration");
                return;
            }
        };
        if let Err(e) = result {
            match e {
                CoreError::SeqExhausted => {
                    defmt::error!("sequence space exhausted: re-provision this tag");
                }
                other => defmt::error!("TagApp: {}", defmt::Debug2Format(&other)),
            }
        }
        for action in out.drain() {
            execute(action).await;
        }
    }
}

fn to_event(e: &AppEvent) -> Event<'_> {
    match e {
        AppEvent::Fix(f) => Event::Fix(*f),
        AppEvent::NoFix => Event::NoFix,
        AppEvent::Impact { g } => Event::Impact { g: *g },
        AppEvent::Battery { percent } => Event::Battery { percent: *percent },
        AppEvent::Rx {
            len,
            buf,
            rssi_dbm_x10,
            snr_db_x10,
        } => Event::Rx(RxFrame {
            bytes: buf.get(..*len).unwrap_or(&[]),
            rssi_dbm_x10: *rssi_dbm_x10,
            snr_db_x10: *snr_db_x10,
        }),
        AppEvent::TxDone { end_ms } => Event::TxDone {
            end: CoreInstant::from_millis(*end_ms),
        },
    }
}

async fn execute(action: Action) {
    match action {
        Action::Persist(SeqReserve(v)) => persist(v).await,
        Action::Transmit {
            frame,
            msg_type,
            seq,
            ..
        } => {
            defmt::debug!("tx {} seq {}", defmt::Debug2Format(&msg_type), seq);
            // Await queue space: TX order matters more than latency here.
            RADIO_CMD.send(RadioCmd::Transmit { frame }).await;
        }
        Action::OpenRx { from, until } => {
            RADIO_CMD
                .send(RadioCmd::OpenRx {
                    from_ms: from.as_millis(),
                    until_ms: until.as_millis(),
                })
                .await;
        }
        Action::Buzz(p) => buzz(p),
        Action::StateChanged { from, to, cause } => defmt::info!(
            "state {} -> {} ({})",
            from.name(),
            to.name(),
            defmt::Debug2Format(&cause)
        ),
        Action::SeenAccepted { level, from_id } => {
            defmt::info!("SEEN {} from {:06x}", defmt::Debug2Format(&level), from_id);
        }
    }
}

/// Writes `seq_reserved` before the transmission that needs it (spec 6.5).
/// A persistent flash failure is logged, the rider hears the low-battery
/// warning beep, and transmission continues: staying silent in an emergency is
/// worse than a possible seq reuse (ADR 0033, confirmed 2026-10-04).
async fn persist(v: u32) {
    let mut guard = STORAGE.lock().await;
    let Some(storage) = guard.as_mut() else {
        defmt::error!("no storage for seq_reserved {}", v);
        buzz(Pattern::LowBattery);
        return;
    };
    for attempt in 1..=PERSIST_ATTEMPTS {
        match storage.save_seq_reserved(v).await {
            Ok(()) => return,
            Err(e) => defmt::error!("persist seq_reserved {} attempt {}: {}", v, attempt, e),
        }
    }
    buzz(Pattern::LowBattery);
}

fn buzz(p: Pattern) {
    if BUZZ.try_send(p).is_err() {
        defmt::debug!("buzzer busy, pattern dropped");
    }
}

//! The application task: owns `TagApp`, maps hardware events to
//! `tag::Event` and executes every `Action` in order (spec 9, 10.1).

use beacon_core::crypto::Keys;
use beacon_core::params::FirmwareParams;
use beacon_core::state::{Pattern, Retained, Start};
use beacon_core::tag::{Action, ActionBuf, Event, RxFrame, SeqReserve, TagApp};
use beacon_core::{CoreError, Instant as CoreInstant};
use embassy_futures::select::{Either4, select4};
use embassy_time::{Instant, Timer};
use fw_board::rng::SplitMix64;

use crate::led::{self, Fault};
use crate::shared::{
    self, APP_EVENTS, AppEvent, BUTTON, BUZZ, IMU_THRESHOLD, RADIO_CMD, RELOAD, RadioCmd, STORAGE,
};
use crate::storage::StorageError;

/// How often `handle` runs without other events (ADR 0005: at least 1 Hz).
const TICK_MS: u64 = 1000;

// One short-lived value on the app task's stack; no allocator to box it.
#[allow(clippy::large_enum_variant)]
enum Loaded {
    Ready(TagApp),
    /// Not provisioned yet (or storage unusable): wait for the console.
    Idle,
}

async fn load(start: Start) -> Loaded {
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
    led::set_test_mode(tag_cfg.test_mode);
    // Resume what a reset interrupted (spec 7.8, ADR 0039 #1). A console
    // reload passes the start of the boot again, which resumes the same state.
    let kept = storage.load_retained().await;
    let resume = kept.after(start);
    // Store what was actually resumed, so a later fault reset cannot bring
    // back a session this start dropped.
    if resume != kept
        && let Err(e) = storage.save_retained(resume).await
    {
        defmt::error!("retain after start: {}", e);
    }
    match TagApp::new(tag_cfg, Keys::derive(&key), seq_reserved) {
        Ok(mut app) => {
            defmt::info!(
                "tag {:06x} ready, seq {}, test mode {}",
                tag_cfg.id,
                seq_reserved,
                tag_cfg.test_mode
            );
            if resume != Retained::default() {
                defmt::warn!(
                    "resuming {} after {} (SEEN level {})",
                    resume.state.name(),
                    start_label(start),
                    resume.seen_level
                );
            }
            app.resume(resume);
            Loaded::Ready(app)
        }
        Err(e) => {
            defmt::error!("TagApp: {}", defmt::Debug2Format(&e));
            Loaded::Idle
        }
    }
}

#[embassy_executor::task]
pub async fn app_task(seed: u64, start: Start) -> ! {
    let mut rng = SplitMix64::new(seed);
    // p10: allow R2 -- embassy task: runs for the firmware's life; the watchdog bounds a stall
    loop {
        // Loading may repair a torn flash write; the watchdog counts from here.
        shared::app_alive();
        match load(start).await {
            Loaded::Idle => {
                led::set_fault(Fault::NotReady, true);
                // Drain hardware events while the tag cannot beacon, beeping
                // "not ready" (spec 7.5, ADR 0039 #5); wait for the console.
                let period = FirmwareParams::v0().not_ready_beep_period.as_millis();
                let mut next_beep = shared::now_ms();
                // p10: allow R2 -- ends on a console reload
                loop {
                    shared::app_alive();
                    if shared::now_ms() >= next_beep {
                        buzz(Pattern::NotReady);
                        next_beep = shared::now_ms().saturating_add(period);
                    }
                    let tick = Timer::after_millis(TICK_MS);
                    if let Either4::Fourth(()) =
                        select4(BUTTON.receive(), APP_EVENTS.receive(), tick, RELOAD.wait()).await
                    {
                        break;
                    }
                }
            }
            Loaded::Ready(app) => {
                led::set_fault(Fault::NotReady, false);
                run(app, &mut rng).await;
            }
        }
    }
}

/// Runs until the console asks for a reload.
async fn run(mut app: TagApp, rng: &mut SplitMix64) {
    let mut out = ActionBuf::new();
    #[cfg(feature = "timing")]
    let mut marks = crate::timing::Marks::default();
    // p10: allow R2 -- ends on a console reload; the watchdog bounds each iteration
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
        app.set_sensor_fault(shared::sensor_fault());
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
        #[cfg(feature = "timing")]
        {
            match &ev {
                Either4::Second(AppEvent::Fix(_)) => marks.fix(now.as_millis()),
                Either4::Second(AppEvent::TxDone { end_ms }) => marks.done(*end_ms),
                _ => {}
            }
            if out.iter().any(|a| matches!(a, Action::Transmit { .. })) {
                marks.handoff(now.as_millis());
            }
        }
        if let Err(e) = result {
            match e {
                CoreError::SeqExhausted => {
                    defmt::error!("sequence space exhausted: re-provision this tag");
                }
                other => defmt::error!("TagApp: {}", defmt::Debug2Format(&other)),
            }
        }
        // The fix the frames below carry, for the status LED (spec 10.8).
        let fix = app.position(now).flags.fix_valid();
        for action in out.drain(..) {
            match execute(action, fix).await {
                Some(Written::Seq(r)) => app.persisted(r),
                Some(Written::Retained(r)) => app.retained_written(r),
                None => {}
            }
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

/// A flash write that `TagApp` must hear about, or it asks again.
enum Written {
    Seq(SeqReserve),
    Retained(Retained),
}

/// Executes one action; returns the flash write it completed, if any. `fix`
/// goes with a transmission to the status LED.
async fn execute(action: Action, fix: bool) -> Option<Written> {
    match action {
        Action::Persist(r) => return persist(r).await.map(Written::Seq),
        Action::Retain(r) => return retain(r).await.map(Written::Retained),
        Action::Transmit {
            frame,
            msg_type,
            seq,
            ..
        } => {
            defmt::debug!("tx {} seq {}", defmt::Debug2Format(&msg_type), seq);
            // Await queue space: TX order matters more than latency here.
            RADIO_CMD.send(RadioCmd::Transmit { frame, fix }).await;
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
    None
}

/// Writes `seq_reserved` before the transmission that needs it (spec 6.5),
/// once: `TagApp` asks again before every later transmission until a write
/// succeeds (ADR 0033 amendment). A failure is logged, the rider hears the
/// low-battery warning beep, and transmission continues: staying silent in an
/// emergency is worse than a possible seq reuse (ADR 0033).
async fn persist(r: SeqReserve) -> Option<SeqReserve> {
    let mut guard = STORAGE.lock().await;
    let result = match guard.as_mut() {
        Some(storage) => storage.save_seq_reserved(r.0).await,
        None => Err(StorageError::Flash),
    };
    match result {
        Ok(()) => Some(r),
        Err(e) => {
            defmt::error!("persist seq_reserved {}: {}", r.0, e);
            buzz(Pattern::LowBattery);
            None
        }
    }
}

/// Writes the retained state (spec 10.6), once: `TagApp` asks again before
/// every later transmission until a write succeeds. A failure is logged and
/// the tag goes on.
async fn retain(r: Retained) -> Option<Retained> {
    let mut guard = STORAGE.lock().await;
    let result = match guard.as_mut() {
        Some(storage) => storage.save_retained(r).await,
        None => Err(StorageError::Flash),
    };
    match result {
        Ok(()) => Some(r),
        Err(e) => {
            defmt::error!("retain {}: {}", r.state.name(), e);
            None
        }
    }
}

fn buzz(p: Pattern) {
    if BUZZ.try_send(p).is_err() {
        defmt::debug!("buzzer busy, pattern dropped");
    }
}

/// The resume log's name for a start class. `Start::PowerOn` also covers the
/// RESET pin, a brownout and a button wake, which RESETREAS cannot all tell
/// apart; the boot's `start reason` line has the raw bits.
fn start_label(start: Start) -> &'static str {
    match start {
        Start::PowerOn => "power-on, RESET pin, brownout or button wake",
        Start::Docked => "docking",
        Start::Fault => "watchdog, lockup or soft reset",
    }
}

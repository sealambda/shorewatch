//! One named test per row of the spec 7.2 transition table (spec 16:
//! "Transition coverage"), plus the clarifications in spec 7.8.
#![allow(
    clippy::arithmetic_side_effects,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use beacon_core::frame::SeenLevel;
use beacon_core::params::Params;
use beacon_core::state::{Cause, Effect, Effects, Inputs, Machine, Pattern, Press, State};
use beacon_core::{Duration, Instant};

const RIDE: u32 = 8000; // mm/s, well above v_ride
const SLOW: u32 = 2000; // between v_stop and v_ride
const STILL: u32 = 200; // below v_stop

/// Drives a `Machine` one second at a time.
struct Rig {
    m: Machine,
    p: Params,
    now: Instant,
    log: Vec<Effect>,
}

impl Rig {
    fn new() -> Self {
        Self::with(Params::wing())
    }

    fn with(p: Params) -> Self {
        Self {
            m: Machine::new(Instant::ZERO),
            p,
            now: Instant::ZERO,
            log: Vec::new(),
        }
    }

    fn step_with(&mut self, inp: Inputs) -> Vec<Effect> {
        let mut fx = Effects::new();
        self.m.step(
            &Inputs {
                now: self.now,
                ..inp
            },
            &self.p,
            &mut fx,
        );
        let v: Vec<Effect> = fx.iter().copied().collect();
        self.log.extend(v.iter().copied());
        self.now = self.now + Duration::from_secs(1);
        v
    }

    fn speed(&mut self, mmps: u32) -> Vec<Effect> {
        self.step_with(Inputs {
            speed_mmps: mmps,
            ..Inputs::default()
        })
    }

    /// Holds `mmps` for `secs` steps.
    fn hold(&mut self, mmps: u32, secs: u64) {
        for _ in 0..secs {
            self.speed(mmps);
        }
    }

    fn press(&mut self, mmps: u32, press: Press) -> Vec<Effect> {
        self.step_with(Inputs {
            speed_mmps: mmps,
            press: Some(press),
            ..Inputs::default()
        })
    }

    fn seen(&mut self, mmps: u32, level: SeenLevel) -> Vec<Effect> {
        self.step_with(Inputs {
            speed_mmps: mmps,
            seen: Some(level),
            ..Inputs::default()
        })
    }

    fn impact(&mut self, mmps: u32, g: u8) -> Vec<Effect> {
        self.step_with(Inputs {
            speed_mmps: mmps,
            impact_g: Some(g),
            ..Inputs::default()
        })
    }

    /// A step where no usable speed sample has arrived for `secs` (fix lost).
    fn no_fix(&mut self, last_mmps: u32, secs: u64) -> Vec<Effect> {
        self.step_with(Inputs {
            speed_mmps: last_mmps,
            no_speed_for: Duration::from_secs(secs),
            ..Inputs::default()
        })
    }

    fn in_zone(&mut self, mmps: u32) -> Vec<Effect> {
        self.step_with(Inputs {
            speed_mmps: mmps,
            in_launch_zone: true,
            ..Inputs::default()
        })
    }

    fn state(&self) -> State {
        self.m.state()
    }

    fn riding(&mut self) {
        self.hold(RIDE, 11);
        assert_eq!(self.state(), State::Riding);
    }

    fn stopped(&mut self) {
        self.riding();
        self.hold(STILL, 21);
        assert_eq!(self.state(), State::Stopped);
    }

    fn prealert(&mut self) {
        self.stopped();
        self.hold(STILL, 300);
        assert_eq!(self.state(), State::PreAlert);
    }

    fn alert(&mut self) {
        self.prealert();
        self.hold(STILL, 60);
        assert_eq!(self.state(), State::Alert);
    }

    fn sos(&mut self, mmps: u32) {
        self.press(mmps, Press::Hold3s);
        assert_eq!(self.state(), State::Sos);
    }
}

fn transition(fx: &[Effect]) -> Option<(State, State, Cause)> {
    fx.iter().find_map(|e| match e {
        Effect::Transition { from, to, cause } => Some((*from, *to, *cause)),
        _ => None,
    })
}

fn has(fx: &[Effect], e: Effect) -> bool {
    fx.contains(&e)
}

// --- Row 1: Any | Button held ≥ 3 s | SOS | SOS buzz; transmit immediately

#[test]
fn row01_any_state_hold_3s_enters_sos() {
    for setup in [
        Rig::riding as fn(&mut Rig),
        Rig::stopped,
        Rig::prealert,
        Rig::alert,
        |_: &mut Rig| {},
    ] {
        let mut r = Rig::new();
        setup(&mut r);
        let from = r.state();
        let fx = r.press(STILL, Press::Hold3s);
        assert_eq!(transition(&fx), Some((from, State::Sos, Cause::SosButton)));
        assert!(has(&fx, Effect::Buzz(Pattern::SosSent)));
        assert!(has(&fx, Effect::TransmitNow));
    }
}

#[test]
fn row01_hold_3s_while_in_sos_is_a_no_op() {
    let mut r = Rig::new();
    r.sos(STILL);
    let fx = r.press(STILL, Press::Hold3s);
    assert!(fx.is_empty(), "{fx:?}");
}

// --- Row 2: SOS | Button held ≥ 10 s | RIDING or STOPPED by speed | cancel buzz; transmit BEACON

#[test]
fn row02_sos_hold_10s_cancels_to_stopped_when_still() {
    let mut r = Rig::new();
    r.sos(STILL);
    r.hold(STILL, 12);
    let fx = r.press(STILL, Press::Hold10s);
    assert_eq!(
        transition(&fx),
        Some((State::Sos, State::Stopped, Cause::SosCancelled))
    );
    assert!(has(&fx, Effect::Buzz(Pattern::Chirp)));
    assert!(has(&fx, Effect::TransmitNow));
}

#[test]
fn row02_sos_hold_10s_cancels_to_riding_at_speed() {
    let mut r = Rig::new();
    r.sos(RIDE);
    r.hold(RIDE, 12);
    let fx = r.press(RIDE, Press::Hold10s);
    assert_eq!(
        transition(&fx),
        Some((State::Sos, State::Riding, Cause::SosCancelled))
    );
}

#[test]
fn row02_single_long_press_cannot_raise_and_cancel_sos() {
    // One continuous hold: Hold3s at 3 s raises SOS, Hold10s at 10 s must not cancel it.
    let mut r = Rig::new();
    r.sos(STILL);
    r.hold(STILL, 6);
    let fx = r.press(STILL, Press::Hold10s);
    assert!(transition(&fx).is_none());
    assert_eq!(r.state(), State::Sos);
}

#[test]
fn row02_by_current_speed_between_thresholds_is_stopped() {
    let mut r = Rig::new();
    r.sos(SLOW);
    r.hold(SLOW, 12);
    r.press(SLOW, Press::Hold10s);
    assert_eq!(r.state(), State::Stopped);
}

// --- Row 3: SOS, ALERT | SEEN level 3 | RIDING or STOPPED by speed | resolved chirp

#[test]
fn row03_sos_seen_level3_resolves() {
    let mut r = Rig::new();
    r.sos(STILL);
    let fx = r.seen(STILL, SeenLevel::Resolved);
    assert_eq!(
        transition(&fx),
        Some((State::Sos, State::Stopped, Cause::Resolved))
    );
    assert!(has(&fx, Effect::Buzz(Pattern::Chirp)));
}

#[test]
fn row03_alert_seen_level3_resolves_by_speed() {
    let mut r = Rig::new();
    r.alert();
    let fx = r.seen(RIDE, SeenLevel::Resolved);
    assert_eq!(
        transition(&fx),
        Some((State::Alert, State::Riding, Cause::Resolved))
    );
}

#[test]
fn row03_seen_level3_ignored_outside_emergency() {
    let mut r = Rig::new();
    r.prealert();
    let fx = r.seen(STILL, SeenLevel::Resolved);
    assert!(transition(&fx).is_none());
    assert_eq!(r.state(), State::PreAlert);
}

#[test]
fn row03_seen_level3_sets_resolved_remotely_until_alert_sos_or_idle() {
    // ADR 0122: the flag outlives the RIDING or STOPPED the resolution lands
    // in, and clears on entering ALERT, SOS or IDLE.
    let mut r = Rig::new();
    r.sos(STILL);
    assert!(!r.m.resolved_remotely());
    r.seen(STILL, SeenLevel::Resolved);
    assert!(r.m.resolved_remotely());
    r.riding();
    assert!(r.m.resolved_remotely(), "survives STOPPED → RIDING");
    r.sos(RIDE);
    assert!(!r.m.resolved_remotely(), "cleared by a new SOS");
    r.seen(STILL, SeenLevel::Resolved);
    r.in_zone(STILL);
    assert_eq!(r.state(), State::Idle);
    assert!(!r.m.resolved_remotely(), "cleared on the beach");
}

#[test]
fn row03_the_riders_own_cancel_never_sets_resolved_remotely() {
    let mut r = Rig::new();
    r.sos(STILL);
    r.hold(STILL, 10);
    r.press(STILL, Press::Hold10s);
    assert_eq!(r.state(), State::Stopped);
    assert!(!r.m.resolved_remotely());
    r.alert();
    r.press(STILL, Press::Hold1s);
    assert_eq!(r.state(), State::Stopped);
    assert!(!r.m.resolved_remotely());
}

// --- Row 4: IDLE, STOPPED | speed ≥ v_ride for t_ride_confirm | RIDING

#[test]
fn row04_idle_ride_confirm_enters_riding() {
    let mut r = Rig::new();
    r.hold(RIDE, 10);
    assert_eq!(r.state(), State::Idle, "needs the full 10 s");
    let fx = r.speed(RIDE);
    assert_eq!(
        transition(&fx),
        Some((State::Idle, State::Riding, Cause::RideConfirmed))
    );
}

#[test]
fn row04_stopped_ride_confirm_enters_riding() {
    let mut r = Rig::new();
    r.stopped();
    r.hold(RIDE, 10);
    let fx = r.speed(RIDE);
    assert_eq!(
        transition(&fx),
        Some((State::Stopped, State::Riding, Cause::RideConfirmed))
    );
}

#[test]
fn row04_interrupted_ride_does_not_confirm() {
    let mut r = Rig::new();
    r.hold(RIDE, 8);
    r.speed(SLOW);
    r.hold(RIDE, 8);
    assert_eq!(r.state(), State::Idle);
}

// --- Row 5: RIDING | speed < v_stop for t_stop_confirm | STOPPED | start stop timer

#[test]
fn row05_riding_stop_confirm_enters_stopped() {
    let mut r = Rig::new();
    r.riding();
    r.hold(STILL, 20);
    assert_eq!(r.state(), State::Riding);
    let t = r.now;
    let fx = r.speed(STILL);
    assert_eq!(
        transition(&fx),
        Some((State::Riding, State::Stopped, Cause::StopConfirmed))
    );
    assert_eq!(r.m.entered_at(), t, "stop timer starts on entry");
}

#[test]
fn row05_slow_speed_between_thresholds_keeps_riding() {
    let mut r = Rig::new();
    r.riding();
    r.hold(SLOW, 120);
    assert_eq!(r.state(), State::Riding);
}

// --- Row 6: STOPPED | stop timer ≥ T_prealert | PRE_ALERT | pre-alert buzz every 5 s

#[test]
fn row06_stopped_timer_enters_prealert_and_buzzes_every_5s() {
    let mut r = Rig::new();
    r.stopped();
    r.hold(STILL, 299);
    assert_eq!(r.state(), State::Stopped);
    let fx = r.speed(STILL);
    assert_eq!(
        transition(&fx),
        Some((State::Stopped, State::PreAlert, Cause::StopTimer))
    );
    assert!(has(&fx, Effect::Buzz(Pattern::PreAlert)));
    let mut buzzes = 0;
    for _ in 0..20 {
        if r.speed(STILL).contains(&Effect::Buzz(Pattern::PreAlert)) {
            buzzes += 1;
        }
    }
    assert_eq!(buzzes, 4, "every 5 s");
    assert_eq!(r.m.cancel_timeout(), Duration::from_secs(60));
}

#[test]
fn row06_kite_profile_waits_longer() {
    let mut r = Rig::with(Params::kite());
    r.stopped();
    r.hold(STILL, 400);
    assert_eq!(r.state(), State::Stopped);
    r.hold(STILL, 80);
    assert_eq!(r.state(), State::PreAlert);
}

// --- Row 7: PRE_ALERT | short press | STOPPED | reset stop timer; chirp

#[test]
fn row07_prealert_short_press_cancels() {
    let mut r = Rig::new();
    r.prealert();
    let t = r.now;
    let fx = r.press(STILL, Press::Short);
    assert_eq!(
        transition(&fx),
        Some((State::PreAlert, State::Stopped, Cause::RiderCancel))
    );
    assert!(has(&fx, Effect::Buzz(Pattern::Chirp)));
    assert!(
        has(&fx, Effect::TransmitNow),
        "transmit on every cancel (7.6)"
    );
    assert_eq!(r.m.entered_at(), t, "stop timer reset");
    r.hold(STILL, 299);
    assert_eq!(r.state(), State::Stopped);
}

// --- Row 8: PRE_ALERT | speed ≥ v_ride for t_ride_confirm | RIDING

#[test]
fn row08_prealert_riding_again() {
    let mut r = Rig::new();
    r.prealert();
    r.hold(RIDE, 10);
    let fx = r.speed(RIDE);
    assert_eq!(
        transition(&fx),
        Some((State::PreAlert, State::Riding, Cause::RideConfirmed))
    );
}

// --- Row 9: PRE_ALERT | time in state ≥ T_cancel | ALERT | transmit immediately

#[test]
fn row09_prealert_timeout_enters_alert() {
    let mut r = Rig::new();
    r.prealert();
    r.hold(STILL, 59);
    assert_eq!(r.state(), State::PreAlert);
    let fx = r.speed(STILL);
    assert_eq!(
        transition(&fx),
        Some((State::PreAlert, State::Alert, Cause::CancelTimeout))
    );
    assert!(has(&fx, Effect::TransmitNow));
}

// --- Row 10: RIDING, STOPPED | impact then stillness within window | PRE_ALERT (T_cancel_impact)

#[test]
fn row10_riding_impact_then_stillness() {
    let mut r = Rig::new();
    r.riding();
    r.impact(RIDE, 9);
    r.hold(RIDE, 3); // median filter lag
    let fx = r.speed(STILL);
    assert_eq!(
        transition(&fx),
        Some((State::Riding, State::PreAlert, Cause::ImpactStillness))
    );
    assert!(r.m.impact_detected());
    assert_eq!(r.m.cancel_timeout(), Duration::from_secs(30));
    r.hold(STILL, 29);
    assert_eq!(r.state(), State::PreAlert);
    r.speed(STILL);
    assert_eq!(r.state(), State::Alert);
    assert!(r.m.impact_detected(), "flag stays until next RIDING");
}

#[test]
fn row10_impact_then_lost_fix_counts_as_stillness() {
    // ADR 0008: the rider goes under, the fix is lost and the median filter
    // still reports riding speed; losing the fix > 3 s inside the window counts.
    let mut r = Rig::new();
    r.riding();
    r.impact(RIDE, 9);
    r.no_fix(RIDE, 1);
    r.no_fix(RIDE, 2);
    r.no_fix(RIDE, 3);
    assert_eq!(
        r.state(),
        State::Riding,
        "3 s is not more than speed_stale_after"
    );
    let fx = r.no_fix(RIDE, 4);
    assert_eq!(
        transition(&fx),
        Some((State::Riding, State::PreAlert, Cause::ImpactStillness))
    );
    assert_eq!(r.m.cancel_timeout(), Duration::from_secs(30));
    assert!(r.m.impact_detected());
}

#[test]
fn row10_lost_fix_after_the_window_does_not_trigger() {
    let mut r = Rig::new();
    r.riding();
    r.impact(RIDE, 9);
    r.hold(RIDE, 11); // window expires while still riding
    for s in 1..=25 {
        r.no_fix(RIDE, s);
    }
    assert_eq!(r.state(), State::Riding);
}

#[test]
fn row10_lost_fix_without_impact_does_not_trigger() {
    let mut r = Rig::new();
    r.riding();
    for s in 1..=25 {
        r.no_fix(RIDE, s);
    }
    assert_eq!(r.state(), State::Riding);
}

#[test]
fn stale_speed_never_confirms_riding() {
    // ADR 0008: the median filter holds the last speed while the fix is lost;
    // that must not confirm RIDING (rows 4, 8, 12).
    let mut r = Rig::new();
    r.stopped();
    for s in 4..=30 {
        r.no_fix(RIDE, s);
    }
    assert_eq!(r.state(), State::Stopped);
    let mut r = Rig::new();
    r.alert();
    for s in 4..=90 {
        r.no_fix(RIDE, s);
    }
    assert_eq!(r.state(), State::Alert, "no auto-clear on stale speed");
}

#[test]
fn row10_stopped_impact_triggers_immediately() {
    let mut r = Rig::new();
    r.stopped();
    let fx = r.impact(STILL, 7);
    assert_eq!(
        transition(&fx),
        Some((State::Stopped, State::PreAlert, Cause::ImpactStillness))
    );
}

#[test]
fn row10_hard_landing_at_speed_does_not_trigger() {
    let mut r = Rig::new();
    r.riding();
    r.impact(RIDE, 12);
    r.hold(RIDE, 11);
    r.hold(STILL, 5);
    assert_eq!(r.state(), State::Riding);
}

#[test]
fn row10_impact_below_threshold_ignored() {
    let mut r = Rig::new();
    r.riding();
    r.impact(RIDE, 5); // wing G_impact = 6
    r.hold(STILL, 5);
    assert_eq!(r.state(), State::Riding);
}

#[test]
fn row10_impact_flag_clears_on_next_riding() {
    let mut r = Rig::new();
    r.stopped();
    r.impact(STILL, 7);
    assert!(r.m.impact_detected());
    r.hold(RIDE, 11);
    assert_eq!(r.state(), State::Riding);
    assert!(!r.m.impact_detected());
}

#[test]
fn row10_idle_never_escalates_on_impact() {
    let mut r = Rig::new();
    r.impact(STILL, 15);
    r.hold(STILL, 3600);
    assert_eq!(r.state(), State::Idle);
}

// --- Row 11: ALERT | held 1–3 s, released | STOPPED | rider OK; transmit immediately

#[test]
fn row11_alert_hold1s_rider_ok() {
    let mut r = Rig::new();
    r.alert();
    let fx = r.press(STILL, Press::Hold1s);
    assert_eq!(
        transition(&fx),
        Some((State::Alert, State::Stopped, Cause::RiderOk))
    );
    assert!(has(&fx, Effect::Buzz(Pattern::Chirp)));
    assert!(has(&fx, Effect::TransmitNow));
}

#[test]
fn row11_a_short_press_does_not_end_alert() {
    // A knock on the button is short (ADR 0039).
    let mut r = Rig::new();
    r.alert();
    let fx = r.press(STILL, Press::Short);
    assert!(fx.is_empty(), "{fx:?}");
    assert_eq!(r.state(), State::Alert);
}

#[test]
fn hold1s_outside_alert_is_ignored() {
    let mut r = Rig::new();
    let fx = r.press(STILL, Press::Hold1s);
    assert!(fx.is_empty(), "{fx:?}");
    r.prealert();
    let fx = r.press(STILL, Press::Hold1s);
    assert!(transition(&fx).is_none(), "{fx:?}");
    assert_eq!(r.state(), State::PreAlert);
}

// --- Former row 12: motion no longer clears ALERT (ADR 0039)

#[test]
fn motion_never_clears_alert() {
    let mut r = Rig::new();
    r.alert();
    r.hold(RIDE, 3600);
    assert_eq!(r.state(), State::Alert);
}

// --- Row 13: STOPPED, PRE_ALERT | inside launch zone, speed < v_stop | IDLE

#[test]
fn row13_stopped_in_launch_zone_goes_idle() {
    let mut r = Rig::new();
    r.stopped();
    let fx = r.in_zone(STILL);
    assert_eq!(
        transition(&fx),
        Some((State::Stopped, State::Idle, Cause::LaunchZone))
    );
}

#[test]
fn row13_prealert_in_launch_zone_goes_idle() {
    let mut r = Rig::new();
    r.prealert();
    let fx = r.in_zone(STILL);
    assert_eq!(
        transition(&fx),
        Some((State::PreAlert, State::Idle, Cause::LaunchZone))
    );
}

#[test]
fn row13_riding_through_launch_zone_stays_riding() {
    let mut r = Rig::new();
    r.riding();
    r.in_zone(RIDE);
    assert_eq!(r.state(), State::Riding);
}

// --- Spec 7.8 clarifications: SEEN levels 1 and 2

#[test]
fn seen_levels_set_flags_and_buzz_only_when_rising() {
    let mut r = Rig::new();
    r.sos(STILL);
    let fx = r.seen(STILL, SeenLevel::Received);
    assert!(has(&fx, Effect::Buzz(Pattern::SeenReceived)));
    assert!(r.m.seen_received() && !r.m.responder_coming());
    // Automatic level-1 answers to every SOS frame do not buzz again.
    let fx = r.seen(STILL, SeenLevel::Received);
    assert!(fx.is_empty(), "{fx:?}");
    let fx = r.seen(STILL, SeenLevel::ResponderComing);
    assert!(has(&fx, Effect::Buzz(Pattern::ResponderComing)));
    assert!(r.m.responder_coming());
    let fx = r.seen(STILL, SeenLevel::Received);
    assert!(fx.is_empty(), "{fx:?}");
    assert!(
        r.m.responder_coming(),
        "level never drops within an emergency"
    );
    assert_eq!(r.state(), State::Sos, "SEEN 1/2 keep the SOS state");
}

#[test]
fn seen_flags_survive_alert_to_sos_and_clear_on_leaving_emergency() {
    let mut r = Rig::new();
    r.alert();
    r.seen(STILL, SeenLevel::ResponderComing);
    r.press(STILL, Press::Hold3s);
    assert_eq!(r.state(), State::Sos);
    assert!(r.m.responder_coming());
    r.seen(STILL, SeenLevel::Resolved);
    assert!(!r.m.seen_received() && !r.m.responder_coming());
}

#[test]
fn seen_outside_emergency_is_ignored() {
    let mut r = Rig::new();
    r.riding();
    let fx = r.seen(RIDE, SeenLevel::ResponderComing);
    assert!(fx.is_empty(), "{fx:?}");
    assert!(!r.m.seen_received());
}

// --- Threshold boundaries (7.2, 7.8)

#[test]
fn speed_exactly_v_stop_is_not_stopped() {
    // Row 5: STOPPED needs speed strictly below v_stop.
    let p = Params::wing();
    let mut r = Rig::new();
    r.riding();
    r.hold(p.v_stop_mmps, 60);
    assert_eq!(r.state(), State::Riding);
    r.hold(p.v_stop_mmps - 1, 21);
    assert_eq!(r.state(), State::Stopped);
}

#[test]
fn speed_exactly_v_ride_confirms_riding() {
    // Row 4: speed ≥ v_ride for t_ride_confirm.
    let p = Params::wing();
    let mut r = Rig::new();
    r.hold(p.v_ride_mmps, 11);
    assert_eq!(r.state(), State::Riding);
}

#[test]
fn speed_sample_exactly_stale_after_old_still_confirms_riding() {
    // ADR 0008: only a sample *older* than speed_stale_after is stale.
    let mut r = Rig::new();
    for _ in 0..11 {
        r.no_fix(RIDE, 3);
    }
    assert_eq!(r.state(), State::Riding);
    let mut r = Rig::new();
    for _ in 0..11 {
        r.step_with(Inputs {
            speed_mmps: RIDE,
            no_speed_for: Duration::from_millis(3001),
            ..Inputs::default()
        });
    }
    assert_eq!(r.state(), State::Idle);
}

#[test]
fn row10_stillness_at_the_last_instant_of_the_window_triggers() {
    // "within t_impact_window" includes its end: impact at T, stillness at T + 10 s.
    let mut r = Rig::new();
    r.riding();
    let t = r.now;
    r.impact(RIDE, 9);
    r.hold(RIDE, 9);
    assert_eq!(r.now, t + Duration::from_secs(10));
    let fx = r.speed(STILL);
    assert_eq!(
        transition(&fx),
        Some((State::Riding, State::PreAlert, Cause::ImpactStillness))
    );
}

#[test]
fn row10_impact_window_survives_stopped_to_riding() {
    // An impact armed in STOPPED keeps its window when the rider is confirmed
    // RIDING a moment later: stillness inside the window still raises PRE_ALERT.
    let mut r = Rig::new();
    r.stopped();
    r.hold(RIDE, 9);
    r.impact(RIDE, 9);
    assert_eq!(r.state(), State::Stopped);
    let fx = r.speed(RIDE);
    assert_eq!(
        transition(&fx),
        Some((State::Stopped, State::Riding, Cause::RideConfirmed))
    );
    let fx = r.speed(STILL);
    assert_eq!(
        transition(&fx),
        Some((State::Riding, State::PreAlert, Cause::ImpactStillness))
    );
    assert_eq!(r.m.cancel_timeout(), Duration::from_secs(30));
}

#[test]
fn row07_cancelling_an_impact_prealert_disarms_the_impact() {
    // After the rider cancels, the same impact does not raise PRE_ALERT again.
    let mut r = Rig::new();
    r.stopped();
    r.impact(STILL, 7);
    assert_eq!(r.state(), State::PreAlert);
    let fx = r.press(STILL, Press::Short);
    assert_eq!(
        transition(&fx),
        Some((State::PreAlert, State::Stopped, Cause::RiderCancel))
    );
    r.hold(STILL, 20);
    assert_eq!(r.state(), State::Stopped);
}

#[test]
fn sos_cancel_does_not_revive_an_earlier_impact() {
    // Entering SOS drops a pending impact window, even a long one (params are config).
    let mut r = Rig::with(Params {
        t_impact_window: Duration::from_secs(60),
        ..Params::wing()
    });
    r.riding();
    r.step_with(Inputs {
        speed_mmps: RIDE,
        impact_g: Some(9),
        press: Some(Press::Hold3s),
        ..Inputs::default()
    });
    assert_eq!(r.state(), State::Sos);
    r.hold(STILL, 10);
    r.press(STILL, Press::Hold10s);
    assert_eq!(r.state(), State::Stopped);
    r.hold(STILL, 20);
    assert_eq!(r.state(), State::Stopped);
}

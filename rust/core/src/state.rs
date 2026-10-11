//! Tag state machine (spec section 7) as a pure step function.
//!
//! `Machine::step` takes the current inputs and time and returns effects; it
//! never touches hardware, clocks or randomness. Clarifications of the 7.2
//! table are recorded in spec 7.8 and ADR 0003.

use crate::buf::ArrayVec;
use crate::frame::SeenLevel;
use crate::params::Params;
use crate::time::{Duration, Instant};

/// Tag state (7.1); the value is sent on air in the `state` byte.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[repr(u8)]
pub enum State {
    #[default]
    Idle = 0,
    Riding = 1,
    Stopped = 2,
    PreAlert = 3,
    Alert = 4,
    Sos = 5,
}

impl State {
    pub const ALL: [State; 6] = [
        State::Idle,
        State::Riding,
        State::Stopped,
        State::PreAlert,
        State::Alert,
        State::Sos,
    ];

    #[must_use]
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(State::Idle),
            1 => Some(State::Riding),
            2 => Some(State::Stopped),
            3 => Some(State::PreAlert),
            4 => Some(State::Alert),
            5 => Some(State::Sos),
            _ => None,
        }
    }

    /// ALERT and SOS: transmit fast, open RX windows, accept SEEN.
    #[must_use]
    pub const fn is_emergency(self) -> bool {
        matches!(self, State::Alert | State::Sos)
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            State::Idle => "IDLE",
            State::Riding => "RIDING",
            State::Stopped => "STOPPED",
            State::PreAlert => "PRE_ALERT",
            State::Alert => "ALERT",
            State::Sos => "SOS",
        }
    }
}

/// Classified button press (7.5). The button task emits `Hold3s` once the
/// button has been held 3 s and `Hold10s` once held 10 s, while still held.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Press {
    Short,
    Hold3s,
    Hold10s,
}

/// Buzzer patterns (7.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Pattern {
    /// 3 short beeps, repeated every 5 s while in `PRE_ALERT`.
    PreAlert,
    /// 1 long beep.
    SosSent,
    /// 2 short beeps.
    SeenReceived,
    /// 4 short beeps.
    ResponderComing,
    /// 1 short chirp: cancel, OK or resolved.
    Chirp,
    /// 1 short beep every 60 s.
    LowBattery,
}

/// Why a transition happened: one variant per row of the 7.2 table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Cause {
    /// Any → SOS: button held ≥ 3 s.
    SosButton,
    /// SOS → RIDING/STOPPED: button held ≥ 10 s.
    SosCancelled,
    /// SOS, ALERT → RIDING/STOPPED: SEEN level 3.
    Resolved,
    /// IDLE, STOPPED, `PRE_ALERT` → RIDING: speed ≥ `v_ride` for `t_ride_confirm`.
    RideConfirmed,
    /// RIDING → STOPPED: speed < `v_stop` for `t_stop_confirm`.
    StopConfirmed,
    /// STOPPED → `PRE_ALERT`: stop timer ≥ `T_prealert`.
    StopTimer,
    /// `PRE_ALERT` → STOPPED: short press.
    RiderCancel,
    /// `PRE_ALERT` → ALERT: time in state ≥ `T_cancel` (or `T_cancel_impact`).
    CancelTimeout,
    /// RIDING, STOPPED → `PRE_ALERT`: impact then stillness (or loss of fix, ADR 0008).
    ImpactStillness,
    /// ALERT → STOPPED: short press, rider reports OK.
    RiderOk,
    /// ALERT → RIDING: speed ≥ `v_ride` for 60 s.
    ClearedByMotion,
    /// STOPPED, `PRE_ALERT` → IDLE: inside a launch zone and stopped.
    LaunchZone,
}

/// Something the machine wants done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Effect {
    Transition {
        from: State,
        to: State,
        cause: Cause,
    },
    Buzz(Pattern),
    /// Transmit a frame now instead of waiting for the next interval.
    TransmitNow,
}

/// Effects produced by one step.
pub type Effects = ArrayVec<Effect, 6>;

/// Inputs for one step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Inputs {
    pub now: Instant,
    /// Filtered ground speed; 0 when there has been no usable fix for
    /// longer than `fix_timeout` (7.4).
    pub speed_mmps: u32,
    /// Time since the last usable speed sample (zero = fresh). Older than
    /// `speed_stale_after`, the speed never confirms riding, and inside the
    /// impact window it counts as stillness (ADR 0008).
    pub no_speed_for: Duration,
    /// Last fresh position lies inside a launch zone.
    pub in_launch_zone: bool,
    pub press: Option<Press>,
    /// Peak acceleration of an impact interrupt, in g.
    pub impact_g: Option<u8>,
    /// A verified SEEN addressed to this tag.
    pub seen: Option<SeenLevel>,
}

/// The state machine. Pure: all time arrives through [`Inputs::now`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Machine {
    state: State,
    entered_at: Instant,
    cancel_timeout: Duration,
    above_ride_since: Option<Instant>,
    below_stop_since: Option<Instant>,
    impact_armed_until: Option<Instant>,
    impact_flag: bool,
    seen_level: u8,
    next_prealert_buzz: Instant,
}

impl Machine {
    #[must_use]
    pub fn new(now: Instant) -> Self {
        Self {
            state: State::Idle,
            entered_at: now,
            cancel_timeout: Duration::ZERO,
            above_ride_since: None,
            below_stop_since: None,
            impact_armed_until: None,
            impact_flag: false,
            seen_level: 0,
            next_prealert_buzz: now,
        }
    }

    #[must_use]
    pub fn state(&self) -> State {
        self.state
    }

    /// When the current state was entered (the stop timer in STOPPED).
    #[must_use]
    pub fn entered_at(&self) -> Instant {
        self.entered_at
    }

    #[must_use]
    pub fn time_in_state(&self, now: Instant) -> Duration {
        now.saturating_since(self.entered_at)
    }

    /// `impact_detected` flag: set on impact-triggered `PRE_ALERT` until next RIDING.
    #[must_use]
    pub fn impact_detected(&self) -> bool {
        self.impact_flag
    }

    /// `seen_received` flag: SEEN level ≥ 1 received in this emergency.
    #[must_use]
    pub fn seen_received(&self) -> bool {
        self.seen_level >= 1
    }

    /// `responder_coming` flag: SEEN level 2 received in this emergency.
    #[must_use]
    pub fn responder_coming(&self) -> bool {
        self.seen_level >= 2
    }

    /// Cancel window of the current `PRE_ALERT`.
    #[must_use]
    pub fn cancel_timeout(&self) -> Duration {
        self.cancel_timeout
    }

    /// "RIDING or STOPPED by current speed" (ADR 0003): RIDING only at or
    /// above `v_ride`; anything slower lands in STOPPED, the safer choice.
    #[must_use]
    pub fn by_speed(speed_mmps: u32, p: &Params) -> State {
        if speed_mmps >= p.v_ride_mmps {
            State::Riding
        } else {
            State::Stopped
        }
    }

    fn enter(&mut self, to: State, cause: Cause, now: Instant, fx: &mut Effects) {
        let from = self.state;
        self.state = to;
        self.entered_at = now;
        match to {
            State::Riding => {
                self.impact_flag = false;
                self.seen_level = 0;
            }
            State::Idle | State::Stopped => self.seen_level = 0,
            State::PreAlert => self.next_prealert_buzz = now,
            State::Alert | State::Sos => {}
        }
        if !matches!(to, State::Riding | State::Stopped) {
            self.impact_armed_until = None;
        }
        let _ = fx.push(Effect::Transition { from, to, cause });
    }

    fn enter_prealert(
        &mut self,
        impact: bool,
        cause: Cause,
        now: Instant,
        p: &Params,
        fx: &mut Effects,
    ) {
        self.cancel_timeout = if impact {
            p.t_cancel_impact
        } else {
            p.t_cancel
        };
        if impact {
            self.impact_flag = true;
        }
        self.enter(State::PreAlert, cause, now, fx);
    }

    fn held_for(since: Option<Instant>, now: Instant, d: Duration) -> bool {
        since.is_some_and(|t| now.saturating_since(t) >= d)
    }

    /// Advances the machine by one step.
    pub fn step(&mut self, inp: &Inputs, p: &Params, fx: &mut Effects) {
        let now = inp.now;
        let speed = inp.speed_mmps;
        let stopped = speed < p.v_stop_mmps;
        let speed_stale = inp.no_speed_for > p.speed_stale_after;

        // Speed runs (7.4): when did the current above/below streak start?
        // A stale speed (fix lost) is no evidence of riding (ADR 0008).
        if speed >= p.v_ride_mmps && !speed_stale {
            self.above_ride_since.get_or_insert(now);
        } else {
            self.above_ride_since = None;
        }
        if stopped {
            self.below_stop_since.get_or_insert(now);
        } else {
            self.below_stop_since = None;
        }

        // Impact arms a window in which stillness triggers PRE_ALERT.
        if let Some(g) = inp.impact_g
            && g >= p.g_impact
            && matches!(self.state, State::Riding | State::Stopped)
        {
            self.impact_armed_until = Some(now + p.t_impact_window);
        }
        if self.impact_armed_until.is_some_and(|until| now > until) {
            self.impact_armed_until = None;
        }

        let transitioned = self.on_press(inp, p, fx) || self.on_seen(inp, p, fx);
        if !transitioned {
            self.automatic(inp, stopped, p, fx);
        }

        if self.state == State::PreAlert && now >= self.next_prealert_buzz {
            let _ = fx.push(Effect::Buzz(Pattern::PreAlert));
            self.next_prealert_buzz = now + p.prealert_buzz_period;
        }
    }

    fn on_press(&mut self, inp: &Inputs, p: &Params, fx: &mut Effects) -> bool {
        let now = inp.now;
        match (inp.press, self.state) {
            (Some(Press::Hold3s), s) if s != State::Sos => {
                self.enter(State::Sos, Cause::SosButton, now, fx);
                let _ = fx.push(Effect::Buzz(Pattern::SosSent));
                let _ = fx.push(Effect::TransmitNow);
                true
            }
            // The 10 s hold must have started after SOS was entered, so one
            // long press cannot raise and cancel SOS (ADR 0003).
            (Some(Press::Hold10s), State::Sos) if self.time_in_state(now) >= p.sos_cancel_hold => {
                let to = Self::by_speed(inp.speed_mmps, p);
                self.enter(to, Cause::SosCancelled, now, fx);
                let _ = fx.push(Effect::Buzz(Pattern::Chirp));
                let _ = fx.push(Effect::TransmitNow);
                true
            }
            (Some(Press::Short), State::PreAlert) => {
                self.enter(State::Stopped, Cause::RiderCancel, now, fx);
                let _ = fx.push(Effect::Buzz(Pattern::Chirp));
                let _ = fx.push(Effect::TransmitNow);
                true
            }
            (Some(Press::Short), State::Alert) => {
                self.enter(State::Stopped, Cause::RiderOk, now, fx);
                let _ = fx.push(Effect::Buzz(Pattern::Chirp));
                let _ = fx.push(Effect::TransmitNow);
                true
            }
            _ => false,
        }
    }

    fn on_seen(&mut self, inp: &Inputs, p: &Params, fx: &mut Effects) -> bool {
        let Some(level) = inp.seen else {
            return false;
        };
        if !self.state.is_emergency() {
            return false;
        }
        match level {
            SeenLevel::Resolved => {
                let to = Self::by_speed(inp.speed_mmps, p);
                self.enter(to, Cause::Resolved, inp.now, fx);
                let _ = fx.push(Effect::Buzz(Pattern::Chirp));
                true
            }
            SeenLevel::Received | SeenLevel::ResponderComing => {
                // Buzz only when the acknowledged level rises, not on every
                // automatic level-1 answer (ADR 0003).
                if level as u8 > self.seen_level {
                    self.seen_level = level as u8;
                    let pattern = if level == SeenLevel::ResponderComing {
                        Pattern::ResponderComing
                    } else {
                        Pattern::SeenReceived
                    };
                    let _ = fx.push(Effect::Buzz(pattern));
                }
                false
            }
        }
    }

    fn automatic(&mut self, inp: &Inputs, stopped: bool, p: &Params, fx: &mut Effects) {
        let now = inp.now;
        let ride_confirmed = Self::held_for(self.above_ride_since, now, p.t_ride_confirm);
        let speed_stale = inp.no_speed_for > p.speed_stale_after;
        let impact_still = (stopped || speed_stale) && self.impact_armed_until.is_some();
        match self.state {
            State::Idle => {
                if ride_confirmed {
                    self.enter(State::Riding, Cause::RideConfirmed, now, fx);
                }
            }
            State::Riding => {
                if impact_still {
                    self.enter_prealert(true, Cause::ImpactStillness, now, p, fx);
                } else if Self::held_for(self.below_stop_since, now, p.t_stop_confirm) {
                    self.enter(State::Stopped, Cause::StopConfirmed, now, fx);
                }
            }
            State::Stopped => {
                if inp.in_launch_zone && stopped {
                    self.enter(State::Idle, Cause::LaunchZone, now, fx);
                } else if ride_confirmed {
                    self.enter(State::Riding, Cause::RideConfirmed, now, fx);
                } else if impact_still {
                    self.enter_prealert(true, Cause::ImpactStillness, now, p, fx);
                } else if self.time_in_state(now) >= p.t_prealert {
                    self.enter_prealert(false, Cause::StopTimer, now, p, fx);
                }
            }
            State::PreAlert => {
                if inp.in_launch_zone && stopped {
                    self.enter(State::Idle, Cause::LaunchZone, now, fx);
                } else if ride_confirmed {
                    self.enter(State::Riding, Cause::RideConfirmed, now, fx);
                } else if self.time_in_state(now) >= self.cancel_timeout {
                    self.enter(State::Alert, Cause::CancelTimeout, now, fx);
                    let _ = fx.push(Effect::TransmitNow);
                }
            }
            State::Alert => {
                if Self::held_for(self.above_ride_since, now, p.t_alert_clear) {
                    self.enter(State::Riding, Cause::ClearedByMotion, now, fx);
                }
            }
            State::Sos => {}
        }
    }
}

/// Median-of-last-5 ground-speed filter (7.4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpeedFilter {
    samples: [u32; 5],
    len: usize,
    next: usize,
    last_at: Option<Instant>,
}

impl SpeedFilter {
    /// Adds an accepted sample. Samples older than `timeout` are discarded
    /// first so a stale history cannot leak into a fresh fix.
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "next < 5 and len <= 5, the array's length, so neither + 1 nor % can fail"
    )]
    pub fn push(&mut self, now: Instant, speed_mmps: u32, timeout: Duration) {
        if self
            .last_at
            .is_some_and(|t| now.saturating_since(t) > timeout)
        {
            self.len = 0;
            self.next = 0;
        }
        if let Some(slot) = self.samples.get_mut(self.next) {
            *slot = speed_mmps;
        }
        self.next = (self.next + 1) % self.samples.len();
        self.len = (self.len + 1).min(self.samples.len());
        self.last_at = Some(now);
    }

    /// Median speed, or 0 when there is no sample within `timeout`.
    #[must_use]
    pub fn current(&self, now: Instant, timeout: Duration) -> u32 {
        match self.last_at {
            Some(t) if now.saturating_since(t) <= timeout && self.len > 0 => {
                let mut s = [0u32; 5];
                for (d, v) in s.iter_mut().zip(self.samples.iter().take(self.len)) {
                    *d = *v;
                }
                let used = s.get_mut(..self.len).unwrap_or(&mut []);
                used.sort_unstable();
                used.get(used.len() / 2).copied().unwrap_or(0)
            }
            _ => 0,
        }
    }

    #[must_use]
    pub fn last_at(&self) -> Option<Instant> {
        self.last_at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_filter_median_and_timeout() {
        let mut f = SpeedFilter::default();
        let to = Duration::from_secs(30);
        let t = |s| Instant::from_secs(s);
        assert_eq!(f.current(t(0), to), 0);
        for (i, v) in [5000, 100, 4800, 5200, 4900].into_iter().enumerate() {
            f.push(t(i as u64), v, to);
        }
        assert_eq!(f.current(t(4), to), 4900);
        f.push(t(5), 0, to);
        f.push(t(6), 0, to);
        // Two zero samples are not enough to move the median of five.
        assert_eq!(f.current(t(6), to), 4800);
        f.push(t(7), 0, to);
        assert_eq!(f.current(t(7), to), 0);
        // No sample for longer than the fix timeout counts as stopped.
        assert_eq!(f.current(t(38), to), 0);
    }

    #[test]
    fn speed_filter_keeps_history_up_to_the_timeout() {
        // A sample exactly `timeout` after the previous one still joins the
        // median; one later than that starts a fresh history (7.4).
        let to = Duration::from_secs(30);
        let t = |s| Instant::from_secs(s);
        let mut f = SpeedFilter::default();
        f.push(t(0), 5000, to);
        f.push(t(1), 5000, to);
        f.push(t(31), 0, to);
        assert_eq!(f.current(t(31), to), 5000);
        assert_eq!(f.last_at(), Some(t(31)));
        let mut g = SpeedFilter::default();
        g.push(t(0), 5000, to);
        g.push(t(1), 5000, to);
        g.push(t(32), 0, to);
        assert_eq!(g.current(t(32), to), 0, "stale history dropped");
        g.push(t(33), 4000, to);
        g.push(t(34), 4000, to);
        assert_eq!(g.current(t(34), to), 4000);
        // `current` reports the median while the last sample is at most
        // `timeout` old.
        assert_eq!(g.current(t(64), to), 4000);
        assert_eq!(g.current(t(65), to), 0);
    }

    #[test]
    fn state_values_and_names_match_spec() {
        // Spec 7.1: the value is sent on air in the `state` byte.
        let expected = [
            (0, State::Idle, "IDLE"),
            (1, State::Riding, "RIDING"),
            (2, State::Stopped, "STOPPED"),
            (3, State::PreAlert, "PRE_ALERT"),
            (4, State::Alert, "ALERT"),
            (5, State::Sos, "SOS"),
        ];
        for (v, s, name) in expected {
            assert_eq!(s as u8, v);
            assert_eq!(State::from_u8(v), Some(s));
            assert_eq!(s.name(), name);
        }
        assert_eq!(State::ALL.map(|s| s as u8), [0, 1, 2, 3, 4, 5]);
        for v in [6, 7, 0x80, 0xFF] {
            assert_eq!(State::from_u8(v), None);
        }
        let emergency: [bool; 6] = State::ALL.map(State::is_emergency);
        assert_eq!(emergency, [false, false, false, false, true, true]);
    }

    #[test]
    fn by_speed_rides_only_at_or_above_v_ride() {
        // ADR 0003: RIDING at or above v_ride, otherwise STOPPED.
        let p = Params::wing();
        assert_eq!(Machine::by_speed(p.v_ride_mmps, &p), State::Riding);
        assert_eq!(Machine::by_speed(p.v_ride_mmps - 1, &p), State::Stopped);
        assert_eq!(Machine::by_speed(0, &p), State::Stopped);
    }
}

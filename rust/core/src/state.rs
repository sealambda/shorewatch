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

/// What started the current escalation: the high nibble of the on-air
/// `state` byte (6.2, ADR 0114). 6–15 are reserved; receivers accept them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[repr(u8)]
pub enum Reason {
    /// None, or not reported: always outside `PRE_ALERT`, ALERT and SOS.
    #[default]
    None = 0,
    /// The stop timer ran out (`PRE_ALERT`, ALERT).
    StoppedTimeout = 1,
    /// Impact then stillness, or impact then loss of fix (ADR 0008).
    Impact = 2,
    /// Capsize detector (ADR 0116, M9).
    Capsize = 3,
    /// Pressure sensor (ADR 0119, M9).
    Submersion = 4,
    /// Manual SOS.
    Manual = 5,
}

impl Reason {
    #[must_use]
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Reason::None),
            1 => Some(Reason::StoppedTimeout),
            2 => Some(Reason::Impact),
            3 => Some(Reason::Capsize),
            4 => Some(Reason::Submersion),
            5 => Some(Reason::Manual),
            _ => None,
        }
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Reason::None => "none",
            Reason::StoppedTimeout => "stopped_timeout",
            Reason::Impact => "impact",
            Reason::Capsize => "capsize",
            Reason::Submersion => "submersion",
            Reason::Manual => "manual",
        }
    }
}

/// Classified button press (7.5). The button task emits `Short` and `Hold1s`
/// on release (under 1 s, and from 1 s to under 3 s), and `Hold3s` once the
/// button has been held 3 s and `Hold10s` once held 10 s, while still held.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Press {
    Short,
    /// Held 1–3 s, then released: the rider's OK in ALERT (ADR 0039).
    Hold1s,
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
    /// 3 long beeps, every 10 s while the tag cannot beacon (ADR 0039 #5).
    NotReady,
    /// 2 long beeps: this tag is relaying a rider in distress (7.5, ADR 0112).
    NearbyDistress,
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
    /// ALERT → STOPPED: a 1–3 s hold, rider reports OK (ADR 0039).
    RiderOk,
    /// IDLE → the retained state, at the first step after a reset (ADR 0039 #1).
    Resumed,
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

/// Most effects one step can produce: a press or a SEEN gives a transition,
/// a buzz and `TransmitNow`, and a `PRE_ALERT` buzz may follow.
pub const MAX_EFFECTS_PER_STEP: usize = 4;

/// Effects produced by one step.
pub type Effects = ArrayVec<Effect, MAX_EFFECTS_PER_STEP>;

/// Appends an effect. `Effects` holds `MAX_EFFECTS_PER_STEP`, the most a
/// step produces, so a failed push is a bug that tests and the simulator
/// catch through the `debug_assert!`.
fn emit(fx: &mut Effects, e: Effect) {
    let pushed = fx.push(e).is_ok();
    debug_assert!(pushed, "more than MAX_EFFECTS_PER_STEP effects in one step");
}

/// The state that survives a reset (ADR 0039 #1, spec 7.8): written to flash
/// whenever it changes, and handed back to [`Machine::resume`] at boot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Retained {
    /// IDLE, STOPPED (for RIDING, STOPPED and `PRE_ALERT`), ALERT or SOS.
    pub state: State,
    /// SEEN level acknowledged in this emergency, 0–2.
    pub seen_level: u8,
    pub impact: bool,
    /// Why ALERT or SOS started (ADR 0114); `None` in IDLE and STOPPED.
    pub reason: Reason,
}

/// A session resumes as STOPPED: its stop timer restarts, the safe side.
fn retained_state(s: State) -> State {
    match s {
        State::Idle => State::Idle,
        State::Riding | State::Stopped | State::PreAlert => State::Stopped,
        s @ (State::Alert | State::Sos) => s,
    }
}

/// How the tag started, from POWER.RESETREAS (spec 10.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    /// Power-on, brownout or a wake by the button: a fresh start cannot be
    /// told from a brownout.
    PowerOn,
    /// Woken by docking (VBUS).
    Docked,
    /// Watchdog, lockup or a soft reset (the panic handler).
    Fault,
}

impl Retained {
    /// What to resume after `start` (spec 7.8): an emergency after any start
    /// but docking, a session only after a fault reset.
    #[must_use]
    pub fn after(self, start: Start) -> Self {
        let keep = match start {
            Start::Docked => false,
            Start::PowerOn => self.state.is_emergency(),
            Start::Fault => true,
        };
        if keep { self } else { Self::default() }
    }
}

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
    /// What started the current escalation (ADR 0114).
    reason: Reason,
    /// A SEEN level 3 ended the last emergency (ADR 0122).
    resolved_remotely: bool,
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
            reason: Reason::None,
            resolved_remotely: false,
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

    /// What started the current escalation (ADR 0114): set on entering
    /// `PRE_ALERT` or SOS, kept into ALERT, `None` in IDLE, RIDING and STOPPED.
    #[must_use]
    pub fn reason(&self) -> Reason {
        self.reason
    }

    /// `resolved_remotely` flag (ADR 0122): a SEEN level 3 ended the last
    /// SOS or ALERT. Cleared on entering ALERT, SOS or IDLE, so it outlives
    /// the RIDING or STOPPED the resolution lands in; not retained.
    #[must_use]
    pub fn resolved_remotely(&self) -> bool {
        self.resolved_remotely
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

    /// A machine that starts at `now` in the retained state, as after a reset
    /// (spec 7.8). The state's clock starts at `now`.
    #[must_use]
    pub fn resume(now: Instant, r: Retained) -> Self {
        let state = retained_state(r.state);
        Self {
            state,
            impact_flag: r.impact && state != State::Idle,
            seen_level: if state.is_emergency() {
                r.seen_level.min(SeenLevel::ResponderComing as u8)
            } else {
                0
            },
            reason: if state.is_emergency() {
                r.reason
            } else {
                Reason::None
            },
            ..Self::new(now)
        }
    }

    /// The state to keep across a reset (spec 7.8).
    #[must_use]
    pub fn retained(&self) -> Retained {
        let state = retained_state(self.state);
        Retained {
            state,
            seen_level: self.seen_level,
            impact: self.impact_flag,
            reason: if state.is_emergency() {
                self.reason
            } else {
                Reason::None
            },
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
            State::Sos => self.reason = Reason::Manual,
            State::Alert => {}
        }
        // `enter_prealert` sets the reason first; ALERT keeps it (ADR 0114).
        if matches!(to, State::Idle | State::Riding | State::Stopped) {
            self.reason = Reason::None;
        }
        if matches!(to, State::Idle | State::Alert | State::Sos) {
            self.resolved_remotely = false;
        }
        if !matches!(to, State::Riding | State::Stopped) {
            self.impact_armed_until = None;
        }
        emit(fx, Effect::Transition { from, to, cause });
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
        self.reason = if impact {
            Reason::Impact
        } else {
            Reason::StoppedTimeout
        };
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
            emit(fx, Effect::Buzz(Pattern::PreAlert));
            self.next_prealert_buzz = now + p.prealert_buzz_period;
        }
    }

    fn on_press(&mut self, inp: &Inputs, p: &Params, fx: &mut Effects) -> bool {
        let now = inp.now;
        match (inp.press, self.state) {
            (Some(Press::Hold3s), s) if s != State::Sos => {
                self.enter(State::Sos, Cause::SosButton, now, fx);
                emit(fx, Effect::Buzz(Pattern::SosSent));
                emit(fx, Effect::TransmitNow);
                true
            }
            // The 10 s hold must have started after SOS was entered, so one
            // long press cannot raise and cancel SOS (ADR 0003).
            (Some(Press::Hold10s), State::Sos) if self.time_in_state(now) >= p.sos_cancel_hold => {
                let to = Self::by_speed(inp.speed_mmps, p);
                self.enter(to, Cause::SosCancelled, now, fx);
                emit(fx, Effect::Buzz(Pattern::Chirp));
                emit(fx, Effect::TransmitNow);
                true
            }
            (Some(Press::Short), State::PreAlert) => {
                self.enter(State::Stopped, Cause::RiderCancel, now, fx);
                emit(fx, Effect::Buzz(Pattern::Chirp));
                emit(fx, Effect::TransmitNow);
                true
            }
            (Some(Press::Hold1s), State::Alert) => {
                self.enter(State::Stopped, Cause::RiderOk, now, fx);
                emit(fx, Effect::Buzz(Pattern::Chirp));
                emit(fx, Effect::TransmitNow);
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
                self.resolved_remotely = true;
                emit(fx, Effect::Buzz(Pattern::Chirp));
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
                    emit(fx, Effect::Buzz(pattern));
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
                    emit(fx, Effect::TransmitNow);
                }
            }
            // Only the rider, SOS or a SEEN level 3 ends an emergency; motion
            // never does (ADR 0039).
            State::Alert | State::Sos => {}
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
    fn resume_keeps_impact_only_in_a_session() {
        let r = |state| Retained {
            state,
            seen_level: 2,
            impact: true,
            reason: Reason::Impact,
        };
        let t = Instant::from_secs(5);
        let idle = Machine::resume(t, r(State::Idle));
        assert!(!idle.impact_detected());
        assert_eq!(idle.retained(), Retained::default());
        let stopped = Machine::resume(t, r(State::PreAlert));
        assert_eq!(stopped.state(), State::Stopped);
        assert!(stopped.impact_detected());
        assert!(!stopped.seen_received());
        assert_eq!(stopped.reason(), Reason::None, "a session has no reason");
        let sos = Machine::resume(t, r(State::Sos));
        assert!(sos.impact_detected() && sos.responder_coming());
        assert_eq!(sos.entered_at(), t);
        assert_eq!(
            sos.reason(),
            Reason::Impact,
            "the retained reason comes back"
        );
        assert_eq!(sos.retained(), r(State::Sos));
    }

    #[test]
    fn by_speed_rides_only_at_or_above_v_ride() {
        // ADR 0003: RIDING at or above v_ride, otherwise STOPPED.
        let p = Params::wing();
        assert_eq!(Machine::by_speed(p.v_ride_mmps, &p), State::Riding);
        assert_eq!(Machine::by_speed(p.v_ride_mmps - 1, &p), State::Stopped);
        assert_eq!(Machine::by_speed(0, &p), State::Stopped);
    }

    #[test]
    fn reason_values_match_adr_0114() {
        let expected = [
            (0, Reason::None, "none"),
            (1, Reason::StoppedTimeout, "stopped_timeout"),
            (2, Reason::Impact, "impact"),
            (3, Reason::Capsize, "capsize"),
            (4, Reason::Submersion, "submersion"),
            (5, Reason::Manual, "manual"),
        ];
        for (v, r, name) in expected {
            assert_eq!(r as u8, v);
            assert_eq!(Reason::from_u8(v), Some(r));
            assert_eq!(r.name(), name);
        }
        for v in [6, 15, 16, 0xFF] {
            assert_eq!(Reason::from_u8(v), None);
        }
        assert_eq!(Reason::default(), Reason::None);
    }
}

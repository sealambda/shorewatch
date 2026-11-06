//! `TagApp`: the tag's whole application as events in, actions out (spec 9).
//!
//! Synchronous and pure so the simulator can run hundreds of tags without an
//! async runtime each. The firmware maps hardware events to [`Event`] and
//! executes every [`Action`] in order (a `Persist` always precedes the
//! `Transmit` that needs it).
//!
//! Call [`TagApp::handle`] at least once per second (a GNSS `Fix`/`NoFix`
//! counts) and at [`TagApp::next_tx_at`], which includes pending relays.

use rand_core::Rng;

use crate::airtime;
use crate::buf::ArrayVec;
use crate::crypto::Keys;
use crate::crypto::MIC_LEN;
use crate::duty::DutyLedger;
use crate::error::CoreError;
use crate::frame::{
    self, BATTERY_UNKNOWN, Body, Flags, Frame, FrameBuf, HEADER_LEN, IdKind, MsgType,
    POSITION_FRAME_LEN, Position, RELAY_PREFIX_LEN, Relay, SEQ_LIMIT, SeenLevel, units,
};
use crate::geo::{self, LatLon};
use crate::params::TagConfig;
use crate::relay::{Heard, Me, RELAY_HOP_LIMIT, RelayStats, RelayTx, Relays};
use crate::replay::ReplayTable;
use crate::sched;
use crate::state::{
    Cause, Effect, Effects, Inputs, Machine, Pattern, Press, Retained, SpeedFilter, State,
};
use crate::time::{Duration, Instant};

/// Sequence numbers reserved per flash write (6.5): a reservation lost to a
/// reset reuses at most this many (ADR 0033 amendment).
pub const SEQ_RESERVE_STEP: u32 = 64;

/// A GNSS fix as delivered by u-blox NAV-PVT (only valid fixes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Fix {
    pub lat_e7: i32,
    pub lon_e7: i32,
    /// Horizontal accuracy estimate, mm.
    pub h_acc_mm: u32,
    /// Ground speed, mm/s.
    pub speed_mmps: u32,
    /// Speed accuracy estimate, mm/s.
    pub speed_acc_mmps: u32,
    /// Heading of motion, 1e-5 degrees.
    pub course_e5: i32,
}

impl Fix {
    #[must_use]
    pub fn latlon(&self) -> LatLon {
        LatLon::from_e7(self.lat_e7, self.lon_e7)
    }
}

/// A received frame. The `handle` call's `now` is taken as its `rx_done`,
/// which times relays and the relay slot (7.9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RxFrame<'a> {
    pub bytes: &'a [u8],
    pub rssi_dbm_x10: i16,
    pub snr_db_x10: i16,
}

/// Inputs to the tag application.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event<'a> {
    Tick,
    Fix(Fix),
    NoFix,
    Impact {
        g: u8,
    },
    Button(Press),
    /// Battery percentage from the SAADC task; 255 = unknown.
    Battery {
        percent: u8,
    },
    Rx(RxFrame<'a>),
    TxDone {
        end: Instant,
    },
}

/// New `seq_reserved` value to write to flash before transmitting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SeqReserve(pub u32);

/// Outputs of the tag application.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Transmit `frame` at `at` (always "now" in v0).
    Transmit {
        frame: FrameBuf,
        at: Instant,
        airtime_us: u32,
        msg_type: MsgType,
        seq: u32,
    },
    /// Listen for SEEN between `from` and `until`.
    OpenRx {
        from: Instant,
        until: Instant,
    },
    Buzz(Pattern),
    /// Persist `seq_reserved`; must complete before the next `Transmit`.
    /// Repeated before every `Transmit` until [`TagApp::persisted`] confirms
    /// it (ADR 0033 amendment).
    Persist(SeqReserve),
    /// Write the retained state, which changed, before the next `Transmit`
    /// (spec 7.8, ADR 0039 #1). Repeated before every `Transmit` until
    /// [`TagApp::retained_written`] confirms it.
    Retain(Retained),
    /// Informational, for logs and the simulator.
    StateChanged {
        from: State,
        to: State,
        cause: Cause,
    },
    /// Informational: a SEEN addressed to this tag was accepted.
    SeenAccepted {
        level: SeenLevel,
        from_id: u32,
    },
}

/// Actions produced by one `handle` call. At most: a transition, a SEEN
/// accepted, three buzzes, Retain, and two transmissions (the tag's own
/// frame, then a relay) each with its Persist.
pub type ActionBuf = ArrayVec<Action, 16>;

/// Counters for diagnostics and simulation metrics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TagStats {
    pub tx_frames: u32,
    pub tx_airtime_us: u64,
    /// Transmissions the duty-cycle budget held back, each counted once however
    /// often it was retried before it went out.
    pub tx_deferred_duty: u32,
    pub rx_frames: u32,
    pub rx_rejected: u32,
    pub seen_accepted: u32,
}

/// The last SHORE heard from a shore station (7.10, ADR 0113).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ShoreHeard {
    pub at: Instant,
    pub station_id: u32,
    pub tx_power_dbm: i8,
    pub period_s: u8,
    pub rssi_dbm_x10: i16,
}

/// A tag stays covered for this many SHORE periods after hearing one (7.10).
pub const COVERED_PERIODS: u64 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LastFix {
    at: Instant,
    fix: Fix,
}

/// The tag application.
#[derive(Clone, Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "four independent flags of the transmit schedule and the state clock, not one state"
)]
pub struct TagApp {
    cfg: TagConfig,
    keys: Keys,
    machine: Machine,
    speed: SpeedFilter,
    last_fix: Option<LastFix>,
    battery: u8,
    seq: u32,
    seq_reserved: u32,
    /// The last reservation the firmware confirmed as written.
    seq_durable: u32,
    /// The retained state as last emitted in `Retain`.
    retained: Retained,
    /// The firmware confirmed `retained` as written.
    retained_durable: bool,
    /// Applied at the first event (see `handle`).
    resume: Option<Retained>,
    ledger: DutyLedger,
    next_tx_at: Option<Instant>,
    last_tx_at: Option<Instant>,
    pending_now: bool,
    /// The next transmission is waiting for duty-cycle budget.
    duty_deferred: bool,
    last_tx_emergency: bool,
    /// The repeat of the first emergency frame, while it is scheduled
    /// (ADR 0122).
    repeat_at: Option<Instant>,
    next_low_battery_beep: Option<Instant>,
    replay: ReplayTable<4>,
    relays: Relays,
    shore: Option<ShoreHeard>,
    stats: TagStats,
    /// Whether an event has set the state clock yet (see `handle`).
    clock_started: bool,
    /// A sensor the profile needs is missing or stalled (ADR 0129).
    sensor_fault: bool,
}

impl TagApp {
    /// `seq_reserved` is the value read from flash at boot (0 when fresh).
    ///
    /// # Errors
    ///
    /// [`CoreError::InvalidConfig`] when `cfg.id` is not in the tag ID range.
    pub fn new(cfg: TagConfig, keys: Keys, seq_reserved: u32) -> Result<Self, CoreError> {
        if IdKind::of(cfg.id) != IdKind::Tag {
            return Err(CoreError::InvalidConfig);
        }
        let s = &cfg.sched;
        let ledger = DutyLedger::new(
            s.duty_window.as_millis().saturating_mul(1000),
            s.duty_budget.as_millis().saturating_mul(1000),
        );
        Ok(Self {
            cfg,
            keys,
            machine: Machine::new(Instant::ZERO),
            speed: SpeedFilter::default(),
            last_fix: None,
            battery: BATTERY_UNKNOWN,
            seq: seq_reserved,
            seq_reserved,
            seq_durable: seq_reserved,
            retained: Retained::default(),
            retained_durable: true,
            resume: None,
            ledger,
            next_tx_at: None,
            last_tx_at: None,
            pending_now: false,
            duty_deferred: false,
            last_tx_emergency: false,
            repeat_at: None,
            next_low_battery_beep: None,
            replay: ReplayTable::default(),
            relays: Relays::default(),
            shore: None,
            stats: TagStats::default(),
            clock_started: false,
            sensor_fault: false,
        })
    }

    #[must_use]
    pub fn state(&self) -> State {
        self.machine.state()
    }

    #[must_use]
    pub fn machine(&self) -> &Machine {
        &self.machine
    }

    #[must_use]
    pub fn config(&self) -> &TagConfig {
        &self.cfg
    }

    #[must_use]
    pub fn id(&self) -> u32 {
        self.cfg.id
    }

    /// Next sequence number to be used.
    #[must_use]
    pub fn seq(&self) -> u32 {
        self.seq
    }

    #[must_use]
    pub fn stats(&self) -> &TagStats {
        &self.stats
    }

    /// When the next transmission is due: the tag's own frame or a relay.
    #[must_use]
    pub fn next_tx_at(&self) -> Option<Instant> {
        match (self.next_tx_at, self.relays.next_due()) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    #[must_use]
    pub fn relay_stats(&self) -> &RelayStats {
        self.relays.stats()
    }

    /// The tags this one is relaying (11.9).
    pub fn relaying(&self) -> impl Iterator<Item = u32> + '_ {
        self.relays.relaying()
    }

    /// The last SHORE heard, if any (7.10).
    #[must_use]
    pub fn shore(&self) -> Option<&ShoreHeard> {
        self.shore.as_ref()
    }

    /// Heard a SHORE within 3 × the `period_s` it carried (7.10).
    #[must_use]
    pub fn covered(&self, now: Instant) -> bool {
        self.shore.is_some_and(|s| {
            now.saturating_since(s.at)
                <= Duration::from_secs(u64::from(s.period_s).saturating_mul(COVERED_PERIODS))
        })
    }

    /// The radio listens whenever it is not transmitting: at or above
    /// `critical_battery_pct`, or with the battery unknown (7.6, ADR 0112).
    /// Below it the tag listens only in RX windows, and never relays.
    #[must_use]
    pub fn rx_continuous(&self) -> bool {
        self.battery == BATTERY_UNKNOWN || self.battery >= self.cfg.params.critical_battery_pct
    }

    /// May relay: not in ALERT or SOS itself, and listening continuously (7.9).
    fn relay_eligible(&self) -> bool {
        !self.state().is_emergency() && self.rx_continuous()
    }

    /// Starts in `r` instead of IDLE, as after a reset (spec 7.8). Takes effect
    /// at the first event, so call it before the first `handle`. `r` is
    /// already filtered by [`Retained::after`].
    pub fn resume(&mut self, r: Retained) {
        self.resume = Some(r);
    }

    /// The firmware wrote the retained state `r` to flash (spec 10.6).
    pub fn retained_written(&mut self, r: Retained) {
        if r == self.retained {
            self.retained_durable = true;
        }
    }

    /// The firmware wrote `r` to flash (ADR 0033 amendment).
    pub fn persisted(&mut self, r: SeqReserve) {
        self.seq_durable = self.seq_durable.max(r.0);
    }

    pub fn set_test_mode(&mut self, on: bool) {
        self.cfg.test_mode = on;
    }

    /// The firmware found a sensor the profile needs missing or stalled, or
    /// working again; frames carry `sensor_fault` meanwhile (ADR 0129).
    pub fn set_sensor_fault(&mut self, on: bool) {
        self.sensor_fault = on;
    }

    /// Filtered speed the state machine currently sees.
    #[must_use]
    pub fn speed_mmps(&self, now: Instant) -> u32 {
        self.speed.current(now, self.cfg.params.fix_timeout)
    }

    /// Duty-cycle airtime used in the current window, µs.
    #[must_use]
    pub fn duty_used_us(&self, now: Instant) -> u64 {
        self.ledger.used_us(now.as_micros())
    }

    /// Processes one event and appends the resulting actions to `out`.
    ///
    /// # Errors
    ///
    /// [`CoreError::SeqExhausted`] when a transmission was due but the
    /// sequence space is used up (6.5); other actions are still valid.
    /// [`CoreError::BufferFull`] when `out` cannot hold every action, and
    /// [`CoreError::Frame`] when the frame cannot be encoded.
    pub fn handle(
        &mut self,
        now: Instant,
        ev: Event<'_>,
        rng: &mut impl Rng,
        out: &mut ActionBuf,
    ) -> Result<(), CoreError> {
        // `new` takes no time, and the firmware rebuilds the app at any uptime
        // (console reload, spec 10), so IDLE starts at the first event, not at
        // Instant::ZERO: otherwise `state_age` (6.2) would report the whole
        // uptime until the first state change (ADR 0037).
        if !self.clock_started {
            self.clock_started = true;
            self.machine = Machine::new(now);
            if let Some(r) = self.resume.take() {
                self.resume_at(now, r, out)?;
            }
        }
        let p = self.cfg.params;
        let mut inp = Inputs {
            now,
            ..Inputs::default()
        };
        match ev {
            Event::Tick | Event::NoFix => {}
            Event::Fix(f) => {
                if f.speed_acc_mmps <= p.speed_acc_max_mmps {
                    self.speed.push(now, f.speed_mmps, p.fix_timeout);
                }
                self.last_fix = Some(LastFix { at: now, fix: f });
            }
            Event::Impact { g } => inp.impact_g = Some(g),
            Event::Button(press) => inp.press = Some(press),
            Event::Battery { percent } => {
                self.battery = if percent > 100 {
                    BATTERY_UNKNOWN
                } else {
                    percent
                };
            }
            Event::Rx(rx) => {
                self.stats.rx_frames = self.stats.rx_frames.saturating_add(1);
                if let Some((level, from_id)) = self.on_rx(now, rx, rng) {
                    self.stats.seen_accepted = self.stats.seen_accepted.saturating_add(1);
                    inp.seen = Some(level);
                    push(out, Action::SeenAccepted { level, from_id })?;
                }
            }
            Event::TxDone { end } => {
                if self.last_tx_emergency {
                    let (from, until) = sched::rx_window(end, &self.cfg.sched);
                    push(out, Action::OpenRx { from, until })?;
                }
            }
        }
        inp.speed_mmps = self.speed.current(now, p.fix_timeout);
        inp.no_speed_for = self
            .speed
            .last_at()
            .map_or(Duration::from_millis(u64::MAX), |t| now.saturating_since(t));
        inp.in_launch_zone = self.in_launch_zone(now);

        let mut fx = Effects::new();
        self.machine.step(&inp, &p, &mut fx);
        let mut changed = false;
        for e in fx.drain(..) {
            match e {
                Effect::Transition { from, to, cause } => {
                    changed = true;
                    push(out, Action::StateChanged { from, to, cause })?;
                }
                Effect::Buzz(pattern) => push(out, Action::Buzz(pattern))?,
                Effect::TransmitNow => self.pending_now = true,
            }
        }
        if changed && !self.pending_now {
            self.reschedule_after_state_change(now, rng);
        }
        self.drop_acknowledged_repeat(rng);
        self.retain(out)?;
        self.low_battery_beep(now, out)?;
        self.maybe_transmit(now, rng, out)?;
        self.maybe_relay(now, out)
    }

    /// Dispatches a received frame (7.8, 7.9, 7.10). Returns a SEEN, direct
    /// or relayed, that the state machine should see.
    fn on_rx(
        &mut self,
        now: Instant,
        rx: RxFrame<'_>,
        rng: &mut impl Rng,
    ) -> Option<(SeenLevel, u32)> {
        let Ok(d) = frame::decode_relayed(&self.keys, rx.bytes) else {
            self.stats.rx_rejected = self.stats.rx_rejected.saturating_add(1);
            return None;
        };
        let f = d.frame;
        let src = f.header.src_id;
        if src == self.cfg.id {
            return None;
        }
        let rp = self.cfg.relay;
        match f.body {
            Body::Seen(_) => return self.on_seen_frame(now, &f, Some(rx.bytes)),
            Body::Relay(_) => {
                // The inner frame suppresses and acknowledges, but is never
                // relayed again: tags relay only what they hear directly
                // (`relay_hop_limit` 1, 7.9).
                let inner = d.inner?;
                self.relays.on_relay(inner.header.src_id, inner.header.seq);
                if matches!(inner.body, Body::Seen(_)) {
                    return self.on_seen_frame(now, &inner, None);
                }
            }
            Body::Position(p) => {
                if IdKind::of(src) == IdKind::Tag {
                    let me = Me {
                        eligible: self.relay_eligible(),
                        covered: self.covered(now),
                    };
                    let heard = Heard {
                        src_id: src,
                        seq: f.header.seq,
                        bytes: rx.bytes,
                        rssi_dbm: units::rssi_dbm_from_x10(rx.rssi_dbm_x10),
                        snr_db_x4: units::snr_db_x4_from_x10(rx.snr_db_x10),
                    };
                    let rx_close = self.cfg.sched.rx_close_after;
                    let distress = f.header.msg_type == MsgType::Sos || p.is_distress();
                    let acked = p.flags.seen_received();
                    self.relays
                        .on_position(now, heard, distress, acked, me, &rp, rx_close, rng);
                }
            }
            Body::Shore(s) => {
                // Only from a shore-station ID (6.8).
                if IdKind::of(src) == IdKind::Station {
                    self.shore = Some(ShoreHeard {
                        at: now,
                        station_id: src,
                        tx_power_dbm: s.tx_power_dbm,
                        period_s: s.period_s,
                        rssi_dbm_x10: rx.rssi_dbm_x10,
                    });
                }
            }
        }
        None
    }

    /// A SEEN heard directly (`bytes` given) or inside a RELAY: for this
    /// tag, vetted for the state machine; for another tag from a shore
    /// station or mobile responder, it acknowledges that tag's distress (7.9).
    fn on_seen_frame(
        &mut self,
        now: Instant,
        f: &Frame,
        bytes: Option<&[u8]>,
    ) -> Option<(SeenLevel, u32)> {
        let seen = f.seen_body()?;
        if seen.target_id == self.cfg.id {
            let vetted = self.vet_seen(f);
            if vetted.is_none() {
                self.stats.rx_rejected = self.stats.rx_rejected.saturating_add(1);
            }
            return vetted;
        }
        if matches!(
            IdKind::of(f.header.src_id),
            IdKind::Station | IdKind::Mobile
        ) {
            let direct = bytes.map(|b| (b, f.header.src_id, f.header.seq));
            self.relays.on_seen(
                now,
                seen.target_id,
                seen.target_seq,
                direct,
                &self.cfg.relay,
            );
        }
        None
    }

    /// Sends one due relay (7.9). The duty ledger may refuse it: then it is
    /// dropped, never deferred.
    fn maybe_relay(&mut self, now: Instant, out: &mut ActionBuf) -> Result<(), CoreError> {
        let Some(tx) = self.relays.take_due(now, self.relay_eligible()) else {
            return Ok(());
        };
        let len = (HEADER_LEN + RELAY_PREFIX_LEN + MIC_LEN).saturating_add(tx.inner.len());
        let relay = relay_body(&tx);
        let sent = self.send(
            now,
            len,
            MsgType::Relay,
            |seq, id| Frame::relay(id, seq, relay),
            out,
        )?;
        if sent.is_none() {
            self.relays.refused();
            return Ok(());
        }
        if self.relays.sent(now, &tx, &self.cfg.relay) {
            push(out, Action::Buzz(Pattern::NearbyDistress))?;
        }
        Ok(())
    }

    fn resume_at(
        &mut self,
        now: Instant,
        r: Retained,
        out: &mut ActionBuf,
    ) -> Result<(), CoreError> {
        self.machine = Machine::resume(now, r);
        self.retained = self.machine.retained();
        let to = self.state();
        if to != State::Idle {
            push(
                out,
                Action::StateChanged {
                    from: State::Idle,
                    to,
                    cause: Cause::Resumed,
                },
            )?;
        }
        // An emergency transmits at once, as on entering it (7.6).
        self.pending_now = to.is_emergency();
        Ok(())
    }

    /// Emits `Retain` when the retained state changed in this step.
    fn retain(&mut self, out: &mut ActionBuf) -> Result<(), CoreError> {
        let now = self.machine.retained();
        if now != self.retained {
            push(out, Action::Retain(now))?;
            self.retained = now;
            self.retained_durable = false;
        }
        Ok(())
    }

    fn low_battery(&self) -> bool {
        self.battery != BATTERY_UNKNOWN && self.battery <= self.cfg.params.low_battery_pct
    }

    fn low_battery_beep(&mut self, now: Instant, out: &mut ActionBuf) -> Result<(), CoreError> {
        if !self.low_battery() {
            self.next_low_battery_beep = None;
            return Ok(());
        }
        let due = self.next_low_battery_beep.is_none_or(|t| now >= t);
        if due {
            self.next_low_battery_beep = Some(now + self.cfg.params.low_battery_beep_period);
            push(out, Action::Buzz(Pattern::LowBattery))?;
        }
        Ok(())
    }

    fn in_launch_zone(&self, now: Instant) -> bool {
        match self.last_fix {
            Some(lf) if now.saturating_since(lf.at) <= self.cfg.params.fix_timeout => {
                let here = lf.fix.latlon();
                self.cfg.zones().any(|z| z.contains(here))
            }
            _ => false,
        }
    }

    fn interval(&self) -> Duration {
        sched::base_interval(
            self.state(),
            self.battery,
            self.cfg.params.critical_battery_pct,
            self.cfg.test_mode,
            &self.cfg.sched,
        )
    }

    fn reschedule_after_state_change(&mut self, now: Instant, rng: &mut impl Rng) {
        let iv = sched::jittered(self.interval(), self.cfg.sched.jitter_permille, rng);
        let candidate = self.last_tx_at.map_or(now + iv, |t| (t + iv).max(now));
        if self.next_tx_at.is_none_or(|t| candidate < t) {
            self.next_tx_at = Some(candidate);
        }
    }

    /// A first emergency frame that was acknowledged needs no repeat: the
    /// normal interval takes over (ADR 0122).
    fn drop_acknowledged_repeat(&mut self, rng: &mut impl Rng) {
        if self.repeat_at.is_some() && self.machine.seen_received() {
            self.repeat_at = None;
            if let Some(t) = self.last_tx_at {
                let iv = sched::jittered(self.interval(), self.cfg.sched.jitter_permille, rng);
                self.next_tx_at = Some(t + iv);
            }
        }
    }

    fn maybe_transmit(
        &mut self,
        now: Instant,
        rng: &mut impl Rng,
        out: &mut ActionBuf,
    ) -> Result<(), CoreError> {
        let Some(next) = self.next_tx_at else {
            if !self.pending_now {
                // First transmission at a random phase so tags booted
                // together do not stay synchronised.
                self.next_tx_at = Some(now + sched::uniform(self.interval(), rng));
                return Ok(());
            }
            return self.transmit(now, rng, out);
        };
        if self.pending_now || now >= next {
            self.transmit(now, rng, out)
        } else {
            Ok(())
        }
    }

    fn transmit(
        &mut self,
        now: Instant,
        rng: &mut impl Rng,
        out: &mut ActionBuf,
    ) -> Result<(), CoreError> {
        if self.seq >= SEQ_LIMIT {
            self.pending_now = false;
            self.next_tx_at = Some(now + self.interval());
            return Err(CoreError::SeqExhausted);
        }
        let state = self.state();
        let msg_type = if state == State::Sos {
            MsgType::Sos
        } else {
            MsgType::Beacon
        };
        let pos = self.position(now);
        let frame_of = |seq, id| match msg_type {
            MsgType::Sos => Frame::sos(id, seq, pos),
            _ => Frame::beacon(id, seq, pos),
        };
        let Some(airtime_us) = self.send(now, POSITION_FRAME_LEN, msg_type, frame_of, out)? else {
            let airtime_us = airtime::airtime_us(&self.cfg.radio.modulation(), POSITION_FRAME_LEN);
            let now_us = now.as_micros();
            if !self.duty_deferred {
                self.duty_deferred = true;
                self.stats.tx_deferred_duty = self.stats.tx_deferred_duty.saturating_add(1);
            }
            let next_us = self
                .ledger
                .next_allowed(now_us, u64::from(airtime_us))
                .unwrap_or(now_us.saturating_add(3_600_000_000));
            self.next_tx_at = Some(Instant::from_millis(next_us.div_ceil(1000)));
            return Ok(());
        };
        self.last_tx_at = Some(now);
        self.last_tx_emergency = state.is_emergency();
        // A frame sent at once on entering or resuming SOS or ALERT is sent
        // again once its RX window has closed, so a SEEN in any responder
        // slot is never cut off (7.6, ADR 0122).
        let repeat = self.pending_now && state.is_emergency() && !self.machine.seen_received();
        self.pending_now = false;
        self.duty_deferred = false;
        self.repeat_at = repeat.then(|| {
            let s = &self.cfg.sched;
            now + Duration::from_millis(u64::from(airtime_us).div_ceil(1000))
                + s.rx_close_after
                + sched::uniform(s.emergency_repeat_spread, rng)
        });
        let iv = sched::jittered(self.interval(), self.cfg.sched.jitter_permille, rng);
        self.next_tx_at = Some(self.repeat_at.unwrap_or(now + iv));
        Ok(())
    }

    /// Spends one seq and `len` bytes of airtime on the frame `frame_of`
    /// builds from (seq, own ID): Persist and Retain first when they are due,
    /// then Transmit. `None`, with nothing spent, when the duty ledger refuses.
    fn send(
        &mut self,
        now: Instant,
        len: usize,
        msg_type: MsgType,
        frame_of: impl FnOnce(u32, u32) -> Frame,
        out: &mut ActionBuf,
    ) -> Result<Option<u32>, CoreError> {
        if self.seq >= SEQ_LIMIT {
            return Err(CoreError::SeqExhausted);
        }
        let airtime_us = airtime::airtime_us(&self.cfg.radio.modulation(), len);
        let now_us = now.as_micros();
        if !self.ledger.can_transmit(now_us, u64::from(airtime_us)) {
            return Ok(None);
        }
        if self.seq >= self.seq_reserved {
            self.seq_reserved = self.seq.saturating_add(SEQ_RESERVE_STEP).min(SEQ_LIMIT);
            push(out, Action::Persist(SeqReserve(self.seq_reserved)))?;
        } else if self.seq_durable < self.seq_reserved {
            // The last write failed: ask again, then transmit regardless.
            push(out, Action::Persist(SeqReserve(self.seq_reserved)))?;
        }
        // Likewise an unwritten retained state, unless this step asked already:
        // an SOS whose record failed must not be lost to the next brownout.
        let retain = Action::Retain(self.retained);
        if !self.retained_durable && !out.contains(&retain) {
            push(out, retain)?;
        }
        let buf = frame::encode(&self.keys, &frame_of(self.seq, self.cfg.id))?;
        push(
            out,
            Action::Transmit {
                frame: buf,
                at: now,
                airtime_us,
                msg_type,
                seq: self.seq,
            },
        )?;
        self.ledger.record(now_us, u64::from(airtime_us));
        self.stats.tx_frames = self.stats.tx_frames.saturating_add(1);
        self.stats.tx_airtime_us = self
            .stats
            .tx_airtime_us
            .saturating_add(u64::from(airtime_us));
        self.seq = self.seq.saturating_add(1);
        Ok(Some(airtime_us))
    }

    /// The position body the tag would send now.
    #[must_use]
    pub fn position(&self, now: Instant) -> Position {
        let p = &self.cfg.params;
        let mut flags = Flags::default();
        let (lat, lon, h_acc, course, fix_age) = match self.last_fix {
            Some(lf) => {
                let age = now.saturating_since(lf.at);
                flags.set(Flags::FIX_VALID, age <= p.fix_valid_max_age);
                (
                    geo::lat_to_i24(f64::from(lf.fix.lat_e7) / 1e7),
                    geo::lon_to_i24(f64::from(lf.fix.lon_e7) / 1e7),
                    units::sat_u8(u64::from(lf.fix.h_acc_mm).div_ceil(1000)),
                    units::course_from_deg(f64::from(lf.fix.course_e5) / 1e5),
                    units::sat_u8(age.as_secs()),
                )
            }
            None => (0, 0, u8::MAX, 0, u8::MAX),
        };
        flags.set(Flags::LOW_BATTERY, self.low_battery());
        flags.set(Flags::IMPACT_DETECTED, self.machine.impact_detected());
        flags.set(Flags::SEEN_RECEIVED, self.machine.seen_received());
        flags.set(Flags::RESPONDER_COMING, self.machine.responder_coming());
        flags.set(Flags::TEST_MODE, self.cfg.test_mode);
        flags.set(Flags::RESOLVED_REMOTELY, self.machine.resolved_remotely());
        flags.set(Flags::SENSOR_FAULT, self.sensor_fault);
        Position {
            lat,
            lon,
            speed: units::speed_from_mmps(self.speed.current(now, p.fix_timeout)),
            course,
            state: self.state() as u8,
            reason: self.machine.reason() as u8,
            flags,
            battery: self.battery,
            fix_age,
            h_acc,
            state_age: units::state_age_from_s(self.machine.time_in_state(now).as_secs()),
        }
    }

    /// Accepts a SEEN addressed to this tag that acknowledges one of its
    /// recent frames and is not a replay (ADR 0003).
    fn vet_seen(&mut self, f: &Frame) -> Option<(SeenLevel, u32)> {
        let seen = f.seen_body()?;
        if seen.target_id != self.cfg.id {
            return None;
        }
        let level = seen.level()?;
        if !matches!(
            IdKind::of(f.header.src_id),
            IdKind::Station | IdKind::Mobile
        ) {
            return None;
        }
        let last_sent = self.seq.checked_sub(1)?;
        if self.last_tx_at.is_none()
            || seen.target_seq > last_sent
            || last_sent.saturating_sub(seen.target_seq) >= self.cfg.sched.seen_seq_window
        {
            return None;
        }
        self.replay
            .accept(f.header.src_id, f.header.seq)
            .is_accept()
            .then_some((level, f.header.src_id))
    }
}

fn relay_body(tx: &RelayTx) -> Relay {
    Relay {
        hops: RELAY_HOP_LIMIT,
        rssi_dbm: tx.rssi_dbm,
        snr_db_x4: tx.snr_db_x4,
        inner: tx.inner,
    }
}

fn push(out: &mut ActionBuf, a: Action) -> Result<(), CoreError> {
    out.push(a).map_err(|_| CoreError::BufferFull)
}

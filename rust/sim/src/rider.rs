//! Synthetic rider kinematics and behaviour (spec 11.2), plus the GNSS model.
//!
//! One step per simulated second. Riders reach across the wind, gybe, fall,
//! rest, relaunch kites, and react to wind drops, crashes and SOS. Every
//! distribution comes from [`Behaviour`].

use beacon_core::params::SportProfile;
use beacon_core::tag::Fix;
use serde::Serialize;

use crate::geo::{Polygon, Proj, advance, bearing, dist};
use crate::rng::{self, SimRng};
use crate::scenario::{Behaviour, Gnss};

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Activity {
    /// On the beach, before launching or after the session.
    Ashore,
    /// Heading out from the launch zone to open water.
    Launching,
    Riding,
    Fallen {
        until: f64,
    },
    Resting {
        until: f64,
    },
    Relaunching {
        until: f64,
    },
    /// Session over, heading back to the launch zone.
    Returning,
    /// Wind drop: speed decays to zero.
    Decelerating {
        from: f64,
        start: f64,
        dur: f64,
    },
    /// Stranded, drifting downwind.
    Drifting {
        speed: f64,
    },
    /// Riding straight away from the station until `until`, then home
    /// (`ride_out`, ADR 0092). It crosses the shore if it must: the event
    /// models range, not navigation.
    RidingOut {
        until: f64,
    },
    Crashed,
    Sos,
}

/// Ground truth about the rider, independent of what the tag believes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Condition {
    Normal,
    Stranded,
    Crashed,
    Sos,
}

/// Static context for a step.
pub struct Env<'a> {
    pub water: Option<&'a Polygon>,
    pub centroid: (f64, f64),
    pub wind_from: f64,
    pub b: &'a Behaviour,
}

#[derive(Clone, Debug)]
pub struct Rider {
    pub number: u32,
    pub profile: SportProfile,
    pub pos: (f64, f64),
    pub heading: f64,
    pub speed: f64,
    pub activity: Activity,
    pub condition: Condition,
    pub cruise: f64,
    pub start_at: f64,
    pub session_end: Option<f64>,
    pub home: (f64, f64),
    pub home_radius: f64,
    tack: f64,
    reach: f64,
    leg_left: f64,
    escape_until: f64,
    submerged_until: f64,
    crash_submerged: bool,
    crash_toggle_at: f64,
    crash_range: Option<[f64; 2]>,
    /// Last time the antenna was under water (for GNSS reacquisition).
    pub last_submerged: f64,
    pub rng: SimRng,
}

impl Rider {
    #[allow(clippy::too_many_arguments)] // plain data, all required
    #[must_use]
    pub fn new(
        number: u32,
        profile: SportProfile,
        home: (f64, f64),
        home_radius: f64,
        start_at: f64,
        session_end: Option<f64>,
        mut rng: SimRng,
        b: &Behaviour,
    ) -> Self {
        let speeds = match profile {
            SportProfile::Wing => b.wing_speed_mps,
            SportProfile::Kite => b.kite_speed_mps,
        };
        let cruise = rng::range(&mut rng, speeds);
        let jitter_r = rng::unit(&mut rng).sqrt() * home_radius * 0.5;
        let jitter_a = rng::range(&mut rng, [0.0, 360.0]);
        let pos = advance(home, jitter_a, jitter_r);
        let tack = if rng::chance(&mut rng, 0.5) {
            1.0
        } else {
            -1.0
        };
        let reach = rng::range(&mut rng, b.reach_angle_deg);
        let leg_left = rng::range(&mut rng, b.gybe_every_m);
        Self {
            number,
            profile,
            pos,
            heading: 0.0,
            speed: 0.0,
            activity: Activity::Ashore,
            condition: Condition::Normal,
            cruise,
            start_at,
            session_end,
            home,
            home_radius,
            tack,
            reach,
            leg_left,
            escape_until: f64::NEG_INFINITY,
            submerged_until: f64::NEG_INFINITY,
            crash_submerged: false,
            crash_toggle_at: f64::INFINITY,
            crash_range: None,
            last_submerged: f64::NEG_INFINITY,
            rng,
        }
    }

    /// Places the rider directly on the water, already riding.
    pub fn start_riding_at(&mut self, pos: (f64, f64)) {
        self.pos = pos;
        self.activity = Activity::Riding;
        self.speed = self.cruise;
        self.start_at = f64::NEG_INFINITY;
    }

    #[must_use]
    pub fn submerged(&self, t: f64) -> bool {
        t < self.submerged_until || (self.crash_range.is_some() && self.crash_submerged)
    }

    /// On the water (counts toward rider-hours).
    #[must_use]
    pub fn on_water(&self) -> bool {
        !matches!(self.activity, Activity::Ashore)
    }

    /// Antenna low in the water rather than up on a riding rider.
    #[must_use]
    pub fn in_water(&self) -> bool {
        matches!(
            self.activity,
            Activity::Fallen { .. }
                | Activity::Resting { .. }
                | Activity::Relaunching { .. }
                | Activity::Drifting { .. }
                | Activity::Decelerating { .. }
                | Activity::Crashed
                | Activity::Sos
        )
    }

    /// Does the rider respond to a pre-alert buzz by cancelling it?
    #[must_use]
    pub fn cancel_prob(&self, b: &Behaviour) -> f64 {
        match self.condition {
            Condition::Normal => b.prealert_cancel_prob,
            Condition::Stranded => b.stranded_cancel_prob,
            Condition::Crashed | Condition::Sos => 0.0,
        }
    }

    pub fn submerge(&mut self, t: f64, secs: f64) {
        self.submerged_until = self.submerged_until.max(t + secs);
        self.last_submerged = self.last_submerged.max(t + secs);
    }

    pub fn crash(&mut self, t: f64, b: &Behaviour, submerged_s: Option<[f64; 2]>) {
        self.activity = Activity::Crashed;
        self.condition = Condition::Crashed;
        self.speed = 0.0;
        self.submerge_intermittently(t, submerged_s.unwrap_or(b.crash_submerged_s));
    }

    /// From `t` the antenna is under water for intervals drawn from `r`,
    /// separated by `crash_surface_s` above it: a crash, or an SOS with
    /// `submerged_s` (spec 11.2, ADR 0016).
    pub fn submerge_intermittently(&mut self, t: f64, r: [f64; 2]) {
        self.crash_submerged = true;
        self.crash_toggle_at = t + rng::range(&mut self.rng, r);
        self.crash_range = Some(r);
    }

    /// Rides straight away from `station` for `secs` at cruise speed, if on
    /// the water and not in trouble (ADR 0092).
    pub fn ride_out(&mut self, t: f64, station: (f64, f64), secs: f64) {
        if matches!(
            self.activity,
            Activity::Launching
                | Activity::Riding
                | Activity::Fallen { .. }
                | Activity::Resting { .. }
                | Activity::Relaunching { .. }
                | Activity::Returning
        ) {
            self.heading = bearing(station, self.pos);
            self.activity = Activity::RidingOut { until: t + secs };
        }
    }

    pub fn sos(&mut self) {
        self.activity = Activity::Sos;
        self.condition = Condition::Sos;
    }

    /// The rider cancelled their own SOS (10 s hold): they are fine and ride
    /// on (ADR 0016). Riders in other trouble stay in it.
    pub fn cancel_sos(&mut self) {
        if self.condition == Condition::Sos {
            self.activity = Activity::Riding;
            self.condition = Condition::Normal;
            self.crash_range = None;
            self.crash_submerged = false;
            self.crash_toggle_at = f64::INFINITY;
        }
    }

    pub fn wind_drop(&mut self, t: f64, b: &Behaviour) {
        match self.activity {
            Activity::Crashed | Activity::Sos => {}
            Activity::Ashore => self.start_at = f64::INFINITY,
            _ => {
                let dur = rng::range(&mut self.rng, b.wind_drop_decay_s);
                let from = if self.speed > 0.5 { self.speed } else { 0.0 };
                self.activity = Activity::Decelerating {
                    from,
                    start: t,
                    dur,
                };
                self.condition = Condition::Stranded;
            }
        }
    }

    fn riding_heading(&self, wind_from: f64) -> f64 {
        beacon_core::geo::normalize_deg(wind_from + self.tack * self.reach)
    }

    fn gybe(&mut self, b: &Behaviour) {
        self.tack = -self.tack;
        self.reach = rng::range(&mut self.rng, b.reach_angle_deg);
        self.leg_left = rng::range(&mut self.rng, b.gybe_every_m);
    }

    fn outside(env: &Env, p: (f64, f64)) -> bool {
        env.water.is_some_and(|w| !w.contains(p))
    }

    /// Moves `d` metres along the heading, but never out of the water.
    fn move_inside(&mut self, env: &Env, d: f64) {
        let next = advance(self.pos, self.heading, d);
        if Self::outside(env, next) && !Self::outside(env, self.pos) {
            self.speed = 0.0;
        } else {
            self.pos = next;
        }
    }

    /// Advances one step of `dt` seconds ending at time `t`.
    pub fn step(&mut self, t: f64, dt: f64, env: &Env) {
        let b = env.b;
        if self.crash_range.is_some() && t >= self.crash_toggle_at {
            self.crash_submerged = !self.crash_submerged;
            let r = if self.crash_submerged {
                self.crash_range.unwrap_or(b.crash_submerged_s)
            } else {
                b.crash_surface_s
            };
            self.crash_toggle_at = t + rng::range(&mut self.rng, r);
        }
        if self.submerged(t) {
            self.last_submerged = t;
        }
        match self.activity {
            Activity::Ashore => {
                self.speed = 0.0;
                if t >= self.start_at {
                    self.activity = Activity::Launching;
                }
            }
            Activity::Launching => {
                self.heading = bearing(self.pos, env.centroid);
                self.speed = self.cruise * 0.6;
                self.pos = advance(self.pos, self.heading, self.speed * dt);
                let clear = env.water.is_none_or(|w| {
                    w.contains(self.pos) && w.edge_distance(self.pos) > b.edge_margin_m
                });
                if clear || dist(self.pos, self.home) > 2000.0 {
                    // Pick the tack that points away from shore.
                    let h1 = beacon_core::geo::normalize_deg(env.wind_from + self.reach);
                    let h2 = beacon_core::geo::normalize_deg(env.wind_from - self.reach);
                    let want = self.heading;
                    self.tack = if angle_diff(h1, want) < angle_diff(h2, want) {
                        1.0
                    } else {
                        -1.0
                    };
                    self.activity = Activity::Riding;
                }
            }
            Activity::Riding => self.step_riding(t, dt, env),
            Activity::Fallen { until }
            | Activity::Resting { until }
            | Activity::Relaunching { until } => {
                let drift = match self.activity {
                    Activity::Relaunching { .. } => rng::range(&mut self.rng, [0.3, 0.6]),
                    Activity::Resting { .. } => rng::range(&mut self.rng, [0.0, 0.3]),
                    _ => rng::range(&mut self.rng, [0.0, 0.15]),
                };
                self.speed = drift;
                self.heading = beacon_core::geo::normalize_deg(env.wind_from + 180.0);
                self.move_inside(env, drift * dt);
                if t >= until {
                    self.activity = Activity::Riding;
                }
            }
            Activity::Returning => {
                self.heading = bearing(self.pos, self.home);
                self.speed = self.cruise;
                let d = dist(self.pos, self.home);
                if d <= self.home_radius * 0.5 || d <= self.speed * dt {
                    self.activity = Activity::Ashore;
                    self.speed = 0.0;
                    self.start_at = f64::INFINITY;
                } else {
                    self.pos = advance(self.pos, self.heading, self.speed * dt);
                }
            }
            Activity::Decelerating { from, start, dur } => {
                let k = ((t - start) / dur).clamp(0.0, 1.0);
                self.speed = from * (1.0 - k);
                self.move_inside(env, self.speed * dt);
                if k >= 1.0 {
                    let s = rng::range(&mut self.rng, b.wind_drop_drift_mps);
                    self.activity = Activity::Drifting { speed: s };
                }
            }
            Activity::Drifting { speed } => {
                self.heading = beacon_core::geo::normalize_deg(env.wind_from + 180.0);
                self.speed = speed;
                let next = advance(self.pos, self.heading, speed * dt);
                if Self::outside(env, next) && !Self::outside(env, self.pos) {
                    // Drifted onto the shore: ashore and out of trouble,
                    // which ends the wind-drop incident (ADR 0016).
                    self.activity = Activity::Ashore;
                    self.condition = Condition::Normal;
                    self.speed = 0.0;
                    self.start_at = f64::INFINITY;
                } else {
                    self.pos = next;
                }
            }
            Activity::RidingOut { until } => self.step_riding_out(t, dt, until),
            Activity::Crashed | Activity::Sos => self.step_adrift(dt, env),
        }
    }

    /// Crashed or in SOS: barely moving, downwind, never out of the water.
    fn step_adrift(&mut self, dt: f64, env: &Env) {
        let max = if self.activity == Activity::Sos {
            0.2
        } else {
            0.1
        };
        self.speed = rng::range(&mut self.rng, [0.0, max]);
        self.heading = beacon_core::geo::normalize_deg(env.wind_from + 180.0);
        self.move_inside(env, self.speed * dt);
    }

    fn step_riding_out(&mut self, t: f64, dt: f64, until: f64) {
        self.speed = self.cruise;
        self.pos = advance(self.pos, self.heading, self.speed * dt);
        if t >= until {
            self.activity = Activity::Returning;
        }
    }

    fn step_riding(&mut self, t: f64, dt: f64, env: &Env) {
        let b = env.b;
        if self.session_end.is_some_and(|e| t >= e) {
            self.activity = Activity::Returning;
            return;
        }
        if rng::chance(&mut self.rng, b.fall_rate_per_hour * dt / 3600.0) {
            let relaunch = self.profile == SportProfile::Kite
                && rng::chance(&mut self.rng, b.kite_relaunch_prob);
            let until = if relaunch {
                t + rng::range(&mut self.rng, b.kite_relaunch_s)
            } else {
                t + rng::range(&mut self.rng, b.fall_duration_s)
            };
            self.activity = if relaunch {
                Activity::Relaunching { until }
            } else {
                Activity::Fallen { until }
            };
            let splash = rng::range(&mut self.rng, b.fall_submerged_s);
            if splash > 0.5 {
                self.submerge(t, splash);
            }
            self.speed = 0.0;
            return;
        }
        if rng::chance(&mut self.rng, b.rest_rate_per_hour * dt / 3600.0) {
            let until = t + rng::range(&mut self.rng, b.rest_duration_s);
            self.activity = Activity::Resting { until };
            self.speed = 0.0;
            return;
        }
        if self.leg_left <= 0.0 {
            self.gybe(b);
        }
        let mut h = self.riding_heading(env.wind_from);
        if t < self.escape_until {
            h = bearing(self.pos, env.centroid);
        } else if Self::outside(env, advance(self.pos, h, b.edge_margin_m)) {
            self.gybe(b);
            h = self.riding_heading(env.wind_from);
            if Self::outside(env, advance(self.pos, h, b.edge_margin_m)) {
                // Both tacks hit the shore (a corner): head for open water.
                self.escape_until = t + 20.0;
                h = bearing(self.pos, env.centroid);
            }
        }
        self.heading = beacon_core::geo::normalize_deg(h + rng::normal(&mut self.rng, 0.0, 2.0));
        self.speed = (self.cruise + rng::normal(&mut self.rng, 0.0, 0.3)).max(0.5 * self.cruise);
        let d = self.speed * dt;
        self.leg_left -= d;
        let next = advance(self.pos, self.heading, d);
        if Self::outside(env, next) && !Self::outside(env, self.pos) {
            self.gybe(b);
            self.escape_until = t + 10.0;
        } else {
            self.pos = next;
        }
    }
}

fn angle_diff(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d)
}

/// GNSS receiver state for one tag.
#[derive(Clone, Debug)]
pub struct GnssSim {
    pub rng: SimRng,
    /// Velocity noise, on its own stream so the vector model does not
    /// reshuffle the position draws (ADR 0011).
    pub vel_rng: SimRng,
}

impl GnssSim {
    /// A NAV-PVT style fix at time `t`, or `None` (submerged, reacquiring, outage).
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "fix fields scaled to the protocol's integer units; speed and accuracies are non-negative"
    )]
    pub fn fix(&mut self, rider: &Rider, t: f64, cfg: &Gnss, proj: &Proj) -> Option<Fix> {
        if rider.submerged(t) || t < rider.last_submerged + cfg.reacquire_s {
            return None;
        }
        if rng::chance(&mut self.rng, cfg.outage_prob) {
            return None;
        }
        let r = &mut self.rng;
        let p = (
            rider.pos.0 + rng::normal(r, 0.0, cfg.h_sigma_m),
            rider.pos.1 + rng::normal(r, 0.0, cfg.h_sigma_m),
        );
        let ll = proj.to_latlon(p);
        // NAV-PVT speed and heading of motion come from one Doppler velocity
        // vector with noise on each axis: a resting rider reads ~0.2 m/s at a
        // random heading, and heading scatter grows as speed falls (ADR 0011).
        let (speed, course) = noisy_velocity(
            rider.speed,
            rider.heading,
            cfg.speed_sigma_mps,
            &mut self.vel_rng,
        );
        let r = &mut self.rng;
        Some(Fix {
            lat_e7: (ll.lat * 1e7).round() as i32,
            lon_e7: (ll.lon * 1e7).round() as i32,
            h_acc_mm: (rng::range(r, cfg.h_acc_m) * 1000.0) as u32,
            speed_mmps: (speed * 1000.0) as u32,
            speed_acc_mmps: (rng::range(r, cfg.speed_acc_mps) * 1000.0) as u32,
            course_e5: (course * 1e5) as i32,
        })
    }
}

/// Ground speed (m/s) and course (degrees, 0–360) of a velocity vector with
/// independent N(0, σ) noise on the north and east axes.
pub fn noisy_velocity(speed: f64, heading_deg: f64, sigma: f64, r: &mut SimRng) -> (f64, f64) {
    let h = heading_deg.to_radians();
    let vn = speed * h.cos() + rng::normal(r, 0.0, sigma);
    let ve = speed * h.sin() + rng::normal(r, 0.0, sigma);
    (vn.hypot(ve), ve.atan2(vn).to_degrees().rem_euclid(360.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn velocity_noise_is_rayleigh_at_rest_and_scatters_heading_when_slow() {
        let mut r = rng::stream(5, 5);
        let n = 20_000;
        let stats = |v: f64, r: &mut SimRng| {
            let (mut sum_v, mut sum_d2) = (0.0, 0.0);
            for _ in 0..n {
                let (s, c) = noisy_velocity(v, 90.0, 0.15, r);
                sum_v += s;
                sum_d2 += angle_diff(c, 90.0).powi(2);
            }
            (sum_v / f64::from(n), (sum_d2 / f64::from(n)).sqrt())
        };
        let (rest_v, _) = stats(0.0, &mut r);
        // Rayleigh mean σ·√(π/2) ≈ 0.188 m/s for σ = 0.15.
        assert!((rest_v - 0.188).abs() < 0.01, "{rest_v}");
        let (_, slow) = stats(0.5, &mut r);
        let (_, fast) = stats(8.0, &mut r);
        // atan(0.15 / 0.5) ≈ 17°; at 8 m/s about 1°.
        assert!((14.0..22.0).contains(&slow), "{slow}");
        assert!(fast < 2.0, "{fast}");
    }

    fn square() -> Polygon {
        Polygon {
            ring: vec![
                (-3000.0, -3000.0),
                (3000.0, -3000.0),
                (3000.0, 3000.0),
                (-3000.0, 3000.0),
            ],
        }
    }

    #[test]
    fn riders_stay_on_the_water_and_ride_at_profile_speed() {
        let b = Behaviour {
            fall_rate_per_hour: 0.0,
            rest_rate_per_hour: 0.0,
            ..Behaviour::default()
        };
        let w = square();
        let env = Env {
            water: Some(&w),
            centroid: (0.0, 0.0),
            wind_from: 200.0,
            b: &b,
        };
        let mut r = Rider::new(
            1,
            SportProfile::Wing,
            (0.0, -2950.0),
            100.0,
            0.0,
            None,
            rng::stream(1, 1),
            &b,
        );
        let mut speeds = Vec::new();
        for s in 1..=7200 {
            r.step(f64::from(s), 1.0, &env);
            if s > 600 {
                assert!(w.contains(r.pos), "left the water at {s}: {:?}", r.pos);
                speeds.push(r.speed);
            }
        }
        assert_eq!(r.activity, Activity::Riding);
        let mean = speeds.iter().sum::<f64>() / speeds.len() as f64;
        assert!((7.0..=10.0).contains(&mean), "{mean}");
    }

    #[test]
    fn wind_drop_strands_riders() {
        let b = Behaviour::default();
        let w = square();
        let env = Env {
            water: Some(&w),
            centroid: (0.0, 0.0),
            wind_from: 200.0,
            b: &b,
        };
        let mut r = Rider::new(
            1,
            SportProfile::Kite,
            (0.0, 0.0),
            100.0,
            0.0,
            None,
            rng::stream(1, 2),
            &b,
        );
        r.start_riding_at((0.0, 0.0));
        for s in 1..=60 {
            r.step(f64::from(s), 1.0, &env);
        }
        r.wind_drop(60.0, &b);
        for s in 61..=600 {
            r.step(f64::from(s), 1.0, &env);
        }
        assert!(matches!(r.activity, Activity::Drifting { .. }));
        assert!((0.3..=0.8).contains(&r.speed));
        assert_eq!(r.condition, Condition::Stranded);
    }

    #[test]
    fn a_stranded_rider_who_drifts_ashore_is_out_of_trouble() {
        // ADR 0016: the wind-drop incident ends at the shore.
        let b = Behaviour::default();
        let w = square();
        let env = Env {
            water: Some(&w),
            centroid: (0.0, 0.0),
            wind_from: 180.0, // drift due north
            b: &b,
        };
        let mut r = Rider::new(
            1,
            SportProfile::Wing,
            (0.0, 0.0),
            100.0,
            0.0,
            None,
            rng::stream(1, 4),
            &b,
        );
        r.start_riding_at((0.0, 2700.0));
        r.speed = 0.0;
        r.wind_drop(0.0, &b);
        let mut ashore_at = None;
        for s in 1..=3600 {
            r.step(f64::from(s), 1.0, &env);
            if ashore_at.is_none() && r.activity == Activity::Ashore {
                ashore_at = Some(s);
                assert_eq!(r.condition, Condition::Normal);
                assert!(w.contains(r.pos) && r.pos.1 > 2999.0, "{:?}", r.pos);
            }
        }
        // 300 m at 0.3–0.8 m/s, after a deceleration of 2–5 min.
        assert!(ashore_at.is_some_and(|s| s < 1400), "{ashore_at:?}");
        assert_eq!(r.activity, Activity::Ashore, "stays ashore");
        assert!(!r.on_water());
    }

    #[test]
    fn an_sos_rider_can_be_washed_over_until_cancelling() {
        // ADR 0016: the pessimistic SOS regression variant.
        let b = Behaviour::default();
        let env = Env {
            water: None,
            centroid: (0.0, 0.0),
            wind_from: 200.0,
            b: &b,
        };
        let mut r = Rider::new(
            1,
            SportProfile::Wing,
            (0.0, 0.0),
            100.0,
            0.0,
            None,
            rng::stream(1, 6),
            &b,
        );
        r.start_riding_at((0.0, 0.0));
        r.sos();
        assert!(!r.submerged(10.0), "a plain SOS stays above water");
        r.submerge_intermittently(10.0, [5.0, 20.0]);
        assert!(r.submerged(10.0));
        let mut under = 0;
        for s in 11..=600 {
            r.step(f64::from(s), 1.0, &env);
            under += usize::from(r.submerged(f64::from(s)));
        }
        // Under 5–20 s, above 10–60 s: about a third of the time.
        assert!((100..=350).contains(&under), "{under}");
        r.cancel_sos();
        for s in 601..=700 {
            r.step(f64::from(s), 1.0, &env);
            assert!(!r.submerged(f64::from(s)), "riding again at {s}");
        }
    }

    #[test]
    fn only_an_sos_rider_recovers_by_cancelling() {
        let b = Behaviour::default();
        let mut r = Rider::new(
            1,
            SportProfile::Kite,
            (0.0, 0.0),
            100.0,
            0.0,
            None,
            rng::stream(1, 5),
            &b,
        );
        r.sos();
        r.cancel_sos();
        assert_eq!(
            (r.activity, r.condition),
            (Activity::Riding, Condition::Normal)
        );
        r.crash(10.0, &b, None);
        r.cancel_sos();
        assert_eq!(r.condition, Condition::Crashed, "a crash is not cancelled");
    }

    #[test]
    fn crash_alternates_submersion() {
        let b = Behaviour::default();
        let env = Env {
            water: None,
            centroid: (0.0, 0.0),
            wind_from: 200.0,
            b: &b,
        };
        let mut r = Rider::new(
            1,
            SportProfile::Wing,
            (0.0, 0.0),
            100.0,
            0.0,
            None,
            rng::stream(1, 3),
            &b,
        );
        r.start_riding_at((0.0, 0.0));
        r.crash(10.0, &b, Some([5.0, 20.0]));
        let mut under = 0;
        for s in 11..=1000 {
            r.step(f64::from(s), 1.0, &env);
            if r.submerged(f64::from(s)) {
                under += 1;
            }
        }
        assert!(under > 100 && under < 900, "{under}");
    }
}

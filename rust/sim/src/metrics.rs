//! Per-run metrics (spec 11.3) and their aggregation over many runs.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::air::Outcome;

/// Packet outcomes binned by distance.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Bins {
    pub bin_m: f64,
    pub sent: Vec<u64>,
    pub decoded: Vec<u64>,
    pub weak: Vec<u64>,
    pub collision: Vec<u64>,
    pub half_duplex: Vec<u64>,
}

impl Bins {
    pub fn new(bin_m: f64, n: usize) -> Self {
        Self {
            bin_m,
            sent: vec![0; n],
            decoded: vec![0; n],
            weak: vec![0; n],
            collision: vec![0; n],
            half_duplex: vec![0; n],
        }
    }

    pub fn add(&mut self, d_m: f64, o: Outcome) {
        let n = self.sent.len();
        let i = ((d_m / self.bin_m) as usize).min(n - 1);
        self.sent[i] += 1;
        match o {
            Outcome::Decoded => self.decoded[i] += 1,
            Outcome::Weak | Outcome::NotListening => self.weak[i] += 1,
            Outcome::Collision => self.collision[i] += 1,
            Outcome::HalfDuplex => self.half_duplex[i] += 1,
        }
    }

    pub fn merge(&mut self, o: &Bins) {
        for (a, b) in [
            (&mut self.sent, &o.sent),
            (&mut self.decoded, &o.decoded),
            (&mut self.weak, &o.weak),
            (&mut self.collision, &o.collision),
            (&mut self.half_duplex, &o.half_duplex),
        ] {
            if a.len() < b.len() {
                a.resize(b.len(), 0);
            }
            for (x, y) in a.iter_mut().zip(b) {
                *x += y;
            }
        }
    }

    /// (sent, decoded, collision) for distances below `max_m`.
    pub fn totals_within(&self, max_m: f64) -> (u64, u64, u64) {
        let k = ((max_m / self.bin_m).ceil() as usize).min(self.sent.len());
        (
            self.sent[..k].iter().sum(),
            self.decoded[..k].iter().sum(),
            self.collision[..k].iter().sum(),
        )
    }

    pub fn pdr_within(&self, max_m: f64) -> Option<f64> {
        let (s, d, _) = self.totals_within(max_m);
        (s > 0).then(|| d as f64 / s as f64)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReceiverMetrics {
    pub id: u32,
    pub kind: String,
    /// Every tag frame.
    pub all: Bins,
    /// Frames sent while the tag reported RIDING.
    pub riding: Bins,
}

/// One SOS or ALERT episode on a tag.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Episode {
    pub rider: u32,
    pub start_s: f64,
    /// First station decode of a frame showing the episode.
    pub detected_s: Option<f64>,
    /// First SEEN accepted by the tag.
    pub seen_s: Option<f64>,
    pub seen_level: u8,
    /// True when the episode was caused by an injected incident.
    pub true_incident: bool,
    /// The tag was submerged for the whole episode (excluded from LOS checks).
    pub continuously_submerged: bool,
}

impl Episode {
    pub fn detect_latency(&self) -> Option<f64> {
        self.detected_s.map(|d| d - self.start_s)
    }
    pub fn seen_latency(&self) -> Option<f64> {
        self.seen_s.map(|d| d - self.start_s)
    }
}

/// An alert raised by the station model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AlertRecord {
    pub t_s: f64,
    pub rider: u32,
    pub rule: String,
    pub level: String,
    pub true_incident: bool,
}

/// An injected incident and how long the station took to raise an alert.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Incident {
    pub rider: u32,
    pub kind: String,
    pub t_s: f64,
    pub first_alert_s: Option<f64>,
    pub first_alert_rule: Option<String>,
    pub first_alert_level: Option<String>,
}

impl Incident {
    pub fn time_to_alarm(&self) -> Option<f64> {
        self.first_alert_s.map(|a| a - self.t_s)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RibRecord {
    pub id: u32,
    pub target_rider: Option<u32>,
    pub dispatched_s: Option<f64>,
    pub reached_s: Option<f64>,
    pub min_distance_m: Option<f64>,
    pub seen_sent: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DutyStats {
    pub mean: f64,
    pub max: f64,
}

/// Everything measured in one run.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RunMetrics {
    pub scenario: String,
    pub seed: u64,
    pub duration_s: f64,
    pub riders: u32,
    pub rider_hours: f64,
    pub tag_frames_sent: u64,
    pub receivers: Vec<ReceiverMetrics>,
    /// Lost to collision at stations / (decoded + collision) at stations.
    pub collision_rate: f64,
    pub duty_cycle: DutyStats,
    pub sos: Vec<Episode>,
    pub alert: Vec<Episode>,
    pub alerts: Vec<AlertRecord>,
    pub false_alerts_per_rider_hour: BTreeMap<String, f64>,
    pub lost_contact_false_watch_per_rider_hour: f64,
    pub seen_sent: u64,
    pub seen_dropped_duty: u64,
    pub ribs: Vec<RibRecord>,
    pub incidents: Vec<Incident>,
    /// PRE_ALERT entries by cause (StopTimer, ImpactStillness).
    pub prealert_causes: BTreeMap<String, u64>,
    /// Age of the newest station-decoded position of each riding tag within
    /// 3 km, sampled every second: bucket `i` counts samples aged `i` s,
    /// the last bucket ≥ `POSITION_AGE_MAX_S` or never heard. The operator's
    /// view of where riders are (ADR 0010 proposal; spec 16 candidate).
    #[serde(default)]
    pub position_age_hist: Vec<u64>,
}

/// Position ages at or above this land in the last histogram bucket.
pub const POSITION_AGE_MAX_S: usize = 300;

impl RunMetrics {
    pub fn record_position_age(&mut self, age_s: Option<f64>) {
        if self.position_age_hist.len() != POSITION_AGE_MAX_S + 1 {
            self.position_age_hist = vec![0; POSITION_AGE_MAX_S + 1];
        }
        let i = age_s.map_or(POSITION_AGE_MAX_S, |a| {
            (a.max(0.0) as usize).min(POSITION_AGE_MAX_S)
        });
        if let Some(b) = self.position_age_hist.get_mut(i) {
            *b += 1;
        }
    }

    pub fn finalize_rates(&mut self) {
        let rh = self.rider_hours.max(1e-9);
        let mut by_rule: BTreeMap<String, f64> = BTreeMap::new();
        let mut lc_watch = 0.0;
        for a in self.alerts.iter().filter(|a| !a.true_incident) {
            *by_rule.entry(a.rule.clone()).or_default() += 1.0;
            if a.rule == "lost_contact" && a.level == "WATCH" {
                lc_watch += 1.0;
            }
        }
        for v in by_rule.values_mut() {
            *v /= rh;
        }
        self.false_alerts_per_rider_hour = by_rule;
        self.lost_contact_false_watch_per_rider_hour = lc_watch / rh;
    }

    /// Station PDR within `max_m` (all stations combined), optionally riding-only.
    pub fn station_pdr_within(&self, max_m: f64, riding_only: bool) -> Option<f64> {
        let mut b = Bins::default();
        for r in self.receivers.iter().filter(|r| r.kind == "station") {
            b.merge(if riding_only { &r.riding } else { &r.all });
        }
        if b.sent.is_empty() {
            return None;
        }
        b.bin_m = self.receivers.first().map_or(250.0, |r| r.all.bin_m);
        b.pdr_within(max_m)
    }
}

/// Percentiles of a latency sample where misses count as +∞.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Latency {
    pub n: usize,
    pub detected: usize,
    pub p50: Option<f64>,
    pub p95: Option<f64>,
    pub p99: Option<f64>,
}

impl Latency {
    pub fn of(samples: impl IntoIterator<Item = Option<f64>>) -> Self {
        let mut v: Vec<f64> = samples
            .into_iter()
            .map(|x| x.unwrap_or(f64::INFINITY))
            .collect();
        v.sort_by(f64::total_cmp);
        let pct = |p: f64| -> Option<f64> {
            if v.is_empty() {
                return None;
            }
            let i = ((p * v.len() as f64).ceil() as usize).clamp(1, v.len()) - 1;
            v.get(i).copied().filter(|x| x.is_finite())
        };
        Self {
            n: v.len(),
            detected: v.iter().filter(|x| x.is_finite()).count(),
            p50: pct(0.50),
            p95: pct(0.95),
            p99: pct(0.99),
        }
    }

    /// Share of samples at or below `limit`.
    pub fn share_within(samples: &[Option<f64>], limit: f64) -> Option<f64> {
        (!samples.is_empty()).then(|| {
            samples
                .iter()
                .filter(|x| x.is_some_and(|v| v <= limit))
                .count() as f64
                / samples.len() as f64
        })
    }
}

/// Aggregate over many runs (spec 11.3 summary).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    /// Share of riding-tag time (≤ 3 km) with a station position younger
    /// than 15/30/45/60 s, keyed by the threshold.
    #[serde(default)]
    pub position_fresh: BTreeMap<String, f64>,
    #[serde(default)]
    pub position_age_p95_s: Option<f64>,
    #[serde(default)]
    pub position_age_p99_s: Option<f64>,
    pub scenario: String,
    pub runs: usize,
    pub rider_hours: f64,
    pub receivers: Vec<ReceiverMetrics>,
    pub station_pdr: Option<f64>,
    pub station_pdr_riding_3km: Option<f64>,
    pub collision_rate: f64,
    pub duty_cycle_mean: f64,
    pub duty_cycle_max: f64,
    pub sos_detection_s: Latency,
    pub alert_detection_s: Latency,
    pub seen_round_trip_s: Latency,
    pub seen_success_rate: Option<f64>,
    pub false_alerts_per_rider_hour: BTreeMap<String, f64>,
    pub lost_contact_false_watch_per_rider_hour: f64,
    pub rib_reached_rate: Option<f64>,
    /// Injected incident → first station WATCH-or-higher alert, by kind.
    pub time_to_alarm_s: BTreeMap<String, Latency>,
    pub prealert_causes: BTreeMap<String, u64>,
    pub seen_sent: u64,
    pub seen_dropped_duty: u64,
}

impl Summary {
    pub fn of(runs: &[RunMetrics]) -> Self {
        let mut s = Summary {
            scenario: runs.first().map(|r| r.scenario.clone()).unwrap_or_default(),
            runs: runs.len(),
            ..Default::default()
        };
        let mut receivers: BTreeMap<(String, u32), ReceiverMetrics> = BTreeMap::new();
        let (mut coll, mut dec) = (0u64, 0u64);
        let mut duty_sum = 0.0;
        let mut false_counts: BTreeMap<String, f64> = BTreeMap::new();
        let mut lc = 0.0;
        for r in runs {
            s.rider_hours += r.rider_hours;
            for rm in &r.receivers {
                let e = receivers
                    .entry((rm.kind.clone(), rm.id))
                    .or_insert_with(|| ReceiverMetrics {
                        id: rm.id,
                        kind: rm.kind.clone(),
                        all: Bins::new(rm.all.bin_m, 0),
                        riding: Bins::new(rm.riding.bin_m, 0),
                    });
                e.all.merge(&rm.all);
                e.riding.merge(&rm.riding);
                if rm.kind == "station" {
                    coll += rm.all.collision.iter().sum::<u64>();
                    dec += rm.all.decoded.iter().sum::<u64>();
                }
            }
            duty_sum += r.duty_cycle.mean;
            s.duty_cycle_max = s.duty_cycle_max.max(r.duty_cycle.max);
            for (k, v) in &r.false_alerts_per_rider_hour {
                *false_counts.entry(k.clone()).or_default() += v * r.rider_hours;
            }
            lc += r.lost_contact_false_watch_per_rider_hour * r.rider_hours;
        }
        s.receivers = receivers.into_values().collect();
        let stations: Vec<&ReceiverMetrics> =
            s.receivers.iter().filter(|r| r.kind == "station").collect();
        let mut all = Bins::default();
        let mut riding = Bins::default();
        for r in &stations {
            all.merge(&r.all);
            riding.merge(&r.riding);
            all.bin_m = r.all.bin_m;
            riding.bin_m = r.riding.bin_m;
        }
        s.station_pdr = (!all.sent.is_empty())
            .then(|| all.pdr_within(f64::INFINITY))
            .flatten();
        s.station_pdr_riding_3km = (!riding.sent.is_empty())
            .then(|| riding.pdr_within(3000.0))
            .flatten();
        let mut ages = vec![0u64; POSITION_AGE_MAX_S + 1];
        for r in runs {
            for (a, b) in ages.iter_mut().zip(&r.position_age_hist) {
                *a += b;
            }
        }
        let total: u64 = ages.iter().sum();
        if total > 0 {
            for limit in [15usize, 30, 45, 60] {
                let fresh: u64 = ages.iter().take(limit).sum();
                s.position_fresh
                    .insert(format!("{limit}s"), fresh as f64 / total as f64);
            }
            let quantile = |q: f64| {
                let target = (q * total as f64).ceil() as u64;
                let mut acc = 0;
                ages.iter().enumerate().find_map(|(i, n)| {
                    acc += n;
                    (acc >= target).then_some(i as f64)
                })
            };
            s.position_age_p95_s = quantile(0.95);
            s.position_age_p99_s = quantile(0.99);
        }
        s.collision_rate = if coll + dec > 0 {
            coll as f64 / (coll + dec) as f64
        } else {
            0.0
        };
        s.duty_cycle_mean = if runs.is_empty() {
            0.0
        } else {
            duty_sum / runs.len() as f64
        };
        let rh = s.rider_hours.max(1e-9);
        s.false_alerts_per_rider_hour =
            false_counts.into_iter().map(|(k, v)| (k, v / rh)).collect();
        s.lost_contact_false_watch_per_rider_hour = lc / rh;
        let sos: Vec<&Episode> = runs.iter().flat_map(|r| &r.sos).collect();
        let alert: Vec<&Episode> = runs.iter().flat_map(|r| &r.alert).collect();
        s.sos_detection_s = Latency::of(sos.iter().map(|e| e.detect_latency()));
        s.alert_detection_s = Latency::of(alert.iter().map(|e| e.detect_latency()));
        let em: Vec<&&Episode> = sos.iter().chain(alert.iter()).collect();
        s.seen_round_trip_s = Latency::of(em.iter().map(|e| e.seen_latency()));
        s.seen_success_rate = (!em.is_empty())
            .then(|| em.iter().filter(|e| e.seen_s.is_some()).count() as f64 / em.len() as f64);
        let mut by_kind: BTreeMap<String, Vec<Option<f64>>> = BTreeMap::new();
        for i in runs.iter().flat_map(|r| &r.incidents) {
            by_kind
                .entry(i.kind.clone())
                .or_default()
                .push(i.time_to_alarm());
        }
        s.time_to_alarm_s = by_kind
            .into_iter()
            .map(|(k, v)| (k, Latency::of(v)))
            .collect();
        for r in runs {
            for (k, v) in &r.prealert_causes {
                *s.prealert_causes.entry(k.clone()).or_default() += v;
            }
            s.seen_sent += r.seen_sent;
            s.seen_dropped_duty += r.seen_dropped_duty;
        }
        let ribs: Vec<&RibRecord> = runs
            .iter()
            .flat_map(|r| &r.ribs)
            .filter(|r| r.dispatched_s.is_some())
            .collect();
        s.rib_reached_rate = (!ribs.is_empty()).then(|| {
            ribs.iter().filter(|r| r.reached_s.is_some()).count() as f64 / ribs.len() as f64
        });
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latency_percentiles_count_misses() {
        let l = Latency::of([Some(1.0), Some(2.0), Some(3.0), None]);
        assert_eq!(l.n, 4);
        assert_eq!(l.detected, 3);
        assert_eq!(l.p50, Some(2.0));
        assert_eq!(l.p95, None, "the 95th percentile is a miss");
        assert_eq!(
            Latency::share_within(&[Some(1.0), Some(20.0), None], 15.0),
            Some(1.0 / 3.0)
        );
    }

    #[test]
    fn bins() {
        let mut b = Bins::new(250.0, 4);
        b.add(10.0, Outcome::Decoded);
        b.add(300.0, Outcome::Collision);
        b.add(5000.0, Outcome::Weak);
        assert_eq!(b.sent, vec![1, 1, 0, 1]);
        assert_eq!(b.pdr_within(500.0), Some(0.5));
    }
}

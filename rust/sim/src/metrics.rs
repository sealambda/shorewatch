//! Per-run metrics (spec 11.3) and their aggregation over many runs.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::air::Outcome;

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if passes a reference"
)]
fn is_false(b: &bool) -> bool {
    !*b
}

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
    #[must_use]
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

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "bin index from a non-negative distance, capped at the last bin"
    )]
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
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "bin count from a non-negative range, capped at the number of bins"
    )]
    pub fn totals_within(&self, max_m: f64) -> (u64, u64, u64) {
        let k = ((max_m / self.bin_m).ceil() as usize).min(self.sent.len());
        (
            self.sent[..k].iter().sum(),
            self.decoded[..k].iter().sum(),
            self.collision[..k].iter().sum(),
        )
    }

    #[must_use]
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
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts about one episode: true incident, submerged, visitor, and the two relay paths"
)]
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
    /// The rider's true distance to the nearest station when the episode
    /// started; `None` without stations (ADR 0016).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub station_distance_m: Option<f64>,
    /// A visiting tag (ADR 0015); excluded from the home-rider summary.
    #[serde(default, skip_serializing_if = "is_false")]
    pub visitor: bool,
    /// The first station decode came inside a RELAY (11.9).
    #[serde(default, skip_serializing_if = "is_false")]
    pub detected_via_relay: bool,
    /// The first SEEN the tag accepted came inside a RELAY (11.9).
    #[serde(default, skip_serializing_if = "is_false")]
    pub seen_via_relay: bool,
}

impl Episode {
    #[must_use]
    pub fn detect_latency(&self) -> Option<f64> {
        self.detected_s.map(|d| d - self.start_s)
    }
    #[must_use]
    pub fn seen_latency(&self) -> Option<f64> {
        self.seen_s.map(|d| d - self.start_s)
    }
}

/// An alert raised by the station model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AlertRecord {
    pub t_s: f64,
    /// Rider number; 0 when the tag ID is not a simulated tag.
    pub rider: u32,
    /// Tag ID the station alerted on.
    #[serde(default)]
    pub id: u32,
    pub rule: String,
    pub level: String,
    pub true_incident: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub visitor: bool,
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
    #[serde(default, skip_serializing_if = "is_false")]
    pub visitor: bool,
    /// When the rider was out of trouble again (ADR 0016); `None` while
    /// the incident is still open at the end of the run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_s: Option<f64>,
}

impl Incident {
    #[must_use]
    pub fn time_to_alarm(&self) -> Option<f64> {
        self.first_alert_s.map(|a| a - self.t_s)
    }

    /// Ended before any alarm: the rider was safe before the station needed
    /// to know, so it is neither a detection nor a miss (ADR 0016).
    #[must_use]
    pub fn resolved_unalarmed(&self) -> bool {
        self.end_s.is_some() && self.first_alert_s.is_none()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RibRecord {
    pub id: u32,
    /// Rider number of the first target; `None` for a tag that is not
    /// simulated (a real HIL tag).
    pub target_rider: Option<u32>,
    /// Tag ID of the first target.
    #[serde(default)]
    pub target_id: Option<u32>,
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
    /// Shore SEENs lost to a collision at their target tag (ADR 0137).
    #[serde(default)]
    pub seen_lost_collision: u64,
    pub ribs: Vec<RibRecord>,
    pub incidents: Vec<Incident>,
    /// `PRE_ALERT` entries by cause (`StopTimer`, `ImpactStillness`).
    pub prealert_causes: BTreeMap<String, u64>,
    /// `PRE_ALERT` entries while the rider was ashore (ADR 0015).
    #[serde(default)]
    pub prealert_ashore: u64,
    /// Visiting tags (ADR 0015). Every other field covers home riders only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visitors: Option<VisitorMetrics>,
    /// Age of the newest station-decoded position of each riding tag within
    /// 3 km, sampled every second: bucket `i` counts samples aged `i` s,
    /// the last bucket ≥ `POSITION_AGE_MAX_S` or never heard. The operator's
    /// view of where riders are (ADR 0010 proposal; spec 16 candidate).
    #[serde(default)]
    pub position_age_hist: Vec<u64>,
    /// For each lost-contact WATCH on a home rider, how long before it the
    /// same tag's weak-link alert was raised; `None` when there was none
    /// (ADR 0092).
    #[serde(default)]
    pub weak_link_lead_s: Vec<Option<f64>>,
    /// RELAY frames home tags put on air, and their airtime (11.9).
    #[serde(default)]
    pub relay_frames: u64,
    #[serde(default)]
    pub relay_airtime_s: f64,
    /// Relay counters summed over home tags (11.9).
    #[serde(default)]
    pub relays: RelayTotals,
    /// SHOREs batch stations put on air (ADR 0113).
    #[serde(default)]
    pub shore_sent: u64,
}

/// Relay counters of one run, summed over home tags (11.9).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayTotals {
    pub distress_sent: u64,
    pub seen_sent: u64,
    pub suppressed: u64,
    pub dropped_duty: u64,
}

/// What visiting tags did in one run (ADR 0015).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct VisitorMetrics {
    pub riders: u32,
    pub rider_hours: f64,
    pub frames_sent: u64,
    /// Visitor frames decoded by a station radio, summed over stations.
    pub station_decoded: u64,
    /// Visitor frames a station authenticated and accepted, summed over
    /// stations. Zero for tags under a foreign key.
    pub station_accepted: u64,
    pub prealert_causes: BTreeMap<String, u64>,
    pub prealert_ashore: u64,
    pub false_alerts_per_rider_hour: BTreeMap<String, f64>,
}

/// Lead of the latest weak-link alert before each lost-contact WATCH of the
/// same tag (home riders only), or `None` (ADR 0092).
fn weak_link_leads(alerts: &[AlertRecord]) -> Vec<Option<f64>> {
    alerts
        .iter()
        .filter(|a| !a.visitor && a.rule == "lost_contact" && a.level == "WATCH")
        .map(|lc| {
            alerts
                .iter()
                .filter(|w| w.id == lc.id && w.rule == "weak_link" && w.t_s <= lc.t_s)
                .map(|w| lc.t_s - w.t_s)
                .min_by(f64::total_cmp)
        })
        .collect()
}

/// Position ages at or above this land in the last histogram bucket.
pub const POSITION_AGE_MAX_S: usize = 300;

impl RunMetrics {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "age clamped at zero, then capped at POSITION_AGE_MAX_S"
    )]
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
        if let Some(v) = self.visitors.as_mut() {
            v.false_alerts_per_rider_hour = false_alert_rates(&self.alerts, true, v.rider_hours);
        }
        let rh = self.rider_hours.max(1e-9);
        let mut by_rule: BTreeMap<String, f64> = BTreeMap::new();
        let mut lc_watch = 0.0;
        for a in self
            .alerts
            .iter()
            .filter(|a| !a.true_incident && !a.visitor)
        {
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
        self.weak_link_lead_s = weak_link_leads(&self.alerts);
    }

    /// Station PDR within `max_m` (all stations combined), optionally riding-only.
    #[must_use]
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

/// False alerts by rule per rider-hour, over home riders or visitors.
fn false_alert_rates<'a>(
    alerts: impl IntoIterator<Item = &'a AlertRecord>,
    visitor: bool,
    rider_hours: f64,
) -> BTreeMap<String, f64> {
    let mut by_rule: BTreeMap<String, f64> = BTreeMap::new();
    for a in alerts
        .into_iter()
        .filter(|a| !a.true_incident && a.visitor == visitor)
    {
        *by_rule.entry(a.rule.clone()).or_default() += 1.0;
    }
    let rh = rider_hours.max(1e-9);
    by_rule.into_iter().map(|(k, v)| (k, v / rh)).collect()
}

/// Incident → first WATCH-or-higher alert, by incident kind.
fn time_to_alarm<'a>(
    incidents: impl IntoIterator<Item = &'a Incident>,
    visitor: bool,
) -> BTreeMap<String, Latency> {
    let mut by_kind: BTreeMap<String, Vec<Option<f64>>> = BTreeMap::new();
    for i in incidents
        .into_iter()
        .filter(|i| i.visitor == visitor && !i.resolved_unalarmed())
    {
        by_kind
            .entry(i.kind.clone())
            .or_default()
            .push(i.time_to_alarm());
    }
    by_kind
        .into_iter()
        .map(|(k, v)| (k, Latency::of(v)))
        .collect()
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
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "percentile rank from p in [0, 1], clamped to the sample range"
    )]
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
    #[must_use]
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
    #[serde(default)]
    pub prealert_ashore: u64,
    pub seen_sent: u64,
    pub seen_dropped_duty: u64,
    #[serde(default)]
    pub seen_lost_collision: u64,
    /// Weak-link warning ahead of lost contact (ADR 0092): `n` lost-contact
    /// alerts at WATCH, `detected` of them warned, and the lead-time
    /// percentiles.
    #[serde(default)]
    pub weak_link_lead_s: Latency,
    /// Visiting tags (ADR 0015); every other field covers home riders.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visitors: Option<VisitorSummary>,
}

/// Visiting tags over many runs (ADR 0015).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct VisitorSummary {
    pub rider_hours: f64,
    pub frames_sent: u64,
    pub station_decoded: u64,
    pub station_accepted: u64,
    pub sos_detection_s: Latency,
    pub alert_detection_s: Latency,
    pub false_alerts_per_rider_hour: BTreeMap<String, f64>,
    pub time_to_alarm_s: BTreeMap<String, Latency>,
    pub prealert_causes: BTreeMap<String, u64>,
    pub prealert_ashore: u64,
}

impl VisitorSummary {
    fn of(runs: &[RunMetrics]) -> Option<Self> {
        let groups: Vec<&VisitorMetrics> =
            runs.iter().filter_map(|r| r.visitors.as_ref()).collect();
        if groups.is_empty() {
            return None;
        }
        let mut s = VisitorSummary::default();
        for v in &groups {
            s.rider_hours += v.rider_hours;
            s.frames_sent += v.frames_sent;
            s.station_decoded += v.station_decoded;
            s.station_accepted += v.station_accepted;
            s.prealert_ashore += v.prealert_ashore;
            for (k, n) in &v.prealert_causes {
                *s.prealert_causes.entry(k.clone()).or_default() += n;
            }
        }
        let visiting = |eps: &[Episode]| -> Vec<Option<f64>> {
            eps.iter()
                .filter(|e| e.visitor)
                .map(Episode::detect_latency)
                .collect()
        };
        s.sos_detection_s = Latency::of(runs.iter().flat_map(|r| visiting(&r.sos)));
        s.alert_detection_s = Latency::of(runs.iter().flat_map(|r| visiting(&r.alert)));
        s.false_alerts_per_rider_hour =
            false_alert_rates(runs.iter().flat_map(|r| &r.alerts), true, s.rider_hours);
        s.time_to_alarm_s = time_to_alarm(runs.iter().flat_map(|r| &r.incidents), true);
        Some(s)
    }
}

impl Summary {
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::too_many_lines,
        reason = "one pass that aggregates every metric of the batch; ranks come from q in [0, 1] times a count"
    )]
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
        s.weak_link_lead_s =
            Latency::of(runs.iter().flat_map(|r| r.weak_link_lead_s.iter().copied()));
        let sos: Vec<&Episode> = runs
            .iter()
            .flat_map(|r| &r.sos)
            .filter(|e| !e.visitor)
            .collect();
        let alert: Vec<&Episode> = runs
            .iter()
            .flat_map(|r| &r.alert)
            .filter(|e| !e.visitor)
            .collect();
        s.sos_detection_s = Latency::of(sos.iter().map(|e| e.detect_latency()));
        s.alert_detection_s = Latency::of(alert.iter().map(|e| e.detect_latency()));
        let em: Vec<&&Episode> = sos.iter().chain(alert.iter()).collect();
        s.seen_round_trip_s = Latency::of(em.iter().map(|e| e.seen_latency()));
        s.seen_success_rate = (!em.is_empty())
            .then(|| em.iter().filter(|e| e.seen_s.is_some()).count() as f64 / em.len() as f64);
        s.time_to_alarm_s = time_to_alarm(runs.iter().flat_map(|r| &r.incidents), false);
        for r in runs {
            for (k, v) in &r.prealert_causes {
                *s.prealert_causes.entry(k.clone()).or_default() += v;
            }
            s.prealert_ashore += r.prealert_ashore;
            s.seen_sent += r.seen_sent;
            s.seen_dropped_duty += r.seen_dropped_duty;
            s.seen_lost_collision += r.seen_lost_collision;
        }
        let ribs: Vec<&RibRecord> = runs
            .iter()
            .flat_map(|r| &r.ribs)
            .filter(|r| r.dispatched_s.is_some())
            .collect();
        s.rib_reached_rate = (!ribs.is_empty()).then(|| {
            ribs.iter().filter(|r| r.reached_s.is_some()).count() as f64 / ribs.len() as f64
        });
        s.visitors = VisitorSummary::of(runs);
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

    fn episode(rider: u32, detected: Option<f64>, visitor: bool) -> Episode {
        Episode {
            rider,
            start_s: 10.0,
            detected_s: detected,
            seen_s: detected.map(|d| d + 1.0),
            seen_level: 1,
            true_incident: true,
            continuously_submerged: false,
            station_distance_m: Some(500.0),
            visitor,
            detected_via_relay: false,
            seen_via_relay: false,
        }
    }

    fn alert(rider: u32, rule: &str, truth: bool, visitor: bool) -> AlertRecord {
        AlertRecord {
            t_s: 1.0,
            rider,
            id: rider + 0x100,
            rule: rule.into(),
            level: "WATCH".into(),
            true_incident: truth,
            visitor,
        }
    }

    fn incident(rider: u32, alarm: Option<f64>, visitor: bool) -> Incident {
        Incident {
            rider,
            kind: "sos".into(),
            t_s: 10.0,
            first_alert_s: alarm,
            first_alert_rule: alarm.map(|_| "sos".into()),
            first_alert_level: alarm.map(|_| "SOS".into()),
            visitor,
            end_s: None,
        }
    }

    /// One run: home rider 1 and visitor rider 2, each with an SOS; the
    /// visitor's is never heard (foreign key).
    fn mixed_run() -> RunMetrics {
        let mut r = RunMetrics {
            rider_hours: 2.0,
            sos: vec![episode(1, Some(12.0), false), episode(2, None, true)],
            alerts: vec![
                alert(1, "sos", true, false),
                alert(1, "lost_contact", false, false),
                alert(2, "tag_prealert", false, true),
                alert(2, "tag_prealert", false, true),
                alert(2, "tag_alert", false, true),
                alert(2, "lost_contact", false, true),
            ],
            incidents: vec![incident(1, Some(12.0), false), incident(2, None, true)],
            prealert_causes: [("StopTimer".to_string(), 1)].into(),
            prealert_ashore: 0,
            visitors: Some(VisitorMetrics {
                riders: 1,
                rider_hours: 0.5,
                frames_sent: 40,
                station_decoded: 30,
                station_accepted: 0,
                prealert_causes: [("StopTimer".to_string(), 3)].into(),
                prealert_ashore: 3,
                ..Default::default()
            }),
            ..Default::default()
        };
        r.finalize_rates();
        r
    }

    #[test]
    fn visitors_are_kept_out_of_home_rates() {
        let r = mixed_run();
        assert_eq!(
            r.false_alerts_per_rider_hour,
            [("lost_contact".to_string(), 0.5)].into()
        );
        // Rider 1's lost-contact WATCH counts; rider 2's (a visitor) does not.
        assert_eq!(r.lost_contact_false_watch_per_rider_hour, 0.5);
        let v = r.visitors.as_ref().unwrap();
        assert_eq!(
            v.false_alerts_per_rider_hour,
            [
                ("lost_contact".to_string(), 2.0),
                ("tag_alert".to_string(), 2.0),
                ("tag_prealert".to_string(), 4.0)
            ]
            .into()
        );
    }

    #[test]
    fn summary_splits_home_riders_from_visitors() {
        let runs = [mixed_run(), mixed_run()];
        let s = Summary::of(&runs);
        // Home: one detected SOS per run.
        assert_eq!(s.sos_detection_s.n, 2);
        assert_eq!(s.sos_detection_s.detected, 2);
        assert_eq!(s.sos_detection_s.p99, Some(2.0));
        assert_eq!(s.seen_success_rate, Some(1.0));
        assert_eq!(s.time_to_alarm_s["sos"].detected, 2);
        assert_eq!(s.time_to_alarm_s["sos"].n, 2);
        assert_eq!(s.prealert_causes["StopTimer"], 2);
        assert_eq!(s.prealert_ashore, 0);
        assert_eq!(s.rider_hours, 4.0);
        assert_eq!(s.false_alerts_per_rider_hour["lost_contact"], 0.5);
        assert_eq!(s.lost_contact_false_watch_per_rider_hour, 0.5);
        // Visitors: SOS never detected, beach pre-alerts.
        let v = s.visitors.unwrap();
        assert_eq!(v.rider_hours, 1.0);
        assert_eq!(
            (v.frames_sent, v.station_decoded, v.station_accepted),
            (80, 60, 0)
        );
        assert_eq!(v.sos_detection_s.n, 2);
        assert_eq!(v.sos_detection_s.detected, 0);
        assert_eq!(v.alert_detection_s.n, 0);
        assert_eq!(v.time_to_alarm_s["sos"].detected, 0);
        assert_eq!(v.prealert_causes["StopTimer"], 6);
        assert_eq!(v.prealert_ashore, 6);
        assert_eq!(v.false_alerts_per_rider_hour["tag_prealert"], 4.0);
        assert_eq!(v.false_alerts_per_rider_hour["tag_alert"], 2.0);
    }

    #[test]
    fn incidents_that_ended_before_any_alarm_are_not_misses() {
        // ADR 0016: a stranded rider who reached the shore before any alarm
        // was never missed by the station.
        let mut r = mixed_run();
        r.incidents = vec![
            incident(1, Some(12.0), false),
            incident(2, None, false),
            Incident {
                end_s: Some(50.0),
                ..incident(3, None, false)
            },
            Incident {
                end_s: Some(50.0),
                ..incident(4, Some(30.0), false)
            },
        ];
        let l = &Summary::of(&[r]).time_to_alarm_s["sos"];
        assert_eq!((l.n, l.detected), (3, 2), "{l:?}");
        assert!(!incident(2, None, false).resolved_unalarmed());
    }

    #[test]
    fn no_visitors_no_visitor_summary() {
        let mut r = mixed_run();
        r.visitors = None;
        assert_eq!(Summary::of(&[r]).visitors, None);
        assert_eq!(Summary::of(&[]).visitors, None);
    }

    #[test]
    fn json_shape_without_visitors_is_unchanged() {
        // Runs without visitors serialise exactly the fields they had before
        // ADR 0015, plus `prealert_ashore`, alert `id` and RIB `target_id`.
        let mut r = mixed_run();
        r.visitors = None;
        for e in &mut r.sos {
            e.visitor = false;
        }
        let v = serde_json::to_value(&r).unwrap();
        assert!(v.get("visitors").is_none());
        assert!(v["sos"][1].get("visitor").is_none());
        assert_eq!(v["prealert_ashore"], 0);
        assert_eq!(v["alerts"][0]["id"], 0x101);
        assert!(v["alerts"][2]["visitor"].as_bool().unwrap());
        let s = serde_json::to_value(Summary::of(&[r])).unwrap();
        assert!(s.get("visitors").is_none());
    }

    #[test]
    fn older_json_still_parses() {
        // A run file written before ADR 0015 has none of the new fields.
        let mut v = serde_json::to_value(mixed_run()).unwrap();
        let o = v.as_object_mut().unwrap();
        o.remove("visitors");
        o.remove("prealert_ashore");
        for a in o["alerts"].as_array_mut().unwrap() {
            let a = a.as_object_mut().unwrap();
            a.remove("id");
            a.remove("visitor");
        }
        let r: RunMetrics = serde_json::from_value(v).unwrap();
        assert_eq!(r.prealert_ashore, 0);
        assert!(r.visitors.is_none());
        assert!(r.alerts.iter().all(|a| a.id == 0 && !a.visitor));
        let rib: RibRecord = serde_json::from_str(
            r#"{"id":15794177,"target_rider":5,"dispatched_s":1.0,"reached_s":null,"min_distance_m":null,"seen_sent":0}"#,
        )
        .unwrap();
        assert_eq!(rib.target_id, None);
        let s: Summary = serde_json::from_value({
            let mut s = serde_json::to_value(Summary::of(&[mixed_run()])).unwrap();
            let o = s.as_object_mut().unwrap();
            o.remove("visitors");
            o.remove("prealert_ashore");
            s
        })
        .unwrap();
        assert!(s.visitors.is_none());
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

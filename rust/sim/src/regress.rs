//! Scenario regression checks for every row of the spec 16 thresholds table
//! (fixed seeds). Run in CI via `sim regress`.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::batch;
use crate::metrics::{Latency, RunMetrics, Summary};
use crate::scenario::Scenario;

/// The SOS rows count an SOS only from a tag this close to a station when
/// it pressed (spec 16: line of sight, ≤ 2 km; ADR 0016).
pub const SOS_LOS_MAX_M: f64 = 2000.0;

#[derive(Clone, Debug, Serialize)]
pub struct Check {
    pub name: &'static str,
    pub scenario: String,
    pub runs: usize,
    pub threshold: String,
    pub value: Option<f64>,
    pub pass: bool,
    /// False for report-only lines, which never fail the run.
    pub gating: bool,
    /// Episodes the value is computed over, where that differs from `runs`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub samples: Option<usize>,
}

/// SOS detection within 15 s and SEEN within 30 s, over the first SOS of
/// each run that started within [`SOS_LOS_MAX_M`] of a station. `complete`
/// guards the scenario's premise: every run has an SOS, and none stayed
/// submerged throughout.
struct SosShares {
    detected_15s: Option<f64>,
    seen_30s: Option<f64>,
    samples: usize,
    complete: bool,
}

fn sos_shares(runs: &[RunMetrics]) -> SosShares {
    let first: Vec<_> = runs.iter().filter_map(|r| r.sos.first()).collect();
    let eps: Vec<_> = first
        .iter()
        .filter(|e| e.station_distance_m.is_some_and(|d| d <= SOS_LOS_MAX_M))
        .collect();
    let det: Vec<Option<f64>> = eps.iter().map(|e| e.detect_latency()).collect();
    let seen: Vec<Option<f64>> = eps.iter().map(|e| e.seen_latency()).collect();
    SosShares {
        detected_15s: Latency::share_within(&det, 15.0),
        seen_30s: Latency::share_within(&seen, 30.0),
        samples: eps.len(),
        complete: first.len() == runs.len() && first.iter().all(|e| !e.continuously_submerged),
    }
}

/// Relay success (spec 16, 11.9) over the first SOS of each run: decoded
/// by the station through a relay within 30 s, and the SEEN back to the tag
/// through a relayer within 60 s. A direct decode or SEEN does not count:
/// the scenario's premise is that the station cannot hear the tag.
struct RelayShares {
    detected_30s: Option<f64>,
    seen_60s: Option<f64>,
    complete: bool,
}

fn relay_shares(runs: &[RunMetrics]) -> RelayShares {
    let first: Vec<_> = runs.iter().filter_map(|r| r.sos.first()).collect();
    let det: Vec<Option<f64>> = first
        .iter()
        .map(|e| e.detect_latency().filter(|_| e.detected_via_relay))
        .collect();
    let seen: Vec<Option<f64>> = first
        .iter()
        .map(|e| e.seen_latency().filter(|_| e.seen_via_relay))
        .collect();
    RelayShares {
        detected_30s: Latency::share_within(&det, 30.0),
        seen_60s: Latency::share_within(&seen, 60.0),
        complete: first.len() == runs.len(),
    }
}

/// Relay frames per run, averaged.
#[expect(
    clippy::cast_precision_loss,
    reason = "frame and run counts are far below 2^52"
)]
fn relays_per_run(runs: &[RunMetrics]) -> f64 {
    runs.iter().map(|r| r.relay_frames).sum::<u64>() as f64 / runs.len().max(1) as f64
}

fn load(dir: &Path, f: &str) -> Result<Scenario, String> {
    Scenario::load(&dir.join(f))
}

/// Default directory of the regression scenarios.
#[must_use]
pub fn scenario_dir() -> PathBuf {
    crate::scenario::repo_root().join("scenarios/regression")
}

/// Runs all checks. `scale` multiplies the run counts (1.0 = CI).
///
/// # Errors
///
/// Fails when a scenario in `dir` cannot be loaded or a batch fails.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::too_many_lines,
    reason = "the table of spec 16 checks reads best in one place; run counts come from a positive scale factor"
)]
pub fn run_all(dir: &Path, scale: f64, threads: usize) -> Result<Vec<Check>, String> {
    let n = |base: usize| ((base as f64 * scale).ceil() as usize).max(2);
    let mut out = Vec::new();

    // Row 1: position age (ADR 0013). For riding tags within 3 km, the
    // station holds a position younger than 30 s for ≥ 95% of the time.
    // Per-frame delivery is reported but does not gate: its mean sits on the
    // old 0.85 threshold and flips with the seed.
    let sc = load(dir, "delivery-30-riders.toml")?;
    let runs = batch::run_many(&sc, n(20), threads)?;
    let summary = Summary::of(&runs);
    let fresh = summary.position_fresh.get("30s").copied();
    out.push(Check {
        name: "position_fresh_30s",
        gating: true,
        scenario: sc.name.clone(),
        runs: runs.len(),
        threshold: ">= 0.95 of riding time".into(),
        value: fresh,
        pass: fresh.is_some_and(|v| v >= 0.95),
        samples: None,
    });
    let pdr = summary.station_pdr_riding_3km;
    out.push(Check {
        name: "station_delivery_ratio",
        gating: false,
        scenario: sc.name.clone(),
        runs: runs.len(),
        threshold: "report only (was >= 0.85)".into(),
        value: pdr,
        pass: true,
        samples: None,
    });

    // Report only: the same riders with one babbling tag (spec 11.2, 25.5).
    // The other riders' position age; no threshold yet (spec 19).
    let sc = load(dir, "babbling-tag.toml")?;
    let runs = batch::run_many(&sc, n(20), threads)?;
    let fresh = Summary::of(&runs).position_fresh.get("30s").copied();
    out.push(Check {
        name: "babbling_tag_position_fresh_30s",
        gating: false,
        scenario: sc.name.clone(),
        runs: runs.len(),
        threshold: "report only (others' riding time; no target yet)".into(),
        value: fresh,
        pass: true,
        samples: None,
    });

    // Rows 2 and 3: SOS detection within 15 s in ≥ 99% of runs; SEEN within
    // 30 s in ≥ 95% of runs. Only SOS pressed within 2 km of the station
    // count (about three runs in four; ADR 0016). 2000 runs: at n = 200 the
    // 95% interval around 0.99 is ±0.014, too wide to tell a pass from a
    // fail.
    let sc = load(dir, "sos-los.toml")?;
    let runs = batch::run_many(&sc, n(2000), threads)?;
    let sos = sos_shares(&runs);
    out.push(Check {
        name: "sos_detection_15s",
        gating: true,
        scenario: sc.name.clone(),
        runs: runs.len(),
        threshold: ">= 0.99 of runs".into(),
        value: sos.detected_15s,
        pass: sos.detected_15s.is_some_and(|v| v >= 0.99) && sos.complete,
        samples: Some(sos.samples),
    });
    out.push(Check {
        name: "seen_round_trip_30s",
        gating: true,
        scenario: sc.name.clone(),
        runs: runs.len(),
        threshold: ">= 0.95 of runs".into(),
        value: sos.seen_30s,
        pass: sos.seen_30s.is_some_and(|v| v >= 0.95) && sos.complete,
        samples: Some(sos.samples),
    });

    // Report only: the same SOS with the antenna washed over after the first
    // frame (ADR 0016). No threshold until Giorgio sets one (spec 16, 19).
    let sc = load(dir, "sos-los-submerged.toml")?;
    let runs = batch::run_many(&sc, n(2000), threads)?;
    let wet = sos_shares(&runs);
    for (name, value) in [
        ("sos_detection_15s_submerged", wet.detected_15s),
        ("seen_round_trip_30s_submerged", wet.seen_30s),
    ] {
        out.push(Check {
            name,
            gating: false,
            scenario: sc.name.clone(),
            runs: runs.len(),
            threshold: "report only (pessimistic; no target yet)".into(),
            value,
            pass: true,
            samples: Some(wet.samples),
        });
    }

    // Row 4: lost-contact false alarms ≤ 1 WATCH per 10 rider-hours.
    let sc = load(dir, "baseline-no-incidents.toml")?;
    let runs = batch::run_many(&sc, n(10), threads)?;
    let baseline_relays = relays_per_run(&runs);
    let lc = Summary::of(&runs).lost_contact_false_watch_per_rider_hour;
    out.push(Check {
        name: "lost_contact_false_alarms",
        gating: true,
        scenario: sc.name.clone(),
        runs: runs.len(),
        threshold: "<= 0.1 WATCH per rider-hour".into(),
        value: Some(lc),
        pass: lc <= 0.1,
        samples: None,
    });

    // Row 5: virtual RIB reaches within 20 m using RF frames only.
    let sc = load(dir, "crash-dispatch.toml")?;
    let runs = batch::run_many(&sc, n(20), threads)?;
    let reached = runs
        .iter()
        .filter(|r| {
            r.ribs
                .iter()
                .any(|b| b.reached_s.is_some() && b.target_rider == Some(5))
        })
        .count() as f64
        / runs.len() as f64;
    out.push(Check {
        name: "virtual_rib_reaches_target",
        gating: true,
        scenario: sc.name,
        runs: runs.len(),
        threshold: "every run within 20 m".into(),
        value: Some(reached),
        pass: reached >= 1.0,
        samples: None,
    });

    // Relay rows (ADR 0112, spec 11.9). Success: an SOS the station cannot
    // hear, with one rider 300 m away who hears both.
    let sc = load(dir, "relay-out-of-range.toml")?;
    let runs = batch::run_many(&sc, n(200), threads)?;
    let relay = relay_shares(&runs);
    out.push(Check {
        name: "relay_detection_30s",
        gating: true,
        scenario: sc.name.clone(),
        runs: runs.len(),
        threshold: ">= 0.95 of runs, through a relay".into(),
        value: relay.detected_30s,
        pass: relay.detected_30s.is_some_and(|v| v >= 0.95) && relay.complete,
        samples: None,
    });
    out.push(Check {
        name: "relay_seen_60s",
        gating: true,
        scenario: sc.name.clone(),
        runs: runs.len(),
        threshold: ">= 0.90 of runs, through the relayer".into(),
        value: relay.seen_60s,
        pass: relay.seen_60s.is_some_and(|v| v >= 0.90) && relay.complete,
        samples: None,
    });
    // Report only: two relayers in range; suppression keeps the count down.
    let sc = load(dir, "relay-out-of-range-two.toml")?;
    let runs = batch::run_many(&sc, n(200), threads)?;
    out.push(Check {
        name: "relay_frames_two_relayers",
        gating: false,
        scenario: sc.name.clone(),
        runs: runs.len(),
        threshold: "report only (RELAY frames per run)".into(),
        value: Some(relays_per_run(&runs)),
        pass: true,
        samples: None,
    });
    // Channel load: 5 SOS within a minute out of station range, in a crowd.
    // The worst run's relay airtime, as a share of the event's channel time.
    let sc = load(dir, "relay-mass-event.toml")?;
    let runs = batch::run_many(&sc, n(20), threads)?;
    let share = runs
        .iter()
        .map(|r| r.relay_airtime_s / r.duration_s.max(1.0))
        .fold(0.0, f64::max);
    // Report only until a fix for suppression in a dense crowd is chosen
    // (ADR 0112, open): the worst run sits above the 2% target.
    out.push(Check {
        name: "relay_airtime_share",
        gating: false,
        scenario: sc.name.clone(),
        runs: runs.len(),
        threshold: "report only (target <= 0.02 of channel time, worst run)".into(),
        value: Some(share),
        pass: true,
        samples: None,
    });
    let fresh = Summary::of(&runs).position_fresh.get("30s").copied();
    out.push(Check {
        name: "relay_mass_position_fresh_30s",
        gating: true,
        scenario: sc.name,
        runs: runs.len(),
        threshold: ">= 0.95 of riding time".into(),
        value: fresh,
        pass: fresh.is_some_and(|v| v >= 0.95),
        samples: None,
    });
    // No relay without distress, on the baseline runs of row 4.
    out.push(Check {
        name: "no_relay_without_distress",
        gating: true,
        scenario: "regression-baseline-no-incidents".into(),
        runs: n(10),
        threshold: "zero RELAY frames".into(),
        value: Some(baseline_relays),
        pass: baseline_relays == 0.0,
        samples: None,
    });

    // Two stations of one operator (ADR 0137): areas of responsibility
    // against every station in the shore slot, and against per-station
    // slots without areas. Same seeds for all three.
    let areas = load(dir, "two-stations.toml")?;
    let mut all = areas.clone();
    all.spot.areas = None;
    all.name = format!("{}-all-answer", areas.name);
    let mut slots = all.clone();
    slots.name = format!("{}-slots", areas.name);
    if let Some(b) = slots.stations.get_mut(1) {
        b.no_position_slot = beacon_core::areas::Slot::Deferred;
    }
    let runs = n(100);
    let mut lost = Vec::new();
    let names = [
        [
            "two_stations_all_answer_seen_30s",
            "two_stations_all_answer_seen_p99_s",
            "two_stations_all_answer_seen_lost",
        ],
        [
            "two_stations_slots_seen_30s",
            "two_stations_slots_seen_p99_s",
            "two_stations_slots_seen_lost",
        ],
        [
            "two_stations_areas_seen_30s",
            "two_stations_areas_seen_p99_s",
            "two_stations_areas_seen_lost",
        ],
    ];
    for (k, (sc, [n30, n99, nlost])) in [&all, &slots, &areas].into_iter().zip(names).enumerate() {
        let r = batch::run_many(sc, runs, threads)?;
        let seen: Vec<Option<f64>> = r
            .iter()
            .flat_map(|m| &m.sos)
            .map(crate::metrics::Episode::seen_latency)
            .collect();
        let per_episode =
            r.iter().map(|m| m.seen_lost_collision).sum::<u64>() as f64 / seen.len().max(1) as f64;
        lost.push(per_episode);
        let gating = k == 2;
        let seen_30s = Latency::share_within(&seen, 30.0);
        out.push(Check {
            name: n30,
            scenario: sc.name.clone(),
            runs,
            threshold: if gating {
                ">= 0.99 of SOS episodes"
            } else {
                "report only"
            }
            .into(),
            value: seen_30s,
            pass: !gating || seen_30s.is_some_and(|v| v >= 0.99),
            gating,
            samples: Some(seen.len()),
        });
        out.push(Check {
            name: n99,
            scenario: sc.name.clone(),
            runs,
            threshold: "report only".into(),
            value: Latency::of(seen).p99,
            pass: true,
            gating: false,
            samples: None,
        });
        out.push(Check {
            name: nlost,
            scenario: sc.name.clone(),
            runs,
            threshold: if gating {
                "< 1/4 of all-answer (shore SEENs lost to collision at the tag per SOS)"
            } else {
                "report only (shore SEENs lost to collision at the tag per SOS)"
            }
            .into(),
            value: Some(per_episode),
            pass: !gating || lost.first().is_some_and(|a| per_episode < a / 4.0),
            gating,
            samples: None,
        });
    }
    Ok(out)
}

/// Batch path used by the regression report helper.
#[must_use]
pub fn report(checks: &[Check]) -> String {
    let mut s = String::new();
    for c in checks {
        let samples = c.samples.map_or(String::new(), |n| format!(" (n={n})"));
        // Writing to a String cannot fail.
        let _ = writeln!(
            s,
            "{} {:<30} {:<40} runs={:<4} value={:<8} threshold {}{}",
            match (c.gating, c.pass) {
                (false, _) => "INFO",
                (true, true) => "PASS",
                (true, false) => "FAIL",
            },
            c.name,
            c.scenario,
            c.runs,
            c.value.map_or("-".into(), |v| format!("{v:.4}")),
            c.threshold,
            samples
        );
    }
    s
}

pub use batch::default_threads;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metrics::Episode;

    fn run(distance_m: f64, detected_s: Option<f64>, submerged: bool) -> RunMetrics {
        RunMetrics {
            sos: vec![Episode {
                rider: 3,
                start_s: 600.0,
                detected_s,
                seen_s: detected_s.map(|d| d + 1.0),
                seen_level: 1,
                true_incident: true,
                continuously_submerged: submerged,
                station_distance_m: Some(distance_m),
                visitor: false,
                detected_via_relay: false,
                seen_via_relay: false,
            }],
            ..Default::default()
        }
    }

    #[test]
    fn sos_rows_count_only_an_sos_within_2_km_when_pressed() {
        // ADR 0016: the far SOS (not decoded) is outside the row's premise.
        let runs = [
            run(1500.0, Some(601.0), false),
            run(1999.0, Some(620.0), false),
            run(2500.0, None, false),
        ];
        let s = sos_shares(&runs);
        assert_eq!(s.samples, 2);
        assert_eq!(s.detected_15s, Some(0.5));
        assert_eq!(s.seen_30s, Some(1.0));
        assert!(s.complete);
        // A run without an SOS, or one submerged throughout, breaks the
        // premise and fails the gate.
        assert!(!sos_shares(&[run(100.0, None, true)]).complete);
        let mut none = run(100.0, Some(601.0), false);
        none.sos.clear();
        assert!(!sos_shares(&[runs[0].clone(), none]).complete);
    }
}

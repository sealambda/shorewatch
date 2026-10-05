//! Scenario regression checks for every row of the spec 16 thresholds table
//! (fixed seeds). Run nightly via `sim regress`.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::batch;
use crate::metrics::{Latency, Summary};
use crate::scenario::Scenario;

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
}

fn load(dir: &Path, f: &str) -> Result<Scenario, String> {
    Scenario::load(&dir.join(f))
}

/// Default directory of the regression scenarios.
pub fn scenario_dir() -> PathBuf {
    crate::scenario::repo_root().join("scenarios/regression")
}

/// Runs all checks. `scale` multiplies the run counts (1.0 = nightly).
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
    });

    // Rows 2 and 3: SOS detection within 15 s in ≥ 99% of runs; SEEN within
    // 30 s in ≥ 95% of runs. Episodes that stayed submerged are excluded.
    // 2000 runs: at n = 200 the 95% interval around 0.99 is ±0.014, too wide
    // to tell a pass from a fail (5000 runs at spec defaults give 0.990).
    let sc = load(dir, "sos-los.toml")?;
    let runs = batch::run_many(&sc, n(2000), threads)?;
    let eps: Vec<_> = runs
        .iter()
        .flat_map(|r| r.sos.first())
        .filter(|e| !e.continuously_submerged)
        .collect();
    let det: Vec<Option<f64>> = eps.iter().map(|e| e.detect_latency()).collect();
    let seen: Vec<Option<f64>> = eps.iter().map(|e| e.seen_latency()).collect();
    let d = Latency::share_within(&det, 15.0);
    out.push(Check {
        name: "sos_detection_15s",
        gating: true,
        scenario: sc.name.clone(),
        runs: runs.len(),
        threshold: ">= 0.99 of runs".into(),
        value: d,
        pass: d.is_some_and(|v| v >= 0.99) && eps.len() == runs.len(),
    });
    let s = Latency::share_within(&seen, 30.0);
    out.push(Check {
        name: "seen_round_trip_30s",
        gating: true,
        scenario: sc.name.clone(),
        runs: runs.len(),
        threshold: ">= 0.95 of runs".into(),
        value: s,
        pass: s.is_some_and(|v| v >= 0.95),
    });

    // Row 4: lost-contact false alarms ≤ 1 WATCH per 10 rider-hours.
    let sc = load(dir, "baseline-no-incidents.toml")?;
    let runs = batch::run_many(&sc, n(10), threads)?;
    let lc = Summary::of(&runs).lost_contact_false_watch_per_rider_hour;
    out.push(Check {
        name: "lost_contact_false_alarms",
        gating: true,
        scenario: sc.name.clone(),
        runs: runs.len(),
        threshold: "<= 0.1 WATCH per rider-hour".into(),
        value: Some(lc),
        pass: lc <= 0.1,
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
    });
    Ok(out)
}

/// Batch path used by the regression report helper.
pub fn report(checks: &[Check]) -> String {
    let mut s = String::new();
    for c in checks {
        s.push_str(&format!(
            "{} {:<28} {:<40} runs={:<4} value={:<8} threshold {}\n",
            match (c.gating, c.pass) {
                (false, _) => "INFO",
                (true, true) => "PASS",
                (true, false) => "FAIL",
            },
            c.name,
            c.scenario,
            c.runs,
            c.value.map_or("-".into(), |v| format!("{v:.4}")),
            c.threshold
        ));
    }
    s
}

pub use batch::default_threads;

//! `sim sweep`: capacity grids (riders × interval × SF) to CSV (spec 11.3).

use std::fmt::Write as _;

use crate::batch;
use crate::metrics::Summary;
use crate::scenario::Scenario;

#[derive(Clone, Debug)]
pub struct Grid {
    pub riders: Vec<u32>,
    pub intervals_s: Vec<f64>,
    pub sfs: Vec<u8>,
    pub runs: usize,
}

impl Default for Grid {
    fn default() -> Self {
        Self {
            riders: vec![10, 20, 30, 40, 50, 60, 70, 80, 90, 100],
            intervals_s: vec![5.0, 10.0, 15.0, 20.0, 30.0],
            sfs: vec![7, 8, 9],
            runs: 4,
        }
    }
}

/// Applies one grid cell to the base scenario: the swept interval applies to
/// RIDING, STOPPED and `PRE_ALERT`; IDLE stays at max(30 s, interval); ALERT
/// and SOS keep their 5 s.
#[must_use]
pub fn cell(base: &Scenario, riders: u32, interval_s: f64, sf: u8) -> Scenario {
    let mut s = base.clone();
    s.riders.count = riders;
    s.radio.sf = sf;
    s.tag.interval_s = Some([
        interval_s.max(30.0),
        interval_s,
        interval_s,
        interval_s,
        5.0,
        5.0,
    ]);
    s.name = format!("{}-r{riders}-i{interval_s}-sf{sf}", base.name);
    s
}

pub const HEADER: &str = "riders,interval_s,sf,runs,offered_load_g,station_pdr_riding_3km,station_pdr,collision_rate,duty_mean,duty_max,alert_detection_p95_s";

/// Runs the grid and returns CSV text (one row per cell).
///
/// # Errors
///
/// Fails when a batch fails.
pub fn run(
    base: &Scenario,
    grid: &Grid,
    threads: usize,
    mut progress: impl FnMut(&str),
) -> Result<String, String> {
    let mut csv = String::from(HEADER);
    csv.push('\n');
    for &sf in &grid.sfs {
        for &iv in &grid.intervals_s {
            for &n in &grid.riders {
                let sc = cell(base, n, iv, sf);
                let runs = batch::run_many(&sc, grid.runs, threads)?;
                let s = Summary::of(&runs);
                let air = f64::from(beacon_core::airtime::airtime_us(
                    &beacon_core::airtime::LoraModulation::v0_default().with_sf(sf),
                    beacon_core::frame::POSITION_FRAME_LEN,
                )) / 1e6;
                let frames: u64 = runs.iter().map(|r| r.tag_frames_sent).sum();
                let dur: f64 = runs.iter().map(|r| r.duration_s).sum();
                let g = frames as f64 * air / dur.max(1.0);
                let fmt = |x: Option<f64>| x.map_or(String::new(), |v| format!("{v:.4}"));
                let row = format!(
                    "{n},{iv},{sf},{},{g:.4},{},{},{:.4},{:.5},{:.5},{}",
                    grid.runs,
                    fmt(s.station_pdr_riding_3km),
                    fmt(s.station_pdr),
                    s.collision_rate,
                    s.duty_cycle_mean,
                    s.duty_cycle_max,
                    fmt(s.alert_detection_s.p95),
                );
                progress(&row);
                let _ = writeln!(csv, "{row}");
            }
        }
    }
    Ok(csv)
}

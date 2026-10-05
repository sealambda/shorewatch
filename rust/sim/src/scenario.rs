//! Scenario files (spec 11.2): TOML with every distribution configurable.
//!
//! Field names follow the spec example; everything beyond it has a default
//! marked as an initial guess, so a minimal scenario stays short.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Development community key (the test-vector key, ADR 0006).
pub const DEFAULT_KEY_HEX: &str = "000102030405060708090a0b0c0d0e0f";

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LatLonCfg {
    pub lat: f64,
    pub lon: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub name: String,
    #[serde(default = "d_seed")]
    pub seed: u64,
    pub duration_s: u64,
    pub spot: Spot,
    #[serde(default)]
    pub radio: Radio,
    #[serde(default)]
    pub channel: Channel,
    #[serde(default)]
    pub keys: Keys,
    #[serde(default, rename = "station")]
    pub stations: Vec<Station>,
    #[serde(default, rename = "rib")]
    pub ribs: Vec<Rib>,
    pub riders: Riders,
    #[serde(default)]
    pub events: Vec<EventSpec>,
    #[serde(default)]
    pub behaviour: Behaviour,
    #[serde(default)]
    pub gnss: Gnss,
    #[serde(default)]
    pub station_rules: StationRules,
    #[serde(default)]
    pub tag: TagOverrides,
    /// Directory the scenario was loaded from; relative paths resolve here
    /// first, then against the repository root.
    #[serde(skip)]
    pub base_dir: Option<PathBuf>,
}

fn d_seed() -> u64 {
    1
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spot {
    pub origin: LatLonCfg,
    #[serde(default)]
    pub water_polygon: Option<String>,
    #[serde(default)]
    pub launch_zones: Vec<Zone>,
    #[serde(default = "d_wind")]
    pub wind_from_deg: f64,
}

fn d_wind() -> f64 {
    200.0
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Zone {
    pub lat: f64,
    pub lon: f64,
    pub radius_m: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Radio {
    pub freq_hz: u32,
    pub sf: u8,
    pub bw_khz: u16,
    /// Coding-rate denominator, 5–8.
    pub cr: u8,
    pub preamble: u16,
    pub tag_tx_power_dbm: i8,
    pub station_tx_power_dbm: i8,
    pub tag_antenna_gain_dbi: f64,
    /// Tag antenna height above water while riding (vest ≈ 1.0, helmet ≈ 1.8).
    pub tag_antenna_height_m: f64,
    /// Tag antenna height while the rider is in the water.
    pub tag_in_water_height_m: f64,
}

impl Default for Radio {
    fn default() -> Self {
        Self {
            freq_hz: 869_525_000,
            sf: 7,
            bw_khz: 125,
            cr: 5,
            preamble: 8,
            tag_tx_power_dbm: 22,
            station_tx_power_dbm: 14,
            tag_antenna_gain_dbi: 0.0,
            tag_antenna_height_m: 1.0,
            tag_in_water_height_m: 0.3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PathLossModel {
    LogDistance,
    TwoRay,
    Raster,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Submerged {
    /// Total loss while submerged.
    Drop,
    /// `submerged_loss_db` extra loss.
    Partial,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Channel {
    pub model: PathLossModel,
    /// Path-loss exponent (initial guess 2.8).
    pub n: f64,
    /// Shadow fading σ in dB (initial guess 6).
    pub sigma_db: f64,
    /// Loss at 1 m (free space at 868 MHz).
    pub ref_loss_db: f64,
    pub mount_loss_db: f64,
    pub submerged: Submerged,
    pub submerged_loss_db: f64,
    pub capture_db: f64,
    pub noise_figure_db: f64,
    pub background_rate_hz: f64,
    pub background_airtime_ms: u64,
    pub background_rssi_mean_dbm: f64,
    pub background_rssi_sd_db: f64,
    /// Interferers weaker than noise floor minus this are ignored.
    pub interference_floor_db: f64,
}

impl Default for Channel {
    fn default() -> Self {
        Self {
            model: PathLossModel::LogDistance,
            n: 2.8,
            sigma_db: 6.0,
            ref_loss_db: 31.2,
            mount_loss_db: 3.0,
            submerged: Submerged::Drop,
            submerged_loss_db: 20.0,
            capture_db: 6.0,
            noise_figure_db: 6.0,
            background_rate_hz: 0.0,
            background_airtime_ms: 100,
            background_rssi_mean_dbm: -110.0,
            background_rssi_sd_db: 6.0,
            interference_floor_db: 20.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keys {
    pub community_key: String,
}

impl Default for Keys {
    fn default() -> Self {
        Self {
            community_key: DEFAULT_KEY_HEX.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RasterRef {
    pub h_rx_m: f64,
    pub path: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Station {
    pub id: u32,
    pub pos: LatLonCfg,
    #[serde(default = "d_station_h")]
    pub antenna_height_m: f64,
    #[serde(default = "d_station_gain")]
    pub antenna_gain_dbi: f64,
    #[serde(default = "d_station_cable")]
    pub cable_loss_db: f64,
    /// Overrides `[channel] model` for links to this station.
    #[serde(default)]
    pub model: Option<PathLossModel>,
    /// Single raster (spec 11.2 example); used for every rider height.
    #[serde(default)]
    pub coverage_raster: Option<String>,
    /// Rasters per rider antenna height; the nearest height is used.
    #[serde(default)]
    pub coverage_rasters: Vec<RasterRef>,
    #[serde(default)]
    pub tx_power_dbm: Option<i8>,
}

fn d_station_h() -> f64 {
    12.0
}
fn d_station_gain() -> f64 {
    3.0
}
fn d_station_cable() -> f64 {
    1.5
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RibBehaviour {
    /// In-process autopilot using only its own RF frames (ADR 0006).
    DispatchOnAlert,
    /// Steered by `rib-cli` through the control interface.
    External,
    /// Listens only.
    Idle,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rib {
    pub id: u32,
    pub start: LatLonCfg,
    #[serde(default = "d_rib_speed")]
    pub speed_mps: f64,
    #[serde(default = "d_rib_behaviour")]
    pub behaviour: RibBehaviour,
    #[serde(default = "d_rib_h")]
    pub antenna_height_m: f64,
    #[serde(default = "d_rib_gain")]
    pub antenna_gain_dbi: f64,
    #[serde(default = "d_rib_cable")]
    pub cable_loss_db: f64,
    #[serde(default = "d_rib_power")]
    pub tx_power_dbm: i8,
    /// The autopilot stops this close to its target.
    #[serde(default = "d_rib_arrive")]
    pub arrive_m: f64,
}

fn d_rib_speed() -> f64 {
    8.0
}
fn d_rib_behaviour() -> RibBehaviour {
    RibBehaviour::DispatchOnAlert
}
fn d_rib_h() -> f64 {
    1.5
}
fn d_rib_gain() -> f64 {
    2.0
}
fn d_rib_cable() -> f64 {
    0.5
}
fn d_rib_power() -> i8 {
    14
}
fn d_rib_arrive() -> f64 {
    5.0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileMix {
    pub wing: f64,
    pub kite: f64,
}

impl Default for ProfileMix {
    fn default() -> Self {
        Self {
            wing: 1.0,
            kite: 0.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Riders {
    pub count: u32,
    #[serde(default)]
    pub profile_mix: ProfileMix,
    /// "synthetic" or a directory of GPX/FIT files.
    #[serde(default = "d_tracks")]
    pub tracks: String,
    /// Riders launch at a uniform time in [0, start_spread_s].
    #[serde(default = "d_spread")]
    pub start_spread_s: f64,
    /// Session length range; `None` rides until the scenario ends.
    #[serde(default)]
    pub session_s: Option<[f64; 2]>,
    /// Initial battery range, percent.
    #[serde(default = "d_battery")]
    pub battery_pct: [f64; 2],
    #[serde(default = "d_drain")]
    pub battery_drain_pct_per_hour: f64,
    /// Riders start on the water instead of in a launch zone.
    #[serde(default)]
    pub start_on_water: bool,
    /// Maximum distance from the first station for `start_on_water` placement.
    #[serde(default)]
    pub max_distance_m: Option<f64>,
}

fn d_tracks() -> String {
    "synthetic".into()
}
fn d_spread() -> f64 {
    300.0
}
fn d_battery() -> [f64; 2] {
    [60.0, 100.0]
}
fn d_drain() -> f64 {
    6.0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    Crash,
    WindDrop,
    Kill,
    Sos,
    Submerge,
    Press,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventSpec {
    pub at_s: f64,
    pub kind: EventKind,
    #[serde(default)]
    pub rider: Option<u32>,
    /// Crash: range of each submersion interval (spec example `[5, 20]`).
    #[serde(default)]
    pub submerged_s: Option<[f64; 2]>,
    /// Submerge: duration.
    #[serde(default)]
    pub duration_s: Option<f64>,
    /// Press: "short" | "hold3" | "hold10".
    #[serde(default)]
    pub press: Option<String>,
}

/// Rider behaviour distributions (spec 11.2 synthetic tracks; initial guesses).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Behaviour {
    pub wing_speed_mps: [f64; 2],
    pub kite_speed_mps: [f64; 2],
    pub reach_angle_deg: [f64; 2],
    pub gybe_every_m: [f64; 2],
    pub fall_rate_per_hour: f64,
    pub fall_duration_s: [f64; 2],
    /// Head/antenna briefly under water on a fall.
    pub fall_submerged_s: [f64; 2],
    pub rest_rate_per_hour: f64,
    pub rest_duration_s: [f64; 2],
    pub kite_relaunch_prob: f64,
    pub kite_relaunch_s: [f64; 2],
    pub wind_drop_decay_s: [f64; 2],
    pub wind_drop_drift_mps: [f64; 2],
    pub crash_submerged_s: [f64; 2],
    pub crash_surface_s: [f64; 2],
    pub crash_impact_g: u8,
    /// Probability that a rider cancels a pre-alert buzz.
    pub prealert_cancel_prob: f64,
    /// Same, for riders stranded by a wind drop.
    pub stranded_cancel_prob: f64,
    pub prealert_reaction_s: [f64; 2],
    /// Riders turn when this close to the water edge.
    pub edge_margin_m: f64,
}

impl Default for Behaviour {
    fn default() -> Self {
        Self {
            wing_speed_mps: [7.0, 10.0],
            kite_speed_mps: [8.0, 13.0],
            reach_angle_deg: [60.0, 110.0],
            gybe_every_m: [300.0, 1200.0],
            fall_rate_per_hour: 4.0,
            fall_duration_s: [5.0, 60.0],
            fall_submerged_s: [0.0, 3.0],
            rest_rate_per_hour: 1.5,
            rest_duration_s: [60.0, 240.0],
            kite_relaunch_prob: 0.3,
            kite_relaunch_s: [120.0, 360.0],
            wind_drop_decay_s: [120.0, 300.0],
            wind_drop_drift_mps: [0.3, 0.8],
            crash_submerged_s: [5.0, 20.0],
            crash_surface_s: [10.0, 60.0],
            crash_impact_g: 10,
            prealert_cancel_prob: 0.9,
            stranded_cancel_prob: 0.5,
            prealert_reaction_s: [5.0, 30.0],
            edge_margin_m: 60.0,
        }
    }
}

/// GNSS receiver model (initial guesses).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Gnss {
    pub h_sigma_m: f64,
    pub h_acc_m: [f64; 2],
    pub speed_sigma_mps: f64,
    pub speed_acc_mps: [f64; 2],
    /// Seconds without fix after the antenna surfaces.
    pub reacquire_s: f64,
    /// Per-second probability of a missing solution while above water.
    pub outage_prob: f64,
}

impl Default for Gnss {
    fn default() -> Self {
        Self {
            h_sigma_m: 2.0,
            h_acc_m: [1.5, 4.0],
            speed_sigma_mps: 0.15,
            speed_acc_mps: [0.2, 0.5],
            reacquire_s: 3.0,
            outage_prob: 0.0,
        }
    }
}

/// Batch station model (subset of spec 14.2 needed for metrics).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct StationRules {
    pub lost_contact_watch_s: f64,
    pub lost_contact_alert_s: f64,
    /// Answer SOS/ALERT frames with SEEN level 1 (spec 14.3).
    pub auto_seen: bool,
    /// Simulated operator presses "Responding" this long after an alert.
    pub operator_responding_after_s: Option<f64>,
    /// Stop answering once the tag's frames carry `seen_received` /
    /// `responder_coming` for the level being sent (spec 14.3, ADR 0009).
    /// Set false to reproduce the original "every frame" rule.
    pub seen_until_acknowledged: bool,
}

impl Default for StationRules {
    fn default() -> Self {
        Self {
            lost_contact_watch_s: 120.0,
            lost_contact_alert_s: 300.0,
            auto_seen: true,
            operator_responding_after_s: None,
            seen_until_acknowledged: true,
        }
    }
}

/// Overrides of `beacon_core::params` for sweeps and tuning.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct TagOverrides {
    /// Beacon interval per state IDLE…SOS, seconds.
    pub interval_s: Option<[f64; 6]>,
    pub test_mode: bool,
    /// Override `Params::speed_stale_after` (ADR 0008), seconds. A very large
    /// value restores the pre-ADR-0008 behaviour, for comparisons.
    pub speed_stale_after_s: Option<f64>,
}

impl Scenario {
    pub fn from_toml(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut s = Self::from_toml(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        s.base_dir = path.parent().map(Path::to_path_buf);
        Ok(s)
    }

    /// Resolves a path from the scenario: absolute, relative to the scenario
    /// file, relative to the current directory, or relative to the repo root.
    pub fn resolve(&self, p: &str) -> PathBuf {
        let path = PathBuf::from(p);
        if path.is_absolute() {
            return path;
        }
        let mut candidates = Vec::new();
        if let Some(b) = &self.base_dir {
            candidates.push(b.join(&path));
        }
        candidates.push(path.clone());
        candidates.push(repo_root().join(&path));
        candidates.into_iter().find(|c| c.exists()).unwrap_or(path)
    }

    pub fn community_key(&self) -> Result<[u8; 16], String> {
        beacon_core::crypto::parse_hex_key(&self.keys.community_key)
            .ok_or_else(|| "keys.community_key must be 32 hex characters".to_string())
    }

    pub fn validate(&self) -> Result<(), String> {
        use beacon_core::frame::IdKind;
        if self.riders.count == 0 || self.riders.count > 0x0F_FFFF {
            return Err("riders.count must be 1..=1048575".into());
        }
        for s in &self.stations {
            if IdKind::of(s.id) != IdKind::Station {
                return Err(format!("station id {:#x} outside 0xF00000–0xF0FFFF", s.id));
            }
        }
        for r in &self.ribs {
            if IdKind::of(r.id) != IdKind::Mobile {
                return Err(format!("rib id {:#x} outside 0xF10000–0xF1FFFF", r.id));
            }
        }
        for e in &self.events {
            let needs_rider = !matches!(e.kind, EventKind::WindDrop);
            match (needs_rider, e.rider) {
                (true, None) => return Err(format!("{:?} event needs a rider", e.kind)),
                (true, Some(r)) if r == 0 || r > self.riders.count => {
                    return Err(format!("event rider {r} out of 1..={}", self.riders.count));
                }
                _ => {}
            }
        }
        if !(5..=12).contains(&self.radio.sf) {
            return Err("radio.sf must be 5–12".into());
        }
        self.community_key()?;
        Ok(())
    }
}

/// The repository root (two levels above this crate).
pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The spec 11.2 example parses unchanged.
    #[test]
    fn spec_example_parses() {
        let text = r#"
name = "upper-como-30-riders-wind-drop"
seed = 42
duration_s = 7200

[spot]
origin = { lat = 46.15, lon = 9.35 }  # projection origin
water_polygon = "scenarios/upper-como/water.geojson"
launch_zones = [{ lat = 46.149109, lon = 9.333255, radius_m = 70 }]  # beach (spot.placeholder.toml)
wind_from_deg = 200

[radio]
freq_hz = 869525000
sf = 7
bw_khz = 125
tag_tx_power_dbm = 22

[channel]
model = "log_distance"
n = 2.8
sigma_db = 6.0
mount_loss_db = 3.0
submerged = "drop"
capture_db = 6.0
background_rate_hz = 0.0

[[station]]
id = 0xF00001
pos = { lat = 46.148633, lon = 9.330871 }  # site-a (spot.placeholder.toml)
antenna_height_m = 12
antenna_gain_dbi = 3
cable_loss_db = 1.5
# coverage_raster = "analysis/out/site-a-h1.0.tif"

[[rib]]
id = 0xF10001
start = { lat = 46.149109, lon = 9.333255 }
speed_mps = 8
behaviour = "dispatch_on_alert"

[riders]
count = 30
profile_mix = { wing = 0.6, kite = 0.4 }
tracks = "synthetic"            # or a directory of GPX files

[[events]]
at_s = 1800
kind = "crash"
rider = 7
submerged_s = [5, 20]

[[events]]
at_s = 3600
kind = "wind_drop"
"#;
        let s = Scenario::from_toml(text).unwrap();
        s.validate().unwrap();
        assert_eq!(s.stations[0].id, 0xF00001);
        assert_eq!(s.ribs[0].behaviour, RibBehaviour::DispatchOnAlert);
        assert_eq!(s.events.len(), 2);
        assert_eq!(s.channel.model, PathLossModel::LogDistance);
        assert_eq!(s.keys.community_key, DEFAULT_KEY_HEX);
    }

    #[test]
    fn rejects_typos_and_bad_ids() {
        assert!(
            Scenario::from_toml(
                "name='x'\nduration_s=1\nbogus=1\n[spot]\norigin={lat=0,lon=0}\n[riders]\ncount=1"
            )
            .is_err()
        );
        let s = Scenario::from_toml(
            "name='x'\nduration_s=1\n[spot]\norigin={lat=0,lon=0}\n[riders]\ncount=1\n[[station]]\nid=5\npos={lat=0,lon=0}",
        )
        .unwrap();
        assert!(s.validate().is_err());
    }
}

//! Scenario files (spec 11.2): TOML with every distribution configurable.
//!
//! Field names follow the spec example; everything beyond it has a default
//! marked as an initial guess, so a minimal scenario stays short.

use std::path::{Path, PathBuf};

use beacon_core::geo::LatLon;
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
    /// Tags provisioned by other deployments, riding here (ADR 0051, 0015).
    #[serde(default)]
    pub visitors: Vec<Visitors>,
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
    /// A station spot GeoJSON whose `area` features, keyed by
    /// `properties.station_id`, are the stations' areas (14.10, ADR 0137).
    #[serde(default)]
    pub areas: Option<String>,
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

/// Collision rule (spec 11.7, ADR 0016).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capture {
    /// ≥ `capture_db` above the summed overlapping power, in any order.
    #[default]
    Sum,
    /// The sum rule, plus the receiver's lock on the first preamble it
    /// hears: a later frame takes over only during that preamble.
    PreambleLock,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Channel {
    pub model: PathLossModel,
    /// Path-loss exponent (initial guess 2.8).
    pub n: f64,
    /// Shadow fading σ in dB (initial guess 6), fast and slow parts together.
    pub sigma_db: f64,
    /// SD of the slow, spatially correlated part of σ in dB: `σ_fast` =
    /// √(σ² − slow²), so the total is unchanged. 0 = off (ADR 0016).
    pub slow_sigma_db: f64,
    /// Decorrelation distance of the slow part (Gudmundson), m.
    pub slow_decorr_m: f64,
    /// Decorrelation time of the slow part, s; unset = a static environment.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slow_decorr_s: Option<f64>,
    pub capture: Capture,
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
    /// Tag-to-tag links are evaluated only within this distance (11.9,
    /// initial guess): N tags make about N² links per frame.
    pub relay_link_max_m: f64,
}

impl Default for Channel {
    fn default() -> Self {
        Self {
            model: PathLossModel::LogDistance,
            n: 2.8,
            sigma_db: 6.0,
            slow_sigma_db: 0.0,
            slow_decorr_m: 50.0,
            slow_decorr_s: None,
            capture: Capture::Sum,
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
            relay_link_max_m: 3000.0,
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
    /// Riders whose link with this station is blocked both ways, as behind
    /// a headland (11.9).
    #[serde(default)]
    pub blocked_riders: Vec<u32>,
    /// SHORE period (6.8, ADR 0113), s, ± 10% jitter; 0 = no SHORE. Batch
    /// stations only: in the twin the station host sends it.
    #[serde(default = "d_shore_period")]
    pub shore_period_s: u8,
    /// Slot for a frame without a position or outside every area (14.10).
    #[serde(default)]
    pub no_position_slot: beacon_core::areas::Slot,
}

fn d_shore_period() -> u8 {
    60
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
    /// Riders launch at a uniform time in [0, `start_spread_s`].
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
    /// Tag ID of rider 1; riders get consecutive IDs (ADR 0015). Without
    /// this or `ids`, tag ID = rider number (ADR 0006).
    #[serde(default)]
    pub first_id: Option<u32>,
    /// Tag ID of each rider, in rider order (ADR 0015).
    #[serde(default)]
    pub ids: Option<Vec<u32>>,
    /// Start positions on the water for the first riders, in rider order;
    /// the rest follow `start_on_water` (11.9 relay scenarios).
    #[serde(default)]
    pub start_positions: Vec<LatLonCfg>,
}

/// Launch zones a visiting tag holds (ADR 0051).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VisitorZones {
    /// None that covers this spot: provisioned for its home deployment.
    #[default]
    None,
    /// This spot's zones, as if loaded at check-in (the v1 fix).
    Spot,
}

/// A group of visiting tags (ADR 0051, 0015). Visitors are numbered after
/// the home riders and share the `[riders]` distributions.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Visitors {
    pub count: u32,
    /// Tag ID of the group's first visitor; consecutive after that. Without
    /// this or `ids`, tag ID = rider number.
    #[serde(default)]
    pub first_id: Option<u32>,
    #[serde(default)]
    pub ids: Option<Vec<u32>>,
    #[serde(default)]
    pub zones: VisitorZones,
    /// The home deployment's key; `None` means this deployment's key.
    #[serde(default)]
    pub community_key: Option<String>,
}

/// One simulated tag: who rides it and what it sends on air.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagSpec {
    /// Rider number, `1..=` total riders: the handle in events and metrics.
    pub rider: u32,
    /// Tag ID from the global registry (ADR 0051).
    pub id: u32,
    /// Index into `Scenario::visitors`, or `None` for a home rider.
    pub visitor: Option<usize>,
}

/// Tag IDs for `count` riders from `first_id` or `ids`; rider numbers from
/// `first_rider` when neither is given.
fn allocate_ids(
    what: &str,
    count: u32,
    first_rider: u32,
    first_id: Option<u32>,
    ids: Option<&[u32]>,
) -> Result<Vec<u32>, String> {
    use beacon_core::frame::IdKind;
    let v: Vec<u64> = match (first_id, ids) {
        (Some(_), Some(_)) => return Err(format!("{what}: set first_id or ids, not both")),
        (None, Some(ids)) => {
            if ids.len() != count as usize {
                return Err(format!(
                    "{what}.ids has {} entries but {what}.count is {count}",
                    ids.len()
                ));
            }
            ids.iter().map(|&i| u64::from(i)).collect()
        }
        (Some(f), None) => (0..u64::from(count)).map(|k| u64::from(f) + k).collect(),
        (None, None) => (0..u64::from(count))
            .map(|k| u64::from(first_rider) + k)
            .collect(),
    };
    v.into_iter()
        .map(|id| match u32::try_from(id) {
            Ok(id) if IdKind::of(id) == IdKind::Tag => Ok(id),
            _ => Err(format!("{what}: tag id {id:#x} outside 0x000001–0x0FFFFF")),
        })
        .collect()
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
    /// Ride straight away from the nearest station (spec 11.2, ADR 0092).
    RideOut,
    /// A tag fault: from now on the tag also re-sends its last frame as
    /// often as a 10% duty cycle allows, as a firmware stuck in a TX loop
    /// would (spec 11.2, 25.5).
    Babble,
    /// A tag fault: a watchdog reset. The tag boots from what its flash
    /// holds (spec 7.8, 11.2).
    Reset,
    /// A tag fault: the flash fails every write until the next reset
    /// (ADR 0039 #4).
    FlashFail,
    /// A tag fault: its accelerometer stops answering, so frames carry
    /// `sensor_fault` (ADR 0129).
    SensorFault,
    /// A tag fault: the GNSS receiver or its antenna lead has failed, so
    /// the tag gets no solution from now on, across resets too (spec 11.2).
    GnssDead,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventSpec {
    pub at_s: f64,
    pub kind: EventKind,
    #[serde(default)]
    pub rider: Option<u32>,
    /// Crash: range of each submersion interval (spec example `[5, 20]`).
    /// SOS: if set, the antenna goes under right after the first SOS frame
    /// and then alternates as in a crash (ADR 0016).
    #[serde(default)]
    pub submerged_s: Option<[f64; 2]>,
    /// Submerge: duration. `ride_out`: how long to ride away (default 1800 s).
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
    /// Lost contact waits at least this many expected beacons (ADR 0090).
    pub lost_contact_min_missed: u32,
    /// Answer SOS/ALERT frames with SEEN level 1 (spec 14.3).
    pub auto_seen: bool,
    /// Simulated operator presses "Responding" this long after an alert.
    pub operator_responding_after_s: Option<f64>,
    /// Stop answering once the tag's frames carry `seen_received` /
    /// `responder_coming` for the level being sent (spec 14.3, ADR 0009).
    /// Set false to reproduce the original "every frame" rule.
    pub seen_until_acknowledged: bool,
    /// Weak link (spec 14.7, ADR 0092): median margin over
    /// `weak_link_window_s` (at least `weak_link_min_frames` frames) below
    /// `weak_link_margin_db`, or fewer than `weak_link_min_delivery` of the
    /// expected frames over `weak_link_loss_window_s`.
    pub weak_link_margin_db: f64,
    pub weak_link_window_s: f64,
    pub weak_link_min_frames: usize,
    pub weak_link_loss_window_s: f64,
    pub weak_link_min_delivery: f64,
    /// The loss half counts only while the median margin of the frames that
    /// did arrive is below this: a fall near the station loses frames too.
    pub weak_link_loss_margin_db: f64,
}

impl Default for StationRules {
    fn default() -> Self {
        Self {
            lost_contact_watch_s: 120.0,
            lost_contact_alert_s: 300.0,
            lost_contact_min_missed: 3,
            auto_seen: true,
            operator_responding_after_s: None,
            seen_until_acknowledged: true,
            weak_link_margin_db: 3.0,
            weak_link_window_s: 60.0,
            weak_link_min_frames: 5,
            weak_link_loss_window_s: 120.0,
            weak_link_min_delivery: 0.5,
            weak_link_loss_margin_db: 6.0,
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
    /// Parses a scenario from TOML.
    ///
    /// # Errors
    ///
    /// Fails when `text` is not a valid scenario.
    pub fn from_toml(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }

    /// Loads a scenario file.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be read or is not a valid scenario.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut s = Self::from_toml(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        s.base_dir = path.parent().map(Path::to_path_buf);
        Ok(s)
    }

    /// Each station's area from `[spot] areas` (14.10, ADR 0137): none, or
    /// exactly one Polygon per station, none overlapping.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be read, an area is malformed, or the set
    /// is partial, duplicated or overlapping.
    pub fn areas(&self) -> Result<Vec<(u32, Vec<LatLon>)>, String> {
        let Some(p) = &self.spot.areas else {
            return Ok(Vec::new());
        };
        let path = self.resolve(p);
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        let mut out: Vec<(u32, Vec<LatLon>)> = Vec::new();
        let features = v["features"].as_array().map_or(&[][..], Vec::as_slice);
        for f in features
            .iter()
            .filter(|f| f["properties"]["role"] == "area")
        {
            let id = match &f["properties"]["station_id"] {
                serde_json::Value::Number(n) => n.as_u64().and_then(|n| u32::try_from(n).ok()),
                serde_json::Value::String(s) => s
                    .strip_prefix("0x")
                    .and_then(|h| u32::from_str_radix(h, 16).ok()),
                _ => None,
            }
            .ok_or("area without a station_id")?;
            let ring: Vec<LatLon> = f["geometry"]["coordinates"][0]
                .as_array()
                .filter(|_| f["geometry"]["type"] == "Polygon")
                .ok_or(format!("area of {id:#x}: expected a Polygon"))?
                .iter()
                .filter_map(|q| Some(LatLon::new(q[1].as_f64()?, q[0].as_f64()?)))
                .collect();
            if ring.len() < 4 {
                return Err(format!("area of {id:#x}: ring too short"));
            }
            if out.iter().any(|(o, _)| *o == id) {
                return Err(format!("two areas for station {id:#x}"));
            }
            if let Some((o, _)) = out
                .iter()
                .find(|(_, r)| beacon_core::areas::overlap(r, &ring))
            {
                return Err(format!("areas of {o:#x} and {id:#x} overlap"));
            }
            out.push((id, ring));
        }
        // All or none: a station without an area would answer in its own slot
        // inside another's (14.10).
        for st in &self.stations {
            if !out.is_empty() && !out.iter().any(|(o, _)| *o == st.id) {
                return Err(format!("station {:#x} has no area", st.id));
            }
        }
        Ok(out)
    }

    /// Resolves a path from the scenario: absolute, relative to the scenario
    /// file, relative to the current directory, or relative to the repo root.
    #[must_use]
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

    /// The deployment's community key.
    ///
    /// # Errors
    ///
    /// Fails unless `keys.community_key` is 32 hex characters.
    pub fn community_key(&self) -> Result<[u8; 16], String> {
        beacon_core::crypto::parse_hex_key(&self.keys.community_key)
            .ok_or_else(|| "keys.community_key must be 32 hex characters".to_string())
    }

    /// The key a visitor group's tags hold: their home deployment's, or ours.
    ///
    /// # Errors
    ///
    /// Fails when the group's home key is not 32 hex characters.
    pub fn visitor_key(&self, group: usize) -> Result<[u8; 16], String> {
        match self
            .visitors
            .get(group)
            .and_then(|v| v.community_key.as_ref())
        {
            Some(k) => beacon_core::crypto::parse_hex_key(k).ok_or_else(|| {
                format!("visitors[{group}].community_key must be 32 hex characters")
            }),
            None => self.community_key(),
        }
    }

    /// Home riders plus visitors.
    #[must_use]
    pub fn total_riders(&self) -> u64 {
        u64::from(self.riders.count)
            + self
                .visitors
                .iter()
                .map(|v| u64::from(v.count))
                .sum::<u64>()
    }

    /// Every simulated tag in rider order: home riders `1..=riders.count`,
    /// then each visitor group. Checks that tag IDs are valid and unique.
    ///
    /// # Errors
    ///
    /// Fails when riders and visitors together exceed the tag ID space or their IDs cannot be
    /// allocated.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "rider numbers count the riders of one scenario, far below u32::MAX"
    )]
    pub fn roster(&self) -> Result<Vec<TagSpec>, String> {
        if self.total_riders() > 0x0F_FFFF {
            return Err("riders plus visitors must be at most 1048575".into());
        }
        let mut out = Vec::new();
        let ids = allocate_ids(
            "riders",
            self.riders.count,
            1,
            self.riders.first_id,
            self.riders.ids.as_deref(),
        )?;
        for (k, id) in ids.into_iter().enumerate() {
            out.push(TagSpec {
                rider: k as u32 + 1,
                id,
                visitor: None,
            });
        }
        for (g, v) in self.visitors.iter().enumerate() {
            let first_rider = out.len() as u32 + 1;
            let what = format!("visitors[{g}]");
            let ids = allocate_ids(&what, v.count, first_rider, v.first_id, v.ids.as_deref())?;
            for (k, id) in ids.into_iter().enumerate() {
                out.push(TagSpec {
                    rider: first_rider + k as u32,
                    id,
                    visitor: Some(g),
                });
            }
        }
        let mut seen = std::collections::HashMap::new();
        for t in &out {
            if let Some(other) = seen.insert(t.id, t.rider) {
                return Err(format!(
                    "tag id {:#08x} given to riders {other} and {}",
                    t.id, t.rider
                ));
            }
        }
        Ok(out)
    }

    /// Checks the values that parsing alone cannot.
    ///
    /// # Errors
    ///
    /// Fails with the first value out of range: rider count, station or RIB ID, event rider,
    /// spreading factor or channel parameters.
    pub fn validate(&self) -> Result<(), String> {
        use beacon_core::frame::IdKind;
        if self.riders.count == 0 || self.riders.count > 0x0F_FFFF {
            return Err("riders.count must be 1..=1048575".into());
        }
        self.roster()?;
        for g in 0..self.visitors.len() {
            self.visitor_key(g)?;
        }
        let total = self.total_riders();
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
                (true, Some(r)) if r == 0 || u64::from(r) > total => {
                    return Err(format!("event rider {r} out of 1..={total}"));
                }
                _ => {}
            }
        }
        if self.riders.start_positions.len() > self.riders.count as usize {
            return Err("riders.start_positions has more entries than riders".into());
        }
        if self.channel.relay_link_max_m < 0.0 {
            return Err("channel.relay_link_max_m must not be negative".into());
        }
        if !(5..=12).contains(&self.radio.sf) {
            return Err("radio.sf must be 5–12".into());
        }
        let c = &self.channel;
        if !(0.0..=c.sigma_db).contains(&c.slow_sigma_db) {
            return Err("channel.slow_sigma_db must be 0–sigma_db (it is part of sigma_db)".into());
        }
        if c.slow_decorr_m <= 0.0 || c.slow_decorr_s.is_some_and(|s| s <= 0.0) {
            return Err("channel.slow_decorr_m and slow_decorr_s must be positive".into());
        }
        // World converts it to whole µs in a u32; a larger value would wrap to a short burst.
        if c.background_airtime_ms > u64::from(u32::MAX / 1000) {
            return Err("channel.background_airtime_ms must be at most 4294967".into());
        }
        self.community_key()?;
        Ok(())
    }
}

/// The repository root: `BEACON_REPO_ROOT` if set (for tools that test a
/// copy of `rust/`, such as `just mutants`), else two levels above this crate.
pub fn repo_root() -> PathBuf {
    std::env::var_os("BEACON_REPO_ROOT").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."),
        PathBuf::from,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Areas come all or none, one per station, never overlapping (14.10).
    #[test]
    fn areas_are_all_or_none_and_disjoint() {
        let sc =
            Scenario::load(&repo_root().join("scenarios/regression/two-stations.toml")).unwrap();
        let ids: Vec<u32> = sc.areas().unwrap().iter().map(|a| a.0).collect();
        assert_eq!(ids, [0xF0_0001, 0xF0_0002]);
        let dir = tempfile::tempdir().unwrap();
        let write = |areas: &str| {
            let p = dir.path().join("spot.geojson");
            std::fs::write(
                &p,
                format!(r#"{{"type":"FeatureCollection","features":[{areas}]}}"#),
            )
            .unwrap();
            let mut s = sc.clone();
            s.spot.areas = Some(p.display().to_string());
            s.areas()
        };
        let area = |id: &str, lon0: f64, lon1: f64| {
            format!(
                r#"{{"type":"Feature","properties":{{"role":"area","station_id":"{id}"}},"geometry":{{"type":"Polygon","coordinates":[[[{lon0},46.0],[{lon1},46.0],[{lon1},46.2],[{lon0},46.2],[{lon0},46.0]]]}}}}"#
            )
        };
        let a = area("0xF00001", 9.25, 9.35);
        let partial = write(&a).unwrap_err();
        assert!(partial.contains("0xf00002 has no area"), "{partial}");
        let overlapping = write(&format!("{a},{}", area("0xF00002", 9.30, 9.42))).unwrap_err();
        assert!(overlapping.contains("overlap"), "{overlapping}");
        assert_eq!(
            write(&format!("{a},{}", area("0xF00002", 9.35, 9.42)))
                .unwrap()
                .len(),
            2
        );
        assert!(
            write(&format!("{a},{a}"))
                .unwrap_err()
                .contains("two areas")
        );
    }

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
        assert_eq!(s.stations[0].id, 0xF0_0001);
        assert_eq!(s.ribs[0].behaviour, RibBehaviour::DispatchOnAlert);
        assert_eq!(s.events.len(), 2);
        assert_eq!(s.channel.model, PathLossModel::LogDistance);
        assert_eq!(s.keys.community_key, DEFAULT_KEY_HEX);
    }

    /// A minimal scenario with `extra` appended (riders table open).
    fn minimal(extra: &str) -> Result<Scenario, String> {
        Scenario::from_toml(&format!(
            "name='x'\nduration_s=1\n[spot]\norigin={{lat=0,lon=0}}\n[riders]\ncount=3\n{extra}"
        ))
    }

    fn ids(s: &Scenario) -> Vec<(u32, u32, Option<usize>)> {
        s.roster()
            .unwrap()
            .into_iter()
            .map(|t| (t.rider, t.id, t.visitor))
            .collect()
    }

    fn invalid(extra: &str) -> String {
        let s = minimal(extra).unwrap();
        s.validate().expect_err(extra)
    }

    #[test]
    fn tag_id_defaults_to_the_rider_number() {
        let s = minimal("").unwrap();
        s.validate().unwrap();
        assert_eq!(ids(&s), vec![(1, 1, None), (2, 2, None), (3, 3, None)]);
        assert_eq!(s.total_riders(), 3);
    }

    #[test]
    fn first_id_gives_a_contiguous_block() {
        let s = minimal("first_id = 0x0A0000").unwrap();
        s.validate().unwrap();
        assert_eq!(
            ids(&s),
            vec![
                (1, 0x0A_0000, None),
                (2, 0x0A_0001, None),
                (3, 0x0A_0002, None)
            ]
        );
        // The very top of the tag range is usable.
        let s = minimal("first_id = 0x0FFFFD").unwrap();
        assert_eq!(ids(&s).last().unwrap().1, 0x0F_FFFF);
    }

    #[test]
    fn ids_are_used_in_rider_order() {
        let s = minimal("ids = [0x0B0007, 0x000042, 0x0A0000]").unwrap();
        s.validate().unwrap();
        assert_eq!(
            ids(&s),
            vec![(1, 0x0B_0007, None), (2, 0x42, None), (3, 0x0A_0000, None)]
        );
    }

    #[test]
    fn rejects_bad_tag_ids() {
        for (extra, msg) in [
            ("first_id = 1\nids = [1, 2, 3]", "not both"),
            ("ids = [1, 2]", "ids has 2 entries but riders.count is 3"),
            ("ids = [1, 2, 3, 4]", "ids has 4 entries"),
            ("first_id = 0", "0x0 outside"),
            ("first_id = 0x0FFFFE", "0x100000 outside"),
            ("ids = [1, 0, 2]", "0x0 outside"),
            ("ids = [1, 0xF00001, 2]", "0xf00001 outside"),
            ("ids = [1, 0xF10001, 2]", "0xf10001 outside"),
            ("ids = [1, 0x1000000, 2]", "0x1000000 outside"),
            ("first_id = 0xFFFFFFFF", "outside"),
            ("ids = [5, 6, 5]", "given to riders 1 and 3"),
        ] {
            let e = invalid(extra);
            assert!(e.contains(msg), "{extra}: {e}");
        }
    }

    #[test]
    fn visitors_are_numbered_after_home_riders() {
        let s = minimal(
            "first_id = 0x100\n\
             [[visitors]]\ncount = 2\n\
             [[visitors]]\ncount = 1\nfirst_id = 0x0A0000\nzones = \"spot\"\n\
             [[visitors]]\ncount = 0\n\
             [[visitors]]\ncount = 2\nids = [0x0B0002, 0x0B0001]\n\
             community_key = \"ffeeddccbbaa99887766554433221100\"",
        )
        .unwrap();
        s.validate().unwrap();
        assert_eq!(s.total_riders(), 8);
        assert_eq!(
            ids(&s),
            vec![
                (1, 0x100, None),
                (2, 0x101, None),
                (3, 0x102, None),
                // Without first_id or ids, a visitor's tag ID is its rider number.
                (4, 4, Some(0)),
                (5, 5, Some(0)),
                (6, 0x0A_0000, Some(1)),
                (7, 0x0B_0002, Some(3)),
                (8, 0x0B_0001, Some(3)),
            ]
        );
        assert_eq!(s.visitors[0].zones, VisitorZones::None, "default");
        assert_eq!(s.visitors[1].zones, VisitorZones::Spot);
        assert_eq!(s.visitor_key(0).unwrap(), s.community_key().unwrap());
        assert_eq!(s.visitor_key(3).unwrap()[0], 0xFF);
        assert_eq!(s.visitor_key(9).unwrap(), s.community_key().unwrap());
    }

    #[test]
    fn rejects_bad_visitors() {
        for (extra, msg) in [
            // Default visitor IDs (rider numbers 4, 5) collide with home ids.
            (
                "ids = [4, 5, 6]\n[[visitors]]\ncount = 2",
                "given to riders 1 and 4",
            ),
            (
                "[[visitors]]\ncount = 1\nfirst_id = 2",
                "given to riders 2 and 4",
            ),
            (
                "[[visitors]]\ncount = 2\nids = [9]",
                "visitors[0].ids has 1 entries",
            ),
            (
                "[[visitors]]\ncount = 1\nfirst_id = 0xF00000",
                "visitors[0]: tag id 0xf00000 outside",
            ),
            (
                "[[visitors]]\ncount = 1\ncommunity_key = \"abc\"",
                "visitors[0].community_key must be 32 hex",
            ),
            (
                "[[visitors]]\ncount = 1048573\nfirst_id = 0x10",
                "riders plus visitors must be at most 1048575",
            ),
        ] {
            let e = invalid(extra);
            assert!(e.contains(msg), "{extra}: {e}");
        }
        assert!(minimal("[[visitors]]\ncount = 1\nzones = \"home\"").is_err());
        assert!(minimal("[[visitors]]\ncount = 1\nkey = \"x\"").is_err());
        assert!(
            minimal("[[visitors]]\nzones = \"spot\"").is_err(),
            "count is required"
        );
    }

    #[test]
    fn events_may_name_visitors() {
        let ev = |r: u32| {
            format!("[[visitors]]\ncount = 2\n[[events]]\nat_s = 1\nkind = \"sos\"\nrider = {r}")
        };
        minimal(&ev(5)).unwrap().validate().unwrap();
        let e = invalid(&ev(6));
        assert!(e.contains("event rider 6 out of 1..=5"), "{e}");
        let e = invalid(&ev(0));
        assert!(e.contains("out of 1..=5"), "{e}");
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

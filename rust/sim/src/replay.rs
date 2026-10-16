//! Event-algorithm replay (spec 13): real rides through the real core.
//!
//! GPX and FIT tracks are resampled to 1 Hz and fed to
//! `beacon_core::tag::TagApp` exactly as the tag firmware would feed GNSS
//! fixes. Alerts are matched against label CSVs (`start_iso,end_iso,label`).
//!
//! Phone sensor-log importers (Sensor Logger, phyphox) are deliberately not
//! written yet: spec 13 asks for sample files first because formats vary by
//! app version. Until then replay runs without impact events.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use beacon_core::Instant;
use beacon_core::crypto::Keys;
use beacon_core::geo::{self, Circle, LatLon};
use beacon_core::params::{Params, SportProfile, TagConfig};
use beacon_core::state::State;
use beacon_core::tag::{Action, ActionBuf, Event, Fix, TagApp};
use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::rng;

/// One GNSS sample from a track file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    /// Unix time, seconds.
    pub t: f64,
    pub lat: f64,
    pub lon: f64,
    /// Ground speed if the file has it, m/s.
    pub speed: Option<f64>,
}

fn parse_time(s: &str) -> Option<f64> {
    DateTime::parse_from_rfc3339(s.trim())
        .ok()
        .map(|d| d.with_timezone(&Utc).timestamp_millis() as f64 / 1000.0)
}

/// GPX 1.0/1.1 track points with `<time>` and optional `<speed>` (plain or
/// inside Garmin `TrackPointExtension`).
///
/// # Errors
///
/// Fails when `text` is not well-formed XML.
pub fn load_gpx(text: &str) -> Result<Vec<Sample>, String> {
    let doc = roxmltree::Document::parse(text).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for pt in doc.descendants().filter(|n| n.has_tag_name("trkpt")) {
        let lat = pt.attribute("lat").and_then(|v| v.parse().ok());
        let lon = pt.attribute("lon").and_then(|v| v.parse().ok());
        let time = pt
            .descendants()
            .find(|n| n.has_tag_name("time"))
            .and_then(|n| n.text())
            .and_then(parse_time);
        let speed = pt
            .descendants()
            .find(|n| n.tag_name().name() == "speed")
            .and_then(|n| n.text())
            .and_then(|s| s.trim().parse().ok());
        if let (Some(lat), Some(lon), Some(t)) = (lat, lon, time) {
            out.push(Sample { t, lat, lon, speed });
        }
    }
    if out.is_empty() {
        return Err("no timed track points".into());
    }
    out.sort_by(|a, b| a.t.total_cmp(&b.t));
    Ok(out)
}

/// FIT `record` messages: timestamp, position (semicircles) and speed.
///
/// # Errors
///
/// Fails when `bytes` is not a valid FIT file.
pub fn load_fit(bytes: &[u8]) -> Result<Vec<Sample>, String> {
    let recs = fitparser::from_bytes(bytes).map_err(|e| e.to_string())?;
    let semi = 180.0 / 2f64.powi(31);
    let mut out = Vec::new();
    for r in recs
        .iter()
        .filter(|r| r.kind() == fitparser::profile::MesgNum::Record)
    {
        let mut t = None;
        let (mut lat, mut lon, mut speed) = (None, None, None);
        for f in r.fields() {
            let v: Option<f64> = f.value().clone().try_into().ok();
            match f.name() {
                "timestamp" => t = v,
                "position_lat" => lat = v.map(|x| x * semi),
                "position_long" => lon = v.map(|x| x * semi),
                "enhanced_speed" => speed = v.or(speed),
                "speed" => speed = speed.or(v),
                _ => {}
            }
        }
        if let (Some(t), Some(lat), Some(lon)) = (t, lat, lon) {
            out.push(Sample { t, lat, lon, speed });
        }
    }
    if out.is_empty() {
        return Err("no record messages with position".into());
    }
    out.sort_by(|a, b| a.t.total_cmp(&b.t));
    Ok(out)
}

/// Loads a GPX or FIT track, chosen by file extension.
///
/// # Errors
///
/// Fails when the file cannot be read or parsed, or its extension is neither `gpx` nor `fit`.
pub fn load_track(path: &Path) -> Result<Vec<Sample>, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "gpx" => load_gpx(&std::fs::read_to_string(path).map_err(|e| e.to_string())?),
        "fit" => load_fit(&std::fs::read(path).map_err(|e| e.to_string())?),
        _ => Err(format!(
            "{}: unsupported track format (GPX and FIT only)",
            path.display()
        )),
    }
}

/// A 1 Hz fix (or a gap) derived from a track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tick {
    pub t: i64,
    pub fix: Option<(f64, f64, f64, f64)>, // lat, lon, speed m/s, course deg
}

/// Linear resampling to whole seconds. Gaps longer than `max_gap_s` become
/// "no fix" seconds, as a tag without sky view would see them.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::many_single_char_names,
    clippy::similar_names,
    reason = "track times are Unix seconds, far inside i64; s, a, b, j, k and lat/lon are the interpolation's notation"
)]
pub fn resample_1hz(s: &[Sample], max_gap_s: f64) -> Vec<Tick> {
    let mut out = Vec::new();
    let (Some(first), Some(last)) = (s.first(), s.last()) else {
        return out;
    };
    let mut j = 0;
    for t in first.t.ceil() as i64..=last.t.floor() as i64 {
        let tf = t as f64;
        while j + 1 < s.len() && s[j + 1].t < tf {
            j += 1;
        }
        let a = s[j];
        let b = s.get(j + 1).copied().unwrap_or(a);
        if b.t - a.t > max_gap_s && tf > a.t + 1.0 {
            out.push(Tick { t, fix: None });
            continue;
        }
        let k = if b.t > a.t {
            ((tf - a.t) / (b.t - a.t)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let lat = a.lat + (b.lat - a.lat) * k;
        let lon = a.lon + (b.lon - a.lon) * k;
        let derived = if b.t > a.t {
            geo::distance_m(LatLon::new(a.lat, a.lon), LatLon::new(b.lat, b.lon)) / (b.t - a.t)
        } else {
            0.0
        };
        let speed = match (a.speed, b.speed) {
            (Some(x), Some(y)) => x + (y - x) * k,
            _ => derived,
        };
        let course = geo::bearing_deg(LatLon::new(a.lat, a.lon), LatLon::new(b.lat, b.lon));
        out.push(Tick {
            t,
            fix: Some((lat, lon, speed, course)),
        });
    }
    out
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Label {
    pub start: f64,
    pub end: f64,
    pub label: String,
}

/// `start_iso,end_iso,label` with an optional header line.
///
/// # Errors
///
/// Fails on a line without three fields or with an unparsable time.
pub fn load_labels(text: &str) -> Result<Vec<Label>, String> {
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || (n == 0 && line.starts_with("start")) {
            continue;
        }
        let cols: Vec<&str> = line.split(',').map(str::trim).collect();
        let (Some(s), Some(e), Some(l)) = (cols.first(), cols.get(1), cols.get(2)) else {
            return Err(format!("line {}: expected start_iso,end_iso,label", n + 1));
        };
        let start = parse_time(s).ok_or(format!("line {}: bad start time", n + 1))?;
        let end = parse_time(e).ok_or(format!("line {}: bad end time", n + 1))?;
        out.push(Label {
            start,
            end,
            label: l.to_string(),
        });
    }
    Ok(out)
}

/// Applies `key = value` overrides (durations in ms, speeds in mm/s, g) to
/// a profile's parameters.
///
/// # Errors
///
/// Fails on an unknown parameter or a value of the wrong type.
pub fn params_with_overrides(
    profile: SportProfile,
    overrides: &toml::Table,
) -> Result<Params, String> {
    let base = toml::Value::try_from(Params::for_profile(profile)).map_err(|e| e.to_string())?;
    let mut t = base
        .as_table()
        .cloned()
        .ok_or("params did not serialise to a table")?;
    for (k, v) in overrides {
        if !t.contains_key(k) {
            return Err(format!("unknown parameter {k:?}"));
        }
        t.insert(k.clone(), v.clone());
    }
    toml::Value::Table(t)
        .try_into()
        .map_err(|e: toml::de::Error| e.to_string())
}

#[derive(Clone, Debug)]
pub struct ReplayOpts {
    pub profile: SportProfile,
    pub params: Params,
    /// An ALERT up to this long after an incident span still counts.
    pub grace_s: f64,
    /// Radius of the launch zone placed where an `ashore` span starts.
    pub zone_radius_m: f64,
    pub max_gap_s: f64,
}

impl ReplayOpts {
    #[must_use]
    pub fn new(profile: SportProfile) -> Self {
        Self {
            profile,
            params: Params::for_profile(profile),
            grace_s: 600.0,
            zone_radius_m: 150.0,
            max_gap_s: 5.0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct IncidentResult {
    pub start: f64,
    pub end: f64,
    pub detected_at: Option<f64>,
    pub delay_s: Option<f64>,
}

/// One `PRE_ALERT` or ALERT with what started it (spec 13, ADR 0114).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct AlertEntry {
    pub t: f64,
    pub state: String,
    pub reason: String,
    /// Outside every labelled incident (plus the grace time).
    pub false_alert: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct SessionReport {
    pub name: String,
    pub rider_hours: f64,
    pub prealerts: Vec<f64>,
    pub alerts: Vec<f64>,
    pub false_prealerts: usize,
    pub false_alerts: usize,
    pub incidents: Vec<IncidentResult>,
    pub transitions: Vec<(f64, String, String, String)>,
    /// Every `PRE_ALERT` and ALERT with its reason, matched against labels.
    pub alert_list: Vec<AlertEntry>,
    /// False ALERTs per reason, so each detector can be tuned on its own.
    pub false_alerts_by_reason: BTreeMap<String, usize>,
}

fn in_any(t: f64, spans: &[&Label], grace: f64) -> bool {
    spans.iter().any(|l| t >= l.start && t <= l.end + grace)
}

/// Replays one session through `TagApp`.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::too_many_lines,
    reason = "one pass over the session, then matching against labels; ticks are sorted, so t - t0 is non-negative; fix fields are scaled to the protocol's integer units, and speed is clamped at zero"
)]
pub fn replay_session(
    name: &str,
    samples: &[Sample],
    labels: &[Label],
    o: &ReplayOpts,
) -> SessionReport {
    let ticks = resample_1hz(samples, o.max_gap_s);
    let mut cfg = TagConfig::new(1, o.profile);
    cfg.params = o.params;
    // Launch zones where the rider went ashore (labels stand in for the
    // deployment's provisioned zones).
    for l in labels.iter().filter(|l| l.label == "ashore") {
        if let Some(p) = ticks
            .iter()
            .find(|tk| tk.t as f64 >= l.start)
            .and_then(|tk| tk.fix)
        {
            cfg.add_zone(Circle::new(p.0, p.1, o.zone_radius_m));
        }
    }
    let Ok(mut app) = TagApp::new(cfg, Keys::derive(&[0; 16]), 0) else {
        return SessionReport {
            name: name.into(),
            ..Default::default()
        };
    };
    let mut r = rng::stream(1, 13);
    let mut rep = SessionReport {
        name: name.into(),
        ..Default::default()
    };
    let t0 = ticks.first().map_or(0, |t| t.t);
    let ashore: Vec<&Label> = labels.iter().filter(|l| l.label == "ashore").collect();
    let incidents: Vec<&Label> = labels.iter().filter(|l| l.label == "incident").collect();
    let mut out = ActionBuf::new();
    for tk in &ticks {
        let now = Instant::from_millis(((tk.t - t0) as u64) * 1000);
        let ev = match tk.fix {
            Some((lat, lon, speed, course)) => Event::Fix(Fix {
                lat_e7: (lat * 1e7).round() as i32,
                lon_e7: (lon * 1e7).round() as i32,
                h_acc_mm: 3000,
                speed_mmps: (speed.max(0.0) * 1000.0) as u32,
                speed_acc_mmps: 300,
                course_e5: (course * 1e5) as i32,
            }),
            None => Event::NoFix,
        };
        out.clear();
        crate::world::check_handled(app.handle(now, ev, &mut r, &mut out));
        for a in &out {
            if let Action::StateChanged { from, to, cause } = a {
                let t = tk.t as f64;
                rep.transitions.push((
                    t,
                    from.name().into(),
                    to.name().into(),
                    format!("{cause:?}"),
                ));
                match to {
                    State::PreAlert => rep.prealerts.push(t),
                    State::Alert => rep.alerts.push(t),
                    _ => {}
                }
                if matches!(to, State::PreAlert | State::Alert) {
                    rep.alert_list.push(AlertEntry {
                        t,
                        state: to.name().into(),
                        reason: app.machine().reason().name().into(),
                        false_alert: !in_any(t, &incidents, o.grace_s),
                    });
                }
            }
        }
        if !in_any(tk.t as f64, &ashore, 0.0) {
            rep.rider_hours += 1.0 / 3600.0;
        }
    }
    rep.false_prealerts = rep
        .prealerts
        .iter()
        .filter(|t| !in_any(**t, &incidents, o.grace_s))
        .count();
    rep.false_alerts = rep
        .alerts
        .iter()
        .filter(|t| !in_any(**t, &incidents, o.grace_s))
        .count();
    for e in rep
        .alert_list
        .iter()
        .filter(|e| e.false_alert && e.state == "ALERT")
    {
        *rep.false_alerts_by_reason
            .entry(e.reason.clone())
            .or_default() += 1;
    }
    for l in incidents {
        let det = rep
            .alerts
            .iter()
            .copied()
            .find(|t| *t >= l.start && *t <= l.end + o.grace_s);
        rep.incidents.push(IncidentResult {
            start: l.start,
            end: l.end,
            detected_at: det,
            delay_s: det.map(|d| d - l.start),
        });
    }
    rep
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct ReplaySummary {
    pub sessions: usize,
    pub rider_hours: f64,
    pub prealerts_per_rider_hour: f64,
    pub alerts_per_rider_hour: f64,
    pub false_prealerts_per_rider_hour: f64,
    pub false_alerts_per_rider_hour: f64,
    pub incidents: usize,
    pub missed_incidents: usize,
    pub delay_p50_s: Option<f64>,
    pub delay_p95_s: Option<f64>,
    pub delay_max_s: Option<f64>,
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "percentile rank from p in [0, 1], clamped to the sample range"
)]
pub fn summarize(reports: &[SessionReport]) -> ReplaySummary {
    let rh: f64 = reports.iter().map(|r| r.rider_hours).sum();
    let per = |n: usize| if rh > 0.0 { n as f64 / rh } else { 0.0 };
    let mut delays: Vec<f64> = reports
        .iter()
        .flat_map(|r| &r.incidents)
        .filter_map(|i| i.delay_s)
        .collect();
    delays.sort_by(f64::total_cmp);
    let pct = |p: f64| -> Option<f64> {
        (!delays.is_empty())
            .then(|| delays[((p * delays.len() as f64).ceil() as usize).clamp(1, delays.len()) - 1])
    };
    let incidents: usize = reports.iter().map(|r| r.incidents.len()).sum();
    ReplaySummary {
        sessions: reports.len(),
        rider_hours: rh,
        prealerts_per_rider_hour: per(reports.iter().map(|r| r.prealerts.len()).sum()),
        alerts_per_rider_hour: per(reports.iter().map(|r| r.alerts.len()).sum()),
        false_prealerts_per_rider_hour: per(reports.iter().map(|r| r.false_prealerts).sum()),
        false_alerts_per_rider_hour: per(reports.iter().map(|r| r.false_alerts).sum()),
        incidents,
        missed_incidents: reports
            .iter()
            .flat_map(|r| &r.incidents)
            .filter(|i| i.detected_at.is_none())
            .count(),
        delay_p50_s: pct(0.5),
        delay_p95_s: pct(0.95),
        delay_max_s: delays.last().copied(),
    }
}

/// A session on disk: track file plus its label file (same stem, `.csv`).
#[derive(Clone, Debug)]
pub struct SessionFiles {
    pub name: String,
    pub track: PathBuf,
    pub labels: Option<PathBuf>,
}

/// Pairs each track in `tracks` with its label file, if any.
///
/// # Errors
///
/// Fails when the `tracks` directory cannot be read.
pub fn discover(tracks: &Path, labels: Option<&Path>) -> Result<Vec<SessionFiles>, String> {
    let mut v = Vec::new();
    let rd = std::fs::read_dir(tracks).map_err(|e| format!("{}: {e}", tracks.display()))?;
    let mut paths: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    for p in paths {
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext != "gpx" && ext != "fit" {
            continue;
        }
        let stem = p
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("session")
            .to_string();
        let l = labels
            .map(|d| d.join(format!("{stem}.csv")))
            .filter(|p| p.exists());
        v.push(SessionFiles {
            name: stem,
            track: p,
            labels: l,
        });
    }
    Ok(v)
}

pub struct Loaded {
    pub name: String,
    pub samples: Vec<Sample>,
    pub labels: Vec<Label>,
}

/// Loads every session's track and labels.
///
/// # Errors
///
/// Fails when a track or a label file cannot be read or parsed.
pub fn load_all(files: &[SessionFiles]) -> Result<Vec<Loaded>, String> {
    files
        .iter()
        .map(|f| {
            let samples = load_track(&f.track)?;
            let labels = match &f.labels {
                Some(p) => load_labels(&std::fs::read_to_string(p).map_err(|e| e.to_string())?)?,
                None => Vec::new(),
            };
            Ok(Loaded {
                name: f.name.clone(),
                samples,
                labels,
            })
        })
        .collect()
}

#[must_use]
pub fn run(sessions: &[Loaded], o: &ReplayOpts) -> Vec<SessionReport> {
    sessions
        .iter()
        .map(|s| replay_session(&s.name, &s.samples, &s.labels, o))
        .collect()
}

/// Parameter sweep: the cartesian product of `grid` (parameter → values)
/// to CSV, one row per combination, for a Pareto plot of false ALERTs per
/// rider-hour against detection delay (spec 13).
///
/// # Errors
///
/// Fails when a grid parameter is not a known parameter.
pub fn sweep(
    sessions: &[Loaded],
    base: &ReplayOpts,
    grid: &BTreeMap<String, Vec<toml::Value>>,
) -> Result<String, String> {
    let keys: Vec<&String> = grid.keys().collect();
    let mut csv = String::new();
    for k in &keys {
        let _ = write!(csv, "{k},");
    }
    csv.push_str("rider_hours,prealerts_per_rh,alerts_per_rh,false_alerts_per_rh,incidents,missed,delay_p50_s,delay_p95_s\n");
    let mut idx = vec![0usize; keys.len()];
    loop {
        let mut over = toml::Table::new();
        for (i, k) in keys.iter().enumerate() {
            over.insert((*k).clone(), grid[*k][idx[i]].clone());
        }
        let mut o = base.clone();
        o.params = params_with_overrides(base.profile, &over)?;
        let s = summarize(&run(sessions, &o));
        for (i, k) in keys.iter().enumerate() {
            let _ = write!(csv, "{},", grid[*k][idx[i]]);
        }
        let f = |x: Option<f64>| x.map_or(String::new(), |v| format!("{v:.1}"));
        let _ = writeln!(
            csv,
            "{:.3},{:.4},{:.4},{:.4},{},{},{},{}",
            s.rider_hours,
            s.prealerts_per_rider_hour,
            s.alerts_per_rider_hour,
            s.false_alerts_per_rider_hour,
            s.incidents,
            s.missed_incidents,
            f(s.delay_p50_s),
            f(s.delay_p95_s)
        );
        // Next combination.
        let mut i = 0;
        loop {
            if i == keys.len() {
                return Ok(csv);
            }
            idx[i] += 1;
            if idx[i] < grid[keys[i]].len() {
                break;
            }
            idx[i] = 0;
            i += 1;
        }
    }
}

// ------------------------------------------------------------ synthetic data

/// Writes a GPX file from 1 Hz samples.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "sample times in ms since the epoch fit i64"
)]
pub fn write_gpx(samples: &[Sample]) -> String {
    let mut s = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<gpx version=\"1.0\" creator=\"beacon-sim synthetic\">\n<trk><name>synthetic</name><trkseg>\n",
    );
    for p in samples {
        let t = DateTime::<Utc>::from_timestamp_millis((p.t * 1000.0) as i64).unwrap_or_default();
        let _ = write!(
            s,
            "<trkpt lat=\"{:.7}\" lon=\"{:.7}\"><time>{}</time>",
            p.lat,
            p.lon,
            t.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
        );
        if let Some(v) = p.speed {
            let _ = write!(s, "<speed>{v:.2}</speed>");
        }
        s.push_str("</trkpt>\n");
    }
    s.push_str("</trkseg></trk>\n</gpx>\n");
    s
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "times in ms since the epoch fit i64"
)]
fn iso(t: f64) -> String {
    DateTime::<Utc>::from_timestamp_millis((t * 1000.0) as i64)
        .unwrap_or_default()
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

#[must_use]
pub fn write_labels(labels: &[Label]) -> String {
    let mut s = String::from("start_iso,end_iso,label\n");
    for l in labels {
        let _ = writeln!(s, "{},{},{}", iso(l.start), iso(l.end), l.label);
    }
    s
}

/// Synthetic incident generator (spec 13 "No data yet?"): one rider per
/// session using the simulator's rider model, with optional crash or wind
/// drop, written as GPX plus a label CSV.
///
/// # Errors
///
/// Fails when `out` or a session file cannot be written.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::many_single_char_names,
    reason = "duration_s is a positive session length in seconds; n, k, s and t are the session count, session, second and time"
)]
pub fn generate_sessions(
    out: &Path,
    n: usize,
    seed: u64,
    duration_s: f64,
    profile: SportProfile,
) -> Result<(), String> {
    use crate::geo::{Polygon, Proj};
    use crate::rider::{Activity, Env, Rider};
    use crate::scenario::{Behaviour, repo_root};

    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let origin = LatLon::new(46.15, 9.35);
    let proj = Proj::new(origin);
    let water_text =
        std::fs::read_to_string(repo_root().join("scenarios/upper-como/water.geojson"))
            .map_err(|e| e.to_string())?;
    let water = Polygon::from_geojson(&water_text, &proj)?;
    // The launch zone of scenarios/upper-como/spot.placeholder.toml.
    let home = proj.to_xy(LatLon::new(46.149_109, 9.333_255));
    let b = Behaviour::default();
    let t_base = 1_780_300_800.0; // 2026-06-01T08:00:00Z
    for k in 0..n {
        let mut r = rng::stream(seed, 9000 + k as u64);
        let session_end = Some(duration_s * rng::range(&mut r, [0.75, 0.9]));
        let mut rider = Rider::new(
            1,
            profile,
            home,
            70.0,
            30.0,
            session_end,
            rng::stream(seed, 9500 + k as u64),
            &b,
        );
        let incident = match k % 3 {
            0 => None,
            1 => Some(("crash", rng::range(&mut r, [900.0, duration_s * 0.5]))),
            _ => Some(("wind_drop", rng::range(&mut r, [900.0, duration_s * 0.5]))),
        };
        let env = Env {
            water: Some(&water),
            centroid: water.centroid(),
            wind_from: 200.0,
            b: &b,
        };
        let t0 = t_base + 86_400.0 * k as f64;
        let mut samples = Vec::new();
        let mut labels: Vec<Label> = Vec::new();
        for s in 0..duration_s as u64 {
            let t = s as f64;
            if let Some((kind, at)) = incident
                && (t - at).abs() < 0.5
            {
                match kind {
                    "crash" => rider.crash(t, &b, None),
                    _ => rider.wind_drop(t, &b),
                }
            }
            rider.step(t, 1.0, &env);
            let label = match rider.activity {
                Activity::Ashore => "ashore",
                Activity::Fallen { .. } => "fall",
                Activity::Resting { .. } => "rest",
                Activity::Relaunching { .. } => "relaunch",
                Activity::Crashed
                | Activity::Sos
                | Activity::Drifting { .. }
                | Activity::Decelerating { .. } => "incident",
                _ => "riding",
            };
            let abs = t0 + t;
            match labels.last_mut() {
                Some(l) if l.label == label => l.end = abs,
                _ => labels.push(Label {
                    start: abs,
                    end: abs,
                    label: label.into(),
                }),
            }
            if rider.submerged(t) {
                continue; // a watch under water records nothing
            }
            let p = (
                rider.pos.0 + rng::normal(&mut r, 0.0, 2.0),
                rider.pos.1 + rng::normal(&mut r, 0.0, 2.0),
            );
            let ll = proj.to_latlon(p);
            let v = (rider.speed + rng::normal(&mut r, 0.0, 0.15)).max(0.0);
            samples.push(Sample {
                t: abs,
                lat: ll.lat,
                lon: ll.lon,
                speed: Some(v),
            });
        }
        let name = format!("synthetic-{k:03}");
        std::fs::write(out.join(format!("{name}.gpx")), write_gpx(&samples))
            .map_err(|e| e.to_string())?;
        std::fs::write(out.join(format!("{name}.csv")), write_labels(&labels))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpx_round_trip_and_resample() {
        let s: Vec<Sample> = (0..10)
            .map(|i| Sample {
                t: 1_780_300_800.0 + f64::from(i) * 2.0,
                lat: 46.15 + f64::from(i) * 1e-5,
                lon: 9.35,
                speed: Some(1.0),
            })
            .collect();
        let back = load_gpx(&write_gpx(&s)).unwrap();
        assert_eq!(back.len(), 10);
        assert!((back[3].lat - s[3].lat).abs() < 1e-7);
        let ticks = resample_1hz(&back, 5.0);
        assert_eq!(ticks.len(), 19);
        assert!(ticks.iter().all(|t| t.fix.is_some()));
        // A 20 s hole becomes no-fix seconds.
        let mut gap = s.clone();
        gap[5].t += 20.0;
        for g in gap.iter_mut().skip(6) {
            g.t += 20.0;
        }
        let ticks = resample_1hz(&gap, 5.0);
        assert!(ticks.iter().filter(|t| t.fix.is_none()).count() >= 18);
    }

    #[test]
    fn gpx_speed_from_garmin_extension_or_positions() {
        let text = r#"<gpx xmlns:gpxtpx="http://www.garmin.com/xmlschemas/TrackPointExtension/v2"><trk><trkseg>
<trkpt lat="46.0" lon="9.0"><time>2026-06-01T10:00:00Z</time><extensions><gpxtpx:TrackPointExtension><gpxtpx:speed>7.5</gpxtpx:speed></gpxtpx:TrackPointExtension></extensions></trkpt>
<trkpt lat="46.0001" lon="9.0"><time>2026-06-01T10:00:01Z</time></trkpt>
</trkseg></trk></gpx>"#;
        let s = load_gpx(text).unwrap();
        assert_eq!(s[0].speed, Some(7.5));
        assert_eq!(s[1].speed, None);
        let ticks = resample_1hz(&s, 5.0);
        // Second sample has no speed: derived from positions (≈ 11.1 m/s).
        assert!(
            (ticks[1].fix.unwrap().2 - 11.1).abs() < 0.2,
            "{:?}",
            ticks[1]
        );
    }

    #[test]
    fn labels_parse() {
        let l = load_labels(
            "start_iso,end_iso,label\n2026-06-01T10:00:00Z,2026-06-01T10:05:00Z,rest\n",
        )
        .unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].end - l[0].start, 300.0);
        assert!(load_labels("garbage").is_err());
    }

    #[test]
    fn param_overrides() {
        let mut t = toml::Table::new();
        t.insert("t_prealert".into(), toml::Value::Integer(120_000));
        let p = params_with_overrides(SportProfile::Kite, &t).unwrap();
        assert_eq!(p.t_prealert.as_secs(), 120);
        assert_eq!(p.g_impact, 8, "kite base kept");
        t.insert("bogus".into(), toml::Value::Integer(1));
        assert!(params_with_overrides(SportProfile::Wing, &t).is_err());
    }

    /// Minimal FIT writer for tests: file header, one definition and N
    /// `record` data messages (timestamp, `position_lat/long`, speed), CRCs.
    fn fit_file(points: &[(u32, i32, i32, u16)]) -> Vec<u8> {
        fn crc(mut c: u16, b: u8) -> u16 {
            const T: [u16; 16] = [
                0x0000, 0xCC01, 0xD801, 0x1400, 0xF001, 0x3C00, 0x2800, 0xE401, 0xA001, 0x6C00,
                0x7800, 0xB401, 0x5000, 0x9C01, 0x8801, 0x4400,
            ];
            let mut tmp = T[(c & 0xF) as usize];
            c = (c >> 4) & 0x0FFF;
            c = c ^ tmp ^ T[(b & 0xF) as usize];
            tmp = T[(c & 0xF) as usize];
            c = (c >> 4) & 0x0FFF;
            c ^ tmp ^ T[((b >> 4) & 0xF) as usize]
        }
        let mut data = Vec::new();
        // Definition: local 0, little endian, global 20 (record), 4 fields.
        data.extend_from_slice(&[0x40, 0, 0, 20, 0, 4]);
        data.extend_from_slice(&[253, 4, 0x86, 0, 4, 0x85, 1, 4, 0x85, 6, 2, 0x84]);
        for &(ts, lat, lon, spd) in points {
            data.push(0x00);
            data.extend_from_slice(&ts.to_le_bytes());
            data.extend_from_slice(&lat.to_le_bytes());
            data.extend_from_slice(&lon.to_le_bytes());
            data.extend_from_slice(&spd.to_le_bytes());
        }
        let mut f = vec![14u8, 0x20];
        f.extend_from_slice(&2132u16.to_le_bytes());
        f.extend_from_slice(&u32::try_from(data.len()).unwrap().to_le_bytes());
        f.extend_from_slice(b".FIT");
        let hc = f.iter().fold(0u16, |c, b| crc(c, *b));
        f.extend_from_slice(&hc.to_le_bytes());
        f.extend_from_slice(&data);
        let fc = f.iter().fold(0u16, |c, b| crc(c, *b));
        f.extend_from_slice(&fc.to_le_bytes());
        f
    }

    #[test]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "test FIT writer: record lengths and semicircles fit their fields"
    )]
    fn fit_records_import() {
        let semi = |deg: f64| (deg * 2f64.powi(31) / 180.0) as i32;
        let pts: Vec<(u32, i32, i32, u16)> = (0..5)
            .map(|i| {
                (
                    1_100_000_000 + i,
                    semi(46.15 + f64::from(i) * 1e-4),
                    semi(9.35),
                    8500,
                )
            })
            .collect();
        let s = load_fit(&fit_file(&pts)).unwrap();
        assert_eq!(s.len(), 5);
        assert!(
            (s[0].lat - 46.15).abs() < 1e-6 && (s[0].lon - 9.35).abs() < 1e-6,
            "{:?}",
            s[0]
        );
        assert!((s[0].speed.unwrap() - 8.5).abs() < 1e-6, "{:?}", s[0].speed);
        assert_eq!(s[1].t - s[0].t, 1.0);
    }

    #[test]
    fn synthetic_sessions_replay_end_to_end() {
        let dir = tempfile::tempdir().unwrap();
        generate_sessions(dir.path(), 6, 5, 3600.0, SportProfile::Wing).unwrap();
        let files = discover(dir.path(), Some(dir.path())).unwrap();
        assert_eq!(files.len(), 6);
        assert!(files.iter().all(|f| f.labels.is_some()));
        let sessions = load_all(&files).unwrap();
        let reports = run(&sessions, &ReplayOpts::new(SportProfile::Wing));
        let s = summarize(&reports);
        assert_eq!(s.incidents, 4, "sessions 1, 2, 4, 5 have an incident");
        assert_eq!(s.missed_incidents, 0, "{reports:#?}");
        assert!(s.rider_hours > 3.0);
        // Detection within T_prealert + T_cancel + slack for a crash or drop.
        assert!(s.delay_max_s.unwrap() < 900.0, "{s:?}");
        // Every alert names what started it (ADR 0114): the synthetic
        // incidents are stops and crashes, never a manual SOS.
        let listed: Vec<&AlertEntry> = reports.iter().flat_map(|r| &r.alert_list).collect();
        assert_ne!(listed.len(), 0);
        assert_eq!(
            listed.iter().filter(|e| e.state == "ALERT").count(),
            reports.iter().map(|r| r.alerts.len()).sum::<usize>()
        );
        assert!(
            listed
                .iter()
                .all(|e| ["stopped_timeout", "impact"].contains(&e.reason.as_str())),
            "{listed:?}"
        );
        let false_alerts: usize = reports.iter().map(|r| r.false_alerts).sum();
        let by_reason: usize = reports
            .iter()
            .flat_map(|r| r.false_alerts_by_reason.values())
            .sum();
        assert_eq!(by_reason, false_alerts);
        // Sweep produces one row per combination plus the header.
        let mut grid = BTreeMap::new();
        grid.insert(
            "t_prealert".to_string(),
            vec![toml::Value::Integer(180_000), toml::Value::Integer(300_000)],
        );
        let csv = sweep(&sessions, &ReplayOpts::new(SportProfile::Wing), &grid).unwrap();
        assert_eq!(csv.lines().count(), 3, "{csv}");
    }
}

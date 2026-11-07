//! The nightly spec 16 gate (`sim regress`) on the committed regression
//! scenarios: it passes as committed, and every gating row fails when its
//! scenario is broken on purpose (ADR 0013, ADR 0060).

use std::path::Path;

use beacon_sim::regress::{self, Check};
use beacon_sim::scenario::repo_root;

const ROWS: [(&str, bool); 24] = [
    ("position_fresh_30s", true),
    ("station_delivery_ratio", false),
    ("babbling_tag_position_fresh_30s", false),
    ("sos_detection_15s", true),
    ("seen_round_trip_30s", true),
    ("sos_detection_15s_submerged", false),
    ("seen_round_trip_30s_submerged", false),
    ("lost_contact_false_alarms", true),
    ("virtual_rib_reaches_target", true),
    ("relay_detection_30s", true),
    ("relay_seen_60s", true),
    ("relay_frames_two_relayers", false),
    ("relay_airtime_share", false),
    ("relay_mass_position_fresh_30s", true),
    ("no_relay_without_distress", true),
    ("two_stations_all_answer_seen_30s", false),
    ("two_stations_all_answer_seen_p99_s", false),
    ("two_stations_all_answer_seen_lost", false),
    ("two_stations_slots_seen_30s", false),
    ("two_stations_slots_seen_p99_s", false),
    ("two_stations_slots_seen_lost", false),
    ("two_stations_areas_seen_30s", true),
    ("two_stations_areas_seen_p99_s", false),
    ("two_stations_areas_seen_lost", true),
];

/// Copies the regression scenarios into `dir`, shortened so the debug-build
/// test stays fast, applying `edit` to each file's TOML. The water polygon
/// path is made absolute so it still resolves.
fn copy_scenarios(dir: &Path, edit: impl Fn(&str, &mut toml::Table)) {
    let src = regress::scenario_dir();
    let water = repo_root().join("scenarios/upper-como/water.geojson");
    for e in std::fs::read_dir(&src).unwrap().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let mut t: toml::Table = std::fs::read_to_string(e.path()).unwrap().parse().unwrap();
        t["spot"]["water_polygon"] = water.display().to_string().into();
        if t["spot"].get("areas").is_some() {
            let areas = repo_root().join("scenarios/two-stations/spot.geojson");
            t["spot"]["areas"] = areas.display().to_string().into();
        }
        // The crash is at 300 s; the RIB needs a few minutes to get there.
        let duration: i64 = if name == "crash-dispatch.toml" {
            1200
        } else {
            900
        };
        if t["duration_s"].as_integer().unwrap() > duration {
            t["duration_s"] = duration.into();
        }
        edit(&name, &mut t);
        std::fs::write(dir.join(&name), toml::to_string(&t).unwrap()).unwrap();
    }
}

fn shape(checks: &[Check]) {
    let got: Vec<(&str, bool)> = checks.iter().map(|c| (c.name, c.gating)).collect();
    assert_eq!(got, ROWS);
    for c in checks {
        assert_eq!(c.runs, 2, "{c:?}");
        assert!(c.value.is_some(), "{c:?}");
    }
}

fn line<'a>(report: &'a str, name: &str) -> &'a str {
    report.lines().find(|l| l.contains(name)).unwrap()
}

#[test]
fn the_gate_passes_on_the_committed_scenarios() {
    // Seeded runs are deterministic, so two runs per row cannot flake.
    let dir = tempfile::tempdir().unwrap();
    copy_scenarios(dir.path(), |_, _| {});
    let checks = regress::run_all(dir.path(), 0.001, 4).unwrap();
    shape(&checks);
    let report = regress::report(&checks);
    for c in &checks {
        assert!(c.pass, "{report}");
    }
    assert!(line(&report, "station_delivery_ratio").starts_with("INFO"));
    assert!(line(&report, "sos_detection_15s_submerged").starts_with("INFO"));
    assert!(line(&report, "position_fresh_30s").starts_with("PASS"));
}

#[test]
fn every_gating_row_fails_when_its_scenario_breaks() {
    let dir = tempfile::tempdir().unwrap();
    copy_scenarios(dir.path(), |name, t| match name {
        // Beacons every 60 s: the station's view goes stale (ADR 0013).
        "delivery-30-riders.toml" => {
            t.insert(
                "tag".into(),
                toml::toml! { interval_s = [60.0, 60.0, 60.0, 60.0, 60.0, 60.0] }.into(),
            );
        }
        // Path loss so steep that nothing reaches the station or the tag.
        // two-stations: no SEEN gets through and none collides, so the
        // comparison loses its premise.
        "sos-los.toml" | "two-stations.toml" => {
            t.insert("channel".into(), toml::toml! { n = 5.0 }.into());
        }
        // A 20 s lost-contact timer fires on ordinary frame loss, and an
        // SOS out of station range brings relays to the baseline.
        "baseline-no-incidents.toml" => {
            t.insert(
                "station_rules".into(),
                toml::toml! { lost_contact_watch_s = 20.0 }.into(),
            );
            t["station"][0].as_table_mut().unwrap().insert(
                "blocked_riders".into(),
                toml::toml! { v = [3] }["v"].clone(),
            );
            t.insert(
                "events".into(),
                toml::toml! { v = [{ at_s = 300, kind = "sos", rider = 3 }] }["v"].clone(),
            );
        }
        // Tags never hear each other: nothing relays the SOS.
        "relay-out-of-range.toml" => {
            t.insert(
                "channel".into(),
                toml::toml! { relay_link_max_m = 0.0 }.into(),
            );
        }
        // Beacons every 60 s leave the station's view stale.
        "relay-mass-event.toml" => {
            t.insert(
                "tag".into(),
                toml::toml! { interval_s = [60.0, 60.0, 60.0, 60.0, 5.0, 5.0] }.into(),
            );
        }
        // A RIB too slow to reach the crashed rider in time.
        "crash-dispatch.toml" => {
            t["rib"][0]["speed_mps"] = 0.05.into();
        }
        _ => {}
    });
    // Through the real `sim regress`, as the nightly job runs it: exit 1,
    // the report on stdout, every check in the JSON file.
    let json = dir.path().join("regress.json");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_sim"))
        .args(["regress", "--scale", "0.001", "--threads", "4", "--dir"])
        .arg(dir.path())
        .arg("--json")
        .arg(&json)
        .output()
        .unwrap();
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("regression thresholds not met"), "{stderr}");
    let report = String::from_utf8_lossy(&out.stdout);
    let checks: Vec<serde_json::Value> =
        serde_json::from_slice(&std::fs::read(&json).unwrap()).unwrap();
    assert_eq!(checks.len(), ROWS.len());
    for (c, (name, gating)) in checks.iter().zip(ROWS) {
        assert_eq!(
            (c["name"].as_str(), c["gating"].as_bool()),
            (Some(name), Some(gating))
        );
        assert_eq!(c["runs"], 2);
        // Report-only rows always pass; every gating row fails.
        assert_eq!(c["pass"].as_bool(), Some(!gating), "{report}");
        let tag = if gating { "FAIL" } else { "INFO" };
        assert!(line(&report, name).starts_with(tag), "{report}");
    }
}

#[test]
fn a_missing_scenario_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let e = regress::run_all(dir.path(), 0.001, 1).unwrap_err();
    assert!(e.contains("delivery-30-riders.toml"), "{e}");
}

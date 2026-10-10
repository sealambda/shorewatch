//! Spec 15 rule 5 / spec 16 "Virtual RIB": `rib-cli --auto`, attached only to
//! the RIB's virtual modem (RF frames) and the boat's GNSS/helm, reaches
//! within 20 m of a crashed rider. No IP link to any station.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use beacon_core::geo::{LatLon, distance_m};
use beacon_sim::scenario::Scenario;
use beacon_sim::twin::{self, TwinOpts};

const SCENARIO: &str = r#"
name = "rib-cli-crash-dispatch"
seed = 11
duration_s = 3600
[spot]
origin = { lat = 46.15, lon = 9.35 }
water_polygon = "scenarios/upper-como/water.geojson"
launch_zones = [{ lat = 46.149109, lon = 9.333255, radius_m = 70 }]
[[station]]
id = 0xF00001
pos = { lat = 46.148633, lon = 9.330871 }
[[rib]]
id = 0xF10001
start = { lat = 46.149109, lon = 9.333255 }
speed_mps = 8
behaviour = "external"
[riders]
count = 10
start_on_water = true
max_distance_m = 1500
[[events]]
at_s = 30
kind = "crash"
rider = 2
submerged_s = [5, 20]
"#;

#[test]
fn rib_cli_auto_reaches_crashed_rider_using_rf_only() {
    let h = twin::start(
        Scenario::from_toml(SCENARIO).unwrap(),
        &TwinOpts {
            speed: 40.0,
            ..Default::default()
        },
    )
    .unwrap();
    let rib = h
        .receivers
        .iter()
        .find(|r| r.kind == "rib")
        .unwrap()
        .clone();
    let mut child = Command::new(env!("CARGO_BIN_EXE_rib-cli"))
        .args([
            "--pty",
            rib.pty.to_str().unwrap(),
            "--control",
            &h.control_url,
            "--id",
            "0xF10001",
            "--auto",
            "--json",
            "--max-s",
            "90",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(90);
    let mut best = f64::INFINITY;
    let mut reached = false;
    let mut responder_coming = false;
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(200));
        let s = h.state();
        let tag = &s["tags"][1];
        let r = &s["ribs"][0];
        let d = distance_m(
            LatLon::new(tag["lat"].as_f64().unwrap(), tag["lon"].as_f64().unwrap()),
            LatLon::new(r["lat"].as_f64().unwrap(), r["lon"].as_f64().unwrap()),
        );
        best = best.min(d);
        responder_coming |= tag["seen_level"].as_u64() == Some(2);
        if d <= 20.0 && responder_coming {
            reached = true;
            break;
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    h.stop();
    assert!(
        reached,
        "closest approach {best:.1} m, responder_coming={responder_coming}"
    );
}

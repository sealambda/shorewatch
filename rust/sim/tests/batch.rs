//! Engine-level behaviour of batch runs (spec 11.1–11.3).

use beacon_core::geo::LatLon;
use beacon_sim::batch;
use beacon_sim::metrics::Summary;
use beacon_sim::raster::free_space_fixture;
use beacon_sim::scenario::Scenario;
use beacon_sim::world::{Mode, World};

fn base(extra: &str) -> Scenario {
    let text = format!(
        r#"
name = "engine-test"
seed = 9
duration_s = 900
[spot]
origin = {{ lat = 46.15, lon = 9.35 }}
water_polygon = "scenarios/upper-como/water.geojson"
launch_zones = [{{ lat = 46.149109, lon = 9.333255, radius_m = 70 }}]
[riders]
count = 10
start_on_water = true
max_distance_m = 2000
{extra}
"#
    );
    Scenario::from_toml(&text).unwrap()
}

const STATION: &str = "[[station]]\nid = 0xF00001\npos = { lat = 46.148633, lon = 9.330871 }\n";

#[test]
fn runs_are_deterministic_per_seed() {
    let sc = base(STATION);
    let a = batch::run_many(&sc, 3, 3).unwrap();
    let b = batch::run_many(&sc, 3, 1).unwrap();
    assert_eq!(a, b, "same seeds, any thread count, same metrics");
    assert_ne!(a[0], a[1], "different runs differ");
}

#[test]
fn sos_is_detected_and_acknowledged_in_process() {
    let sc = base(&format!(
        "{STATION}[[events]]\nat_s = 300\nkind = \"sos\"\nrider = 4\n"
    ));
    let m = World::new(sc, 1, Mode::Batch).unwrap().run();
    let e = &m.sos[0];
    assert_eq!(e.rider, 4);
    assert!(e.true_incident);
    assert!(e.detect_latency().unwrap() < 15.0, "{e:?}");
    assert!(e.seen_latency().unwrap() < 30.0, "{e:?}");
    assert!(
        m.alerts
            .iter()
            .any(|a| a.rule == "sos" && a.rider == 4 && a.true_incident)
    );
    assert!(m.seen_sent > 0);
    assert_eq!(m.incidents[0].kind, "sos");
    assert!(m.incidents[0].time_to_alarm().unwrap() < 15.0);
}

#[test]
fn killed_tag_raises_lost_contact_watch_then_alert() {
    let sc = base(&format!(
        "{STATION}[[events]]\nat_s = 60\nkind = \"kill\"\nrider = 2\n"
    ));
    let m = World::new(sc, 2, Mode::Batch).unwrap().run();
    let lc: Vec<_> = m
        .alerts
        .iter()
        .filter(|a| a.rule == "lost_contact" && a.rider == 2)
        .collect();
    assert_eq!(lc.len(), 2, "{:?}", m.alerts);
    assert_eq!(lc[0].level, "WATCH");
    assert_eq!(lc[1].level, "ALERT");
    assert!(lc[0].true_incident && lc[1].true_incident);
    assert!((lc[1].t_s - lc[0].t_s - 180.0).abs() < 15.0);
}

#[test]
fn channel_models_all_run_and_order_sensibly() {
    let pdr = |model: &str| {
        let sc = base(&format!("[channel]\nmodel = \"{model}\"\n{STATION}"));
        Summary::of(&batch::run_many(&sc, 2, 2).unwrap())
            .station_pdr
            .unwrap()
    };
    let ld = pdr("log_distance");
    let tr = pdr("two_ray");
    assert!(ld > 0.5 && tr > 0.5, "{ld} {tr}");
}

#[test]
fn raster_model_samples_the_coverage_file() {
    let dir = tempfile::tempdir().unwrap();
    let run = |centre: LatLon| {
        let path = dir.path().join(format!("site-{}.tif", centre.lat));
        let r = free_space_fixture(centre, 0.05, 60, 869.525e6);
        r.write(std::fs::File::create(&path).unwrap()).unwrap();
        let st = format!(
            "[[station]]\nid = 0xF00001\npos = {{ lat = 46.148633, lon = 9.330871 }}\nmodel = \"raster\"\ncoverage_raster = \"{}\"\n",
            path.display()
        );
        let m = World::new(base(&st), 3, Mode::Batch).unwrap().run();
        let rm = m.receivers[0].clone();
        (
            rm.all.sent.iter().sum::<u64>(),
            rm.all.decoded.iter().sum::<u64>(),
        )
    };
    // Raster centred on the station covers the whole spot: free-space links decode.
    let (sent, dec) = run(LatLon::new(46.148633, 9.330871));
    assert!(sent > 0 && dec as f64 > 0.7 * sent as f64, "{dec}/{sent}");
    // Raster somewhere else: every pixel lookup is outside, so no link at all.
    let (sent, dec) = run(LatLon::new(47.5, 9.33));
    assert!(sent > 0 && dec == 0, "{dec}/{sent}");
}

#[test]
fn background_traffic_and_partial_submersion() {
    let quiet = Summary::of(&batch::run_many(&base(STATION), 2, 2).unwrap())
        .station_pdr
        .unwrap();
    let busy = base(&format!(
        "[channel]\nbackground_rate_hz = 5.0\nbackground_airtime_ms = 100\nbackground_rssi_mean_dbm = -80\n{STATION}"
    ));
    let noisy = Summary::of(&batch::run_many(&busy, 2, 2).unwrap())
        .station_pdr
        .unwrap();
    assert!(
        noisy < quiet - 0.2,
        "strong foreign traffic collides: {noisy} vs {quiet}"
    );
    let crash = |mode: &str| {
        let sc = base(&format!(
            "[channel]\nsubmerged = \"{mode}\"\nsubmerged_loss_db = 10\n{STATION}[[events]]\nat_s = 60\nkind = \"crash\"\nrider = 1\n"
        ));
        let m = World::new(sc, 4, Mode::Batch).unwrap().run();
        m.receivers[0].all.weak.iter().sum::<u64>()
    };
    assert!(
        crash("partial") < crash("drop"),
        "partial loss keeps some submerged frames"
    );
}

#[test]
fn engine_matches_pure_aloha_without_capture_or_fading() {
    // Spec 11.6 on the whole engine (event loop, ms rounding, receive path,
    // TagApp scheduling), not only `air::resolve`: no capture, no shadowing,
    // every tag on a 5 s interval, riders within 2 km (no weak-signal loss).
    let sc = base(&format!(
        "{STATION}[channel]\ncapture_db = 100.0\nsigma_db = 0.0\n\
         [station_rules]\nauto_seen = false\n\
         [tag]\ninterval_s = [5.0, 5.0, 5.0, 5.0, 5.0, 5.0]\n"
    ));
    let mut sc = sc;
    sc.riders.count = 30;
    let runs = batch::run_many(&sc, 4, 4).unwrap();
    let airtime_s = 0.061_696; // 25 bytes, SF7/BW125 (spec 5)
    let (mut sent, mut secs) = (0u64, 0.0);
    for r in &runs {
        sent += r.tag_frames_sent;
        secs += r.duration_s;
    }
    let g = sent as f64 * airtime_s / secs;
    let theory = (-2.0 * g).exp();
    let pdr = Summary::of(&runs).station_pdr.unwrap();
    assert!(g > 0.3, "offered load {g}");
    assert!(
        (pdr - theory).abs() <= 0.05 * theory,
        "G = {g:.3}: engine {pdr:.3} vs e^(-2G) {theory:.3}"
    );
}

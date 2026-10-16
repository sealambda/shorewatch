//! Engine-level behaviour of batch runs (spec 11.1–11.3).

use beacon_core::geo::LatLon;
use beacon_sim::batch;
use beacon_sim::metrics::Summary;
use beacon_sim::raster::free_space_fixture;
use beacon_sim::rider::{Activity, Condition};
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

fn ev(at: u64, kind: &str, rider: u32, extra: &str) -> String {
    format!("[[events]]\nat_s = {at}\nkind = \"{kind}\"\nrider = {rider}\n{extra}\n")
}

/// Lost-contact alerts for `rider` (a long submersion silences the tag).
fn lost_contact(m: &beacon_sim::metrics::RunMetrics, rider: u32) -> Vec<(f64, bool)> {
    m.alerts
        .iter()
        .filter(|a| a.rider == rider && a.rule == "lost_contact")
        .map(|a| (a.t_s, a.true_incident))
        .collect()
}

#[test]
fn a_cancelled_sos_ends_the_incident_and_later_alerts_are_false() {
    // ADR 0016. Rider 2: injected SOS, cancelled with a 10 s hold. Rider 3:
    // a manual SOS (hold 3 s), cancelled the same way. Both are then held
    // under water for 200 s, so the station loses contact with a rider who
    // is not in trouble: a false alert.
    let mut events = String::new();
    for e in [
        ev(60, "sos", 2, ""),
        ev(60, "press", 3, "press = \"hold3\""),
        ev(120, "press", 2, "press = \"hold10\""),
        ev(120, "press", 3, "press = \"hold10\""),
        ev(200, "submerge", 2, "duration_s = 200"),
        ev(200, "submerge", 3, "duration_s = 200"),
    ] {
        events.push_str(&e);
    }
    let m = World::new(base(&format!("{STATION}{events}")), 5, Mode::Batch)
        .unwrap()
        .run();
    for rider in [2, 3] {
        let sos = m
            .alerts
            .iter()
            .find(|a| a.rider == rider && a.rule == "sos")
            .unwrap();
        assert!(sos.true_incident && sos.t_s < 120.0, "{sos:?}");
        let lc = lost_contact(&m, rider);
        assert!(!lc.is_empty() && lc[0].0 > 300.0, "{lc:?}");
        assert!(lc.iter().all(|(_, truth)| !truth), "rider {rider}: {lc:?}");
    }
    // Only the injected SOS is an incident entry; it ended at the cancel.
    assert_eq!(m.incidents.len(), 1, "{:?}", m.incidents);
    let inc = &m.incidents[0];
    assert_eq!((inc.rider, inc.kind.as_str()), (2, "sos"));
    assert_eq!(inc.end_s, Some(120.0));
    assert_eq!(m.sos.len(), 2);
}

#[test]
fn a_cancelled_sos_rider_rides_on() {
    let sc = base(&format!(
        "{STATION}{}{}",
        ev(60, "sos", 2, ""),
        ev(120, "press", 2, "press = \"hold10\"")
    ));
    let mut w = World::new(sc, 5, Mode::Batch).unwrap();
    w.advance_to(100_000);
    assert!(w.tags[1].incident_since.is_some());
    w.advance_to(200_000);
    assert!(w.tags[1].incident_since.is_none());
    assert_eq!(w.tags[1].rider.activity, Activity::Riding);
    assert_eq!(w.tags[1].rider.condition, Condition::Normal);
}

#[test]
fn alerts_are_true_exactly_while_an_incident_is_open() {
    // A wind drop strands every rider; some drift ashore before the end and
    // their incidents end there (ADR 0016). Every alert must be labelled by
    // the incident intervals of its rider.
    let mut sc = base(&format!(
        "{STATION}[[events]]\nat_s = 60\nkind = \"wind_drop\"\n"
    ));
    sc.duration_s = 3600;
    let runs = batch::run_many(&sc, 2, 2).unwrap();
    let mut ended = 0;
    let mut false_after_end = 0;
    for m in &runs {
        for a in &m.alerts {
            let open = m
                .incidents
                .iter()
                .any(|i| i.rider == a.rider && i.t_s <= a.t_s && i.end_s.is_none_or(|e| a.t_s < e));
            assert_eq!(a.true_incident, open, "{a:?}");
            false_after_end += usize::from(!a.true_incident);
        }
        ended += m.incidents.iter().filter(|i| i.end_s.is_some()).count();
    }
    assert!(ended > 0, "some stranded riders reach the shore");
    assert!(false_after_end > 0, "and later pre-alert on the beach");
}

/// Both ADR 0016 options on: slow shadowing with time decorrelation, and
/// the preamble-lock capture rule.
const OPTIONS: &str = "[channel]\nslow_sigma_db = 4.0\nslow_decorr_m = 50.0\n\
                       slow_decorr_s = 120.0\ncapture = \"preamble_lock\"\n";

#[test]
fn channel_options_keep_runs_deterministic_for_any_thread_count() {
    let sc = base(&format!("{OPTIONS}{STATION}"));
    let a = batch::run_many(&sc, 3, 3).unwrap();
    assert_eq!(a, batch::run_many(&sc, 3, 1).unwrap());
    assert_ne!(
        a,
        batch::run_many(&base(STATION), 3, 3).unwrap(),
        "options act"
    );
}

#[test]
fn adding_a_listening_receiver_changes_no_other_link() {
    // ADR 0011, 0016: shadowing (fast and slow) and the lock replay depend
    // only on each link, so an idle RIB, which never transmits, leaves the
    // station's view, and so every metric, unchanged.
    const IDLE_RIB: &str = "[[rib]]\nid = 0xF10001\nstart = { lat = 46.149109, lon = 9.333255 }\nbehaviour = \"idle\"\n";
    for options in ["", OPTIONS] {
        let alone = World::new(base(&format!("{options}{STATION}")), 8, Mode::Batch)
            .unwrap()
            .run();
        let mut with_rib = World::new(
            base(&format!("{options}{STATION}{IDLE_RIB}")),
            8,
            Mode::Batch,
        )
        .unwrap()
        .run();
        assert_eq!(with_rib.receivers.len(), 2);
        assert!(
            with_rib.receivers[1].all.decoded.iter().sum::<u64>() > 0,
            "the RIB hears"
        );
        with_rib.receivers.truncate(1);
        with_rib.ribs.clear();
        assert_eq!(alone, with_rib, "options {options:?}");
    }
}

#[test]
fn preamble_lock_is_never_more_optimistic_than_sum() {
    // Without SEENs nothing the station decodes feeds back into the tags,
    // so the same frames are on air under both rules, and the lock only
    // adds a condition (spec 11.7).
    let pdr = |capture: &str| {
        let sc = base(&format!(
            "[channel]\ncapture = \"{capture}\"\n{STATION}[station_rules]\nauto_seen = false\n\
             [tag]\ninterval_s = [5.0, 5.0, 5.0, 5.0, 5.0, 5.0]\n"
        ));
        let m = World::new(sc, 6, Mode::Batch).unwrap().run();
        let r = &m.receivers[0].all;
        (r.sent.iter().sum::<u64>(), r.decoded.iter().sum::<u64>())
    };
    let (sent, sum) = pdr("sum");
    let (sent_lock, lock) = pdr("preamble_lock");
    assert_eq!(sent, sent_lock);
    assert!(lock < sum, "{lock} vs {sum} of {sent}");
}

#[test]
fn channel_options_are_validated() {
    for (extra, msg) in [
        ("slow_sigma_db = 7.0", "slow_sigma_db"),
        ("slow_sigma_db = -1.0", "slow_sigma_db"),
        ("slow_decorr_m = 0.0", "slow_decorr_m"),
        ("slow_decorr_s = -5.0", "slow_decorr_s"),
        ("background_airtime_ms = 4294968", "background_airtime_ms"),
    ] {
        let e = base(&format!("[channel]\n{extra}\n{STATION}"))
            .validate()
            .unwrap_err();
        assert!(e.contains(msg), "{extra}: {e}");
    }
    assert!(Scenario::from_toml("name='x'\nduration_s=1\n[spot]\norigin={lat=0,lon=0}\n[riders]\ncount=1\n[channel]\ncapture='first'").is_err());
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
    let (sent, dec) = run(LatLon::new(46.148_633, 9.330_871));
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

#[test]
fn a_rider_riding_out_of_range_gets_a_weak_link_before_lost_contact() {
    // ADR 0092: the link fades as the rider rides away, so the INFO usually
    // comes first and lost contact follows. Shadowing can still cut a run of
    // frames before the median margin sags, so this holds over seeds, not in
    // every one (about 4 runs in 5).
    // A lossier channel (n = 3.5) puts the edge of range within the run.
    let (mut first, mut both) = (0, 0);
    for seed in 1..=30 {
        let sc = base(&format!(
            "{STATION}[channel]\nn = 3.5\n{}",
            ev(60, "ride_out", 2, "")
        ));
        let m = World::new(sc, seed, Mode::Batch).unwrap().run();
        let at = |rule: &str| {
            m.alerts
                .iter()
                .find(|a| a.rider == 2 && a.rule == rule)
                .map(|a| (a.t_s, a.level.clone()))
        };
        let (Some((weak, level)), Some((lost, _))) = (at("weak_link"), at("lost_contact")) else {
            continue;
        };
        assert_eq!(level, "INFO");
        both += 1;
        if weak < lost {
            first += 1;
            assert!(
                m.weak_link_lead_s
                    .iter()
                    .any(|l| l.is_some_and(|s| s > 0.0)),
                "seed {seed}: {:?}",
                m.weak_link_lead_s
            );
        }
    }
    assert!(both >= 10, "{both} runs with both alerts");
    assert!(
        first * 10 >= both * 7,
        "weak link first in {first} of {both}"
    );
}

#[test]
fn an_empty_battery_silences_the_tag_and_lost_contact_follows() {
    // ADR 0092: 6% draining 1% a minute; the tag stretches its beacons below
    // 5% and dies at 0%, about 6 minutes in. Lost contact waits 3 of the
    // 60 s critical beacons (ADR 0090).
    let sc = base(&format!(
        "battery_pct = [6, 6]\nbattery_drain_pct_per_hour = 60\n{STATION}"
    ));
    let m = World::new(sc, 2, Mode::Batch).unwrap().run();
    assert!(
        m.incidents.iter().all(|i| i.kind == "battery_death"),
        "{:?}",
        m.incidents
    );
    assert_eq!(m.incidents.len(), 10, "every rider's tag dies");
    let lc: Vec<_> = m
        .alerts
        .iter()
        .filter(|a| a.rule == "lost_contact" && a.level == "WATCH")
        .collect();
    assert_eq!(lc.len(), 10, "{:?}", m.alerts);
    for a in lc {
        let died = m.incidents.iter().find(|i| i.rider == a.rider).unwrap().t_s;
        assert!(a.true_incident);
        assert!(
            a.t_s - died >= 120.0,
            "WATCH {} s after death",
            a.t_s - died
        );
    }
}

#[test]
fn twin_commands_ride_out_and_set_the_battery() {
    let mut w = World::new(base(STATION), 1, Mode::Twin).unwrap();
    w.advance_to(5_000);
    w.command("ride_out 2").unwrap();
    assert!(matches!(
        w.tags[1].rider.activity,
        Activity::RidingOut { .. }
    ));
    w.command("battery 3 4").unwrap();
    assert!((w.tags[2].battery - 4.0).abs() < f64::EPSILON);
    assert!(w.command("battery 3 101").is_err());
    assert!(w.command("battery 3").is_err());
}

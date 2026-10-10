//! Global tag IDs and visiting tags in the engine (ADR 0051, 0015).
//!
//! Tag IDs come from the manufacturer's registry, so a spot's tags are not
//! numbered 1..N; tags from other deployments may ride here, with their own
//! key and without this spot's launch zones.

use beacon_core::crypto::{Keys, parse_hex_key};
use beacon_core::frame::{self, Flags, Frame, Position};
use beacon_sim::batch;
use beacon_sim::metrics::{RunMetrics, Summary};
use beacon_sim::scenario::{DEFAULT_KEY_HEX, Scenario};
use beacon_sim::world::{Mode, World};
use serde_json::Value;

const FOREIGN_KEY: &str = "ffeeddccbbaa99887766554433221100";

/// Upper Como with one station; `riders` and `rest` are appended to the
/// `[riders]` table and after it.
fn scenario(duration_s: u64, riders: &str, rest: &str) -> Scenario {
    let text = format!(
        r#"
name = "ids-test"
seed = 11
duration_s = {duration_s}
[spot]
origin = {{ lat = 46.15, lon = 9.35 }}
water_polygon = "scenarios/upper-como/water.geojson"
launch_zones = [{{ lat = 46.149109, lon = 9.333255, radius_m = 70 }}]
[[station]]
id = 0xF00001
pos = {{ lat = 46.148633, lon = 9.330871 }}
[riders]
{riders}
{rest}
"#
    );
    let sc = Scenario::from_toml(&text).unwrap();
    sc.validate().unwrap();
    sc
}

const ON_WATER: &str = "start_on_water = true\nmax_distance_m = 2000";
const RIB: &str = "[[rib]]\nid = 0xF10001\nstart = { lat = 46.149109, lon = 9.333255 }\nspeed_mps = 8\nbehaviour = \"dispatch_on_alert\"\n";

fn event(at_s: u32, kind: &str, rider: u32) -> String {
    format!("[[events]]\nat_s = {at_s}\nkind = \"{kind}\"\nrider = {rider}\n")
}

/// Everything a run measured, minus the tag IDs themselves.
fn without_ids(mut m: RunMetrics) -> RunMetrics {
    for a in &mut m.alerts {
        a.id = 0;
    }
    m.alerts.sort_by(|a, b| {
        (a.t_s, a.rider, &a.rule, &a.level)
            .partial_cmp(&(b.t_s, b.rider, &b.rule, &b.level))
            .unwrap()
    });
    for r in &mut m.ribs {
        r.target_id = None;
    }
    m
}

fn run(sc: &Scenario, seed: u64) -> RunMetrics {
    World::new(sc.clone(), seed, Mode::Batch).unwrap().run()
}

fn pos_frame(keys: &Keys, id: u32, seq: u32) -> Vec<u8> {
    let p = Position {
        state: 1,
        flags: Flags(Flags::FIX_VALID),
        battery: 90,
        ..Default::default()
    };
    frame::encode(keys, &Frame::beacon(id, seq, p))
        .unwrap()
        .as_slice()
        .to_vec()
}

#[test]
fn tag_ids_do_not_change_results() {
    // Station alerts, incidents, SOS and ALERT episodes, SEEN round trips
    // and the RIB's target all cross the ID ↔ rider mapping.
    let riders = |ids: &str| format!("count = 10\n{ON_WATER}\n{ids}");
    let rest = format!(
        "{RIB}{}{}{}[[events]]\nat_s = 700\nkind = \"wind_drop\"\n",
        event(120, "sos", 4),
        event(200, "kill", 2),
        event(300, "crash", 7),
    );
    let ids = [
        "",
        "first_id = 0x0A0000",
        "ids = [0x0F0000, 0x000005, 0x0B1234, 0x0F_FFFF, 0x000001, 0x0C0000, 0x0A0000, 0x000300, 0x0D0001, 0x000002]",
    ];
    let base = run(&scenario(1500, &riders(ids[0]), &rest), 5);
    assert!(!base.alerts.is_empty() && !base.sos.is_empty() && !base.alert.is_empty());
    assert!(base.ribs[0].reached_s.is_some(), "{:?}", base.ribs);
    for extra in &ids[1..] {
        let sc = scenario(1500, &riders(extra), &rest);
        let roster = sc.roster().unwrap();
        let m = run(&sc, 5);
        // The IDs on air are the configured ones …
        for a in &m.alerts {
            assert_eq!(a.id, roster[a.rider as usize - 1].id, "{a:?}");
        }
        let rib = &m.ribs[0];
        assert_eq!(
            rib.target_id,
            rib.target_rider.map(|r| roster[r as usize - 1].id)
        );
        // … and nothing else moves.
        assert_eq!(without_ids(m), without_ids(base.clone()), "{extra}");
    }
}

#[test]
fn an_sos_on_an_offset_id_lands_on_the_right_rider() {
    let sc = scenario(
        900,
        &format!("count = 10\n{ON_WATER}\nfirst_id = 0x0A0000"),
        &event(300, "sos", 4),
    );
    let m = run(&sc, 1);
    let e = &m.sos[0];
    assert_eq!(e.rider, 4);
    assert!(e.true_incident && !e.visitor);
    assert!(e.detect_latency().unwrap() < 15.0, "{e:?}");
    assert!(e.seen_latency().unwrap() < 30.0, "{e:?}");
    let a = m.alerts.iter().find(|a| a.rule == "sos").unwrap();
    assert_eq!((a.rider, a.id), (4, 0x0A_0003));
    assert!(a.true_incident && !a.visitor);
    assert_eq!(m.incidents[0].rider, 4);
    assert!(m.incidents[0].time_to_alarm().unwrap() < 15.0);
    assert_eq!(m.incidents[0].first_alert_rule.as_deref(), Some("sos"));
}

#[test]
fn rib_reaches_a_rider_with_an_offset_id() {
    // Rider 5 carries a high, non-contiguous ID: the RIB steers by the ID
    // it decodes; "reached" is measured on that rider's true position.
    let ids = "ids = [0x0A0001, 0x0A0002, 0x0A0003, 0x0A0004, 0x0E1234, 0x0A0006]";
    let sc = scenario(
        1200,
        &format!("count = 6\n{ON_WATER}\n{ids}"),
        &format!("{RIB}{}", event(300, "crash", 5)),
    );
    let m = run(&sc, 3);
    let rib = &m.ribs[0];
    assert_eq!(rib.target_rider, Some(5), "{rib:?}");
    assert_eq!(rib.target_id, Some(0x0E_1234));
    assert!(rib.reached_s.is_some(), "{rib:?}");
    assert!(rib.min_distance_m.unwrap() <= 20.0);
}

#[test]
fn twin_state_reports_tag_ids_and_visitors() {
    let sc = scenario(
        600,
        &format!("count = 2\n{ON_WATER}\nfirst_id = 0x000100"),
        &format!(
            "[[visitors]]\ncount = 1\nfirst_id = 0x0B0000\ncommunity_key = \"{FOREIGN_KEY}\"\n"
        ),
    );
    let w = World::new(sc, 1, Mode::Twin).unwrap();
    let st = w.state_json();
    let tags: Vec<(u64, u64, bool)> = st["tags"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            (
                t["rider"].as_u64().unwrap(),
                t["id"].as_u64().unwrap(),
                t["visitor"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        tags,
        vec![(1, 0x100, false), (2, 0x101, false), (3, 0x0B_0000, true)]
    );
    assert!(w.is_tag(0x100) && w.is_tag(0x0B_0000));
    assert!(!w.is_tag(1) && !w.is_tag(3) && !w.is_tag(0xF0_0001));
    assert_eq!(w.rider_of(0x101), Some(2));
    assert_eq!(w.rider_of(0x0B_0000), Some(3));
    assert_eq!(w.rider_of(2), None);
}

#[test]
fn twin_log_events_carry_the_tag_id() {
    let sc = scenario(
        600,
        &format!("count = 3\n{ON_WATER}\nfirst_id = 0x0A0000"),
        RIB,
    );
    let mut w = World::new(sc, 1, Mode::Twin).unwrap();
    w.advance_to(5_000);
    w.command("sos 2").unwrap();
    w.advance_to(20_000);
    let state = w
        .log
        .iter()
        .find(|e| e["event"] == "state" && e["to"] == "SOS")
        .expect("state event");
    assert_eq!(
        (state["rider"].as_u64(), state["id"].as_u64()),
        (Some(2), Some(0x0A_0001))
    );
    // The RIB autopilot answers with SEEN level 2 over the air.
    let seen = w
        .log
        .iter()
        .find(|e| e["event"] == "seen")
        .expect("seen event");
    assert_eq!(
        (seen["rider"].as_u64(), seen["id"].as_u64()),
        (Some(2), Some(0x0A_0001))
    );
    assert_eq!(seen["from"], Value::from(0xF1_0001));
}

#[test]
fn hil_refuses_only_a_real_tag_that_shares_a_virtual_id() {
    let sc = scenario(
        600,
        &format!("count = 3\n{ON_WATER}\nfirst_id = 0x000100"),
        "",
    );
    let mut w = World::new(sc, 1, Mode::Twin).unwrap();
    let keys = Keys::derive(&parse_hex_key(DEFAULT_KEY_HEX).unwrap());
    // ID 2 is below the rider count but no virtual tag has it.
    assert_eq!(
        w.inject_real_frame(&pos_frame(&keys, 2, 1), -900, 70)
            .map(|(id, _)| id),
        Ok(2)
    );
    assert!(w.hil_tags.contains(&2));
    // ID 0x101 is above the rider count but is virtual rider 2's tag.
    let e = w
        .inject_real_frame(&pos_frame(&keys, 0x101, 1), -900, 70)
        .unwrap_err();
    assert!(e.contains("virtual rider 2"), "{e}");
    assert!(!w.hil_tags.contains(&0x101));
    // Not a tag, or not our key.
    let e = w
        .inject_real_frame(&pos_frame(&keys, 0xF0_0002, 1), -900, 70)
        .unwrap_err();
    assert!(e.contains("not a tag"), "{e}");
    let foreign = Keys::derive(&parse_hex_key(FOREIGN_KEY).unwrap());
    assert!(
        w.inject_real_frame(&pos_frame(&foreign, 7, 1), -900, 70)
            .is_err()
    );
}

#[test]
fn foreign_key_visitors_go_unheard() {
    // v0: one key per deployment. A visitor provisioned elsewhere reaches the
    // station's radio, fails the MIC, and its SOS raises nothing (ADR 0051).
    let sc = scenario(
        600,
        &format!("count = 6\n{ON_WATER}"),
        &format!(
            "[[visitors]]\ncount = 2\nfirst_id = 0x0B0000\ncommunity_key = \"{FOREIGN_KEY}\"\n{}{}",
            event(120, "sos", 2),
            event(120, "sos", 7),
        ),
    );
    let m = run(&sc, 2);
    let home = m.sos.iter().find(|e| e.rider == 2).unwrap();
    assert!(!home.visitor && home.detected_s.is_some() && home.seen_s.is_some());
    let visitor = m.sos.iter().find(|e| e.rider == 7).unwrap();
    assert!(visitor.visitor && visitor.true_incident);
    assert_eq!(
        (visitor.detected_s, visitor.seen_s),
        (None, None),
        "{visitor:?}"
    );
    let inc = m.incidents.iter().find(|i| i.rider == 7).unwrap();
    assert!(inc.visitor && inc.first_alert_s.is_none());
    assert!(
        m.alerts.iter().all(|a| !a.visitor && a.rider <= 6),
        "{:?}",
        m.alerts
    );
    let v = m.visitors.as_ref().unwrap();
    assert_eq!(v.riders, 2);
    assert!(v.frames_sent > 0 && v.station_decoded > 0, "{v:?}");
    assert_eq!(v.station_accepted, 0);
    assert!(v.rider_hours > 0.3, "{v:?}");
    // Home metrics cover home tags only: every home frame is binned once at
    // the single station, and no visitor frame is.
    let binned: u64 = m.receivers[0].all.sent.iter().sum();
    assert_eq!(binned, m.tag_frames_sent);
    // Everyone rides the whole run: rider-hours split by head count.
    assert!(
        (m.rider_hours / 6.0 - v.rider_hours / 2.0).abs() < 1e-9,
        "{m:?}"
    );
    let s = Summary::of(&[m]);
    assert_eq!((s.sos_detection_s.n, s.sos_detection_s.detected), (1, 1));
    let vs = s.visitors.unwrap();
    assert_eq!((vs.sos_detection_s.n, vs.sos_detection_s.detected), (1, 0));
    assert_eq!(vs.time_to_alarm_s["sos"].detected, 0);
}

#[test]
fn position_age_samples_home_riders_only() {
    // Every home tag dies at once; the visitors ride on in plain hearing.
    let kills = format!("{}{}", event(0, "kill", 1), event(0, "kill", 2));
    let visited = scenario(
        300,
        &format!("count = 2\n{ON_WATER}"),
        &format!("[[visitors]]\ncount = 3\n{kills}"),
    );
    let m = run(&visited, 1);
    assert_eq!(m.position_age_hist.iter().sum::<u64>(), 0);
    assert!(m.visitors.unwrap().station_accepted > 0);
    // The same three tags as home riders are sampled.
    let home = scenario(300, &format!("count = 5\n{ON_WATER}"), &kills);
    assert!(run(&home, 1).position_age_hist.iter().sum::<u64>() > 3 * 250);
}

#[test]
#[expect(
    clippy::many_single_char_names,
    reason = "sc, m and e follow the other tests in this file"
)]
fn same_key_visitors_are_heard_and_answered() {
    // Visitors under this deployment's key stand for a working v1 key scheme.
    let sc = scenario(
        600,
        &format!("count = 6\n{ON_WATER}"),
        &format!(
            "[[visitors]]\ncount = 2\nfirst_id = 0x0B0000\n{}",
            event(120, "sos", 8)
        ),
    );
    let m = run(&sc, 2);
    // The duty cycle covers home tags: none of them is in SOS (5 s).
    assert!(m.duty_cycle.max < 0.007, "{:?}", m.duty_cycle);
    let e = &m.sos[0];
    assert_eq!(e.rider, 8);
    assert!(e.visitor);
    assert!(e.detect_latency().unwrap() < 15.0, "{e:?}");
    assert!(e.seen_latency().unwrap() < 30.0, "{e:?}");
    let a = m.alerts.iter().find(|a| a.rule == "sos").unwrap();
    assert_eq!((a.rider, a.id), (8, 0x0B_0001));
    assert!(a.visitor && a.true_incident);
    let v = m.visitors.as_ref().unwrap();
    assert!(
        v.station_accepted > 0 && v.station_accepted <= v.station_decoded,
        "{v:?}"
    );
    let s = Summary::of(&[m]);
    assert_eq!(s.sos_detection_s.n, 0, "no home SOS");
    assert_eq!(s.visitors.unwrap().sos_detection_s.detected, 1);
}

#[test]
fn visitors_without_the_spots_zones_pre_alert_on_the_beach() {
    // Short sessions bring every rider back to the beach. Home tags hold the
    // spot's zone and go IDLE; visitors without it stop, then pre-alert.
    let riders = "count = 6\nstart_spread_s = 60\nsession_s = [300, 400]";
    let summary = |zones: &str| {
        let sc = scenario(
            1800,
            riders,
            &format!("[[visitors]]\ncount = 4\nfirst_id = 0x0C0000\nzones = \"{zones}\"\n"),
        );
        Summary::of(&batch::run_many(&sc, 3, 3).unwrap())
    };
    let none = summary("none");
    assert_eq!(none.prealert_ashore, 0, "home riders end in the zone");
    let v = none.visitors.unwrap();
    assert!(v.prealert_ashore >= 12, "every visitor, every run: {v:?}");
    assert_eq!(v.prealert_causes.get("StopTimer"), Some(&v.prealert_ashore));
    assert!(
        v.false_alerts_per_rider_hour
            .get("tag_prealert")
            .is_some_and(|r| *r > 1.0),
        "{v:?}"
    );
    assert!(
        !none
            .false_alerts_per_rider_hour
            .contains_key("tag_prealert")
    );
    // Zones loaded at check-in (the v1 fix) remove it.
    let spot = summary("spot");
    let v = spot.visitors.unwrap();
    assert_eq!(v.prealert_ashore, 0, "{v:?}");
    assert!(v.false_alerts_per_rider_hour.is_empty(), "{v:?}");
}

#[test]
fn visitors_do_not_disturb_home_riders_streams() {
    // Visitors are numbered after home riders, so every home random stream
    // and therefore every home rider's path is unchanged.
    let riders = format!("count = 5\n{ON_WATER}");
    let alone = scenario(900, &riders, "");
    let visited = scenario(
        900,
        &riders,
        &format!("[[visitors]]\ncount = 3\ncommunity_key = \"{FOREIGN_KEY}\"\n"),
    );
    let mut a = World::new(alone, 4, Mode::Batch).unwrap();
    let mut b = World::new(visited, 4, Mode::Batch).unwrap();
    for t in (60_000..=900_000).step_by(60_000) {
        a.advance_to(t);
        b.advance_to(t);
        for i in 0..5 {
            assert_eq!(
                a.tags[i].rider.pos,
                b.tags[i].rider.pos,
                "rider {} at {t}",
                i + 1
            );
        }
    }
    assert_eq!(b.tags.len(), 8);
    assert!(b.tags[5..].iter().all(|t| t.visitor));
    assert_eq!(b.tags[5].rider.number, 6);
}

#[test]
fn visitor_runs_are_deterministic_per_seed() {
    let sc = scenario(
        600,
        &format!("count = 6\n{ON_WATER}"),
        &format!(
            "[[visitors]]\ncount = 2\nfirst_id = 0x0B0000\ncommunity_key = \"{FOREIGN_KEY}\"\n[[visitors]]\ncount = 2\nids = [0x0C0009, 0x0C0003]\n{}",
            event(100, "crash", 9)
        ),
    );
    let a = batch::run_many(&sc, 3, 3).unwrap();
    let b = batch::run_many(&sc, 3, 1).unwrap();
    assert_eq!(a, b);
    assert_eq!(a[0].visitors.as_ref().unwrap().riders, 4);
}

#[test]
fn commands_address_visitors_by_rider_number() {
    let sc = scenario(
        600,
        &format!("count = 2\n{ON_WATER}\nfirst_id = 0x000500"),
        "[[visitors]]\ncount = 1\nfirst_id = 0x0B0000\n",
    );
    let mut w = World::new(sc, 1, Mode::Twin).unwrap();
    w.advance_to(5_000);
    w.command("kill 3").unwrap();
    assert!(!w.tags[2].alive);
    assert!(w.command("kill 4").is_err(), "3 riders in total");
    assert!(
        w.command("kill 0x0B0000").is_err(),
        "tag IDs are not rider numbers"
    );
    assert!(w.rider_position(3).is_some() && w.rider_position(4).is_none());
}

#[test]
fn rider_count_override_must_match_explicit_ids() {
    // `sim batch --riders` and `sim sweep` overwrite riders.count.
    let mut sc = scenario(60, "count = 3\nids = [0x10, 0x20, 0x30]", "");
    sc.riders.count = 5;
    let e = World::new(sc.clone(), 1, Mode::Batch).err().unwrap();
    assert!(
        e.contains("riders.ids has 3 entries but riders.count is 5"),
        "{e}"
    );
    assert!(batch::run_many(&sc, 2, 2).is_err());
}

#[test]
fn every_committed_scenario_loads() {
    let root = beacon_sim::scenario::repo_root().join("scenarios");
    let mut files = Vec::new();
    for dir in [root.clone()].into_iter().chain(
        std::fs::read_dir(&root)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir()),
    ) {
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let p = e.path();
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            // Spot files (`just spot` input) are not scenarios.
            if p.extension().is_some_and(|x| x == "toml") && !name.starts_with("spot.") {
                files.push(p);
            }
        }
    }
    assert!(files.len() >= 7, "{files:?}");
    for p in files {
        let sc = Scenario::load(&p).unwrap_or_else(|e| panic!("{e}"));
        World::new(sc, 1, Mode::Batch).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    }
}

#[test]
fn the_visitors_scenario_shows_both_roaming_risks() {
    let mut sc = Scenario::load(
        &beacon_sim::scenario::repo_root().join("scenarios/upper-como-visitors.toml"),
    )
    .unwrap();
    sc.duration_s = 3300; // past the last SOS
    let m = run(&sc, 51);
    let sos = |r: u32| m.sos.iter().find(|e| e.rider == r).unwrap();
    assert!(sos(7).detected_s.is_some() && !sos(7).visitor, "home rider");
    assert!(
        sos(31).visitor && sos(31).detected_s.is_none(),
        "foreign key"
    );
    assert!(
        sos(34).visitor && sos(34).detected_s.is_some(),
        "this deployment's key"
    );
    let ids: Vec<u32> = sc.roster().unwrap().iter().map(|t| t.id).collect();
    assert_eq!(
        (ids[0], ids[29], ids[30], ids[35]),
        (0x101, 0x11E, 0x0A_1234, 0x0D_0002)
    );
}

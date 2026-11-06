//! The `sim` binary as the `just` recipes and the nightly job call it.

use std::path::Path;
use std::process::{Command, Output};

use beacon_sim::scenario::repo_root;
use beacon_sim::sweep;
use serde_json::Value;

fn sim(args: &[&str], dir: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sim"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

fn scenario(name: &str) -> String {
    repo_root()
        .join("scenarios")
        .join(name)
        .display()
        .to_string()
}

fn json(path: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn ok(o: &Output) {
    assert!(
        o.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
}

#[test]
fn batch_writes_runs_and_summary() {
    let tmp = tempfile::tempdir().unwrap();
    let sc = scenario("upper-como-visitors.toml");
    let o = sim(
        &[
            "batch",
            &sc,
            "--runs",
            "2",
            "--duration-s",
            "120",
            "--threads",
            "2",
            "--out",
            "out",
        ],
        tmp.path(),
    );
    ok(&o);
    let out = tmp.path().join("out");
    for f in ["run-0000.json", "run-0001.json", "summary.json"] {
        assert!(out.join(f).exists(), "{f}");
    }
    let run = json(&out.join("run-0000.json"));
    assert_eq!(run["duration_s"], 120.0);
    assert_eq!(run["riders"], 30);
    assert_eq!(run["visitors"]["riders"], 6);
    // stdout is the summary without the per-receiver bins.
    let stdout: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(stdout["runs"], 2);
    assert_eq!(stdout["scenario"], "upper-como-visitors");
    assert!(stdout.get("receivers").is_none());
    assert!(json(&out.join("summary.json")).get("receivers").is_some());
}

#[test]
fn batch_overrides_riders_interval_and_sf() {
    let tmp = tempfile::tempdir().unwrap();
    let sc = scenario("capacity.toml");
    let args = [
        "batch",
        &sc,
        "--runs",
        "1",
        "--duration-s",
        "60",
        "--riders",
        "4",
        "--interval",
        "20",
        "--sf",
        "8",
        "--out",
        "out",
    ];
    ok(&sim(&args, tmp.path()));
    let run = json(&tmp.path().join("out/run-0000.json"));
    assert_eq!(run["riders"], 4);
    assert_eq!(run["scenario"], "capacity", "the name is kept");
}

#[test]
fn batch_reports_a_bad_scenario() {
    let tmp = tempfile::tempdir().unwrap();
    let o = sim(&["batch", "missing.toml", "--runs", "1"], tmp.path());
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).starts_with("error: missing.toml"));
    // An override that the scenario's explicit IDs cannot satisfy.
    let bad = tmp.path().join("ids.toml");
    std::fs::write(
        &bad,
        "name = 'x'\nduration_s = 60\n[spot]\norigin = { lat = 46.15, lon = 9.35 }\n\
         [riders]\ncount = 2\nids = [0x10, 0x20]\n",
    )
    .unwrap();
    let o = sim(
        &["batch", "ids.toml", "--runs", "1", "--riders", "3"],
        tmp.path(),
    );
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("riders.ids has 2 entries"));
}

#[test]
fn sweep_writes_one_csv_row_per_cell() {
    let tmp = tempfile::tempdir().unwrap();
    let sc = scenario("capacity.toml");
    let args = [
        "sweep",
        "--scenario",
        &sc,
        "--runs",
        "1",
        "--riders",
        "2,3",
        "--intervals",
        "15",
        "--sfs",
        "7",
        "--threads",
        "2",
        "--out",
        "deep/dir/sweep.csv",
    ];
    ok(&sim(&args, tmp.path()));
    let csv = std::fs::read_to_string(tmp.path().join("deep/dir/sweep.csv")).unwrap();
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines[0], sweep::HEADER);
    assert_eq!(lines.len(), 3, "{csv}");
    assert!(
        lines[1].starts_with("2,15,7,1,") && lines[2].starts_with("3,15,7,1,"),
        "{csv}"
    );
    let cols = sweep::HEADER.split(',').count();
    assert!(
        lines[1..].iter().all(|l| l.split(',').count() == cols),
        "{csv}"
    );
}

#[test]
fn gen_tracks_then_replay() {
    let tmp = tempfile::tempdir().unwrap();
    let gen_args = [
        "gen-tracks",
        "--out",
        "tracks",
        "--sessions",
        "2",
        "--duration-s",
        "900",
    ];
    ok(&sim(&gen_args, tmp.path()));
    let replay = [
        "replay", "--tracks", "tracks", "--labels", "tracks", "--out", "replay",
    ];
    ok(&sim(&replay, tmp.path()));
    let sessions = json(&tmp.path().join("replay/sessions.json"));
    assert_eq!(sessions.as_array().unwrap().len(), 2);
    assert!(tmp.path().join("replay/summary.json").exists());
    let o = sim(
        &["replay", "--tracks", "tracks", "--profile", "surf"],
        tmp.path(),
    );
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("profile must be wing or kite"));
}

#[test]
fn twin_prints_discovery_lines_and_exits() {
    let sc = scenario("upper-como-30-riders-wind-drop.toml");
    let tmp = tempfile::tempdir().unwrap();
    let o = sim(
        &["twin", &sc, "--speed", "10", "--exit-after-s", "0.5"],
        tmp.path(),
    );
    ok(&o);
    let lines: Vec<Value> = String::from_utf8_lossy(&o.stdout)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let kinds: Vec<&str> = lines.iter().filter_map(|l| l["event"].as_str()).collect();
    assert_eq!(kinds, ["receiver", "receiver", "ready"], "{lines:?}");
    assert_eq!(lines[2]["speed"], 10.0);
}

#[test]
fn twin_exits_when_its_stdin_closes() {
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;
    let sc = scenario("upper-como-30-riders-wind-drop.toml");
    let mut child = Command::new(env!("CARGO_BIN_EXE_sim"))
        .args([
            "twin",
            &sc,
            "--speed",
            "10",
            "--exit-on-eof",
            "--exit-after-s",
            "60",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    while !line.contains("\"ready\"") {
        line.clear();
        assert!(
            out.read_line(&mut line).unwrap() > 0,
            "twin ended before ready"
        );
    }
    drop(child.stdin.take()); // the station going away
    let t0 = std::time::Instant::now();
    while child.try_wait().unwrap().is_none() {
        assert!(
            t0.elapsed().as_secs() < 10,
            "twin still running 10 s after stdin closed"
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

#[test]
fn regress_reports_missing_scenarios() {
    let tmp = tempfile::tempdir().unwrap();
    let o = sim(&["regress", "--scale", "0.001", "--dir", "."], tmp.path());
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("delivery-30-riders.toml"));
}

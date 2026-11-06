//! `sim` command-line interface.

use std::io::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;

use beacon_sim::metrics::Summary;
use beacon_sim::scenario::Scenario;
use beacon_sim::{batch, regress, replay, sweep, twin};
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "sim",
    about = "Rescue-beacon simulator and digital twin (spec 11)"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Monte Carlo runs of one scenario: per-run JSON plus summary.json.
    Batch {
        scenario: PathBuf,
        #[arg(long, default_value_t = 200)]
        runs: usize,
        #[arg(long, default_value = "results")]
        out: PathBuf,
        #[arg(long)]
        threads: Option<usize>,
        /// Override the scenario duration (seconds).
        #[arg(long)]
        duration_s: Option<u64>,
        /// Override the rider count.
        #[arg(long)]
        riders: Option<u32>,
        /// Override the `RIDING/STOPPED/PRE_ALERT` interval (seconds).
        #[arg(long)]
        interval: Option<f64>,
        /// Override the spreading factor.
        #[arg(long)]
        sf: Option<u8>,
    },
    /// Capacity grid (riders × interval × SF) to CSV.
    Sweep {
        /// Base scenario (default: scenarios/capacity.toml).
        #[arg(long)]
        scenario: Option<PathBuf>,
        #[arg(long, default_value = "results/sweep.csv")]
        out: PathBuf,
        #[arg(long, default_value_t = 4)]
        runs: usize,
        #[arg(long, value_delimiter = ',')]
        riders: Option<Vec<u32>>,
        #[arg(long, value_delimiter = ',')]
        intervals: Option<Vec<f64>>,
        #[arg(long, value_delimiter = ',')]
        sfs: Option<Vec<u8>>,
        #[arg(long)]
        threads: Option<usize>,
    },
    /// Real-time digital twin: virtual modems on pseudo-terminals (ADR 0006).
    Twin {
        scenario: PathBuf,
        #[arg(long, default_value_t = 1.0)]
        speed: f64,
        /// Control HTTP address (port 0 = any free port).
        #[arg(long, default_value = "127.0.0.1:0")]
        control: String,
        #[arg(long)]
        seed: Option<u64>,
        /// Accept TX requests this many simulated ms late before rejecting.
        #[arg(long, default_value_t = 0)]
        tx_late_tolerance_ms: u64,
        /// Print state/SEEN/inject events as JSON lines.
        #[arg(long)]
        log: bool,
        /// Exit after this many wall-clock seconds.
        #[arg(long)]
        exit_after_s: Option<f64>,
        /// The station's coverage assets (`just coverage-assets`): station links
        /// over terrain, computed with beacon-coverage (spec 11.4, ADR 0135).
        #[arg(long)]
        terrain: Option<PathBuf>,
        /// Exit when stdin closes. The station's twin task passes it: its pipe
        /// closes however the station ends, so the twin never outlives it.
        #[arg(long)]
        exit_on_eof: bool,
    },
    /// Replay recorded GPX/FIT sessions through the real tag state machine (spec 13).
    Replay {
        #[arg(long)]
        tracks: PathBuf,
        /// Label CSVs named like the track files (`<stem>.csv`).
        #[arg(long)]
        labels: Option<PathBuf>,
        #[arg(long, default_value = "wing")]
        profile: String,
        /// TOML overrides of `beacon_core::params::Params` (durations in ms).
        #[arg(long)]
        params: Option<PathBuf>,
        /// TOML grid: each key lists values to sweep; writes CSV instead.
        #[arg(long)]
        sweep: Option<PathBuf>,
        #[arg(long, default_value = "results/replay")]
        out: PathBuf,
        #[arg(long, default_value_t = 600.0)]
        grace_s: f64,
    },
    /// Generate synthetic GPX sessions with labels (spec 13 "No data yet?").
    GenTracks {
        #[arg(long, default_value = "results/synthetic-tracks")]
        out: PathBuf,
        #[arg(long, default_value_t = 12)]
        sessions: usize,
        #[arg(long, default_value_t = 1)]
        seed: u64,
        #[arg(long, default_value_t = 5400.0)]
        duration_s: f64,
        #[arg(long, default_value = "wing")]
        profile: String,
    },
    /// Hardware-in-the-loop: join a real modem to the twin (spec 11.5).
    Hil {
        /// Serial device of the real modem, e.g. /dev/ttyACM0.
        #[arg(long)]
        modem: PathBuf,
        scenario: PathBuf,
        #[arg(long, default_value = "127.0.0.1:0")]
        control: String,
        #[arg(long)]
        log: bool,
    },
    /// Spec 16 scenario regression thresholds (fixed seeds). Exit 1 on failure.
    Regress {
        #[arg(long)]
        dir: Option<PathBuf>,
        /// Multiply run counts (1.0 = CI).
        #[arg(long, default_value_t = 1.0)]
        scale: f64,
        #[arg(long)]
        json: Option<PathBuf>,
        #[arg(long)]
        threads: Option<usize>,
    },
}

/// Runs the twin until `exit_after_s` (or forever), printing discovery lines,
/// accepting stdin commands and optionally printing log events.
fn run_twin(
    scenario: &std::path::Path,
    opts: &twin::TwinOpts,
    log: bool,
    exit_after_s: Option<f64>,
    exit_on_eof: bool,
) -> Result<(), String> {
    let sc = Scenario::load(scenario)?;
    let h = twin::start(sc, opts)?;
    for line in h.discovery_lines() {
        println!("{line}");
    }
    let _ = std::io::stdout().flush();
    // Commands on stdin (ADR 0006 grammar). EOF stops reading, and with
    // --exit-on-eof stops the twin.
    let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<String>();
    let eof = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let eof_seen = eof.clone();
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        let mut line = String::new();
        while stdin.read_line(&mut line).is_ok_and(|n| n > 0) {
            if cmd_tx.send(line.trim().to_string()).is_err() {
                return;
            }
            line.clear();
        }
        eof_seen.store(true, std::sync::atomic::Ordering::Relaxed);
    });
    let t0 = std::time::Instant::now();
    loop {
        if let Ok(cmd) = cmd_rx.recv_timeout(std::time::Duration::from_millis(50))
            && !cmd.is_empty()
        {
            match h.command(&cmd) {
                Ok(()) => eprintln!("ok: {cmd}"),
                Err(e) => eprintln!("error: {e}"),
            }
        }
        for ev in h.log.try_iter() {
            if log {
                println!("{ev}");
            }
        }
        let _ = std::io::stdout().flush();
        let closed = exit_on_eof && eof.load(std::sync::atomic::Ordering::Relaxed);
        if closed || exit_after_s.is_some_and(|s| t0.elapsed().as_secs_f64() >= s) {
            h.stop();
            return Ok(());
        }
    }
}

fn parse_profile(s: &str) -> Result<beacon_core::params::SportProfile, String> {
    match s {
        "wing" => Ok(beacon_core::params::SportProfile::Wing),
        "kite" => Ok(beacon_core::params::SportProfile::Kite),
        other => Err(format!("profile must be wing or kite, got {other:?}")),
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "CLI dispatch: one arm per subcommand"
)]
fn main() -> ExitCode {
    let cli = Cli::parse();
    let r = match cli.cmd {
        Cmd::Batch {
            scenario,
            runs,
            out,
            threads,
            duration_s,
            riders,
            interval,
            sf,
        } => (|| {
            let mut sc = Scenario::load(&scenario)?;
            if let Some(d) = duration_s {
                sc.duration_s = d;
            }
            if riders.is_some() || interval.is_some() || sf.is_some() {
                let iv = interval.unwrap_or(10.0);
                let mut c = sweep::cell(
                    &sc,
                    riders.unwrap_or(sc.riders.count),
                    iv,
                    sf.unwrap_or(sc.radio.sf),
                );
                if interval.is_none() {
                    c.tag.interval_s = sc.tag.interval_s;
                }
                c.name.clone_from(&sc.name);
                sc = c;
            }
            let t0 = std::time::Instant::now();
            let results =
                batch::run_many(&sc, runs, threads.unwrap_or_else(batch::default_threads))?;
            let summary = Summary::of(&results);
            batch::write_results(&out, &results, &summary)?;
            eprintln!(
                "{} runs in {:.1} s → {}",
                runs,
                t0.elapsed().as_secs_f64(),
                out.display()
            );
            let mut short = serde_json::to_value(&summary).map_err(|e| e.to_string())?;
            if let Some(o) = short.as_object_mut() {
                o.remove("receivers");
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&short).map_err(|e| e.to_string())?
            );
            Ok::<(), String>(())
        })(),
        Cmd::Sweep {
            scenario,
            out,
            runs,
            riders,
            intervals,
            sfs,
            threads,
        } => (|| {
            let path = scenario.unwrap_or_else(|| {
                beacon_sim::scenario::repo_root().join("scenarios/capacity.toml")
            });
            let base = Scenario::load(&path)?;
            let d = sweep::Grid::default();
            let grid = sweep::Grid {
                riders: riders.unwrap_or(d.riders),
                intervals_s: intervals.unwrap_or(d.intervals_s),
                sfs: sfs.unwrap_or(d.sfs),
                runs,
            };
            eprintln!("{}", sweep::HEADER);
            let csv = sweep::run(
                &base,
                &grid,
                threads.unwrap_or_else(batch::default_threads),
                |row| eprintln!("{row}"),
            )?;
            if let Some(dir) = out.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            std::fs::write(&out, csv).map_err(|e| e.to_string())?;
            eprintln!("wrote {}", out.display());
            Ok(())
        })(),
        Cmd::Twin {
            scenario,
            speed,
            control,
            seed,
            tx_late_tolerance_ms,
            log,
            exit_after_s,
            terrain,
            exit_on_eof,
        } => run_twin(
            &scenario,
            &twin::TwinOpts {
                speed,
                control,
                seed,
                tx_late_tolerance_ms,
                hil_modem: None,
                terrain,
            },
            log,
            exit_after_s,
            exit_on_eof,
        ),
        Cmd::Hil {
            modem,
            scenario,
            control,
            log,
        } => run_twin(
            &scenario,
            &twin::TwinOpts {
                control,
                hil_modem: Some(modem),
                ..Default::default()
            },
            log,
            None,
            false,
        ),
        Cmd::Replay {
            tracks,
            labels,
            profile,
            params,
            sweep: grid,
            out,
            grace_s,
        } => (|| {
            let profile = parse_profile(&profile)?;
            let mut o = replay::ReplayOpts::new(profile);
            o.grace_s = grace_s;
            if let Some(p) = params {
                let text =
                    std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
                let t: toml::Table = toml::from_str(&text).map_err(|e| e.to_string())?;
                o.params = replay::params_with_overrides(profile, &t)?;
            }
            let files = replay::discover(&tracks, labels.as_deref())?;
            let sessions = replay::load_all(&files)?;
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            if let Some(g) = grid {
                let text =
                    std::fs::read_to_string(&g).map_err(|e| format!("{}: {e}", g.display()))?;
                let t: toml::Table = toml::from_str(&text).map_err(|e| e.to_string())?;
                let grid = t
                    .into_iter()
                    .map(|(k, v)| match v {
                        toml::Value::Array(a) => Ok((k, a)),
                        other => Ok((k, vec![other])),
                    })
                    .collect::<Result<std::collections::BTreeMap<_, _>, String>>()?;
                let csv = replay::sweep(&sessions, &o, &grid)?;
                let path = out.join("sweep.csv");
                std::fs::write(&path, &csv).map_err(|e| e.to_string())?;
                print!("{csv}");
                eprintln!("wrote {}", path.display());
                return Ok(());
            }
            let reports = replay::run(&sessions, &o);
            let summary = replay::summarize(&reports);
            for r in &reports {
                for (t, from, to, cause) in &r.transitions {
                    if to == "PRE_ALERT" || to == "ALERT" {
                        println!("{} {:>10.0} {from} -> {to} ({cause})", r.name, t);
                    }
                }
            }
            std::fs::write(
                out.join("sessions.json"),
                serde_json::to_vec_pretty(&reports).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            std::fs::write(
                out.join("summary.json"),
                serde_json::to_vec_pretty(&summary).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            println!(
                "{}",
                serde_json::to_string_pretty(&summary).map_err(|e| e.to_string())?
            );
            Ok(())
        })(),
        Cmd::GenTracks {
            out,
            sessions,
            seed,
            duration_s,
            profile,
        } => (|| {
            replay::generate_sessions(&out, sessions, seed, duration_s, parse_profile(&profile)?)?;
            eprintln!("wrote {sessions} sessions to {}", out.display());
            Ok(())
        })(),
        Cmd::Regress {
            dir,
            scale,
            json,
            threads,
        } => {
            let dir = dir.unwrap_or_else(regress::scenario_dir);
            match regress::run_all(&dir, scale, threads.unwrap_or_else(batch::default_threads)) {
                Ok(checks) => {
                    print!("{}", regress::report(&checks));
                    if let Some(p) = json {
                        let _ = std::fs::write(
                            &p,
                            serde_json::to_vec_pretty(&checks).unwrap_or_default(),
                        );
                    }
                    if checks.iter().all(|c| c.pass || !c.gating) {
                        Ok(())
                    } else {
                        Err("regression thresholds not met".into())
                    }
                }
                Err(e) => Err(e),
            }
        }
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

//! `sim batch`: many seeded runs of one scenario, in parallel threads.

use std::path::Path;

use crate::metrics::{RunMetrics, Summary};
use crate::rng;
use crate::scenario::Scenario;
use crate::world::{Mode, World};

/// Seed of run `i` (deterministic, independent of thread scheduling).
#[must_use]
pub fn run_seed(base: u64, i: usize) -> u64 {
    rng::hash(&[base, i as u64, 0xBA7C])
}

/// Runs `runs` simulations of `sc` and returns their metrics in run order.
///
/// # Errors
///
/// Fails when the world cannot be built from `sc` or a run fails.
pub fn run_many(sc: &Scenario, runs: usize, threads: usize) -> Result<Vec<RunMetrics>, String> {
    sc.validate()?;
    // Fail fast on a broken scenario before spawning threads.
    World::new(sc.clone(), run_seed(sc.seed, 0), Mode::Batch)?;
    let threads = threads.max(1).min(runs.max(1));
    let mut results: Vec<Option<RunMetrics>> = vec![None; runs];
    std::thread::scope(|s| {
        let chunks: Vec<Vec<usize>> = (0..threads)
            .map(|t| (t..runs).step_by(threads).collect())
            .collect();
        let handles: Vec<_> = chunks
            .into_iter()
            .map(|idxs| {
                let sc = sc.clone();
                s.spawn(move || {
                    idxs.into_iter()
                        .map(|i| {
                            let w = World::new(sc.clone(), run_seed(sc.seed, i), Mode::Batch).ok();
                            (i, w.map(World::run))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        for h in handles {
            if let Ok(v) = h.join() {
                for (i, m) in v {
                    results[i] = m;
                }
            }
        }
    });
    results
        .into_iter()
        .map(|m| m.ok_or_else(|| "a run failed".to_string()))
        .collect()
}

#[must_use]
pub fn default_threads() -> usize {
    std::thread::available_parallelism().map_or(4, std::num::NonZero::get)
}

/// Writes `run-NNNN.json` per run and `summary.json` into `out`.
///
/// # Errors
///
/// Fails when `out` cannot be created or a file cannot be serialised or written.
pub fn write_results(out: &Path, runs: &[RunMetrics], summary: &Summary) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    for (i, r) in runs.iter().enumerate() {
        let p = out.join(format!("run-{i:04}.json"));
        std::fs::write(&p, serde_json::to_vec_pretty(r).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    }
    let p = out.join("summary.json");
    std::fs::write(
        &p,
        serde_json::to_vec_pretty(summary).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

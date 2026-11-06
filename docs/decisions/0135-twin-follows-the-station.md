# 0135 — The twin's station follows Setup, over the station's own terrain

Date: 2026-11-06 · Status: Proposed (Giorgio asked for it, 2026-11-06) · Spec 11.4 · Builds on [0134](0134-one-coverage-engine.md)

## Context

Giorgio moved the station in Setup while running `just twin`, and far tags still answered. Two causes:

- **The twin never heard of the move.** Its receiver sits at the scenario's `[[station]] pos`. The station's spot is a separate copy, and nothing carried a change to the twin.
- **The default channel ignores terrain.** `log_distance` with n = 2.8 and σ = 6 dB gives a median range of about 11.6 km with spec 5's link budget. That is most of upper Lake Como from anywhere on its shore.

The scenario can already sample a coverage raster, but only one computed beforehand for a fixed site.

## Decision

- **Terrain from the station's assets.** `sim twin --terrain <dir>` computes each station's rasters with `beacon-coverage` from the same `coverage/` assets the Setup layer uses (12.2). There is one raster per rider antenna height (in the water, riding), over the whole DEM grid, so idle tags on the beach are heard too. Station links then use the `raster` model; tag-to-tag links keep the scenario's.
- **A control command moves a station:** `station <id> at <lat> <lon> <height_m> [surface|water]`. With terrain, a worker thread recomputes that station's rasters, never the world thread. A blocked world would stall every modem's PONG, and at 20× the station raises radio down after 1.5 s of wall time (spec 14.7). The newest move of a station wins.
- **`mix station.twin` wires both.** It passes `--terrain` when the station has its assets, and forwards each `spot_changed` station point and height to the twin, once at start and on every change.
- **Scenarios stay as they are.** CI has no DEM, and the e2e suite, the CLI tests and `just sim-batch` load the default scenario.

## Alternatives

- **Switch the default scenario to terrain.** It would fail wherever the DEM was never downloaded, CI included. Rejected.
- **Fall back to `log_distance` silently when assets are missing.** That hides the very surprise that started this. Rejected: the task prints which model the twin uses.
- **Move the station through the modem protocol.** A real modem has no position. Rejected: the twin's control interface is for exactly this (ADR 0006).

## Consequences

- Spec 11.4. `beacon-sim` depends on `beacon-coverage`.
- A move takes about 1 s for the whole of Lake Como (1502 × 1376 DEM) on a 14-core laptop. Only the water and 300 m of shore are computed, in row bands on every core; over the whole grid on one core it was about 20 s. Riders keep the old rasters until the new ones are in place. The control port answers one request at a time, so other control calls wait behind a move.
- The twin's terrain and the Setup layer use one model, one DEM and one link budget, so what Setup estimates is what the twin's riders experience, before shadow fading.

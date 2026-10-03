# 0011 — Simulator modelling assumptions

Date: 2026-10-03 · Status: Accepted (parameters are initial guesses, replaced by M8 calibration)

## Context

Spec 11 fixes the shape of the channel and rider models but leaves details open. Every metric in ADR 0010 depends on these choices, so they are recorded here.

## Decision

- **Engine.** Discrete events at 1 ms resolution.
  - Riders move and GNSS fixes arrive once per simulated second.
  - Each tag is the real `beacon_core::tag::TagApp`, woken at `next_tx_at()`.
  - Frames are intervals on one shared channel and are resolved when they end.
- **Determinism.**
  - Every random stream is derived from (scenario seed, run index, entity).
  - Shadow fading is a hash of (seed, frame id, receiver), so adding a receiver does not change other links.
  - `sim batch` results are identical for any thread count (tested).
- **Capture** follows spec 11.1 literally: a frame survives only if it is ≥ `capture_db` above the summed power of every overlapping frame. Arrival order is ignored.
  - Real SX126x behaviour is more complicated (preamble lock). That is the largest model uncertainty in ADR 0010.
- **Mount loss** (3 dB) applies to every tag link, not only while riding. This is conservative because the log-distance model ignores antenna height.
- **Submersion** uses `drop` by default. GNSS stays unavailable for `reacquire_s` (3 s) after surfacing.
- **Rider behaviour** follows the spec 11.2 distributions. In addition:
  - a pre-alert buzz is cancelled with probability 0.9 (0.5 if stranded, 0 if crashed or in SOS) after 5–30 s;
  - falls can splash the antenna for 0–3 s;
  - riders turn away from the shore 60 m before it.
  - All of these are configurable under `[behaviour]`.
- **Ground truth.** Injected crash, SOS, kill and wind-drop riders are incidents from their event time. A manual SOS press is always an incident. Any other station alert is false.
- **Batch station model.**
  - It is the minimal subset of spec 14 that the metrics need (14.2 SOS / ALERT / PRE_ALERT and lost contact; 14.3 auto-SEEN level 1).
  - It does not replace the Elixir rules: the real station is exercised through the twin.
- **RIB autopilot.**
  - It reacts only to frames its own virtual radio decodes, heads for the nearest SOS or ALERT position, stops 5 m short, and answers with SEEN level 2 in the mobile slot.
  - "Reached" means within 20 m of the rider's **true** position.

## Consequences

- Changing any of these alters the numbers in ADR 0010. Re-run `sim sweep` and `sim regress` after changes and update that ADR.
- M8's `analysis/calibrate.py` should fit `n`, `sigma_db`, `mount_loss_db` and the submersion behaviour, and the scenario defaults then follow.

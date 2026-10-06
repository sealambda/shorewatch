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

## Amendment 2026-10-05: review of the channel model and metrics

A code review found no bug in the channel engine: link budget, linear-sum capture, half-open overlap and half-duplex all hold. It did find modelling and metric gaps, now addressed or recorded:

- **GNSS velocity is a noisy vector.** Speed and heading of motion come from one velocity with `speed_sigma_mps` of noise on each of the north and east axes, drawn from a separate stream (labels 8000+), so the other random draws and the ADR 0010 numbers do not move.
  - Before, heading was the rider's true heading with no noise. That hid how badly the station's drifting rule ("every course within ±30°") behaves at drift speeds.
  - A resting rider now reads about 0.19 m/s at a random heading, and heading scatter is about atan(σ / v): roughly 17° at 0.5 m/s.
  - `sim regress` is unchanged to four decimals.
- **Engine-level ALOHA check.** `tests/batch.rs::engine_matches_pure_aloha_without_capture_or_fading` runs the full engine with capture off, σ = 0 and a 5 s interval: G = 0.37 gives 0.484 against e^(−2G) = 0.477 (spec 11.6, ±5%). The older test exercised only `air::resolve`.
- **Position age** (`Summary.position_fresh`, `position_age_p95_s` / `p99_s`) samples, once a second, how old the station's newest position of each riding tag within 3 km is. It measures the operator's view directly, and per-frame delivery only indirectly. In `regression/delivery-30-riders`, over 10 base seeds × 20 runs:

  | Metric | Range over seeds |
  | --- | --- |
  | Delivery ratio (spec 16 row, ≥ 0.85) | 0.849–0.856: one seed of ten fails |
  | Riding time with a station position < 30 s old | 0.969–0.971 |
  | Riding time with a station position < 45 s old | 0.992–0.994 |
  | p99 position age | 41–43 s |

- **Still open:**
  - **Shadowing is drawn per frame**, so stationary tags get independent retries. Mean delivery is unbiased, but run lengths, lost-contact false alarms and the position-age tail are optimistic. A spatially correlated slow component should replace part of σ once M8 survey data shows the split.
  - **Capture is order-agnostic.** Delivery is 0.789 with capture off and 0.853 at 6 dB, so the capture model alone moves the delivery row by about six points. SX126x preamble lock is the M6/M8 question.
  - **The incident flag is sticky** (`incident_since` never clears), so false alerts are only measurable in incident-free scenarios.
  - **`regression/sos-los` is the best case.** The SOS rider is never submerged, and "≤ 2 km" applies only to the start position.
  - **HIL frames bypass the air model.** Frames from the real modem enter the twin without colliding with, or being blocked by, virtual traffic. Autopilot SEENs are recorded for the real modem before the busy and duty checks.

## Amendment 2026-10-06: the open items go to ADR 0016

ADR 0016 (Proposed) takes over the "Still open" list above:

- **Shadowing:** an optional slow component, correlated over distance and optionally time, with the total σ unchanged (`slow_sigma_db`, default 0). The default stays per frame until M8 survey data sets the split.
- **Capture:** an optional `capture = "preamble_lock"`. The default stays `sum` until M6 bench data.
- **Incident flag:** incidents now end at a ground-truth point (spec 11.7), which supersedes the "Ground truth" bullet of the decision above. `sim regress` is unchanged.
- **`regression/sos-los`:** the SOS rows count only SOS pressed within 2 km. A report-only variant, `regression/sos-los-submerged`, adds an intermittently submerged antenna after the SOS.
- **HIL:** real frames are transmissions on the twin's channel. Autopilot SEENs reach the real modem only once the RIB's radio has accepted them.

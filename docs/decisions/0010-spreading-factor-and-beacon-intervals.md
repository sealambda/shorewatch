# 0010 — Spreading factor and beacon intervals (M2)

Date: 2026-10-03 · Status: **Accepted** 2026-10-04 by Giorgio (15 s interval, delivery target ≥ 85%); revisit after M8 calibration

## Context

M2 acceptance asks for an ADR fixing SF and beacon intervals from the capacity sweep (spec 11.3, 17). All numbers below come from `beacon-sim` with the spec 11.1 channel model and its initial guesses: log-distance n = 2.8, σ = 6 dB, mount loss 3 dB, capture 6 dB over the summed interferers, NF 6 dB. The spot geometry is the placeholder upper-Como outline, with riders on the water within 3 km of the station. Collisions dominate inside 3 km: weak-signal losses are below 1%, so these results depend on the capture model, not on path loss.

Commands: `sim sweep --runs 4` (150 grid cells, 1800 s each, `results/sweep.csv`; plot with `uv run analysis/plots.py`) and `sim regress` (spec 16 thresholds, fixed seeds).

## Data

Station delivery ratio for riding tags within 3 km (the spec 16 metric), at SF7:

| Riders | 5 s | 10 s | 15 s | 20 s | 30 s |
| --- | --- | --- | --- | --- | --- |
| 10 | 0.85 | 0.92 | 0.95 | 0.95 | 0.98 |
| 20 | 0.73 | 0.86 | 0.89 | 0.91 | 0.96 |
| 30 | 0.61 | 0.79 | 0.85 | 0.87 | 0.93 |
| 60 | 0.39 | 0.62 | 0.72 | 0.77 | 0.85 |
| 100 | 0.22 | 0.45 | 0.59 | 0.66 | 0.76 |

- **SF8 and SF9 are strictly worse inside 3 km.** At 30 riders and 10 s the delivery ratio is SF7 0.79, SF8 0.65, SF9 0.47. Airtime doubles per SF step, offered load G doubles with it, and nothing is gained back because links inside 3 km already have more than 15 dB of SNR margin at SF7.
- **The channel behaves like pure ALOHA with capture.** At 30 riders and 10 s, G = 0.18, pure ALOHA would give e^(−2G) = 0.69, and capture lifts it to 0.79. The ALOHA sanity test (spec 11.6) passes within ±5%.
- **Tag duty cycle** is 0.61% at 10 s and 0.41% at 15 s, well below the 1.5% that spec 7.6 expects.

Interval comparison, 30 riders at SF7. The interval applies to RIDING, STOPPED and PRE_ALERT; ALERT and SOS stay at 5 s.

| RIDING interval | Delivery (≤ 3 km) | SOS decoded ≤ 15 s (200 runs) | SOS p99 | SEEN round trip p95 | Lost-contact false WATCH / rider-h |
| --- | --- | --- | --- | --- | --- |
| 10 s (spec) | 0.785 | 0.985 | 15.4 s | 15.6 s | 0.002 |
| 15 s | 0.853 | 1.000 | 10.1 s | 10.8 s | 0.005 |
| 20 s | 0.882 | 1.000 | 5.5 s | 10.5 s | 0.019 |

SOS detection improves with longer RIDING intervals because the SOS frames compete with less background traffic from the other tags.

## Findings that affect other sections

1. **The spec 16 delivery target is not reachable at 30 riders and 10 s.**
   - 90% needs a RIDING interval of about 25 s at 30 riders, or at most about 12 riders at 10 s.
   - Per-frame delivery is also not the safety metric. Lost-contact false alarms stay about 50× below their threshold even at 79% delivery, because 12 consecutive losses are rare.
2. **Auto-SEEN on every SOS or ALERT frame (spec 14.3) saturates responders in a mass event.**
   - The case: the spec 11.2 wind-drop scenario, 30 riders, 40 runs.
   - The station and the RIB together sent 541 k SEENs, and 19.5 k were dropped at the 10% duty cap.
   - The SEENs also collide with tag frames: station delivery falls to 0.55.
   - With the experimental rule "stop answering once the tag's frames show `seen_received` (level 1) or `responder_coming` (level 2)" (`station_rules.seen_until_acknowledged = true`):
     - SEENs fall to 3.3 k (−99%), with 3 dropped;
     - ALERT detection p95 improves from 24.5 s to 14.2 s;
     - SEEN round-trip p95 improves from 34 s to 20 s;
     - station delivery rises to 0.68.
3. **The impact path rarely fires after a submerging crash (spec 7.2 row 10 with 7.4).**
   - In `regression/crash-dispatch` (40 runs), only 6 of 40 crash PRE_ALERTs came from `ImpactStillness`; 34 came from the stop timer.
   - The cause: the rider goes under, the tag loses its fix, and the filtered speed stays at the last riding value until the 30 s no-fix rule zeroes it. By then the 10 s `t_impact_window` has expired.
   - Time to the first station alert after a crash is p50 345 s instead of about 40 s.
   - Candidate fixes for M4, to decide on real data: count "no fix" as stillness inside the impact window, measure the window from the first loss of fix, or lengthen `t_impact_window`.

## Decision

Accepted 2026-10-04: SF7, RIDING/STOPPED/PRE_ALERT 15 s, spec 16 delivery row ≥ 85% at 30 riders and 15 s, "answer until acknowledged" (ADR 0009), impact-window fix (ADR 0008). Applied to spec 7.1, 14.3 and 16, `SchedParams::v0`, the simulator defaults and the station.

**The delivery margin is thin** (superseded 2026-10-05: ADR 0013 gates the row on position age instead). At 5× the nightly run count (100 runs) the delivery ratio is 0.8508, so the ≥ 0.85 row has about 0.001 of headroom. Treat it as a tripwire: any change to the channel model, the capture rule or the interval can flip it, and the M8 calibration will move it either way. With these defaults the nightly `sim regress` passes every spec 16 row: delivery 0.853 (≥ 0.85), SOS decoded within 15 s 0.998 over 2000 runs, SEEN round trip within 30 s 0.9985, lost-contact false alarms 0.007 per rider-hour, virtual RIB 20/20.

Original proposal:

- **SF7** for all v0 traffic. This confirms the spec 5 default.
- **RIDING / STOPPED / PRE_ALERT interval 15 s** (spec 7.1 has 10 s). IDLE stays at 30 s and ALERT / SOS at 5 s.
  - At 30 riders this passes the SOS-detection row (100% within 15 s) and keeps lost-contact false alarms 20× below target.
  - It raises delivery from 0.79 to 0.85.
- **Revise the spec 16 delivery row** to "≥ 85% for 30 riders", or replace it with a position-age metric, for example "≥ 95% of riding tags have a station position younger than 30 s".
- **Adopt "answer until acknowledged"** for station and mobile responders (spec 14.3, 7.6).
- **Re-examine the impact window** in M4 replay tuning.

Before the decision the nightly `sim regress` reported `station_delivery_ratio` 0.785 and `sos_detection_15s` 0.9895 (2000 runs) as FAIL at the old 10 s interval.

## Consequences

- If accepted: change spec 7.1 intervals, spec 14.3 auto-SEEN and spec 16 thresholds, then `SchedParams::v0`. That is a behaviour change, not a frame-format change, so no vector bump.
- Capacity beyond about 40 riders per spot needs more channels or a concentrator (spec 19 risk "One channel limits capacity"). The numbers above quantify that. Giorgio confirmed on 2026-10-04 that v0 and the pilot target a school with ≤ 30 tags, so capacity work is post-v0.
- Field calibration in M8 replaces n, σ and the mount and submersion losses. Capture behaviour on real SX1262 hardware is the biggest unknown for these numbers.

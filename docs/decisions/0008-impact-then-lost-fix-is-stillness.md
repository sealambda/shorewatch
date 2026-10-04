# 0008 — Impact followed by loss of fix counts as stillness

Date: 2026-10-04 · Status: Accepted (Giorgio, 2026-10-04)

## Context

Spec 7.2 row 10 escalates "impact ≥ G_impact, then speed < v_stop within t_impact_window" to PRE_ALERT with the short T_cancel_impact. After a real crash the rider usually goes under and the tag loses its GNSS fix. The median speed filter then keeps the last riding value until the 30 s no-fix rule (7.4) zeroes it, and by then the 10 s impact window has expired.

In the simulator (`scenarios/regression/crash-dispatch.toml`, 40 runs) only 6 of 40 crash PRE_ALERTs came from the impact path. The rest waited for the 5-minute stop timer, so the median time to the first station alert after a crash was about 345 s instead of about 40 s (ADR 0010, finding 3).

## Decision

A speed sample older than **`speed_stale_after` (3 s, initial guess, in `Params`)** is stale. "Usable" means a fix whose speed accuracy passes the 1 m/s filter (7.4). Spec 7.8 is amended accordingly.

- Inside the impact window, a stale speed **counts as stillness**, the same as speed < v_stop.
- A stale speed **never confirms riding**: it does not count towards "speed ≥ v_ride for t_ride_confirm" or the ALERT auto-clear. Without this, the median filter's last riding value (held for up to 30 s, 7.4) would take a submerged rider straight from PRE_ALERT back to RIDING.

The second rule surfaced in `rust/core/tests/tag_app.rs::submerging_crash_alarms_within_a_minute`.

## Consequences

- A submerging crash now reaches PRE_ALERT a few seconds after the impact and ALERT after T_cancel_impact (30 s). The rider can still cancel with a short press.
- Measured in `regression/crash-dispatch` (40 runs): time from crash to the first station alert went from p50 ≈ 345 s to **p50 22 s, p95 33 s, max 47.5 s**. 33 of 40 crashes are first seen as the tag's PRE_ALERT (WATCH), the rest as its ALERT.
- The cost is a possible extra PRE_ALERT when a hard fall at speed (≥ G_impact) also drops the fix for more than 3 s. That buzzes only the rider. It becomes a station ALERT only if the rider does not cancel within 30 s and does not ride off.
  - The simulator cannot measure this yet, because simulated falls never generate impacts.
  - M4 replay on phone accelerometer logs must quantify it. `impact_no_fix_after` and G_impact are the tuning knobs.
- **Stale speed never confirms riding** applies in every state, not only after an impact. It goes beyond the option Giorgio chose, and was added because without it the fix did not work (see Decision). The risk is that a moving rider with flaky GNSS takes longer to confirm RIDING, which would open a new false PRE_ALERT path through the stop timer. It was measured A/B with the scenario override `[tag] speed_stale_after_s` (3 s against 10⁶ s, i.e. the old behaviour), 40 runs, about 2350 rider-hours each:

  | Scenario | False PRE_ALERT / rider-h (3 s vs off) | False ALERT / rider-h (3 s vs off) |
  | --- | --- | --- |
  | `regression/baseline-no-incidents` | 0.0009 vs 0.0009 | 0 vs 0 |
  | `e2e/upper-como-30-riders-no-rib` (falls, rests, relaunches) | 0.0026 vs 0.0026 | 0.0004 vs 0.0004 |

  No measurable change in the simulator. The GNSS outage model is an initial guess, so M8 field data should recheck this.
- Behaviour change only; frame formats and test vectors are unchanged.

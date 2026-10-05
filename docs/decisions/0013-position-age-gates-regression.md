# 0013 — Position age gates the delivery regression

Date: 2026-10-05 · Status: Accepted (Giorgio, 2026-10-05). Supersedes the delivery threshold in ADR 0010.

## Context

ADR 0010 set the spec 16 row to "per-frame station delivery ≥ 85% at 30 riders, 15 s" and called its 0.001 headroom a tripwire. A review of the simulator showed it is closer to a coin flip.

Re-running the row with 10 base seeds (20 runs each) gives delivery 0.849–0.856: a mean of about 0.852, an SD of about 0.002, and one seed in ten fails. Any change to the random draw order can flip PASS/FAIL without a real regression. The capture assumption alone moves the value by six points (0.789 with capture off, 0.853 at 6 dB).

Per-frame delivery is also not what the operator sees. The map shows each rider's last known position. ADR 0010 already proposed a position-age row instead.

## Decision

- The spec 16 row gates on **position age**: for riding tags within 3 km of a station, sampled every second, the station holds a position younger than 30 s for ≥ 95% of the time.
- Per-frame delivery stays in `sim regress` as a report-only `INFO` line and in every batch summary.

Measured on `regression/delivery-30-riders` (10 seeds × 20 runs):

| Metric | Range over seeds |
| --- | --- |
| Position younger than 30 s | 0.969–0.971 (about 20 SD above 0.95) |
| Position younger than 45 s | 0.992–0.994 |
| p95 / p99 position age | 26–27 s / 41–43 s |

## Consequences

- The nightly no longer flips on unrelated simulator changes, but a real loss still fails it (same scenario, 20 runs):

  | Change | Per-frame delivery | Position younger than 30 s |
  | --- | --- | --- |
  | Baseline (30 riders, 15 s, SF7) | 0.853 | **0.971** |
  | 45 riders | 0.785 | 0.944 ✗ |
  | 60 riders | 0.722 | 0.910 ✗ |
  | 20 s interval | 0.883 | 0.933 ✗ |
  | 30 s interval | 0.920 | 0.900 ✗ |
  | SF8 | 0.750 | 0.924 ✗ |

  The old delivery row would have *passed* a longer interval, which makes the operator's view worse. Position age catches it.
- Shadowing is drawn per frame (ADR 0011 amendment), which makes the position-age tail optimistic for stationary tags. Riding tags, the scope of this row, move enough that per-frame draws are a fair model. M8 survey data revisits both.

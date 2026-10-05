# 0027 — Drifting is computed from positions

Date: 2026-10-05 · Status: Accepted (Giorgio, 2026-10-05)

## Context

Spec 14.2 raises WATCH for a rider drifting: over 5 minutes, a mean speed of 0.2–1.0 m/s, heading within ±30°, not RIDING. ADR 0021 read that as every *reported* course (u-blox heading of motion) being within 30° of the window's circular mean.

The simulator used to report the rider's true heading with no noise, so the rule looked fine in the twin. With a u-blox-like velocity noise model (ADR 0011 amendment: 0.15 m/s per axis), the per-window detection probability of that reading is:

| Drift | Calm | With 0.3 m/s wave motion |
| --- | --- | --- |
| 0.3 m/s | 0% | 0% |
| 0.5 m/s | 16% | 0% |
| 0.8 m/s | 88% | 9% |

The e2e `wind_drop → Drifting` test passed only because one of 30 drifting riders was fast enough.

## Decision

Compute drifting from positions, keeping the spec 14.2 thresholds:

- **Speed** is the net displacement between the oldest and newest valid fix in the window, divided by the time between them.
- **Heading** passes when every segment of `drift_segment_s` (60 s, initial guess) heads within ±`drift_heading_tol_deg` (30°) of the net bearing.
- The rule still needs at least 5 valid fixes spanning ≥ 80% of the window, and a latest state other than RIDING.

In the same noise model this detects 0.3–0.8 m/s drift in about 100% of windows, with or without wave motion, and never at rest.

## Consequences

- A rider slowly paddling or swimming their gear in a straight line also matches. It is a visual WATCH, and arguably someone worth watching.
- At the 0.2 m/s lower edge a 60 s segment is only 12 m, so GNSS noise can break the heading test. Detection there is weaker by design.
- Drifting no longer uses reported speed or course. Ashore still uses reported speed below 1 m/s, which is safe: a rider at rest reads about 0.19 m/s. Tests: `test/station/rules_engine_test.exs` (drifting tracks with GNSS jitter and random reported courses) and the e2e `wind_drop → Drifting`.

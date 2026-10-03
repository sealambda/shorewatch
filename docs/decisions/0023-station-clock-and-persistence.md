# 0023 — Station rule clock and write batching

Date: 2026-10-03 · Status: Accepted

## Context

The e2e suite runs the station against `sim twin --speed 20` (spec 16). Rule thresholds such as 120 s lost contact and 5 min drift are in simulated time. SEEN must leave within the 400 ms shore slot, which is 20 ms of wall time at 20×. Thirty tags at 20× produce about 60–120 frames per second.

## Decision

- **`Station.Clock`** gives the rule clock in ms:
  - System mode: monotonic time × `BEACON_TIME_SCALE` (default 1.0).
  - Manual mode (tests): driven by `set/1` and `advance/1`.
  - Rule ticks run every `tick_ms / time_scale` wall milliseconds.
  - Database rows keep wall-clock UTC.
- **SEEN scheduling ignores the rule clock** and uses `rx_done_us` on the modem clock, so it is correct at any twin speed.
- **The hot path stays off SQLite.** On RX the order is: decode, replay check in ETS, then SEEN scheduling, and only then rules and persistence. `frames`, `positions` and replay windows are batched by `Station.Store` every 500 ms.

## Consequences

- Against the Python fake twin at 20×, SEEN reached the modem before its slot in five out of five runs (`mix test --include fake_twin`).
- A crash loses at most half a second of replay-window updates. A replayed frame from that half-second could be accepted once, which is acceptable for v0 (spec 6.4 already accepts forgeable frames with the shared key).

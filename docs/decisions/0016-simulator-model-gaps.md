# 0016 — Simulator model gaps: incident ends, HIL on air, pessimistic SOS, channel options

Date: 2026-10-06 · Status: Accepted 2026-10-12 by Giorgio. Closes the "Still open" list of ADR 0011 (amendment 2026-10-05) and amends the HIL bridge of ADR 0012.

## Context

The ADR 0011 review left five gaps:

- Two bias the numbers: the incident flag is sticky, and `regression/sos-los` is the best case.
- One makes HIL unfaithful: real frames bypass the air model.
- Two are channel uncertainties, per-frame shadowing and order-agnostic capture. Their real values wait for M8 survey data and M6 bench data, so they get switches, not new defaults.

## Decision

### 1. Incidents end at a ground-truth point

An incident is open while the rider is in trouble by ground truth (the rider's `condition`), not from its start forever. An alert is true while one of the rider's incidents is open, and false otherwise. Spec 11.7 has the table.

- **Manual SOS** (a hold by a rider not in trouble) ends when the tag leaves SOS.
- **Injected SOS** ends when the rider cancels it with a 10 s hold. The rider rides on.
- **Wind drop** ends when the drifting rider reaches the shore. Until now the rider stopped at the water's edge and stayed stranded forever. Now the rider is ashore and safe there.
- **Crash and kill** never end.
- **Not an end:** a SEEN level 3, or a RIB reaching the rider. The simulator does not model the pickup, so the rider is still in the water, and later alerts about them are about a rider in trouble.
- **Metrics.**
  - `Incident.end_s` records the end.
  - `time_to_alarm_s` leaves out incidents that ended before any alarm: they are neither detections nor misses.
  - A rider whose incident ends answers the next pre-alert buzz as a rider in normal condition (the pending decision is redrawn).

No incident ends in any regression scenario, so `sim regress` is unchanged. In `upper-como-30-riders-wind-drop` (20 runs; wind drop at 3600 s):

| Metric | Before | After |
| --- | --- | --- |
| Incidents (crash + wind drop) / ended in the run | 600 / 0 | 600 / 234 |
| Rider-hours on the water | 1174.9 | 1037.5 |
| False alerts (count) | 3 | 448 |
| False alerts per rider-hour: `tag_prealert` / `tag_alert` / `lost_contact` | 0.0017 / 0 / 0.0009 | 0.364 / 0.061 / 0.0067 |
| PRE_ALERT entries while ashore | 0 | 570 |
| Wind-drop time to alarm: n, p50, p95 | 580, 549 s, 1094 s | 493, 546 s, 1035 s |
| ALERT detection: n, p95 | 598, 14.7 s | 554, 10.7 s |
| SEENs sent / refused | 1619 / 4 | 1487 / 1 |

Station delivery and position age do not move.

### 2. HIL frames are transmissions on the twin's channel

- **Timing.** A real frame occupies `[t, t + airtime)` from the twin time `t` at which it arrives. Its twin `rx_done` is `t + airtime`, and the real-to-twin clock offset for SEENs is taken from that.
  - The literal interval `[rx_done − airtime, rx_done)` lies in the past. Virtual frames that ended inside it were already resolved without the real frame, so capture would be one-sided.
  - Shifting the real frame by one airtime (62 ms at SF7) keeps capture symmetric. It changes no statistics, because the real tag's timing is unrelated to the virtual tags'.
- **Position and power.** The frame is sent from the position it carries, else from that tag's last position.
  - A position outside the spot does not count: outside the water polygon, or more than 10 km from the spot origin when the scenario has none.
  - With no usable position, every twin receiver gets the frame at the real RSSI. That is the M7 desk case, where the tag has no fix or one far from the lake.
  - Twin hosts always see the real RSSI and SNR, as before.
- **Responder acceptance.** Internal responders (the batch station model and the RIB autopilot) now accept or refuse a SEEN when they schedule it, as a modem does (spec 8, ADR 0012):
  - refused if it overlaps a transmission the radio has already accepted, the twin host's included;
  - refused if the duty ledger is full; the ledger is charged on acceptance.

  An autopilot SEEN for a real tag reaches the real modem only after it is accepted. Before, it went out ahead of the checks. `seen_sent` still counts transmissions.

Every per-run JSON is byte-identical before and after: the four regression scenarios and the wind drop, 20 runs each.

### 3. SOS rows: ≤ 2 km at the SOS, plus a pessimistic variant

- **Distance at the SOS.** Each SOS and ALERT episode records the rider's true distance to the nearest station when it started (`station_distance_m`). The SOS rows count only SOS pressed within 2 km.
  - In `sos-los`, 479 of 2000 runs had rider 3 beyond 2 km at 600 s, up to 3.9 km away. Riders start within 2 km but ride for 10 minutes first.
  - The run count stays 2000, which leaves 1521 SOS in the sample.
- **Pessimistic variant.** `regression/sos-los-submerged` uses the same seed, so its runs pair with the best case.
  - `submerged_s = [5, 20]` on the SOS event sends the antenna under right after the first SOS frame. It then alternates with the crash model's surface time, 10–60 s.
  - `sim regress` reports it as `INFO` and does not gate on it. A threshold is Giorgio's decision (spec 16, 19).

| Over SOS pressed ≤ 2 km | Best case before (all 2000 runs) | Best case after (n = 1521) | Submerged, report only (n = 1521) |
| --- | --- | --- | --- |
| Decoded within 15 s | 0.9980 | 0.9980 | 0.9191 |
| SEEN within 30 s | 0.9985 | 0.9993 | 0.9671 |
| Detection p50 / p95 / p99 | — | 0.1 / 5.3 / 10.2 s | 0.1 / 19.6 / 24.4 s |
| SEEN p50 / p95 / p99 | — | 0.5 / 10.3 / 16.0 s | 16.2 / 26.6 / 35.9 s (1 never) |

The first SOS frame is decoded in 86% of runs in both cases: 14% are lost to collisions with 30 riders. In the submerged case the SEEN that answers it arrives while the antenna is under. The tag is then heard again, and answered, only after surfacing, 5–20 s later.

### 4. Correlated shadowing and order-aware capture: options, defaults unchanged

- **Slow shadowing** (`slow_sigma_db`, default 0 = off; `slow_decorr_m` 50 m; optional `slow_decorr_s`):
  - **Split.** σ² = σ_fast² + σ_slow². The fast part stays per frame and link.
  - **Field.** The slow part is a field per link with Gudmundson's exponential correlation (Gudmundson 1991) over the position of the link's moving end, times an exponential in time when `slow_decorr_s` is set.
  - **Construction.** A spectral sum of 64 cosines whose parameters are hashed from (seed, link). It is a pure function of position and time, so ADR 0011's determinism holds: it does not depend on evaluation order, frame IDs or other receivers.
  - **Tests.** Correlation e^−1 at 50 m and e^−2 at 100 m. An idle receiver added to a scenario leaves every other metric identical, with the options on or off. `sim batch` gives the same results with 1 and 3 threads.
- **`capture = "preamble_lock"`** (default `"sum"`). A receiver locks onto the first detectable preamble it hears.
  - A later frame takes the lock only during that preamble (8 + 4.25 symbols, 12.5 ms at SF7), and only if it is ≥ `capture_db` stronger.
  - A frame that arrives later is lost: no resynchronisation during a header or payload.
  - The locked frame must still pass the sum rule.
  - This is the usual reading of the SX127x capture measurements (Bor et al. 2016, "Do LoRa low-power wide-area networks scale?"; Rahmadhani and Kuipers 2018, "When LoRaWAN frames collide"). SX1262 behaviour is the M6 bench question.
  - The lock only adds a condition, so it is never more optimistic than `sum` (tested).
- **Defaults are identical.** The `sim regress` JSON and text, and the per-run JSON of seven scenarios × 20 runs, match the output before this change byte for byte.

Sensitivity on `regression/delivery-30-riders` (20 runs, the nightly count). Lost contact is on `regression/baseline-no-incidents` (10 runs). Slow σ = 4.24 dB, half the variance.

| Channel | Position < 30 s | < 45 s | Delivery (≤ 3 km, riding) | Age p95 / p99 | Collision rate | Lost-contact false WATCH / rider-h |
| --- | --- | --- | --- | --- | --- | --- |
| Default (sum, per-frame σ) | **0.9706** | 0.9931 | 0.854 | 27 / 42 s | 0.152 | 0.0017 |
| Slow, 50 m | 0.9709 | 0.9930 | 0.855 | 26 / 42 s | 0.150 | 0.0051 |
| Slow, 500 m (extra) | 0.9698 | 0.9928 | 0.854 | 27 / 42 s | 0.152 | 0.0272 |
| `preamble_lock` | 0.9625 | 0.9910 | 0.828 | 28 / 44 s | 0.175 | 0.0034 |
| Both (slow 50 m + lock) | 0.9626 | 0.9907 | 0.829 | 28 / 44 s | 0.174 | 0.0051 |

- **Riding tags barely notice slow shadowing.** At 7–13 m/s they cross 50 m in about 5 s, less than the 15 s interval, which confirms ADR 0013's assumption. Stationary tags do notice it: lost-contact false alarms rise 3× at 50 m and 16× at 500 m, but stay below the 0.1 threshold.
- **Capture order matters more.** Preamble lock costs 2.6 points of delivery and 0.8 points of position freshness, but every row still passes.
- **Cost.** Slow shadowing adds about 20% CPU, preamble lock about 5%; neither is paid when off.

## Consequences

- **`sim regress`.** The rows that moved are listed in section 3; every other row is identical to four decimals and in full JSON. The run takes about 7 s instead of 4, because of the extra scenario. The SOS lines now print `n=` for the episodes counted.
- **Wind-drop figures.** The wind-drop scenario's alert and SEEN counts moved (table in section 1). ADR 0010's wind-drop figures predate several model changes, so re-run before quoting them.
- **Beached riders** stay where they land with the tag on, so their later pre-alerts count as false. That is the operator's view if riders keep their tags on ashore, and an upper bound if they walk home or switch off.
- **HIL (M7, [HW]).** On a desk the real tag has no fix on the spot, so it behaves as before, plus collisions.
  - With 30 virtual riders at 15 s, about one real frame in five overlaps a virtual one. At a desk's strong real RSSI the real frame usually survives and the virtual one is lost.
  - The pty HIL test (3 riders, about 2% overlap) now repeats the tag's SOS until it is heard.
  - The real modem's own late, busy and duty checks still apply.
- **M8** fits `slow_sigma_db`, `slow_decorr_m` and possibly `slow_decorr_s` (`analysis/calibrate.py`). **M6** measures SX1262 capture with timed pairs of frames and picks the rule. Neither default changes before then.
- **Open for Giorgio:**
  - a threshold for the submerged SOS row, or keep it report-only;
  - whether beached riders should walk back to the launch zone or switch off.

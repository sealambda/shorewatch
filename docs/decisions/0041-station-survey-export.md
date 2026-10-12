# 0041 — Station survey export and condition marks

Date: 2026-10-06 · Status: Accepted 2026-10-12 by Giorgio

## Context

M8 (spec 17) fits the simulator's channel to field data with `analysis/calibrate.py`. It reads survey CSVs with one row per received frame: `time_iso, tag_id, lat, lon, distance_m, rssi_dbm, snr_db, seq_gap[, condition]`. The censored fit counts every frame missed in a `seq_gap` as a draw below sensitivity, at the distance and condition of the next received row.

Tags already have a test mode: 2 s beacons with the `test_mode` flag (spec 7.8, 10). The station already stores every frame it accepts in `frames`, with RSSI and SNR, the decoded wire fields and `receiver_id`. Nothing turned these into the CSV. The station also cannot know whether an antenna was held up, mounted or under water.

## Decision

Spec 14.8 is normative; this records why.

- **Marks are `events` rows.** An operator records a `survey_mark` event: tag, condition, optional label, `at` and actor. A `survey_mark_void` event withdraws one.
  - No migration is needed.
  - `events` is already the append-only audit log and the future sync outbox (spec 14.6), and who recorded which condition belongs there. Withdrawing by a void row keeps the log append-only.
  - Marks are few, so reading every mark event is cheap even though `kind` has no index. The Janitor never purges `events`, so marks outlive the frames they describe. That is harmless.
- **Mark time.** `at` defaults to now. An explicit UTC time lets the boat crew's written notes be entered after the run; up to 60 s ahead of the station clock is accepted, for a phone's clock. A mark applies from its time until the tag's next mark. Of two marks for the same moment, the one recorded later wins. Unmarked frames are `riding`, calibrate's own default.
- **Rows.**
  - Only the station's own receiver (`receiver_id` = station ID), and only BEACON and SOS.
  - By default only frames with `test_mode`; `all=1` adds the rest.
  - Rows are dropped when the frame has no position (6.2, ADR 0026), a 0,0 position, or `fix_age` above `max_fix_age_s`. The threshold is 30 s, an initial guess: the tag itself trusts a fix for 30 s (7.8). Requiring `fix_valid` (fix ≤ 3 s old) would drop most submerged frames, because a tag under water loses its fix while barely moving, and the float test needs exactly those frames. `fix_valid`, `fix_age_s` and `h_acc_m` are exported so the analysis can be stricter.
- **Distance is horizontal, as in the simulator.** `World::path_loss` (`rust/sim/src/world.rs`) feeds both `log_distance` and `two_ray` the planar distance between tag and station on the spot's equirectangular projection. Antenna heights only enter `two_ray`, as separate parameters. The export uses the haversine distance from the spot's `station` point (`Station.Geo.distance_m`), which matches that projection to about 0.1% across a spot a few kilometres wide: about 0.01 dB of path loss. A 3D distance would differ by less than 0.05 dB beyond 150 m from a 12 m mast. Even so, the fitted `n` would then describe a slightly different model from the one the scenarios run.
- **Sequence gaps.**
  - Counted per tag, in time order, over every frame the station's receiver accepted, before any row is dropped. A frame received without a fix was not missed, so it ends a gap.
  - The frame just before a `from` bound seeds the first row's gap.
  - Steps are taken modulo 2^24. A duplicate, or a backwards step such as a re-keyed tag restarting at 0 (ADR 0033), counts 0.
  - A rebooted tag jumps to its next reserved block (6.5, ADR 0033), up to 1024 seqs that were never sent. Calibrate would read them as hundreds of frames below sensitivity at one distance, biasing n and σ upwards. So each gap is capped at round(elapsed / `test_mode_interval_s`) − 1. The interval is station config, 2 s as an initial guess (`beacon_core::params::test_mode_interval`). With the tag's ±10% interval jitter, gaps up to 4 frames are never clipped, and longer ones rarely by one frame.
  - Elapsed time is `received_at` scaled by the rule clock's time scale, so a twin run at 20× that is exported in the same session is capped in simulated time.
  - With `all=1`, the 2 s cap is only an upper bound for slower intervals: it still stops reboot jumps.
- **Units and format.**
  - UTC ISO 8601 times with milliseconds.
  - RSSI in dBm and SNR in dB: `Station.Radio` divides the modem's ×10 values before they are stored.
  - lat/lon from the raw i24 fields to 6 decimals, and `tag_id` as 6 hex digits.
  - Extra columns after calibrate's: `label, seq, fix_valid, fix_age_s, h_acc_m, state, test_mode`. RFC 4180 quoting.
- **Access.**
  - The `/survey` page is linked from Setup, not from the main navigation, which stays focused on alerts.
  - Adding marks and the download need the operator PIN when one is set (`OperatorAuth.can_act?`), as for every action. Every download is logged as a `survey_export` event with actor, row count and options.
  - Without a PIN anyone on the station Wi-Fi can download, as they can already watch the live map. Set a PIN for surveys.
- **Contract test.** A station test drives frames through the fake modem and compares the export with `analysis/tests/fixtures/station_survey.csv` byte for byte. `analysis/tests/test_station_survey.py` loads the same file with `calibrate.load_surveys` and runs a fit. `calibrate.py` is unchanged.
- **Retention.** `Station.Janitor` deletes frames older than `frames_retention_days` (7, ADR 0029) every hour. The survey procedure must export within 7 days of the run; in practice, at the end of each field day.
- **Memory.** The export reads one tag at a time and only the JSON fields it needs (SQLite `json_extract`). It builds the CSV in memory: a field day with three tags in test mode is about 40,000 rows, a few megabytes.

## Consequences

- A range run or float test needs no laptop on the beach: the operator marks conditions on a phone and downloads the CSV that calibrate reads.
- Times are UTC everywhere on the station. The survey page shows the station clock so the crew's local-time notes can be converted. A wrong offset shifts every mark.
- The export is only as good as the spot's `station` point: it must be the real antenna position.
- The twin's tags beacon in test mode only if the scenario sets `[tag] test_mode = true`. Otherwise a twin demo needs "include frames without test mode".
- **Round trip, 2026-10-06.** `scenarios/upper-como-survey.toml` runs one test-mode tag on a known channel in the twin at 20×. The station's export (1515 rows at 2.2–3.5 km, 91 frames missed) went through calibrate:

  | | n | σ (dB) |
  | --- | --- | --- |
  | Scenario (truth) | 3.0 | 6.0 |
  | Censored fit (default) | 2.99 | 5.97 |
  | Least squares (`--least-squares`) | 2.97 | 5.32 |

  The chain from twin to station to calibrate is consistent, and the censored fit removes the σ bias. Mount loss stays at its prior because the twin has no `reference` condition.
- The M8 field procedures (`docs/procedures/`) still have to be written; they should name the export step and the 7-day window.

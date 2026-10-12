# 0075 — Power of Ten review: station

Date: 2026-10-11 · Status: Accepted 2026-10-12 by Giorgio. Every finding is addressed (2026-10-11). The core and firmware half is ADR 0039.

## Context

Holzmann's ten rules were applied to `station/lib`, the `beacon_nif` NIF, `station/assets/js`, the simulator and the tools, with the standard profile: the rules' intent, 70-line functions.

The review traced:

- modem bytes through the NIF into the Tracker, Rules, Alerts and Responder;
- LiveView events from the browser;
- every call that can fail, asking each time whether the operator would still hear an SOS.

## Findings

Ranked by consequence. "Owner" means the fix needs a decision from Giorgio (spec 19).

| # | Finding | Where | Status |
| --- | --- | --- | --- |
| 1 | **"Responding" is lost after a Responder-only restart.** ADR 0071 assumed a station restart resets every episode counter. A crash of the Alarm or the Responder (`rest_for_one`) restarts the Responder and Alerts but not the Tracker. `Alerts.init` re-applies level 2 under episode 0, and Ingest's next frame carries the Tracker's episode (at least 1), so the level falls back to 1. A tag that already set `seen_received` then gets no SEEN at all, and the rider is never told help is coming. The tests crash only the Tracker or the whole pipeline. | `responder.ex` `init`, `alerts.ex` `init` | Fixed (batch 1) |
| 2 | **The only audible alarm is a one-shot browser chime.** Builds use `Alarm.Console` until the M8 GPIO alarm. The chime plays 0.65 s once, when an alert is first raised. A WATCH→ALERT escalation updates the same row, so it is silent. Alerts raised while the page was disconnected never chime. Before the first click the `AudioContext` stays suspended, with no sound and no sign of it. | `config/config.exs`, `live_common.ex`, `assets/js/chime.ts` | Fixed: a repeating alarm and a sound banner (ADR 0085) |
| 3 | **A failed SQLite write stops alerting and can stop the app.** Triggers: disk full, an SD card remounted read-only, a corrupt file. `Repo.insert!` in `Alerts` raises before a new SOS reaches memory or the alarm. `Events.log` raises inside `Rules.start_deaf`, so Rules crash-loops. `Responder.init` asserts its seq reservation, so it cannot start. The pipeline exceeds its restart intensity, and the top supervisor then stops the app. | `alerts.ex`, `rules.ex`, `responder.ex`, `events.ex` | Fixed: memory first, `storage_down` ALERT, degraded Responder (ADR 0077) |
| 4 | **The modem's radio settings are never checked.** CONFIG write results are discarded. `GET_STATUS` is sent only on connect and HELLO, and its `config` is never compared with `Config.radio()`. A modem on the wrong frequency or spreading factor still answers PING. Only the silence rule notices, and it needs at least 3 active tags. | `radio.ex` | Fixed: STATUS polled and compared, `config_mismatch` (ADR 0078) |
| 5 | **No modem configured means no radio-down alarm.** With `BEACON_MODEM` unset, `link_ok?` is true, so `radio_down` is never raised (ADR 0025). | `rules.ex` | Fixed: production refuses to start without `BEACON_MODEM` (ADR 0078) |
| 6 | **No recovery after PONG timeouts.** A stale PONG raises `radio_down`, but the Radio never closes and reopens the port. A re-enumerated `ttyACM1` is not found again. | `radio.ex` | Fixed: the link is closed and reopened (ADR 0078) |
| 7 | **A narrow race can clear `radio_down` without proof.** While the Radio restarts, `health/0` reports `configured: false`. Rules ends the deaf period and resolves `radio_down` as restored, against spec 14.2 and ADR 0072, and the operator's acknowledgement is lost. | `rules.ex` `health` | Fixed (batch 2) |
| 8 | **Crashes upstream of the Radio drop frames.** Under `rest_for_one`, a crash in Alerts, Rules or Ingest restarts the Radio, and `GenServer.cast` to a dead Ingest returns `:ok`. This is ADR 0024's design. Suspicion: the Janitor's hourly `delete_all` over 7 days of rows may hold the write lock past `busy_timeout`, so the insert in finding 3 raises. The Responder logs `seen_rejected` synchronously. | `janitor.ex`, `responder.ex` | Fixed in part (batch 2): chunked deletes, `log_async`; the rest is ADR 0024's design |
| 9 | **The Store drops a failed flush.** Frames, positions and `seen_tx` are logged and dropped, and frames are the restart-recovery source. | `store.ex` | Fixed with 3 (ADR 0077) |
| 10 | **The survey export can exhaust memory.** The time range is optional, rows are loaded with `Repo.all`, and the CSV is built as one binary. A 7-day export on a Pi can kill the BEAM, and the alarms with it. | `survey.ex`, `survey_controller.ex` | Fixed: range required, streamed (ADR 0079) |
| 11 | **The Radio's `pending` list is unbounded,** and replies match first-in-first-out with no token, so one lost `TX_DONE` misattributes every later rejection. | `radio.ex` | Fixed (batch 2): capped at 8 |
| 12 | **The simulator discards `TagApp::handle` errors.** A full action buffer or a frame that fails to encode, which the firmware must handle, is invisible to every twin and regression run. | `rust/sim/src/world.rs` `tag_handle`, `replay.rs` | Fixed (batch 1) |
| 13 | **The e2e RIB test checks `seen_level` once,** the moment the RIB is within 20 m. Spec 15 rule 5 asks only that the RIB reach the rider over RF, so the SEEN may arrive a beacon later. It failed once under load. | `test/e2e/twin_e2e_test.exs` | Fixed (batch 1) |

Lower priority:

- Browser ids go through `String.to_integer`, which crashes only that tab's process.
- `Tracker.accept` reads `track_window_s` without the default `restore_frames` uses.
- `map_hook.ts` `init` is 254 lines long.

Checked and fine:

- **The NIF:** no `unwrap`, fixed stack buffers, range-checked integer terms. Rustler turns panics into `{:error, _}`.
- **Atoms:** no `String.to_atom` on input.
- **Bounded growth:** the Radio receive buffer is capped at 4096 bytes. The ETS table grows only per authenticated sender. Tracks are bounded by the 30-minute window. Map updates are batched every 250 ms.
- **Write before memory:** ack, Responding, resolve and auto-clear write before they update memory and the alarm, so an alert is never acknowledged or cleared before it is stored.
- **The map hook cannot stop the chime:** each `handleEvent` is its own listener, and the chime is pushed first.

## Scanner classification

- **R1, 14 recursions:** each is bounded by the input length, by at most 3 levels, by a single re-dispatch or by a deadline. They get `p10: allow R1` deviations. `Engine.segments` is the only non-tail recursion over runtime data (about 5 segments) and becomes a loop.
- **R4:** the HEEx `render` functions are markup. `map_hook.ts` `init` should be split into source, layer and handler setup.
- **Simulator and tools:** the provisioning loops end at a deadline, and `first_ring` recursion follows the GeoJSON's fixed shape. The `let _ =` discards in the twin's I/O are acceptable, apart from finding 12.

## Decision

Every finding is addressed, through the batches and the owner decisions in the improvement log below; the table's Status column says where. The scanner classification is applied: `Engine.segments` is a loop, and the 15 remaining recursions carry a `p10: allow R1` comment with their bound.

Still open:

- `drawImage` (87 lines) and `render` (86) in `map_hook.ts` are over 70 lines, left for a later pass.
- Browser ids still go through `String.to_integer`: a bad id crashes only that tab's process, which reconnects.
- The production guard against a missing `BEACON_MODEM` has no host test; the NixOS VM check boots with a device that does not exist.

## History

The plan as reviewed (2026-10-11): batch 1 without an owner decision (1, 12, 13, each with a failing test first), then batch 2 (7, 8, 11), then 2 to 6, 9 and 10 once Giorgio decided. The log records each batch as it landed.

### Improvement log

**Batch 1 (2026-10-11).**

- **#1, Responding lost after a Responder crash.** `Responder.init` seeds its episodes from the Tracker, which outlives the crash. `restart_test.exs` has a test that crashes only the Responder; it failed before the fix, with no SEEN sent at all. A full restart still starts every episode again, as ADR 0071 says.
- **#12, simulator errors.** `world::check_handled` stops a twin or regression run on any `TagApp::handle` error other than `SeqExhausted`. `just regression` passes, so no run had been hiding one.
- **#13, e2e race.** The RIB test waits up to 30 s (about 600 s of simulated time at 20×) for level 2 to reach the tag.

**Batch 2 (2026-10-11).**

- **#7, `radio_down` cleared by a Radio restart.** Rules now reads an absent Radio as it reads a hung one: configured, link down. `restart_test.exs` stops the Radio under an acknowledged `radio_down`; before the fix the next tick closed it as restored. It now stays open and acknowledged, the station is deaf meanwhile, and it clears on the restarted Radio's first PONG.
- **#8, crashes upstream of the Radio.**
  - The Janitor deletes in chunks of `delete_chunk` rows (1000, an initial guess) until a chunk comes back short, so no single delete holds SQLite's write lock for an hour of rows. A new index on `positions.ts` lets each chunk, and the short last one, find its rows without a table scan; `frames.received_at` already had one. A `delete_chunk` below 1 counts as 1. The test checks that the loop deletes every expired row; no host test can reproduce the lock contention itself.
  - The Responder logs `seen_rejected` with `log_async`, like `seen_tx` (ADR 0070), so a rejection never waits on SQLite.
  - The rest of the finding is ADR 0024's design and stays.
- **#11, unbounded `pending`.** At most 8 TX wait for a reply, twice the modem's 4-deep queue (spec 10.5). Beyond that the oldest fails with `no_reply` (spec 14.7). The cap bounds the list; replies still match first-in-first-out, so after one lost `TX_DONE` each later `TX_DONE` still answers the request before its own, until a HELLO or a closed link clears the list.

**Lower priority (2026-10-11).** `Tracker.accept` and `restore_frames` read `track_window_s` through one helper with the 1800 s default. `String.to_integer` on browser ids stays: a bad id crashes only that tab's process, which reconnects.

**Owner decisions (2026-10-11).** Giorgio took the proposed defaults for #2 to #6, #9 and #10.

- **#2, one-shot chime.** Every page repeats the ALERT or SOS sound every 5 s while the server's alarm level is on, with a siren for SOS, sounds at once when the level rises or a page loads, and shows a banner while the browser blocks sound (ADR 0085). `operator_flow_live_test.exs` checks that every page carries the level and the period, follows escalation and acknowledgement, and that a page opened late starts with the alarm on.
- **#3 and #9, a failed write stops alerting; the Store drops a failed batch silently.** Alerts change memory first and write the whole row after, best-effort; `Events.log` and `Config.put` return an error instead of raising; every write reports to `Station.Storage`, and Rules raises a `storage_down` ALERT until a write succeeds, when every open alert is written again. The Responder answers within its stored reservation and retries it every 5 s off the SEEN path (ADR 0077). `storage_down_test.exs` makes the test connection `query_only` and checks that an SOS still alarms and gets its SEEN, that the operator can ack and press Responding, that `storage_down` clears on proof and the changed alert is then stored, that `radio_down` and `storage_down` never clear each other, and that the Responder starts and answers after a retry. Each failed first.
- **#4, #5 and #6, the modem is never checked; no modem, no alarm; no recovery.** The Radio polls STATUS every 30 s with its PINGs, compares the config with `Config.radio()`, re-sends CONFIG on a mismatch and reports `config_mismatch` after two in a row, which Rules treats as a link fault. A link without PONG for `radio_down_after_s` plus one PING interval is closed and reopened. `config/runtime.exs` refuses a production start without `BEACON_MODEM`, and the NixOS module requires `modemDevice` (ADR 0078). `radio_test.exs` checks the mismatch, the re-sent CONFIG, `radio_down` and its clearing, the poll interval and the reopening; each failed first. The production guard has no host test; the NixOS VM check boots with a device that does not exist.
- **#10, the survey export can exhaust memory.** `from` is required, an empty `to` is `from` plus 24 h, and a longer, empty or reversed range is refused. The CSV is streamed tag by tag with `Repo.stream` in one read transaction and sent with `send_chunked` (ADR 0079). `survey_live_test.exs` checks the range rules and that the response is chunked, and asserts that SQLite runs in WAL mode, so the read never blocks a write. The range and chunked tests failed first; the WAL assertion is a guard and passed from the start.

**Scanner classification applied (2026-10-11).**

- **R1.** `Engine.segments` is a `Stream.unfold` loop. The 15 remaining recursions carry a `p10: allow R1` comment that states their bound: the 14 the review listed, plus the survey controller's one re-dispatch into the chunked response (ADR 0079).
- **R4.** `map_hook.ts` `init` only builds the map. Its layers are added on load by `addSpotLayers`, `addTrackLayers`, `addMarkerUnderlays`, `addLabelLayers` and `addTagLayers`, in the same drawing order, and the click handlers are bound by `bindTagHandlers`; the longest of them is 64 lines. Two functions the scanner did not list are also over 70 lines, `drawImage` (87) and `render` (86); they are left for a later pass.


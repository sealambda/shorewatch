# 0079 — The survey export covers at most 24 hours and is streamed

Date: 2026-10-11 · Status: Accepted (Giorgio took the proposed defaults, 2026-10-11)

## Context

ADR 0075 #10. The survey export (spec 14.8, ADR 0041) made the time range optional, loaded rows with `Repo.all` and built the CSV as one binary. Seven days of frames from 30 tags at 2 s test-mode beacons is about 9 million rows. On a Pi, exporting them can exhaust the BEAM's memory and take the alarms down with it.

Streaming needs a read transaction for `Repo.stream`. In SQLite's default rollback journal, a long read blocks writers, so a slow download would hold back the alert inserts (ADR 0075 #3). `ecto_sqlite3` opens every connection in WAL mode (`journal_mode: :wal`, its default, which the station does not override). In WAL mode readers and the writer do not block each other.

## Decision

- **Range.** `from` is required. An empty `to` means `from` plus `max_range_h` (24 h, initial guess, `config :station, Station.Survey`). A range that is empty, reversed or longer than the maximum is refused with 400. A range survey or a float test fits in a day; a longer campaign is several downloads.
- **Streaming.** The controller sends the CSV with `send_chunked`. `Survey.reduce_csv/4` runs one read transaction (5-minute timeout) and streams each tag's frames with `Repo.stream`, through the same seq-gap and mark steps as before, in chunks of 500 lines. Memory is bounded by the chunk size, whatever the range.
- **Logging.** The `survey_export` event is logged after the download with the row count, as before.
- **WAL** is asserted by a test, so a config change that leaves WAL mode fails CI.

## Consequences

- The export page's "To" field now reads "empty = 24 h after From".
- A download that stops halfway leaves a truncated CSV with no trailer. `calibrate.py` reads whatever rows arrived; the operator downloads again.
- A WAL read holds back checkpointing until it ends, so the WAL file can grow during a long export. The 5-minute timeout bounds it.

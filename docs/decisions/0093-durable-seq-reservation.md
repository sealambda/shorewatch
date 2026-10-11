# 0093 — The station's seq reservation survives a power cut

Date: 2026-10-11 · Status: Accepted (Giorgio asked for the fix, 2026-10-11). Amends ADRs 0070 and 0077. Unverified on hardware until the M8 Raspberry Pi station exists.

## Context

The station runs SQLite with the `ecto_sqlite3` defaults: WAL mode, and `synchronous=NORMAL`. ADR 0079 relies on WAL, and a test asserts it. With `NORMAL`, a commit appends to the WAL without an fsync. The WAL is synced only at checkpoints. A power cut cannot corrupt the database, but it can roll back the last commits, even ones that already returned.

That is fine for every table but one. Spec 6.5 asks that a sender never use a seq number before its reservation is persisted. The station writes `responder_seq_reserved` at start-up and tops it up after a SEEN (ADR 0070). If a power cut rolls that write back, the station boots from the older reservation and sends the same numbers again:

- **Tags drop the SEENs.** Each tag keeps a replay window per sender (`rust/core/src/tag.rs`, `vet_seen`) and accepts nothing more than 64 behind the highest seq it has seen. A tag that heard the lost block drops every SEEN until the station's counter passes it again, up to 1024 SEENs. A rider in SOS is told nothing although the station heard them.
- **Keystream reuse.** The AES-CTR counter block is built from `src_id` and `seq` (spec 6.4). A reused seq encrypts a new SEEN body with the same keystream as the old one.

The window is narrow: a hard power cut within seconds of a write that happens once per 960 SEENs, plus once per start. A field station on a Raspberry Pi and a battery is the setting where it happens (M8).

## Decision

- **The reservation write commits with `synchronous=FULL`.** In WAL mode, `FULL` fsyncs the WAL at that commit, so the reservation is on disk when `Config.put/3` returns.
- **Every other write keeps `NORMAL`.** The pragma is set on one connection for that write and reset afterwards (`Station.Config.put(key, value, durable: true)`). The write holds that connection throughout, because the pragma applies per connection.
- **No global `FULL`.** It would add an fsync to every `Station.Store` batch (every 500 ms) and to every alert insert, which comes before the alarm (ADR 0075 #3), and wear the SD card faster. The tables other than `config` recover from the tags' next frames: a tag in SOS keeps transmitting, so its alert is raised again.

## Consequences

- The top-up after a SEEN now waits for one fsync, up to hundreds of milliseconds on an SD card, once per 960 SEENs. The Responder handles nothing else while it waits. An emergency frame from another tag in that time can miss its SEEN slot and be answered on its next frame instead. The SEEN that triggered the top-up has already gone to the radio (ADR 0070).
- SQLite refuses `PRAGMA synchronous` inside a transaction. A durable `put` called inside `Repo.transaction` fails as a storage error. No caller does that today.
- The test sandbox holds a transaction open, so `config/test.exs` turns the pragma off (`full_sync: false`). `durable_write_test.exs` turns it on and runs outside the sandbox. It checks the order `FULL` → insert → `NORMAL` through Ecto telemetry, and it fails if the pragma is removed.
- An fsync is the most software can do. An SD card that acknowledges a flush before the data reaches flash can still lose the write. Checking a given card needs a power-pull test on the Pi (M8).
- The station's own replay windows (`devices.last_seq`, `seq_bitmap`) stay on `NORMAL`. A power cut can roll them back a few seconds, and the station then accepts a replay of the frames from those seconds once. That was accepted.

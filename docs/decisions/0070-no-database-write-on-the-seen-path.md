# 0070 — No database write on the SEEN path

Date: 2026-10-06 · Status: Accepted

## Context

A SEEN must reach the modem before its slot: `tx_at_us = rx_done_us + 400 ms ± 50 ms` on the modem clock (spec 7.6). If it is late, the modem rejects it as `too_late`.

`Station.Responder` did two synchronous SQLite writes on that path:

- **The first SEEN after a start wrote the sequence reservation** (`seq_reserved += 1024`, spec 6.5) before it could be sent.
- **Every SEEN wrote its `events` row** before the responder took the next frame. Spec 19 listed this as a known issue.

Both writes also share SQLite's single write lock with `Station.Store`'s batched flushes. On the Raspberry Pi station an SD-card fsync can take hundreds of milliseconds.

The end-to-end suite runs the twin at 20×, which leaves about 17 ms of wall time for the 350 ms worst-case slot. Its SOS test failed once in a full CI run with `SEEN rejected by modem: too_late`, on SEEN seq 0: the first SEEN, the one that waits for the reservation write.

## Decision

- **The responder reserves its first sequence block at start-up.** That is still before the first transmission, as spec 6.5 asks.
- **It tops up the reservation right after a transmission once fewer than 64 numbers are left** (`seq_low_water`, a parameter). So a number is always persisted before it is used, and the write follows a SEEN instead of preceding one. The old write-when-reached path stays as a fallback.
- **The SEEN's `events` row goes through `Events.log_async/2`:**
  - the row is built at the call, with its ULID and timestamp;
  - `Station.Store` inserts it with its next batch and broadcasts it after the commit.

  `Station.Store` shuts down after the responder and flushes in `terminate`, so no row is lost on a clean stop.
- **Other events stay synchronous.** None of them sits on the SEEN path.

## Consequences

- Every start of the responder uses up a block of 1024 numbers, even if it never transmits. Spec 6.5's space of 2^24 allows about 16,000 starts.
- A `seen_tx` event shows up in the dashboard up to one flush interval (500 ms) later.
- The station workstream's ADR range 0020–0029 is full, so its ADRs continue at 0070–0079.

# 0077 — A database that cannot be written never stops alerting

Date: 2026-10-11 · Status: Accepted (Giorgio took the proposed defaults, 2026-10-11)

## Context

ADR 0075 #3 and #9. The station runs on an SD card or a small disk. A full disk, a card remounted read-only or a corrupt file makes every SQLite write fail. Before this decision:

- `Alerts` used `Repo.insert!` and `Repo.update!`, so a new SOS raised before it reached memory or the alarm;
- `Events.log` raised inside `Rules.start_deaf`, so Rules crash-looped;
- `Responder.init` asserted its seq reservation, so it could not start;
- the pipeline went past its restart intensity and the top supervisor stopped the app;
- the Store logged and dropped a failed batch, and nobody was told.

ADR 0075 lists "write before memory" as checked and fine: ack, Responding, resolve and auto-clear wrote before they changed memory and the alarm, so the screen never showed what the database did not hold. A database that cannot be written turns that guarantee into "the operator cannot act".

## Decision

Memory is the source of truth while the station runs; the database is its record.

- **`Station.Storage`** holds one flag, the time storage went down. Every write path reports to it: a failed write sets it, the next successful write clears it. Every write goes through `Storage.write/1`, which catches the raise or exit and returns `{:error, _}`.
- **Best-effort writes.** Under storage down, these change memory, the alarm and the Responder as usual and write after, without raising:
  - alerts: raise, escalate, ack, Responding, resolve, auto-clear. Each write is an upsert of the whole row, so a row that never reached the disk is inserted by its next change;
  - `Events.log`, which every process calls;
  - `Config.put`: the Responder's reservation and the listening heartbeat.
- **`storage_down`.** Rules raises one ALERT for the station's own ID, rule `storage_down`, while the flag is set. It sounds the alarm like `radio_down`. It is reconciled on its own (`only: ["storage_down"]`), so it never clears `radio_down`, and `radio_down` never clears it.
- **Clears on proof.** The next successful write (the Store's 0.5 s batch, the 5 s listening heartbeat, any alert change) clears the flag, and the next tick resolves the alert. When `storage_down` resolves, `Alerts` writes every open alert again.
- **The Responder** keeps answering with the seqs it has already reserved: numbers below the stored reservation can never be reused after a restart. When they run out it stops answering, as when the sequence space is exhausted, and retries the reservation every 5 s on a timer, never on the SEEN path (ADR 0070). It starts even when its first reservation fails.
- **The Store** still drops a failed batch (memory stays bounded) and now reports it, which raises `storage_down`.

## Consequences

- While storage is down, `events`, `frames` and `positions` are lost. Restart recovery (ADR 0024) after such a period starts from what reached the disk.
- An alert raised and closed entirely while storage was down never reaches the disk.
- A restart while storage is down still needs a readable database: `Alerts`, `Tracker` and `Responder` read at start-up. Reading is not covered here.
- The alerts table is written as whole rows. It has no column another process writes, so the upsert cannot overwrite someone else's change.

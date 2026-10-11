# 0033 — Tag storage, sequence persistence and provisioning

Date: 2026-10-03 · Status: Accepted

## Decision

- **Region.** The last 32 KiB of internal flash, 0xF8000–0x100000 (8 pages), excluded from `memory.x`. It is managed by `sequential-storage` 8 as a map with u8 keys: 1 = config record, 2 = `seq_reserved`.
- **Records.** Each record carries its own CRC-16/CCITT-FALSE on top of sequential-storage's checks. The config record is versioned (v1, 106 bytes, layout in `fw_board::config`). The key is stored in plain internal flash, as accepted for v0 (spec 19).
- **Persist before transmit.** `TagApp` emits `Persist` before the `Transmit` that needs it (6.5). The firmware awaits the flash write, retrying up to 3 times, before queueing the TX.
  - If the flash keeps failing, the tag logs the error, plays the low-battery warning beep and **keeps transmitting**. In an emergency, silence is worse than a possible seq reuse after a later reboot. (Confirmed by Giorgio, 2026-10-04.)
  - Giorgio to confirm this trade-off.
- **Corrupt `seq_reserved`.** A record that exists but fails its CRC keeps the tag **silent**, and `show` reports `seq_reserved UNREADABLE`. Guessing a seq could reuse numbers under the same key. Recovery is re-provisioning with a **different** key: the console then resets `seq_reserved` to 0. A new key starts a new sequence space. Only an unreadable record is ever reset, so re-entering the same key never rewinds a working counter.
  - The station keeps replay windows per `src_id`, so a re-keyed deployment also needs its station replay state reset.
- **Console.** The grammar is normative in spec 10.3.
  - Changes persist immediately and rebuild `TagApp`. Seq continues from the persisted reserve, so no seq is reused.
  - The key is never printed. `show` gives a key check value: the first 3 bytes of K_enc.
  - The coordinator builds `beacon-provision` against this grammar.

## Consequences

A fresh tag is silent until `id` and `key` are set. Reprovisioning the ID or key on the beach takes effect without a reboot.

## Amendment (2026-10-11, ADR 0039 #4)

- **Confirmed reservations.** `TagApp` keeps the last reservation the firmware confirmed as written. Until the current one is confirmed, it emits the same `Persist` again before every `Transmit`, and the firmware tries once each time. This replaces the 3 attempts at reservation time: a transient failure heals at the next transmission instead of leaving seqs unbacked until the next reservation, 1024 frames later.
- **Step 64.** The tag reserves 64 seqs per write instead of 1024 (spec 6.5), so a reset loop uses up the seq space 16 times more slowly. It does not bound the reuse after a persistent write failure: the tag's reservation in RAM keeps advancing while flash keeps the old one, so a reset reuses every seq sent while the flash failed. A write every 64 frames is one every 5 min in SOS and every 16 min while riding, well inside the wear budget of `sequential-storage` over 8 pages.
- **Retained state, key 3.** The same region holds the retained state for a resume after a reset (ADR 0039 #1).


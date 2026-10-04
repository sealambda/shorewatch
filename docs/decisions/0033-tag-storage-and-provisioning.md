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

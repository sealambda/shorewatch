# 0050 — Two data paths: LoRa for safety, the dock and BLE for the rest

Date: 2026-10-05 · Status: Proposed. Follows from Giorgio's goal of a rider community (2026-10-05); Giorgio to confirm.

## Context

The platform is meant to grow into a community of riders, schools and spots, with statistics, gamification and weather (spec 20). Those features need far more data than the safety function:

- Top speed, jumps and manoeuvres need 1–5 Hz positions and motion data. The safety function sends one 25-byte frame every 15 s.
- The single LoRa channel is already the capacity limit, at about 30 riders for the ADR 0010 and 0013 targets.
- The tag already runs GNSS at 1 Hz (spec 7.6) and discards everything between beacons.

## Decision

- **LoRa is for safety only.** The channel carries BEACON, SOS, SEEN, RELAY and a future safety downlink (spec 20.6). Statistics, track uploads and community messages never go over LoRa.
- **Community data goes ashore.** It is logged on the tag, on external flash (ADR 0054), and uploaded on shore over USB in a dock or over BLE (ADR 0052).
- **Safety runs first everywhere.**
  - On the tag, logging and BLE run at lower priority than the safety loop. A failed or slow log write never delays a transmission or a `Persist`.
  - On the station, analytics run in their own supervision tree and their own SQLite file, because SQLite allows one writer per file. They never sit on the receive → rules → alert → SEEN path.

## Consequences

- Community features need no change to the over-the-air protocol, and capacity work stays a safety question.
- Session statistics are available only once the tag is back on shore. The station's live view still uses the 15 s positions.
- The tag needs storage beyond its 32 KiB config region. ADR 0054 adds a 2 MB flash.
  - At 16 bytes per record it holds about 36 h at 1 Hz or about 7 h at 5 Hz.
  - RAK notes that the part has fewer write/erase cycles than an EEPROM and is not ideal for constantly changing data. The log is therefore written append-only across the whole part, so wear spreads evenly and a sector is erased only once its contents have been uploaded.

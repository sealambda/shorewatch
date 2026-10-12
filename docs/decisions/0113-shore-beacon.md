# 0113 — The station sends a periodic shore beacon (SHORE)

Date: 2026-10-12 · Status: Proposed · Builds on [0112](0112-tags-relay-distress.md)

## Context

With the relay (ADR 0112), tags listen all the time, but they still cannot tell whether the station hears them. A tag learns that only from a SEEN, and a SEEN comes only in an emergency. The relay brief asked to evaluate a periodic station beacon:

- to rank relayers, so that one the station can hear wins the backoff;
- to drive a "covered" indicator on the tag;
- weighed against its airtime cost.

The link is asymmetric. Tags transmit at 22 dBm and the station at 14 dBm (spec 5), so a tag can be heard by the station well beyond the range at which it hears the station back.

## Decision

- **A new message type, 0x5 SHORE**, sent only by shore stations, every `shore_period_s` (60 s, initial guess) with ±10% jitter.
- **Body, 2 bytes:**
  - `tx_power_dbm` (i8): the station's conducted power;
  - `period_s` (u8): the station's current period.

  With the 7-byte header and the 4-byte MIC, the frame is 13 bytes, about 46.3 ms at SF7.
  - `tx_power_dbm` lets a tag estimate its uplink: the path loss is about `tx_power_dbm` − RSSI, and the tag's own 22 dBm then gives the margin at the station. This undoes the 8 dB asymmetry.
  - `period_s` tells the tag when the next one is due, without station config on the tag.
- **Covered.** A tag counts as covered while it has heard a SHORE within 3 × the `period_s` it last heard. In v0 the only use is relay priority: covered relayers draw their backoff from the first half of the range (7.9).
- **No rider cue yet.** A buzz on losing coverage would fire on every rider at the edge of range all afternoon, as weak link would (ADR 0092). Whether and how to tell the rider is an open question (spec 19). The tag keeps the state, so a cue can be added later without touching the format.
- **Receivers.**
  - Tags accept a SHORE only from a shore-station ID.
  - Stations drop SHORE frames from other stations. They log them as a neighbour heard, which is a coverage hint for a second station (spec 20.6).
  - Mobile responders ignore SHORE.
- **The station sends it** on its rule clock (14.7), through the modem's scheduled TX. A TX that the modem refuses as busy (a SEEN in its slot) or at the duty cap is retried at the next second. SEENs always come first.

## Airtime cost

| Item | Value |
| --- | --- |
| Frame | 13 bytes, 46.3 ms at SF7 |
| Channel occupancy at 60 s | 0.08% |
| Station duty budget used | 2.8 s of its 360 s per hour (0.8%) |
| Tag frames the station misses while transmitting | about 0.08% (half-duplex) |
| For comparison | 30 riders at 15 s offer about 12% channel occupancy |

The cost is negligible against beaconing. At a 10 s period it would still be under 0.5%.

## Alternatives

- **No beacon.** Relayers would draw blind, and a tag could never know it is out of range. Rejected: the cost above is too small to matter.
- **Infer coverage from SEENs.** SEENs come only in emergencies, which is too late and too rare.
- **A flag in SEEN.** It would need SEENs outside emergencies, which costs more airtime than a beacon and breaks ADR 0009's "answer until acknowledged".
- **Wait for the 20.6 downlink.** The downlink needs a station frame type anyway, and SHORE is the natural carrier for a spot-wide recall later. A recall flag is not added now: it needs its own design (who sends it, how a tag shows it, how it is cancelled).

## Consequences

- Spec 5 (station TX for SEEN and SHORE), 6.1, 6.6 and 6.8, 7.9, 11 (stations send SHORE; tags hear it over the station link), 14 (`Station.Shore`), 17 (M1 codec, M2 simulator, M5 station) and 19.
- It is part of the v0 amendment that must land before the first M6 flash (ADR 0111).
- A second station on the same spot sends its own SHORE. The jitter keeps two stations from staying aligned.

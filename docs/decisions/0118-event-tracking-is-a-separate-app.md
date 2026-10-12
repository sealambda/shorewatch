# 0118 — Event tracking is a separate app reading the station's data, not part of the station

Date: 2026-10-12 · Status: Proposed · Applies [0050](0050-two-data-paths.md) and spec 20.1 and 20.7

## Context

Regattas and swim races on the same water would like live positions and a leaderboard, from the same tags and the same station. The review asks whether that belongs in this repository, or in a separate app that consumes the station's event log. At minimum, the data model must not block it.

What the repository already decides:

- **Two data paths (ADR 0050).** LoRa carries safety traffic only. Positions arrive at the safety rate: 15 s while riding, 30 s idle. Full-rate tracks are logged on the tag and uploaded on shore.
- **Safety first on the station (20.1).** Analytics run in their own supervision tree and their own SQLite file, never on the receive → rules → alert → SEEN path.
- **Guardrails (20.7).** There are no open speed rankings, and data on minors needs opt-in, retention limits and pseudonymous IDs.
- **Capacity (section 19).** One channel serves about 30 tags. A 40-boat regatta is already past it.

## Decision

- **Not in the station, and not in this repository for now.** Event tracking is a separate app. It reads the station's data read-only and runs beside the station, never inside it. When it is built it gets its own repository, or a top-level directory here with its own release, decided then.
- **The data model already carries what it needs**, and nothing is added now:
  - `positions`: device, time, lat, lon, speed, course, state; kept 7 days (ADR 0029);
  - `events`: an append-only, ULID-keyed log, already meant as the sync outbox (14.6);
  - `devices`: the device's profile, and `sessions`, the rider name for the day.
- **The future hook**, built with the first real consumer and not before, is a read-only export like the survey export (14.8):
  - `GET /export/positions?from=…&to=…&tag=…`, as CSV and as JSON lines;
  - streamed, bounded to 24 h, gated by the operator PIN, and logged as an event;
  - live positions come from the same endpoint polled with `from`, or from the `events` sync of 20.6.
- **Event rules for that app**, recorded now so that it cannot erode the safety function:
  - it never raises the beacon rate or adds LoRa traffic. A live leaderboard is at the safety rate, and results come from the tags' full-rate logs after the race;
  - it never ranks open speed or distance. It ranks organised races on a course, opt-in per event, with pseudonymous public views (20.7);
  - a field larger than the spot's capacity (section 19) needs capacity work first, or a second channel that the safety channel does not share.

## Alternatives

- **A leaderboard page in Shorewatch.** It is the quickest to build. But it puts race analytics into the operator's safety screen and its process tree, and invites "just shorten the interval for the race". Rejected.
- **A separate app with its own LoRa receiver.** It would double the radios on the spot and still need the community key. Rejected: the station already has the data.
- **Build the export now.** No consumer exists yet, and the survey export shows the pattern takes a day once one does. Deferred.

## Consequences

- Spec 20.6 gains an "Events" entry with these rules, and 14.5 names `positions`, `events` and `devices` as the contract an event app reads.
- **Retention.** Race positions must be exported within the 7 days of ADR 0029, like survey data.
- Spec 19 asks whether event tracking is wanted at all, and who would run it.

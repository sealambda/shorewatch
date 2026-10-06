# 0029 — Positions are kept 7 days

Date: 2026-10-06 · Status: Accepted (Giorgio, 2026-10-06)

## Context

Spec 14.5 kept `frames` for 7 days but left the retention of `positions` undecided (section 19). `Station.Janitor` was already purging both after 7 days, and the ADR 0060 tests found the mismatch.

## Decision

- **Positions** are kept for 7 days, like frames. `Station.Janitor` deletes older rows, and `frames_retention_days` in the station config changes both.
- **Community features** still need an opt-in and their own retention policy before units leave the lab (spec 20.7, 20.8). This decision covers only the station's operational track.

## Consequences

- The code is unchanged. Spec 14.5 now says what the Janitor does.
- A week of tracks remains for incident reviews and replay. Anything to be kept longer, such as an incident report, has to be exported within those 7 days.

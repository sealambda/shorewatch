# 0073 — Operator view: last seen in real time, a chime on every page, a PIN that fails closed

Date: 2026-10-06 · Status: Accepted

## Context

A review of the station's operator-facing paths found four problems:

- **Last seen came from the rule clock's `last_seen_ms`.** Deaf time and restarts move that clock forward on purpose, so they do not count as silence for lost contact (ADR 0024, 0025). As a display, though, it was wrong: after a 10-minute radio outage, a rider last heard 11 minutes ago showed as "last seen 1 min ago".
- **Only the map chimed.** The WATCH chime, its only audible cue (spec 14.2), was pushed by the map page alone. An operator working on the Alerts page heard nothing for a new WATCH.
- **The PIN failed open.** `Config.operator_pin/0` treated a database error as "no PIN set", which opened every action to anyone on the Wi-Fi.
- **Open alerts were sorted by `raised_at` in term order.** DateTime structs compare field by field, with microseconds before minutes, so alerts of the same level came out in no particular order.

## Decision

- **Last seen is the real time since the last frame**, from `last_seen_at`, scaled by the clock's `time_scale` (so the twin shows simulated seconds). The rules keep `last_seen_ms`.
- **`LiveCommon.on_alert/2` pushes the chime from every page.** The browser plays it from a window-level `phx:chime` listener instead of the map hook.
- **An unreadable PIN is `:unavailable`.** Actions are locked and sign-in says the PIN cannot be checked. A database that cannot be read could not record an acknowledgement anyway.
- **Open alerts sort by level, then by `raised_at` as a number.**

## Consequences

- After an outage or a restart, "last seen" and the lost-contact timer disagree by the deaf time. The timer is right for alerting; the display is right for searching.

# 0090 — Low battery escalates, and lost contact counts expected beacons

Date: 2026-10-11 · Status: Accepted 2026-10-12 by Giorgio (levels chosen by Giorgio, 2026-10-11) · Amends [0021](0021-station-alert-semantics.md) and [0024](0024-station-restart-recovery.md)

## Context

Giorgio asked the station to cover tags that stop sending, and to warn before they do: a battery about to die, as well as one that has died. Before this ADR:

- **Low battery was INFO only.** It was raised from the tag's `low_battery` flag (≤ 15%) and never chimed. A dying tag went from a silent INFO straight to lost contact.
- **Critical battery broke lost contact.** Below 5% the tag beacons at most every 60 s (7.1). The 120 s WATCH then fired after one or two lost frames instead of about eight. The result was false WATCHes on a tag that was only low, then nothing to tell a dead battery apart from a crash when it did go.
- **An unknown reading cleared the alert.** A frame with battery 255 has no `low_battery` flag (7.8). A tag rebooting on a sagging cell can send one before its first reading, and the INFO auto-resolved just before the tag died.

## Decision

- **One alert escalates:**
  - INFO while the last known reading carries `low_battery`;
  - WATCH below `critical_battery_pct` (5%), where the tag stretches its beacons. It is the operator's cue to call the rider in.
  - Escalation clears the acknowledgement, as for lost contact. Giorgio chose WATCH over INFO and ALERT: a forgotten charge is not an emergency, but someone should act on it.
- **Last known battery.** The rules use the newest frame whose battery is not 255. An unknown reading never clears the alert; a known one above the low threshold does.
- **Expected interval.** The station predicts the tag's next beacon from its newest frame, as `beacon_core::sched::base_interval` does: the interval for the state, test mode, and the critical floors.
  - The station keeps the values in its own config, mirroring `beacon_core::params`. A NIF call would leave the pure-Elixir codec backend (ADR 0022) without it.
- **Lost contact WATCH** at the longer of `lost_contact_watch_s` (120 s) and `lost_contact_min_missed` (3, initial guess) expected intervals.
  - This changes nothing for normal states: 3 × 15 s is under 120 s.
  - It lengthens the WATCH to 180 s for a critical-battery tag.
  - ALERT stays at 300 s.

## Consequences

- `Station.Tracker` keeps the last known battery and its flag per tag, and restart recovery restores them from `frames`.
- New station config: an interval table per state, `test_mode_interval_s`, `critical_min_interval_s` (60), `critical_min_interval_sos_s` (10), `critical_battery_pct` (5) and `lost_contact_min_missed` (3). A test checks them against spec 7.1.
- A critical-battery tag that goes silent shows its battery in the lost-contact evidence (ADR 0091).

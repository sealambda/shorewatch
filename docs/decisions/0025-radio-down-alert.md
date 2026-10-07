# 0025 — Radio-down alert and deaf time

Date: 2026-10-04 · Status: Accepted (Giorgio chose ALERT with the alarm, 2026-10-04); thresholds are initial guesses

## Context

When the modem's USB link dropped or the modem hung, the station only wrote a `modem_lost` event. About 2 minutes later every active tag raised lost contact, so the operator saw "30 riders lost" instead of "the station is deaf". A modem whose RX path dies while it still answers PING (antenna cable, a wedged radio) was not detected at all.

## Decision

- **One station-level alert.** Rule `radio_down`, level ALERT, raised for the station's own ID (`Station.Config.station_id/0`). It sounds the alarm. It is raised when any of these holds (thresholds in config, initial guesses):
  - the modem link has been closed for `radio_down_after_s` (30 s);
  - the link is open but no PONG has arrived for `radio_down_after_s` (PING every 10 s);
  - no frame from anyone for `radio_silent_after_s` (60 s) while at least `radio_silent_min_active` (3) tags were active: last state ≠ IDLE, outside launch zones, heard within the lost-contact ALERT time.
- **Deaf time pauses lost contact.** The station is deaf from the last frame it received until the radio is healthy again. While `radio_down` is open, per-tag lost contact is held. On recovery, every tag's silence clock moves forward by the deaf time, as for a restart (ADR 0024). A tag that was silent for 100 s before the outage reaches WATCH 20 s after recovery unless it is heard.
- **Auto-resolution** with the note "radio restored": for a link fault once the link is open and PONGs are fresh; for the silence trigger once any frame arrives.

Fewer than 3 active tags never trigger on silence: one or two riders going quiet together is plausible (an SOS rider and a companion), and that is lost contact, not a deaf radio. Three or more falling silent in the same minute is much more likely the station.

## Consequences

- Giorgio's choice was "hold per-tag lost contact until the radio has been back for 120 s". Pausing the silence clocks implements the same intent more precisely: nothing is raised during the outage, and nothing is raised in a burst afterwards.
- A real mass incident in which every tag goes silent at once is indistinguishable from a deaf radio. It still sounds the alarm, as `radio_down`.
- The station's own ID appears in the alert lists with the station's label.

## Note (2026-10-06)

ADR 0072 makes the auto-resolution above strict (a PONG since the link opened, or a frame), leaves the alert alone while the radio state is unknown, keeps the deaf period across a restart of the rules process, and records that deaf time starts at detection.

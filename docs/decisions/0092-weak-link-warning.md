# 0092 — Weak-link warning, and silent-tag scenarios in the simulator

Date: 2026-10-11 · Status: Proposed (level chosen by Giorgio, 2026-10-11) · Amends [0011](0011-simulator-modelling-assumptions.md)

## Context

Giorgio asked for a warning before a tag drops off the map: range growing, SNR near the floor, frames going missing.

Before this ADR:

- **The tracker kept only the latest values.** It held the last RSSI and SNR, and a delivery ratio over the last 64 sequence numbers. At 15 s beacons that is 16 minutes, far too slow to show a fade.
- **No rule read link quality.**
- **The simulator went silent only abruptly.** It modelled silence only as `kill`. Battery drained, but a tag at 0% kept transmitting.

## Decision

- **Link margin** is a frame's SNR minus the decode threshold of the station's spreading factor (SF7 −7.5 dB, spec 11.1), from the best receiver.
  - SNR saturates at strong signal. Margin therefore says little until the link nears its edge, which is the only place this rule looks.
- **Link history.** The tracker keeps each tag's last 5 minutes of margins and RSSI, including frames without a position. Restart recovery rebuilds it from `frames`.
- **The weak-link rule** applies when the last state is not IDLE and the tag is outside launch zones. It fires when either holds:
  - the median margin over `weak_link_window_s` (60 s, at least 3 frames) is below `weak_link_margin_db` (3 dB);
  - fewer than `weak_link_min_delivery` (0.5) of the expected frames arrived over `weak_link_loss_window_s` (120 s).
  - Expected frames come from ADR 0090. All four values are initial guesses.
- **INFO, retuned later** (Giorgio). Riders at the edge of coverage are routine, falls and submersions dip the link too, and a chime for each would fire all day. Ashore suppresses it. It auto-resolves "link recovered".
- **Simulator:**
  - a battery reaching 0% silences the tag, as `kill` does;
  - a new `ride_out` event rides a rider straight away from the station;
  - the twin accepts `ride_out N` and `battery N PCT`;
  - the batch station model gains weak link and reports false weak-link alerts per rider-hour. It also reports lead time: how long before each lost-contact alert the same tag's weak link came, if it did.

## Consequences

- The level is decided again once `sim batch` gives the false-alert rate and the lead time, and once M8 survey data shows real margins on the water.
- The coverage raster of spec 12 is not loaded into the station. Measured margin is the better signal on the day, and "coverage from traffic" (spec 20) is where a station-side coverage map belongs.
- Weak link and lost contact can be open together; the card shows lost contact with weak link listed inside it.

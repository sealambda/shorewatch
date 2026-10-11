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
- **Link history.** The tracker keeps each tag's last 5 minutes of margins, RSSI and the seq gap before each frame, including frames without a position. Restart recovery rebuilds it from `frames`, with no gaps.
- **The weak-link rule** applies when the last state is not IDLE and the tag is outside launch zones. It fires when either holds:
  - the median margin over `weak_link_window_s` (60 s, at least 3 frames) is below `weak_link_margin_db` (3 dB);
  - fewer than `weak_link_min_delivery` (0.5) of the frames sent over `weak_link_loss_window_s` (120 s) arrived, counted from seq gaps.
  - All four values are initial guesses.
- **Losses from seq gaps, not from the expected interval.** The first version divided the window by the newest frame's interval (ADR 0090). In the simulator it fired on riders leaving the beach: the window held IDLE's 30 s beacons, while the newest frame announced RIDING's 15 s. Seq gaps count what was really missed, whatever the interval.
  - A gap is capped by round(time since the last frame / its interval) − 1. A tag that reboots jumps to its next reserved seq block (6.5), and that jump is not a loss.
  - While a tag is silent there are no new gaps; lost contact covers silence.
- **INFO, retuned later** (Giorgio). Riders at the edge of coverage are routine, falls and submersions dip the link too, and a chime for each would fire all day. Ashore suppresses it. It auto-resolves "link recovered".
- **Simulator:**
  - a battery reaching 0% silences the tag, as `kill` does;
  - a new `ride_out` event rides a rider straight away from the nearest station for `duration_s` (30 min), crossing the shore if it must, then home;
  - the twin accepts `ride_out N` and `battery N PCT`;
  - the batch station model gains weak link and reports false weak-link alerts per rider-hour. It also reports lead time: how long before each lost-contact alert the same tag's weak link came, if it did.

## Consequences

- The level is decided again once `sim batch` gives the false-alert rate and the lead time, and once M8 survey data shows real margins on the water.
- **First numbers** (`sim batch`, 20 runs, 2026-10-11):
  - `regression/baseline-no-incidents`, 1175 rider-hours: 1.8 weak-link INFOs per rider-hour with no incident. The loss half alone gives 1.35, the margin half alone 0.49. Falls and submersions lose half the frames in 2 minutes as surely as range does.
  - `regression/delivery-30-riders`: 1.0 per rider-hour.
  - Lead time where lost contact did follow: 5–6 minutes, though lost contact is rare in these scenarios, so the sample is a few alerts.
  - At 30 riders that is about 30–55 INFO entries an hour in the alert lists. They never sound, but the loss half is the first thing to tighten, for example by also requiring a margin below a higher bar. Left as is until Giorgio decides.
- The coverage raster of spec 12 is not loaded into the station. Measured margin is the better signal on the day, and "coverage from traffic" (spec 20) is where a station-side coverage map belongs.
- Weak link and lost contact can be open together; the card shows lost contact with weak link listed inside it.

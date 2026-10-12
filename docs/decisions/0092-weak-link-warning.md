# 0092 — Weak-link warning, and silent-tag scenarios in the simulator

Date: 2026-10-11 · Status: Accepted 2026-10-12 by Giorgio (level chosen by Giorgio, 2026-10-11) · Amends [0011](0011-simulator-modelling-assumptions.md)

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

- The level stays INFO; it is decided again once M8 survey data shows real margins on the water.
- **Tuned with `sim batch`** (2026-10-11, Giorgio asked to fix the rate once known):
  - The first thresholds raised 1.8 weak-link INFOs per rider-hour on `regression/baseline-no-incidents` (1175 rider-hours), about 42 an hour at 30 riders. The loss half gave 1.35 of it: falls and submersions near the station lose half the frames in 2 minutes as surely as range does.
  - The fix gates the loss half on margin: it counts only while the frames that do arrive have a median margin below `weak_link_loss_margin_db` (6 dB). The margin half needs 5 frames, not 3.
  - Probe: the same baseline with 5 riders riding out of range (`ride_out`), 10 runs per setting:

    | Setting | INFOs per hour at 30 riders | Ride-outs warned before lost contact |
    | --- | --- | --- |
    | First thresholds | 42 | 50 of 50 |
    | Loss gated below 10 dB | 22 | 50 of 50 |
    | Loss gated below 6 dB | 16 | 50 of 50 |
    | Loss gated below 6 dB, margin half 5 frames (chosen) | 5 | 50 of 50 |
    | Loss gated below 4 dB, margin below 2 dB, 5 frames | 2 | 47 of 50 |

  - With the chosen setting: 0.17 per rider-hour on the baseline (20 runs), 0.01 on `regression/delivery-30-riders`.
  - The warning comes about 3 minutes before the lost-contact WATCH, which itself waits 2 minutes of silence: about a minute before the tag goes quiet. Sudden losses (a submersion, a headland) get no warning; the lost-contact evidence (ADR 0091) says "strong until silent" for them.
  - The simulator's path loss is smooth; real edges are sharper. M8 survey data checks these values.
- The coverage raster of spec 12 is not loaded into the station. Measured margin is the better signal on the day, and "coverage from traffic" (spec 20) is where a station-side coverage map belongs.
- Weak link and lost contact can be open together; the card shows lost contact with weak link listed inside it.

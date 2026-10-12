# 0091 — Stale tags, lost-contact evidence, and where to look

Date: 2026-10-11 · Status: Accepted 2026-10-12 by Giorgio · Amends [0074](0074-shorewatch-day-chart-operator-view.md)

## Context

Giorgio asked for silent tags to stand out. The station cannot know why a tag is quiet: a dead battery, an antenna under water, a headland in the way, and the edge of range all look the same. It does know what it heard last. When a tag is gone, the operator wants to know where to send the RIB, under two hypotheses: the rider is drifting, or still riding at the speed they had.

Before this ADR:

- **A silent tag looked live.** For 2 minutes, until the lost-contact WATCH, its marker looked like a tag heard a second ago.
- **The alert gave no reasons.** The lost-contact card said nothing about why the tag might be quiet.
- **No estimate of position.** Nothing on the map showed where a silent tag could be. An SOS or ALERT tag that went quiet, the case where this matters most, kept its SOS mark at a fix that was getting older.

## Decision

- **Stale mark.** A tag that is not IDLE and has missed `stale_after_missed` (2, initial guess) expected beacons (ADR 0090) shows its real last-seen age (ADR 0073).
  - Without an open alert, its chevron or dot is drawn hollow. Stale is not an alert, so it adds no level colour.
  - With an open alert, the level mark stays: a silent SOS must still read as SOS.
- **Evidence, not a verdict.** The alert card and the drawer of a stale tag show:
  - the last known battery;
  - the link margin and its change over the 2 minutes before the silence. "Fading" points to range. "Strong until silent" points to the antenna being submerged or blocked;
  - the last state, speed and impact flag;
  - the distance and bearing from the station.
  - Rules that guessed a cause would be wrong often enough to mislead, so the operator draws the conclusion.
- **Two hypotheses on the map.** They are drawn for an open lost-contact alert, and for a stale tag with an open SOS or ALERT. They grow with real silence time, capped at `search_max_s` (10 min):
  - **Kept riding**, only if the last state was RIDING:
    - a dotted line along the net bearing of the last `search_heading_s` (30 s) of fixes, at the median reported speed of the last 60 s;
    - it is cut where it leaves the water, unless the last fix is already off it;
    - the bearing takes at least the last two fixes: the end-to-end ride-out test showed that at the edge of range a 30 s window often holds one;
    - the bearing comes from positions, as for drifting (ADR 0027). Reported speed is fine at riding speed.
  - **Drifting:** a circle of radius `drift_max_mps` × silence time, centred on the last fix moved by the tag's own drift (the drift arrow's measure) when it had one.
- **Not a dead-reckoned point.** Riders gybe every 300–1200 m, so after a minute or two the line is a direction to search, not a position. The label gives the distance it implies.

## Consequences

- The evidence needs the tracker's link history, so it is built here rather than with the weak-link rule (ADR 0092).
- The hypotheses are computed in `StationWeb.Present`, beside the drift arrow, and drawn by the map hook from the same view model. They are recomputed on the 1 s tick while the tag is silent.
- Kept riding at 10 m/s for 10 minutes is 6 km, which is more than the width of upper Lake Como. Cutting the line at the water keeps it honest.
- Tuning `stale_after_missed` and `search_max_s` is a field question (M8).

# 0072 — Radio down clears only on proof, and survives restarts

Date: 2026-10-06 · Status: Accepted

## Context

ADR 0025 resolves `radio_down` "for a link fault once the link is open and PONGs are fresh; for the silence trigger once any frame arrives". `Station.Rules` instead resolved it whenever the alert's condition was not true at that moment, and three paths broke that:

- **A restart with the modem still missing.** The new `Station.Radio` counts its link as down from its own start, so for 30 s `radio_down` was not true. The first tick therefore closed the reloaded alert as "radio restored" and lost the operator's acknowledgement. Thirty seconds later it raised a new alert, and the alarm sounded again.
- **An opened port.** `last_pong_mono` is seeded when the link opens, so a modem that never answers looked healthy for 30 s. The alert was closed on the port opening, then raised again.
- **A crash of `Station.Rules` during an outage.** The deaf period lived only in that process. Under `rest_for_one` the replacement started with none and opened a new one at its first tick. The outage until then was never discounted: a 10-minute outage became a burst of lost-contact ALERTs, which ADR 0025 exists to prevent.

## Decision

- **Radio down clears only on proof that the station hears.**
  - For a link fault: the link is open and a PONG has arrived since it opened, within `radio_down_after_s`. `Station.Radio.health/0` reports this as `ponged`.
  - For the silence trigger: a frame, as before.

  The deaf period ends on the same proof.
- **An unknown state leaves the alert alone.** While the radio is neither down nor proven healthy, the rules do not reconcile `radio_down`. An open alert keeps its acknowledgement. This covers the first 30 s after a restart and the time between the port opening and the first PONG.
- **An alert inherited from an earlier run waits for a frame.** After a restart the station cannot know which trigger raised an open `radio_down`. It clears that alert on the first frame, since an answering modem does not prove the station hears tags. If the new run sees the fault itself (the link down for 30 s, or silence), its own trigger decides from then on.
- **The deaf period is recorded in `Station.Tracker`**, next to the silence clocks it pauses.
  - A restart of `Station.Rules` alone resumes the deaf period, with its start and reason.
  - A restart of the Tracker rebuilds the clocks without the down time (ADR 0024) and starts with no deaf period.
- **Deaf time starts when the station detects it**, not retroactively at the last frame as ADR 0025's wording suggests:
  - the link closing (exact);
  - 30 s without a PONG;
  - 60 s of silence.

  Freezing the clocks retroactively would clear lost-contact alerts raised during the detection delay as "contact restored", although nobody was heard. The detection delay counts as silence instead, so lost contact after a recovery can come up to 60 s early, never late.

## Consequences

- After a restart with no tag transmitting, an inherited `radio_down` stays open until a tag is heard or the operator resolves it.
- A modem that opens but never answers keeps an open alert open and raises a missing one after 30 s, as before.
- `Station.FakeModem.mute/2` lets tests model a modem that takes messages but answers none.
- The PONG age, the PING and STATUS intervals and the link recycle run on the rule clock, like the thresholds they meet. Against the twin at 20×, a hung twin modem raises `radio_down` after 30 simulated seconds, 1.5 s of wall time. On the station the two clocks are the same.

## History

- 2026-10-12 (ADR 0110): the modem link's timers moved from wall time to the rule clock. Until then the PONG age was wall time, and the twin at 20× took 10 simulated minutes to notice a hung modem, a limitation this ADR had accepted.

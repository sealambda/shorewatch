# 0110 — The twin breaks its virtual modems on command

Date: 2026-10-12 · Status: Accepted in part (Giorgio, 2026-10-12: "the point of simulation should be to introduce faults and see how things would react"): modem faults as twin control commands. The rest is Proposed: the four faults shipped first and unplug deferred

## Context

Until now the twin's virtual modem never failed. The station has recovery paths for a modem that fails (spec 14.2, ADRs 0025, 0072, 0078), but none of them ran end to end:

- HELLO handling, which fails pending TX and re-sends CONFIG;
- radio down from PONG age, from a config mismatch or from silence;
- link recycling;
- the deframer's recovery from bad bytes.

Each fault needed a home, and two alternatives were real:

- **Where.** The channel model could add losses instead. But a real SX1262 drops frames that fail the LoRa CRC, so the station never sees them. The channel already drops those frames, and doing it again would count them twice and split batch metrics from the twin. Modem and link faults are what the channel cannot produce.
- **How to trigger.** A `[modem_faults]` scenario table (rates, schedules) or control commands. A table drives faults at fixed times or rates. Commands let a test, or a person at the dashboard, break the modem at the moment that matters and assert the reaction.

## Decision

- **Faults live in the virtual modem and its pty**, not in the channel: `reboot`, `deaf <secs>`, `hang <secs>` and `garble <p>` (spec 11.8). Each mirrors a failure of `fw-modem`, so it behaves like the firmware does:
  - boot config `station_v0`;
  - PING answered by the USB task while the radio is wedged;
  - a watchdog reboot ends `deaf` and `hang`.
- **They are control commands** (`modem <receiver id> <fault>`), on stdin and `POST /cmd` like every other twin event (ADR 0006).
- **Each modem has its own clock**, restarted at 0 by a reboot, as the hardware's is.
- **Not yet:** USB unplug and replug. The station reopens the same path, so a fault would need a stable alias that survives a new pseudo-terminal. That alias has not been tried on macOS and Linux yet. `hang` covers the station's no-PONG reaction meanwhile.

## Consequences

- The e2e suite asserts the station's reaction to each fault (spec 16).
- Scenario files cannot schedule modem faults. Add the table if a batch-style twin soak run needs it.
- Faults exposed two station gaps, fixed with this ADR:
  - The link timers ran on wall time, so at 20× a hung modem took 10 simulated minutes to notice. They now run on the rule clock (ADR 0072, spec 14.7).
  - The modem clock mapping outlived a reboot. A HELLO now resets it, and so does a clock that runs backwards, in case `garble` ate the HELLO.

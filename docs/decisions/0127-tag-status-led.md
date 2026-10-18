# 0127 — The tag's status LED shows frames leaving and whether the tag may go out

Date: 2026-10-18 · Status: Accepted (kit, 2026-10-18: 2 green flashes per frame without a fix and the blue TX blink seen by Giorgio; the fix, fault and heard patterns and rev B unchecked) · Spec 10.8

## Context

On the first bench session the tag drove no LED. Unplugged from USB, the base board's charge LED went dark, and the tag looked dead though it ran on its battery and kept beaconing; only the station showed it was alive. Rev B has one status LED (spec 21.4) with no defined behaviour, and the kit has two.

## Decision

- **Status LED** (rev B's LED, the kit's green), by priority: a fault pattern (3 flashes every 2 s) while the tag cannot do its job (not provisioned, storage unreadable, GNSS silent, radio failed); on rev B, steady on while charging; otherwise 1 flash after each transmitted frame with a fix, 2 without.
- Flashes follow `TX_DONE`, so the LED proves frames leave, not only power.
- **Debug:** the kit's blue LED is on during TX and flashes for each packet heard, like the modem's. On rev B the status LED adds a flash per packet heard, in test mode only.
- Timings are `FirmwareParams` fields (initial guesses).

## Alternatives

- **An SOS strobe as a locating aid.** Rejected: an indicator LED behind a translucent shell cannot be seen from a boat at a useful distance, and offering it as a safety feature would mislead. A real strobe is a separate part and a separate decision.
- **A "responder coming" light for the rider.** Rejected: the rider cannot see an LED on their own helmet or shoulder; the buzzer and the motor carry that (7.5).
- **A steady heartbeat on a timer.** Rejected: it shows power, not that frames leave.

# 0009 — Responders answer until acknowledged

Date: 2026-10-04 · Status: Accepted (Giorgio, 2026-10-04)

## Context

Spec 14.3 said the station "automatically answers every SOS or ALERT frame with SEEN level 1". In the spec 11.2 wind-drop scenario (30 riders, 40 runs), the station and the RIB together sent 541 k SEENs. 19.5 k of them were dropped at the 10% duty cap, and the SEENs collided with tag frames on the single channel: station delivery fell to 0.55. The tag already reports what it heard: `seen_received` and `responder_coming` exist so "the station knows the loop is closed" (7.6).

## Decision

Responders, shore stations and mobile alike, answer an SOS or ALERT frame only while the tag has not acknowledged the level they want to send:

| Wanted level | Send while the frame's flags show |
| --- | --- |
| 1 (automatic) | `seen_received` = 0 |
| 2 (operator Responding) | `responder_coming` = 0 |
| 3 (operator Resolved) | the tag is still in SOS or ALERT |

Spec 14.3 and 7.6 are amended. The modem duty cap stays as the backstop.

## Consequences

- In the same scenario, SEENs drop by 99% (541 k → 3.3 k, 3 dropped). ALERT detection p95 improves from 24.5 s to 14.2 s and SEEN round-trip p95 from 34 s to 20 s.
- If a SEEN is lost, the next unacknowledged frame triggers another one, so no extra state is needed.
- The station and simulator implement the rule (`Station.Responder`, the sim station model and the RIB autopilot). The e2e test checks that `responder_coming` flips only after the operator's Responding.

# 0021 — Station alert semantics

Date: 2026-10-03 · Status: Accepted

## Context

Spec 14.2–14.3 lists rules and an operator flow. Several interactions are left open:

- how a tag learns about Responding or Resolved;
- what "Ashore suppresses the rules above" covers;
- what happens when a condition clears;
- whether an operator-resolved alert can re-raise at once.

## Decision

Normative text is in spec 14.7. In short:

- **Operator levels go out at the tag's next frame.** The tag listens only after its own transmission (7.6), so Responding or Resolved changes the SEEN level used to answer that tag's next SOS or ALERT frame. Until then each frame gets the automatic level 1.
- **Ashore suppresses only the automatic rules** (lost contact, drifting, outside boundary, low battery), never SOS or the tag's own ALERT or PRE_ALERT. A rider pressing SOS on the beach must still raise an alarm.
- **Cleared conditions auto-resolve** with actor `auto` and a reason. For example, ALERT followed by RIDING is logged as "cleared by motion" (spec 7.2).
- **Operator resolution suppresses the same (device, rule)** until the condition clears or rises above the resolved level. A tag still in SOS while SEEN level 3 is on its way therefore does not raise a new alert. A resolved lost-contact WATCH still re-raises at ALERT (300 s).
- **One open alert per (device, rule).** Escalation updates the level and clears the acknowledgement, so the alarm sounds again.

## Consequences

The operator sees no duplicate alerts during the SEEN round trip, and a silent tag still escalates. Each behaviour has a test in `test/station/alerts_test.exs`, `sos_flow_test.exs` or `rules_engine_test.exs`.

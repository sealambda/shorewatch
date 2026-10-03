# 0003 — Tag state machine clarifications

Date: 2026-10-03 · Status: Accepted

## Context

The spec 7.2 transition table leaves several behaviours open: which state "by current speed" means, how a 10 s hold relates to the 3 s hold that raised SOS, when the SEEN flags clear, whether every automatic SEEN buzzes, and where the `low_battery` flag threshold sits.

## Decision

These are recorded as normative text in spec section 7.8. In short:

- "By current speed" means RIDING only at ≥ v_ride, otherwise STOPPED. This is the safer side: the stop timer runs.
- `Hold10s` cancels SOS only when the hold began after SOS was entered, so one long press cannot raise and cancel SOS.
- SEEN levels 1 and 2 buzz only when the acknowledged level rises. The flags clear on entering IDLE, RIDING or STOPPED.
- A SEEN must target the tag, come from a station or mobile ID, acknowledge one of the last 64 seqs, and pass a per-sender replay window.
- `low_battery` is set at ≤ 15% (initial guess), separate from the 5% interval stretch.
- An impact arms a window only in RIDING or STOPPED. The launch-zone rule needs a fix fresher than 30 s.

## Consequences

- Every 7.2 row and every clarification has a named test in `rust/core/tests/transitions.rs` or `tag_app.rs`.
- Thresholds stay in `Params` and are tuned in M4. Only the logic is fixed here.

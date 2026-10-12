# 0115 — Detectors feed one escalation machine; a sport profile is detectors, parameters and a mount

Date: 2026-10-12 · Status: Proposed · Builds on [0114](0114-alert-reason-in-the-state-byte.md); amends spec 7.3, 9 and 17 (new section 24, new milestone M9)

## Context

The tag's state machine (7.2, `core::state`) hard-codes two ways to escalate: the stop timer and impact-then-stillness. The multi-sport review wants more:

- dinghies capsize (ADR 0116);
- a pressure sensor could see a submersion (ADR 0119);
- paddlers and swimmers move at other speeds (ADR 0117).

Each new sport must not need a new machine.

Today the machine is M1's, with one named test per 7.2 row, proptests and mutation testing (ADR 0060). M0–M5 are done. M6–M8 are hardware milestones whose firmware builds on this machine. Wing and kite need nothing new from a refactor: the alert reason (ADR 0114) already reports what they detect.

## Decision

### The design (spec section 24)

- **A sport profile** is:
  - a fixed set of at most `MAX_DETECTORS` (4) tag-side detectors with their parameters;
  - the motion thresholds;
  - the escalation timings;
  - a mount location (24.4);
  - the receiver-side rules and their parameters;
  - the capabilities it needs (ADR 0119).
- **Tag-side detectors** are an enum, `Detector { StoppedTimeout, Impact, Capsize, Submersion }`, dispatched by `match`. There are no trait objects and no allocation. A profile holds them in a fixed array. Each is a pure step: inputs, time and its own parameters in, a verdict out:
  - `Quiet`;
  - `Escalate { reason }`: enter PRE_ALERT with this reason and this detector's cancel window;
  - `Recovered`: the condition is gone, so a PRE_ALERT this detector started returns to the motion state.
- **One generic escalation machine** keeps what is sport-agnostic:
  - the motion states IDLE, ACTIVE and STOPPED;
  - PRE_ALERT and its cancel window;
  - ALERT, SOS, the button, SEEN handling, launch zones and resume after reset.

  The first detector to escalate wins. Its reason goes on air (ADR 0114), and later verdicts do nothing until the tag is back in a motion state. As 7.2 says, motion and `Recovered` never clear ALERT.
- **Each detector is testable and replayable on its own.** It has its own unit tests. `sim replay --detector <name>` runs one detector over recorded inputs, so its false-alarm rate is measured alone (spec 13).
- **RIDING becomes ACTIVE**, with value 1 unchanged, so nothing changes on air. The station shows the profile's own word for it ("riding", "sailing", "paddling", "swimming"). IDLE, STOPPED, PRE_ALERT, ALERT and SOS keep their names.
- **Receiver-side detectors** are the station's 14.2 rules (lost contact, drifting, outside boundary, the separation of ADR 0116), parameterised per profile through `devices.profile`. They stay in Elixir for now. When the RIB app is built (section 15), they move into `core` so that the RIB runs the same code ("one core everywhere").

### The schedule

- **The design is adopted now**, in spec section 24. The 7.3 table moves there.
- **The refactor lands in a new milestone, M9** (sport profiles and the dinghy pilot), after M8. Every existing 7.2 transition test must pass unchanged on the wing and kite profiles. Those tests are the proof that the refactor changes no behaviour.
- **What lands earlier:** only the part that touches frozen bytes, the reason nibble (ADR 0114). Everything else is firmware-internal and arrives by field update (ADR 0053).

## Alternatives

- **Refactor now, inside M1.** This is what the brief suggested. But it reworks a mutation-tested machine just before the bench, for no gain to wing or kite, and the bench would debug a moving target. Rejected for now; M9 is right after the field data that tunes the wing and kite parameters (M4, M8).
- **Trait objects or a detector registry.** Trait objects need `dyn` and usually allocation. An enum is no_std, no-alloc and exhaustively matched, and four detectors fit.
- **A machine per sport.** Each would need its own transition tests, and every safety fix would have to be repeated in each. Rejected.
- **Keep RIDING.** It costs nothing on air, but "a dinghy in RIDING" reads wrong in every log and test name. The rename comes with the refactor, where those names are being touched anyway.

## Consequences

- New spec section 24. Spec 7.3 points to it, so code comments citing 7.3 still resolve. Spec 9 (`params`, a `detect` module at M9), 13 (replay per detector), 17 (M9) and the spec index.
- The provisioning grammar (10.3, `profile wing|kite`) and the versioned config record (10.6) grow with the profiles in M9. The config record's version is bumped then.
- In M9, `Params` splits into the motion and escalation parameters plus one parameter block per detector. The `--params` overrides of `sim replay` follow.

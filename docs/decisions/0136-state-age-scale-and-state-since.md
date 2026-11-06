# 0136 — `state_age` on a two-step scale to 6 h 45 min; the station keeps when each state started and logs state changes

Date: 2026-11-06 · Status: Accepted 2026-11-06 by Giorgio · Spec 6.2, 14.4, 14.7 · Protocol v0 amended in place (ADR 0111)

## Context

`state_age` (6.2) counted time in the current state in 10 s units and saturated at 255, so 42 min 30 s. On the bench, a test tag left in one state showed "Time in state 42 min 30 s" for good. The drawer showed the newest frame's value as it was, with no sign that it had hit its cap.

The field is still worth its byte. It tells a receiver when a state started without a clock on the tag: `started ≈ received − state_age`. That holds for a station that restarts, a tag that comes into range already in ALERT, a frame that arrives through a relay, or an emergency whose first frames were lost. It also lets the station see that a state was left and re-entered between frames it heard (ADR 0071). Its only flaw was the range. A rider can be STOPPED, in ALERT or in SOS for longer than 42 minutes, and those are the cases where time in state matters most.

## Decision

- **Same byte, two steps** (6.2):

  | Value | Time in state | Covers |
  | --- | --- | --- |
  | 0–179 | value × 10 s | 0 – 29 min 50 s |
  | 180–254 | 30 min + (value − 180) × 5 min | 30 min – 6 h 40 min |
  | 255 | at least 6 h 45 min | saturated |

  The tag rounds down, so the value is always the start of its step. The value never decreases while the tag stays in a state, so "a lower `state_age` means the state was re-entered" still holds (14.3).
- **The station keeps when each state started** (14.7, "Time in state"). The tracker sets it from the first frame of a state, as received time minus `state_age`, and only moves it earlier with later frames of the same state. The drawer counts from it, so the shown time keeps growing past any cap and between frames. A start taken from a saturated frame is only a bound, and the drawer says "over".
- **Each state change is logged** as a `tag_state` event: the new state and reason, the previous state, when the state started, the frame's seq, the relayer if any, and the position. This is the backbone of a later per-tag timeline (20.6, "Incident reports").

## Alternatives

- **An absolute timestamp in the frame.** Rejected: the tag has no trustworthy clock without a GNSS fix, which is often missing in an emergency (cold start, submerged antenna). It also costs 3–4 bytes on every frame where `state_age` costs 1. The station has the clock and works out the time itself.
- **A wider field (u16).** Rejected: one more byte of airtime on every frame, for resolution nobody needs after the first half hour.
- **A state-change counter in the frame,** so the station could count transitions it missed. Not now: it needs a new byte on every frame. A log kept on the tag and read after the session gives the full truth more cheaply. That is a separate decision.
- **Only marking the cap in the drawer** ("over 42 min"). Rejected as the whole fix: an emergency or a long STOPPED stretch outlasts 42 minutes, and the station would lose the start time after a restart.

## Consequences

- One vector changes its input but keeps its bytes (`saturation`: `state_age_s` 3000 → 30000, still 255). Two new cases cover the second step (6.6).
- `beacon-core`, `fw-tag`, both station codecs, the Python checker and the station's test helper share the encoding. Bench kits must be reflashed (ADR 0111).
- After a restart the tracker rebuilds the start from the stored frames, and logs no `tag_state` event for what it rebuilt.

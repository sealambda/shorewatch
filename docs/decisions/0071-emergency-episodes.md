# 0071 — Emergency episodes: an operator's level belongs to the emergency it was given for

Date: 2026-10-06 · Status: Accepted 2026-10-12 by Giorgio (a fix from the pre-order review; it changes alert semantics, so Giorgio accepts it)

## Context

The station's responder kept the operator's SEEN level per device: 2 after Responding, 3 after Resolved. It forgot the level only when it heard a non-emergency frame. Alerts kept an operator's suppression per (device, rule) until the condition cleared, and `Station.Rules` only passed on changed condition sets. A lost frame could therefore merge two emergencies into one:

- **A Resolved ALERT cancelled the next SOS.**
  1. The operator resolves a tag ALERT. The next ALERT frame gets level 3, and the tag leaves ALERT.
  2. Its next beacon is lost, and the rider, still in trouble, holds SOS.
  3. The responder answers that SOS with level 3, so the tag leaves SOS.
  4. The new SOS alert then auto-resolves as "SOS cancelled or resolved on tag".

  The station cancelled a rider's SOS with no operator action.
- **A re-pressed SOS was silent.** After a resolved SOS whose next beacon was lost, an SOS pressed again:
  - read the same conditions, so no alert and no alarm;
  - was answered with level 3 again on every press.
- **Late frames moved the tag back in time.** `Station.Tracker` stored any accepted frame as the tag's last frame, a late one from the replay window's past (6.5) included, and the rules read that frame.

## Decision

- **The tracker numbers emergency episodes (`Tag.episode`).** A new episode starts when the tag's newest frame is SOS or ALERT and:
  - the frame before it was not an emergency; or
  - it switches between ALERT and SOS; or
  - `seen_received` drops back to 0, which the tag clears only on entering IDLE, RIDING or STOPPED (7.8); or
  - `state_age` is lower than before.

  Only a frame that advances the replay window counts. The tag's last frame also moves only forward.
- **The responder stores a level with its episode.** A frame from another episode is answered from level 1.
- **`Station.Rules` passes the episode to `Alerts`, and a new episode counts as a change.** For a new episode, `Alerts`:
  - lifts the operator's suppression of `sos` and `tag_alert` for that device, so its alert is raised and the alarm sounds;
  - re-applies Responding (level 2) to a still-open emergency alert.

  The first episode seen after a start is not new.

## Consequences

- A rider's new emergency always reaches the operator and gets level 1, whatever was lost in between.
- One episode can be split in two only if a tag reported something spec 7.8 forbids. If that happens, the station re-raises an alert; it never cancels one.
- After a station restart, the episode counter starts again. Like the operator's suppression (ADR 0024), it is not persisted.
- Tests: `test/station/emergency_episode_test.exs`. The SOS flow test's last frame now carries the flags a real tag still has set.

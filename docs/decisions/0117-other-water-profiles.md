# 0117 — Windsurf, SUP, kayak and rowing are parameter profiles; swimmers carry the tag on the tow buoy

Date: 2026-10-12 · Status: Proposed · Builds on [0115](0115-detectors-and-sport-profiles.md) and [0116](0116-dinghy-profile.md)

## Context

The same spot sees windsurfers, stand-up paddlers, kayakers, rowers and open-water swimmers. The review asks which of them fit the tag as it is, and how the mount enters the profile and the simulator.

## Decision

### Parameter-only profiles (M9, spec 24.3)

| Profile | Detectors | v\_ride / v\_stop | T\_prealert | Why |
| --- | --- | --- | --- | --- |
| `windsurf` | `stopped_timeout`, `impact` (6 g) | 3.0 / 1.0 m/s | 420 s | Uphauling and waterstarts take longer than a wing restart |
| `sup` | `stopped_timeout` | 1.0 / 0.3 m/s | 600 s | Paddlers rest on the board, and falls are soft, so there is no impact rule |
| `kayak` | `stopped_timeout`, plus `capsize` when deck-mounted | 1.2 / 0.4 m/s | 600 s | A wet exit leaves the kayak upside down. A roll is over within seconds, below `t_turtle` |
| `rowing` | `stopped_timeout` | 2.0 / 0.5 m/s | 600 s | Crews rest between pieces |
| `swim_buoy` | `stopped_timeout` | 0.6 / 0.3 m/s | 120 s, `T_cancel` 60 s | The tag rides on the swimmer's tow buoy (below) |

All values are initial guesses, tuned by replay (spec 13) once tracks exist. None of these needs a new detector or a protocol change. The kayak's `capsize` is the dinghy's detector with the kayak's own timings.

### Open-water swimming: the tag rides on the tow buoy

- **On the buoy, not the swimmer.** A wrist or cap tag would be under water most of every stroke, and the frames would not get through (spec 19's core risk, worst case). A tow buoy floats on the surface, tethered at the waist, and follows the swimmer within the leash length.
- **What it can tell.** A swimmer who stops stops the buoy. A buoy stopped for 2 minutes plus the cancel window raises ALERT. That is an awareness rule, not drowning detection. Drowning is quick and silent, and 3 minutes is long. The profile says so, and the product copy says so (spec 19: not a certified distress device).
- **The cancel cue is weak.** A buzzer on a buoy behind the swimmer's head may not be heard, and reaching back to press is awkward. This is an open question (spec 19), and the reason the profile comes last.
- **Swim races** are an event use (ADR 0118). Their safety crews in kayaks are mobile responders (section 15).

### Mount is a profile attribute and a simulator input

Every profile names its mount (spec 24.4). The simulator takes each rider's antenna height in use and in the water, the mount loss and the submersion model from that mount (11.10), instead of the scenario-wide `[radio]` and `[channel]` values. The new mounts:

- SUP and kayak: the deck or the buoyancy aid;
- rowing: the shell's deck;
- the tow buoy: 0.2 m above the water, and never fully submerged in calm water. Splash loss is unmeasured, an initial guess of 3 dB.

## Alternatives

- **Profiles as free parameter sets uploaded by the operator.** That is flexible, but every untested combination would be a safety configuration nobody replayed. Named profiles are each replayed and reviewed. The overrides stay a simulator and replay tool (spec 13).
- **Swim tag on the swimmer.** Rejected for the reason above. A cap-mounted antenna is under water for half of every stroke.
- **No swim profile.** That is defensible, given how weak the rule is. It is kept, last in M9 and report-only, because swim races on the same lake are a real use and lost contact alone is weaker still.

## Consequences

- Spec 24.3 and 24.4 gain the profiles and mounts, spec 11.10 the per-rider mount, spec 17 M9 an item, and spec 19 the swim cancel-cue question and a confirmation of the speeds.
- A scenario `swim-buoy` (M9): 20 swimmers on a 1.5 km course at 0.8–1.5 m/s, buoys at 0.2 m, with Poisson rests and an `incident` event in which the swimmer stops for good. It reports false pre-alerts per swimmer-hour and time to ALERT.

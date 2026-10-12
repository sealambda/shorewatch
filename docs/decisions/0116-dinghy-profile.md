# 0116 — Dinghy profile: a capsize detector on the hull, and receiver-side separation from a paired sailor tag

Date: 2026-10-12 · Status: Proposed · Builds on [0115](0115-detectors-and-sport-profiles.md)

## Context

Giorgio runs a sailing school on Lake Como. It sails from the same water as the wing and kite riders, and could share their station and rescue boats. In a small dinghy a capsize is routine, especially for children: most crews right the boat within a minute or two. A boat that stays over, or turns turtle with a child under the sail, is the emergency. A sailor separated from the boat, drifting while the boat blows away, is the other one.

A speed rule does not fit a dinghy. A capsized boat drifts, and a boat waiting at a mark is stopped on purpose. The hull's attitude is the signal. Every tag already has an accelerometer: the LIS3DH (RAK1904) on the reference kit, and the LIS2DH12 plus the LSM6DSV32X IMU on rev B.

## Decision

### The `capsize` detector (tag-side, spec 24.2)

- **Input.** The accelerometer's gravity vector, sampled at ≥ 10 Hz in low-power mode and averaged over each second: `Event::Gravity { x, y, z }` in mg. A 1 s mean removes waves and hull slap. A boat that heels to 45° on every gust stays well clear of 90°.
- **Reference.** The upright vector `g0` is recorded once per mount, with the boat level on its trolley: a console command, `level` (10.3, M9). It is stored in the config record. `profile dinghy` is refused at provisioning until `level` has stored `g0`, so a dinghy tag always has its reference. A tag is never made silent at runtime for it, because silence is worse (ADRs 0033, 0039). A stored `g0` that later reads back unusable leaves the tag beaconing without the capsize detector, as a missing sensor does (ADR 0119).
- **Heel angle without trigonometry.**
  - cos θ = (g · g0) / (|g| |g0|), in integers;
  - θ > 90° is simply g · g0 < 0;
  - θ > 150° (turtle) is g · g0 < 0 and (g · g0)² > 0.75 |g|² |g0|².
  - Thresholds are stored as squared cosines, so there is no square root and no float. This is no_std, deterministic and cannot panic.
- **Escalation**, initial guesses:

  | Condition | Sustained for | Then | Cancel window | Tag in ALERT after | Station sees |
  | --- | --- | --- | --- | --- | --- |
  | Heel > 90° (`theta_capsize`) | `t_capsize` 60 s | PRE_ALERT, reason `capsize` | `T_cancel_capsize` 120 s | 180 s | WATCH at 60 s, ALERT at 180 s |
  | Heel > 150°, turtled (`theta_turtle`) | `t_turtle` 20 s | PRE_ALERT, reason `capsize` | `T_cancel_turtle` 40 s | 60 s | WATCH at 20 s, ALERT at 60 s |

  The brief's "WATCH after 60 s, ALERT after 180 s" names station levels. On the tag they are PRE_ALERT (shown as WATCH, 14.2) and ALERT.
- **Recovered.** Heel < `theta_righted` (60°) for `t_righted` (10 s): the crew righted the boat. In PRE_ALERT the tag returns to its motion state. In ALERT, as for every detector, righting does not clear it (7.2): only the rider's OK, SEEN level 3 or SOS do.
- **The buzzer** is the crew's cancel cue in PRE_ALERT, as for wing. A short press cancels, as 7.2 says, and restarts the capsize timer.

### The `dinghy` and `dinghy_crew` profiles (spec 24.3)

- **`dinghy`**, on the hull:
  - detectors: `capsize` only, with `stopped_timeout` and `impact` off. Boats stop on purpose, and hulls bang;
  - station rules: lost contact, drifting and outside boundary;
  - label "sailing". `v_ride` and `v_stop` are kept for the motion states and the beacon interval only.
- **`dinghy_crew`**, an optional second tag worn by the sailor:
  - no tag-side detector, so SOS, the button and SEEN only;
  - station rules: lost contact and `separation`.

### The `separation` detector (receiver-side, spec 24.2)

- **Pairing.** The station's device registry pairs a crew tag with a boat tag: `devices.paired_with`, set in Setup for the day. It is held by the station. Tags know nothing about pairing.
- **Rule.** Both tags have a fix no older than `sep_fix_max_age` (20 s). The distance between the two latest fixes, minus an allowance, exceeds `sep_distance_m` (50 m) for `sep_t` (60 s). That raises WATCH, and ALERT when the boat tag is at the same time in a capsize PRE_ALERT or ALERT.
- **The allowance for GNSS error and staleness** is `h_acc_a` + `h_acc_b` + speed_a · age_a + speed_b · age_b. The two tags beacon unsynchronised, 15 s apart at most, so a boat at 5 m/s can have moved 75 m since its last fix. The rule is therefore blunt while the boat sails fast. It is sharp in the case that matters: a sailor in the water, and a boat that is slow, drifting or capsized.
- **Silence** of the crew tag is not separation. Lost contact already covers it, and an antenna at water level loses frames.

### Why separation stays receiver-side

The brief said tags do not listen. With the relay (ADR 0112) they do, so the boat tag could hear the crew tag's beacons itself. It still should not judge separation:

- a crew tag in the water loses most of its frames, so a tag-side rule would read loss as separation;
- the station already has both histories and the GNSS accuracy;
- pairing would otherwise need tag configuration and a downlink.

This is revisited once relay data shows how often boat and crew tags hear each other.

## Alternatives

- **Speed rules for dinghies.** A capsized boat drifting at 0.5 m/s looks like a boat sailing slowly, and a boat hove-to looks like an emergency. Rejected as the primary signal.
- **Gyroscope-based attitude.** The IMU is on rev B only, and integrating rates drifts. Gravity alone gives heel and inversion directly.
- **Learning `g0` automatically from the mean while sailing.** Boats sail heeled, and a tag moved between boats would carry a wrong reference. Rejected for the pilot. Revisit with logged data.
- **The capsize detector on the sailor's tag.** A sailor's attitude says nothing about the boat.

## Consequences

- **Mount location is open.** On a deck or the transom the tag goes under when the boat turtles, just when its frames matter most. On the mast it goes under in every capsize. Spec 24.4 lists the candidates, and Giorgio picks one from a float test on a school boat (spec 19).
- **Prototyping.** Possible on the reference kit (the LIS3DH gives gravity) and on rev B. No new hardware.
- **Simulator** (M9): a dinghy track model, `capsize` events (duration, turtle or not, righting), and boat-crew pairs with an `overboard` event. Scenarios `dinghy-capsize` and `dinghy-separation`, and report-only rows (spec 16). They wait for the code, as the relay scenarios do (ADR 0112).
- **Minors.** A crew tag worn by children under 14 makes the tag a wearable for under-14s, the CRA "important" case of spec 19 and 22.5. The hull tag is not worn. This must be decided before the sailing school uses crew tags.
- **The pilot** is the sailing school, after M9. Whether it replaces or follows the May–June 2027 school pilot is Giorgio's call (spec 19).
- Spec 10.3 (`level`), 11, 14.2 and 14.5 (`separation`, `paired_with`), 16, 17 (M9), 19, 24.

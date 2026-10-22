# 0129 — Faulty tags show themselves: a sensor-fault flag and a flooding alert

Date: 2026-10-22 · Status: Accepted 2026-10-22 by Giorgio (both behaviours; the thresholds are initial guesses) · Spec 6.2, 7.5, 10.6, 10.8, 14.2, 16, 19 · Amends ADR 0034, answers the ADR 0119 question for the accelerometer

## Context

The fault simulations of 2026-10-22 (spec 11.2) found two tag faults that nobody would notice:

- **A stalled or missing accelerometer.** The tag keeps beaconing without impact detection. It must not reset for it, because a wedged I²C bus survives the reset and the tag would reboot in a loop (ADR 0034). Until now it only logged the fault over RTT.
- **A babbling tag**, re-sending its last frame at a 10% duty cycle, takes the other 29 riders from 0.971 to 0.924 of riding time with a fresh station position, below the spec 16 gate. The station drops the copies as duplicates and says nothing.

Giorgio: both should show an error, so that a bad tag is not handed out, and one already on the water can be checked from the RIB.

## Decision

**Sensor fault.**
- The tag sets `sensor_fault`, flags bit 7 (6.2), while a sensor its profile needs is missing or stalled. In v0 that is the accelerometer: no answer or a wrong WHO_AM_I when it is configured, `INT1_SRC` reads failing until it is reconfigured, or an I²C transaction past `stall_limit` (10.6). The flag clears when the accelerometer is configured again.
- The status LED shows the fault pattern while the flag is set (10.8), so the tag shows it on the dock before anyone hands it out.
- The station raises `sensor_fault` at WATCH for that tag: "Sensor fault: impact detection off". The rule ignores launch zones and ashore, because the dock is exactly where a bad tag should be caught.
- v0 is still open (ADR 0111), and the change is additive. Bit 7 was zero in every committed vector, and no receiver rejected it. A new vector carries the flag.

**Flooding.**
- The station raises `flooding` at WATCH for a tag when at least `flood_duplicates` (10) duplicate frames from it arrive within `flood_window_s` (60 s). Relayed copies don't count, since they are expected (14.9). A babbler sends about 100 copies a minute. A healthy tag sends at most one duplicate per emergency episode: the repeated first frame, if the modem hears both copies. Both thresholds are initial guesses in the station's rules config.
- The `babbling-tag` row stays report-only. The alert tells the operator to call the rider in, but the simulator does not model that, so the other riders' freshness stays at 0.924 whatever the station does. Gating it at 0.95 would fail every run for a fault the operator already sees. The e2e suite gates detection instead: after `babble`, the station raises `flooding`.

## Alternatives

- **Show the sensor fault on the tag only** (LED and console): no frame change, but a tag that fails on the water stays invisible to the station and the RIB.
- **A separate health message type** (0x6–0xE are free): no flag bit spent, but more airtime for one bit of state.
- **Reset on a sensor stall:** rejected in ADR 0034 because of the reboot loop.
- **Flooding as ALERT:** a babbler endangers nobody directly; it erodes everyone's position age. WATCH is visible, and the operator can call the rider in.

## Consequences

- New vector `beacon_sensor_fault`. Both station codecs and the bench tool accept bit 7.
- The simulator gains a `sensor_fault <rider>` command, so the e2e suite checks the station's reaction.
- The ADR 0119 question about a required sensor missing at boot is answered for the accelerometer. Other sensors follow the same rule when a profile needs them (M9).

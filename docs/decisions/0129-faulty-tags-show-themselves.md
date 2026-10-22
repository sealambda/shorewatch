# 0129 — Faulty tags show themselves: a sensor-fault flag, a flooding alert and a no-fix alert

Date: 2026-10-22 · Status: Accepted 2026-10-22 by Giorgio (every behaviour; the thresholds are initial guesses). Amended 2026-10-22: the GNSS joins `sensor_fault` (unverified on hardware until procedure 05 step 9 runs), and the station gets `no_fix` · Spec 6.2, 7.5, 10.6, 10.8, 11.2, 14.2, 16, 19 · Amends ADR 0034, answers the ADR 0119 question for the accelerometer and the GNSS

## Context

The fault simulations of 2026-10-22 (spec 11.2) found two tag faults that nobody would notice:

- **A stalled or missing accelerometer.** The tag keeps beaconing without impact detection. It must not reset for it, because a wedged I²C bus survives the reset and the tag would reboot in a loop (ADR 0034). Until now it only logged the fault over RTT.
- **A babbling tag**, re-sending its last frame at a 10% duty cycle, takes the other 29 riders from 0.971 to 0.924 of riding time with a fresh station position, below the spec 16 gate. The station drops the copies as duplicates and says nothing.

Giorgio: both should show an error, so that a bad tag is not handed out, and one already on the water can be checked from the RIB.

A third fault, a dead GNSS (`gnss_dead`, 11.2), showed nothing either. Measured over 20 runs of the 30-rider, two-hour baseline:
- **Dead from boot:** the tag never confirms RIDING and stays IDLE all session. No pre-alert, no impact path and no station rule applies to it, so only SOS protects the rider.
- **Dies on the water:** a stale speed reads as stillness (ADR 0008). The stopped timer fires every 5–8 minutes, and 16 of 20 runs end in a false ALERT, at a median of 39 minutes. Each ALERT carries an old position, and none at all after a reset.

## Decision

**Sensor fault.**
- The tag sets `sensor_fault`, flags bit 7 (6.2), while a sensor its profile needs is missing or stalled. In v0 that is the accelerometer: no answer or a wrong WHO_AM_I when it is configured, `INT1_SRC` reads failing until it is reconfigured, or an I²C transaction past `stall_limit` (10.6). The flag clears when the accelerometer is configured again.
- The status LED shows the fault pattern while the flag is set (10.8), so the tag shows it on the dock before anyone hands it out.
- The GNSS receiver counts too. Once it has been silent through `gnss_reconfigure_after_silences` silent periods (about 10 s, when the configuration is sent again, 10.6), the tag sets `sensor_fault` until its next solution. A receiver that answers without a fix sets nothing, because a fix can be missing for good reasons, such as a roof.
- The station raises `sensor_fault` at WATCH for that tag: "Sensor fault: impact or motion detection off". The rule ignores launch zones and ashore, because the dock is exactly where a bad tag should be caught. The LED pattern is the same for every fault; the RTT log names the sensor (`sensor fault Gnss: true`).
- v0 is still open (ADR 0111), and the change is additive. Bit 7 was zero in every committed vector, and no receiver rejected it. A new vector carries the flag.

**No fix.**
- The station raises `no_fix` at WATCH when a tag's frames have carried no valid fix (`fix_valid` = 0) for `no_fix_watch_s` (600 s, initial guess). The run is timed between frames: from the last frame with a fix, or the first frame heard. So neither the tag's silence nor the station's deaf time counts. Launch zones and ashore do not suppress it. It catches what the tag cannot tell: a broken antenna lead, or a receiver that answers without ever fixing. It also fires on a tag left switched on indoors for ten minutes, which the operator should know before handing it out.
- The tag's stopped timer stays as it is: a tag that cannot see motion keeps asking the rider.

**Flooding.**
- The station raises `flooding` at WATCH for a tag when at least `flood_duplicates` (10) duplicate frames from it arrive within `flood_window_s` (60 s). Relayed copies don't count, since they are expected (14.9). A babbler sends about 100 copies a minute. A healthy tag sends at most one duplicate per emergency episode: the repeated first frame, if the modem hears both copies. Both thresholds are initial guesses in the station's rules config.
- The `babbling-tag` row stays report-only. The alert tells the operator to call the rider in, but the simulator does not model that, so the other riders' freshness stays at 0.924 whatever the station does. Gating it at 0.95 would fail every run for a fault the operator already sees. The e2e suite gates detection instead: after `babble`, the station raises `flooding`.

## Alternatives

- **Show the sensor fault on the tag only** (LED and console): no frame change, but a tag that fails on the water stays invisible to the station and the RIB.
- **A separate health message type** (0x6–0xE are free): no flag bit spent, but more airtime for one bit of state.
- **Reset on a sensor stall:** rejected in ADR 0034 because of the reboot loop.
- **GNSS on the tag only, or on the station only.** The tag flag alone misses a receiver that answers without fixing. The station rule alone waits ten minutes for a dead receiver the tag knows about within seconds. Giorgio chose both.
- **Stop the stopped timer without a fix:** fewer false ALERTs, but it removes the stillness backstop exactly when the station has no position.
- **Flooding as ALERT:** a babbler endangers nobody directly; it erodes everyone's position age. WATCH is visible, and the operator can call the rider in.

## Consequences

- New vector `beacon_sensor_fault`. Both station codecs and the bench tool accept bit 7.
- The simulator gains a `sensor_fault <rider>` command, so the e2e suite checks the station's reaction.
- The simulator's `gnss_dead <rider>` models a receiver that answers without a fix. A silent receiver is `gnss_dead` plus `sensor_fault`. The e2e suite checks that `gnss_dead` raises `no_fix`.
- The ADR 0119 question about a required sensor missing at boot is answered for the accelerometer and the GNSS. Other sensors follow the same rule when a profile needs them (M9).

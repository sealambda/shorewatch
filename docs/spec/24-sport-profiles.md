## 24. Sport profiles

A sport profile tells one tag how to judge its rider: which detectors run, with what parameters, how fast they escalate, where the tag is mounted, and which station rules apply to it (ADR 0115). New sports add a profile, and at most a detector. They never change the protocol: the reason a detector escalates rides in the `state` byte (6.2, ADR 0114).

**Status.** Wing and kite run today on the M1 state machine, whose stop timer and impact rule are the first two detectors below. The generic machine, the other detectors and the other profiles land in M9 (section 17). Every value marked *initial guess* goes in config (`beacon_core::params`, scenario TOML, station config), and is tuned in M4, M8 and M9.

### 24.1 Profile schema

| Field | Meaning |
| --- | --- |
| `name` | Lower-case word, as in the provisioning console (`profile <name>`, 10.3) and `devices.profile` |
| `label` | What the station shows for ACTIVE: "riding", "sailing", "paddling", "swimming" |
| `motion` | `v_ride` (ACTIVE at or above), `v_stop` (STOPPED below), `t_ride_confirm`, `t_stop_confirm` (7.2) |
| `detectors` | Up to `MAX_DETECTORS` (4) tag-side detectors from 24.2, each with its parameters and its own cancel window |
| `escalation` | `T_cancel` default for detectors without their own; the 7.1 intervals stay common to every profile |
| `mount` | A mount location from 24.4 |
| `station_rules` | The receiver-side rules (24.2) that apply, with per-profile parameters; the others keep the 14.2 values |
| `requires` | Capabilities the tag must report (ADR 0119): `accel`, `imu`, `pressure`, `haptic`, `ble`, as found by the boot self-test. A profile is refused at provisioning on a tag without them |

The machine (ADR 0115):

- **Motion states.** IDLE, ACTIVE and STOPPED come from speed, as 7.2 does for RIDING, which ACTIVE replaces with the same value, 1.
- **Escalation.** Each detector is stepped with the same inputs at least once a second. The first `Escalate { reason }` enters PRE_ALERT with that detector's cancel window and reason. After that, only the detector that escalated is listened to, and only for `Recovered`, which returns the tag to its motion state before ALERT.
- **What stays common.** ALERT, SOS, the button, SEEN, launch zones, resume and the relay (7.9) are as in section 7, whatever the profile.

### 24.2 Detector catalogue

**Tag-side** (in `core`, pure, unit-tested and replayable alone with `sim replay --detector <name>`):

| Detector | Escalates when | Recovered when | Reason | Parameters (initial guesses) | Needs |
| --- | --- | --- | --- | --- | --- |
| `stopped_timeout` | STOPPED for `T_prealert` | Speed ≥ `v_ride` for `t_ride_confirm`, or a short press (rider cancel) | `stopped_timeout` (1) | `T_prealert`, `T_cancel` (24.3) | GNSS |
| `impact` | An impact ≥ `G_impact` in ACTIVE or STOPPED, then speed < `v_stop` or no usable speed for `speed_stale_after` within `t_impact_window` (7.8, ADR 0008) | As `stopped_timeout` | `impact` (2) | `G_impact`, `t_impact_window`, `T_cancel_impact`, `speed_stale_after` (3 s) | Accelerometer, GNSS |

| `capsize` (ADR 0116) | Heel > `theta_capsize` (90°) for `t_capsize` (60 s), or > `theta_turtle` (150°, turtled) for `t_turtle` (20 s); heel from the 1 s mean gravity vector against the reference `g0` taken with `level` | Heel < `theta_righted` (60°) for `t_righted` (10 s), or a short press | `capsize` (3) | `T_cancel_capsize` 120 s, `T_cancel_turtle` 40 s; the angles stored as squared cosines, so the test is integer-only: θ > 90° ⇔ g·g0 < 0 | Accelerometer, a stored `g0` |

| `submersion` (ADR 0119) | Pressure at least `p_submerged` (1 kPa, about 10 cm of water) above a slow atmospheric baseline for `t_submerged` (15 s) | Back at the baseline for 10 s, or a short press | `submersion` (4) | `T_cancel_submersion` 30 s; the baseline follows only slow changes (time constant 10 min) | `pressure` capability: rev B's barometer if the 23.9 check passes, otherwise a rev C sealed sensor |

**Receiver-side** (station rules, 14.2; in `core` once the RIB app is built, ADR 0115):

| Detector | Rule | Per-profile parameters |
| --- | --- | --- |
| `lost_contact` | 14.2 Lost contact | WATCH and ALERT times |
| `drifting` | 14.2 Drifting | Speed band, heading tolerance, window |
| `outside_boundary` | 14.2 Outside boundary | Dwell time |
| `ashore` | 14.2 Ashore, Ashore away from launch | Speed, dwell |
| `separation` (ADR 0116) | 14.2 Separation: a crew tag and its paired boat tag (`devices.paired_with`) more than `sep_distance_m` (50 m) apart, beyond an allowance of h_acc_a + h_acc_b + speed_a·age_a + speed_b·age_b, for `sep_t` (60 s), both fixes no older than `sep_fix_max_age` (20 s) | All three; WATCH, ALERT while the boat tag is in a capsize PRE_ALERT or ALERT |
| `low_battery`, `weak_link` | 14.2 | None: the same for every profile |

### 24.3 Profiles

Wing and kite are the 7.3 table, moved here (ADR 0115). Initial guesses, tuned in M4.

| Parameter | Wing | Kite | Meaning |
| --- | --- | --- | --- |
| v\_ride | 3.0 m/s | 3.0 m/s | ≈ 5.8 kn |
| v\_stop | 1.0 m/s | 1.0 m/s | ≈ 1.9 kn |
| t\_ride\_confirm | 10 s | 10 s |  |
| t\_stop\_confirm | 20 s | 20 s |  |
| T\_prealert | 300 s | 480 s | Kite relaunches take longer |
| T\_cancel | 60 s | 60 s |  |
| T\_cancel\_impact | 30 s | 30 s |  |
| G\_impact | 6 g | 8 g | LIS3DH high-g interrupt threshold |
| t\_impact\_window | 10 s | 10 s |  |
| Detectors | `stopped_timeout`, `impact` | `stopped_timeout`, `impact` |  |
| Label | riding | riding |  |
| Mount | Helmet, vest shoulder or board, chosen in M8 | Same |  |

**Dinghy profiles (ADR 0116, M9).** Initial guesses.

| Parameter | `dinghy` (hull) | `dinghy_crew` (sailor) |
| --- | --- | --- |
| Detectors | `capsize` | none: SOS, button and SEEN only |
| `stopped_timeout`, `impact` | off: boats stop on purpose, hulls bang | off |
| Capsize | `t_capsize` 60 s, `T_cancel_capsize` 120 s (station WATCH at 60 s, ALERT at 180 s); turtled `t_turtle` 20 s, `T_cancel_turtle` 40 s (WATCH at 20 s, ALERT at 60 s) | |
| v\_ride / v\_stop | 1.5 / 0.5 m/s: motion state and beacon interval only | 1.5 / 0.5 m/s |
| Station rules | lost contact, drifting, outside boundary | lost contact, separation |
| Label | sailing | sailing |
| Mount | Hull, open (24.4) | Buoyancy aid shoulder |
| Requires | accelerometer; `profile dinghy` is refused until `level` has stored `g0` | |

**Parameter-only profiles (ADR 0117, M9).** Initial guesses; every other parameter as wing.

| Profile | Detectors | v\_ride / v\_stop | T\_prealert / T\_cancel | Label | Mount |
| --- | --- | --- | --- | --- | --- |
| `windsurf` | `stopped_timeout`, `impact` (G\_impact 6 g) | 3.0 / 1.0 m/s | 420 s / 60 s | riding | Helmet or vest shoulder |
| `sup` | `stopped_timeout` | 1.0 / 0.3 m/s | 600 s / 60 s | paddling | Buoyancy aid or board deck |
| `kayak` | `stopped_timeout`; `capsize` when deck-mounted (turtle path only: `t_turtle` 30 s, `T_cancel_turtle` 60 s) | 1.2 / 0.4 m/s | 600 s / 60 s | paddling | Deck or buoyancy aid |
| `rowing` | `stopped_timeout` | 2.0 / 0.5 m/s | 600 s / 60 s | rowing | Shell deck |
| `swim_buoy` | `stopped_timeout` | 0.6 / 0.3 m/s | 120 s / 60 s | swimming | Tow buoy. An awareness rule, not drowning detection: ALERT 3 minutes after the swimmer stops (ADR 0117) |

### 24.4 Mount locations

The mount is part of the profile because it sets both what a detector sees and how the radio link behaves. The simulator takes it per rider (11.2): antenna height in use and in the water, the mount loss, and how often the antenna goes under.

| Mount | Profiles | Antenna height in use / in the water | Mount loss | Notes |
| --- | --- | --- | --- | --- |
| Helmet | Wing, kite | 1.8 m / 0.3 m | 3 dB | Initial guesses, from the simulator's `[radio]` comments; the M8 float test compares the three wing and kite mounts and picks one (17, M8) |
| Vest shoulder | Wing, kite | 1.0 m / 0.3 m | 3 dB | The simulator's defaults today (`tag_antenna_height_m`, `tag_in_water_height_m`) |
| Board | Wing, kite | 0.2 m / 0.1 m | 3 dB | Initial guess; it also floats with the board when the rider is separated from it |

| Hull: transom or deck | Dinghy | 0.5 m / 0 m (under water when turtled) | 3 dB | Candidate (ADR 0116); the mount must hold `g0` fixed, so it is rigid |
| Hull: mast | Dinghy | 1.5 m / 0 m (under water in any capsize) | 3 dB | Candidate; sees heel best, loses the link in every capsize |
| Sailor: buoyancy aid shoulder | Dinghy crew | 1.0 m / 0.3 m | 3 dB | As the wing vest |

| Board or kayak deck | SUP, kayak | 0.2 m / 0.1 m | 3 dB | Initial guess |
| Buoyancy aid shoulder | SUP, kayak | 1.0 m / 0.3 m | 3 dB | As the wing vest |
| Rowing shell deck | Rowing | 0.3 m / 0.1 m | 3 dB | Initial guess |
| Tow buoy | Swim | 0.2 m / 0.2 m (floats) | 3 dB splash loss | Initial guess; never fully submerged in calm water |

The dinghy hull mount is open until a float test on a school boat (spec 19).

Each later profile adds its mounts with its ADR.

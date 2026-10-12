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
| `requires` | Capabilities the tag must report (ADR 0119): a profile is refused at provisioning on a tag without them |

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

Detectors the review adds later are listed with their ADRs: `capsize` (ADR 0116) and `submersion` (ADR 0119).

**Receiver-side** (station rules, 14.2; in `core` once the RIB app is built, ADR 0115):

| Detector | Rule | Per-profile parameters |
| --- | --- | --- |
| `lost_contact` | 14.2 Lost contact | WATCH and ALERT times |
| `drifting` | 14.2 Drifting | Speed band, heading tolerance, window |
| `outside_boundary` | 14.2 Outside boundary | Dwell time |
| `ashore` | 14.2 Ashore, Ashore away from launch | Speed, dwell |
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

### 24.4 Mount locations

The mount is part of the profile because it sets both what a detector sees and how the radio link behaves. The simulator takes it per rider (11.2): antenna height in use and in the water, the mount loss, and how often the antenna goes under.

| Mount | Profiles | Antenna height in use / in the water | Mount loss | Notes |
| --- | --- | --- | --- | --- |
| Helmet | Wing, kite | 1.8 m / 0.3 m | 3 dB | Initial guesses, from the simulator's `[radio]` comments; the M8 float test compares the three wing and kite mounts and picks one (17, M8) |
| Vest shoulder | Wing, kite | 1.0 m / 0.3 m | 3 dB | The simulator's defaults today (`tag_antenna_height_m`, `tag_in_water_height_m`) |
| Board | Wing, kite | 0.2 m / 0.1 m | 3 dB | Initial guess; it also floats with the board when the rider is separated from it |

Each later profile adds its mounts with its ADR.

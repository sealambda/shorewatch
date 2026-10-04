## 11. Simulator and digital twin

`sim` runs the real `core::TagApp` for every virtual tag against a modelled radio channel, in two modes: batch Monte Carlo for metrics, and a real-time twin that the real station software connects to as if it were hardware.

### 11.1 Channel model

- **Link budget:** RSSI = P\_tx + G\_tx + G\_rx − PL − cable loss − mount loss. Noise = −174 + 10·log10(BW) + NF, with NF = 6 dB, giving SNR.
- **Path loss models** (selectable per station):
  - `log_distance`: PL = 31.2 + 10·n·log10(d / 1 m) + Xσ, with n = 2.8 and σ = 6 dB as initial guesses (31.2 dB is free-space loss at 1 m, 868 MHz).
  - `two_ray`: flat-water two-ray ground reflection.
  - `raster`: bilinear sample of a coverage raster from section 12, plus Xσ.
- **Decode threshold** by SNR: SF7 −7.5 dB, SF8 −10, SF9 −12.5, SF10 −15, SF11 −17.5, SF12 −20.
- **Mount and water:** mount loss 3 dB while riding (initial guess). While a tag is submerged, the default is total loss (`submerged = "drop"`); a `partial` option adds a configurable loss. Field data replaces both in M8.
- **Collisions:** frames on the same frequency and SF that overlap in time collide. The strongest survives only if it is ≥ 6 dB (configurable) above the sum of the others; otherwise all are lost.
- **Half-duplex:** a transmitting receiver hears nothing.
- **Background traffic:** optional Poisson foreign frames with a given rate, airtime and RSSI distribution.
- **Timing:** discrete events at 1 ms resolution; every frame is an interval in time.

### 11.2 Scenarios

Scenarios are TOML files. Coordinates below are rough placeholders for upper Lake Como; Giorgio supplies real sites and launch zones.

```toml
name = "upper-como-30-riders-wind-drop"
seed = 42
duration_s = 7200

[spot]
origin = { lat = 46.15, lon = 9.35 }                       # placeholder
water_polygon = "scenarios/upper-como/water.geojson"
launch_zones = [{ lat = 46.152, lon = 9.330, radius_m = 120 }]  # placeholder
wind_from_deg = 200

[radio]
freq_hz = 869525000
sf = 7
bw_khz = 125
tag_tx_power_dbm = 22

[channel]
model = "log_distance"
n = 2.8
sigma_db = 6.0
mount_loss_db = 3.0
submerged = "drop"
capture_db = 6.0
background_rate_hz = 0.0

[[station]]
id = 0xF00001
pos = { lat = 46.16, lon = 9.33 }                           # placeholder
antenna_height_m = 12
antenna_gain_dbi = 3
cable_loss_db = 1.5
# coverage_raster = "analysis/out/site-a-h1.0.tif"

[[rib]]
id = 0xF10001
start = { lat = 46.152, lon = 9.330 }
speed_mps = 8
behaviour = "dispatch_on_alert"

[riders]
count = 30
profile_mix = { wing = 0.6, kite = 0.4 }
tracks = "synthetic"            # or a directory of GPX files

[[events]]
at_s = 1800
kind = "crash"
rider = 7
submerged_s = [5, 20]

[[events]]
at_s = 3600
kind = "wind_drop"
```

**Synthetic tracks** (every distribution configurable; initial guesses):

- Reaches at 60–110° to the wind; riding speed 7–10 m/s for wing, 8–13 m/s for kite.
- Gybes every 300–1200 m.
- Falls as a Poisson process, lasting 5–60 s; rests of 1–4 min on the board; kite relaunches of 2–6 min.
- `wind_drop`: speeds decay over 2–5 min, then riders drift downwind at 0.3–0.8 m/s.
- `crash`: speed to zero with random submersion intervals.
- `kill`: the tag goes silent, as with a dead battery.

### 11.3 Batch mode

`sim batch <scenario> --runs 200 --out results/` writes per-run JSON and a summary of:

- Packet delivery ratio per receiver, by distance bin.
- Collision rate and duty cycle per tag.
- Detection latency (event → first station decode) for SOS and ALERT, as p50/p95/p99.
- False alerts per rider-hour, split by rule.
- SEEN round-trip success rate and latency.
- Lost-contact false alarms.

`sim sweep` runs grids (riders 10–100, interval 5–30 s, SF 7–9) to CSV; `analysis/plots.py` draws capacity curves.

### 11.4 Real-time twin

- `sim twin <scenario> --speed 1.0` creates one pseudo-terminal per receiver (each station and each RIB) speaking the section 8 protocol, and prints their paths. The station opens one exactly as it would `/dev/ttyACM0`.
- A control interface on stdin or a local HTTP port injects events live: `sos 7`, `crash 3`, `wind_drop`, `kill 12`, `submerge 4 30`, `press 5 short`.
- `tools/rib-cli` attaches to the RIB's pseudo-terminal, decodes with `core`, prints bearing and distance from its own simulated position to each active SOS or ALERT, and sends SEEN level 2 on a keypress. It is the stand-in for the future phone app.

### 11.5 Hardware-in-the-loop bridge (M7)

`sim hil --modem /dev/ttyACM0 <scenario>` joins a real modem to the twin. Frames the real modem receives from a real tag enter the twin as one more tag. SEEN frames addressed to that tag go out through the real modem. One real tag and 30 virtual ones then share a single dashboard at the desk.

### 11.6 Validating the simulator

- Airtime matches the values in section 5.
- Collision and capture logic have unit tests.
- A pure-ALOHA sanity scenario (N tags, no fading, offered load G) gives throughput within ±5% of G·e^(−2G).

### 11.7 As implemented (`beacon-sim`, ADRs 0010–0012)

**Commands** (binary `sim`, crate `rust/sim`):

| Command | Purpose |
| --- | --- |
| `sim batch <scenario> --runs N --out DIR [--riders --interval --sf --duration-s]` | Per-run JSON (`run-NNNN.json`) plus `summary.json`; runs are seeded `hash(seed, run index)` and are identical for any thread count |
| `sim sweep [--scenario scenarios/capacity.toml] --out results/sweep.csv` | Grid riders × interval × SF; `uv run analysis/plots.py results/sweep.csv` draws the capacity curves |
| `sim regress [--scale 1.0]` | One check per spec 16 threshold row, using `scenarios/regression/*.toml` with fixed seeds; exits 1 on failure |
| `sim twin <scenario> --speed S` | Real-time twin (ADR 0006) |
| `sim hil --modem /dev/ttyACM0 <scenario>` | HIL bridge (11.5); real time only |
| `sim replay …`, `sim gen-tracks …` | Spec 13 |
| `rib-cli --pty P --control URL --id ID [--auto]` | In `rust/tools`; the virtual RIB (11.4, 15) |

**Scenario extensions.** Every field of the 11.2 example parses unchanged. The additional, optional tables are listed below; every value in them is an initial guess:

- `[keys] community_key`
- `[behaviour]`: every rider-model distribution, plus how riders react to the pre-alert buzz: whether they cancel and how fast
- `[gnss]`: noise, accuracy, reacquisition time after surfacing
- `[station_rules]`: lost-contact times, auto-SEEN, a simulated operator, the experimental `seen_until_acknowledged` rule
- `[tag] interval_s`: interval overrides per state
- `riders.start_on_water`, `riders.max_distance_m`, `riders.session_s`, `riders.battery_pct`
- per station: `model`, `coverage_raster(s)`, `tx_power_dbm`
- per RIB: `antenna_height_m`, `antenna_gain_dbi`, `cable_loss_db`, `tx_power_dbm`
- RIB `behaviour`: `dispatch_on_alert`, `external` or `idle`

**Channel details.**

- Shadow fading Xσ is drawn independently per frame and per receiving link, from a hash of (seed, frame, receiver). Results therefore do not depend on evaluation order.
- Mount loss applies to every tag link.
- The tag antenna is `tag_antenna_height_m` while riding and `tag_in_water_height_m` while in the water. Height matters only for `two_ray` and `raster`.
- `two_ray` is max(free space, plane-earth 40·log10 d − 20·log10(ht·hr)).
- `raster` uses the nearest-height raster for station links and falls back to `log_distance` for links without a raster.
- Interferers weaker than the noise floor minus `interference_floor_db` (20 dB) are ignored.
- Tags receive SEEN only when the whole frame falls inside an RX window.

**Batch station model.** A subset of 14.2 and 14.3:

- SOS, tag ALERT and tag PRE_ALERT alerts;
- lost contact: WATCH at 120 s, ALERT at 300 s, for non-IDLE tags outside launch zones;
- SEEN level 1 for SOS and ALERT frames in the shore slot until the tag's frames carry `seen_received` (14.3, ADR 0009; `station_rules.seen_until_acknowledged = false` restores "every frame"), capped by the 10% duty ledger.

The full rule set lives in the Elixir station.

**Metrics.** Everything listed in 11.3, plus:

- per-incident time to the first station alert of WATCH or higher (`time_to_alarm_s`);
- PRE_ALERT entries by cause;
- SEENs sent and dropped at the duty cap.

**Ground truth.** Injected crash, SOS, kill and wind-drop riders (and manual SOS presses) are true incidents from their event time. Every other station alert counts as a false alert.

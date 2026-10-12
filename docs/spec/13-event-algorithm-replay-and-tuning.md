## 13. Event-algorithm replay and tuning

Alert thresholds are tuned on real rides before any tag exists. The inputs are GPS tracks riders already record, plus phone sensor logs as a stand-in for the accelerometer.

- **Inputs:**
  - GPX and FIT exports from riders' watches and session apps.
  - Phone logs from Sensor Logger or phyphox (CSV with GPS and accelerometer at about 100 Hz), with the phone strapped to the vest.
  - Ask Giorgio for sample files before writing the phone importers, because formats vary by app version.
- **Labels:** one CSV per session with `start_iso, end_iso, label`, where label is one of riding, fall, rest, relaunch, incident, ashore. `analysis/label.py` plots speed and acceleration with Plotly and helps mark spans.
  - The CSV has exactly the header `start_iso,end_iso,label`, ISO 8601 times (UTC `Z` or an offset), and no overlapping spans. `label.py check` enforces this.
  - `label.py suggest` writes a draft from the wing speed thresholds: riding ≥ 3 m/s; stops < 60 s are falls, longer stops are rests, stops at the session ends are ashore. Relaunch and incident are left to the human.
  - For GPX/FIT sessions the acceleration panel is derived from GNSS speed. True accelerometer data needs the phone-log importers, which wait for Giorgio's sample files.
- **Replay:** `sim replay --tracks <dir> --labels <dir> --profile wing --params params.toml` feeds each session through the real `core` state machine. GNSS is resampled to 1 Hz; impact events come from the accelerometer log at G\_impact. The output lists every alert with its timestamp and alert reason (ADR 0114), matched against labels, so false alerts can be counted per detector.
  - *As implemented:*
    - Importers: GPX (`<speed>` plain or Garmin TrackPointExtension, otherwise derived from positions) and FIT `record` messages.
    - Labels are read from `<labels>/<track stem>.csv`. `ashore` spans become 150 m launch zones, standing in for provisioned zones.
    - Gaps longer than 5 s become no-fix seconds.
    - `--params` overrides `beacon_core::params::Params` fields; durations are in ms.
    - `--sweep grid.toml` (each key lists values) writes `sweep.csv` for the Pareto plot.
    - ALERTs within the incident span plus `--grace-s` (600 s) count as detections.
    - Replay simulates no rider cancels, so every PRE_ALERT the rider does not ride out becomes an ALERT. Counts are therefore an upper bound.
    - Impact events wait for the phone-log importers.
    - `sim gen-tracks` writes synthetic labelled GPX sessions from the 11.2 rider model.
- **Per detector (M9, ADR 0115):** `sim replay --detector <name>` runs one detector of section 24 alone over the same inputs, so each one's false alarms and delay are measured without the others.
- **Metrics:** PRE\_ALERTs and ALERTs per rider-hour, missed incidents, detection delay.
- **Sweep:** a parameter grid producing a Pareto plot of false ALERTs per rider-hour against detection delay. The chosen defaults per profile go into an ADR.
- **Initial targets (Giorgio to confirm):** ALERT false alarms ≤ 1 per 20 rider-hours; incident detection ≤ T\_prealert + T\_cancel + 30 s. Pre-alerts that only the rider hears are cheap; alerts that reach the station are not.
- **No data yet?** Use the synthetic incident generator from section 11.2 (wind drop, crash with stillness) until real tracks arrive.

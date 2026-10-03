## 13. Event-algorithm replay and tuning

Alert thresholds are tuned on real rides before any tag exists. The inputs are GPS tracks riders already record, plus phone sensor logs as a stand-in for the accelerometer.

- **Inputs:**
  - GPX and FIT exports from riders' watches and session apps.
  - Phone logs from Sensor Logger or phyphox (CSV with GPS and accelerometer at about 100 Hz), with the phone strapped to the vest.
  - Ask Giorgio for sample files before writing the phone importers, because formats vary by app version.
- **Labels:** one CSV per session with `start_iso, end_iso, label`, where label is one of riding, fall, rest, relaunch, incident, ashore. `analysis/label.py` plots speed and acceleration with Plotly and helps mark spans.
- **Replay:** `sim replay --tracks <dir> --labels <dir> --profile wing --params params.toml` feeds each session through the real `core` state machine. GNSS is resampled to 1 Hz; impact events come from the accelerometer log at G\_impact. The output lists every alert with its timestamp, matched against labels.
- **Metrics:** PRE\_ALERTs and ALERTs per rider-hour, missed incidents, detection delay.
- **Sweep:** a parameter grid producing a Pareto plot of false ALERTs per rider-hour against detection delay. The chosen defaults per profile go into an ADR.
- **Initial targets (Giorgio to confirm):** ALERT false alarms ≤ 1 per 20 rider-hours; incident detection ≤ T\_prealert + T\_cancel + 30 s. Pre-alerts that only the rider hears are cheap; alerts that reach the station are not.
- **No data yet?** Use the synthetic incident generator from section 11.2 (wind drop, crash with stillness) until real tracks arrive.

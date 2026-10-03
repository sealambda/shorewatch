# analysis/

Offline Python tools, run with [uv](https://docs.astral.sh/uv/) on Python 3.12. Dependencies are pinned in `pyproject.toml` and `uv.lock`. Nothing here is a runtime dependency of the station or the simulator. Internet is needed only by `fetch_dem`.

| Tool | Spec | What it does |
| --- | --- | --- |
| `coverage/` | 12 (M3) | Terrain-aware path-loss rasters per candidate station site, overlays, KML and a site comparison table |
| `label.py` | 13 (M4) | Plots GPX/FIT sessions and maintains `start_iso,end_iso,label` CSVs for `sim replay` |
| `calibrate.py` | 17 M8 | Fits n, σ, mount loss and submersion loss from field-survey CSVs |
| `plots.py` | 11.3 (M2) | Capacity curves from `sim sweep`, owned by the simulator |

Run every command from this directory. Tests are offline:

```sh
uv run pytest
```

## Coverage pipeline (spec 12)

```sh
uv run python -m coverage.fetch_dem --config coverage/coverage.toml   # Copernicus GLO-30 → data/dem/upper-como.tif
uv run python -m coverage.run                                         # → out/<site>-h<h_rx>.{tif,json,overlay.png,map.png,kml}, out/summary.{md,csv,json}
```

- **Inputs.**
  - Parameters: `coverage/coverage.toml` (link budget, grid, propagation).
  - Candidate sites: `coverage/sites.placeholder.toml`. These are **placeholders**; Giorgio supplies the real ones.
  - Water polygon: `scenarios/upper-como/water.geojson`, also a **placeholder**.
- **Model.** Free space plus ITU-R P.526 delta-Bullington diffraction over 30 m DEM profiles, with the spherical-Earth term for low rider antennas (ADR 0040).
  - `coverage/signal_server_compare.py` cross-checks it against Signal-Server ITM in Docker (`coverage/signal-server/Dockerfile`).
- **Rasters** follow ADR 0007: float32 EPSG:4326 strips, NaN nodata, JSON sidecar. The simulator's `raster` channel model reads them.
  - `uv run python -m coverage.make_fixture` regenerates the small synthetic fixtures in `coverage/tests/fixtures/`, which the Rust reader is tested against.
- **Summary.** The share of the water polygon where predicted RSSI ≥ sensitivity (−124.5 dBm at SF7/BW125, NF 6 dB) + 15 dB margin, for each site and rider antenna height (0.3, 1.0, 1.8 m).

## Labelling (spec 13)

```sh
uv run python label.py suggest session.fit            # draft spans → session.suggested.csv
uv run python label.py plot session.fit --labels session.labels.csv
uv run python label.py add session.labels.csv 2026-05-01T10:02:00Z 2026-05-01T10:02:40Z fall
uv run python label.py check session.fit session.labels.csv
```

- The allowed labels are `riding`, `fall`, `rest`, `relaunch`, `incident` and `ashore`.
- Plots are self-contained HTML: Plotly is inlined, so they work offline.
- Phone sensor logs (Sensor Logger, phyphox) are **not supported yet**. Their formats vary by app version, so the importers wait for sample files.

## Calibration (M8)

```sh
uv run python calibrate.py survey.csv [more.csv …]   # → out/calibration/{calibration.json,channel.toml}
```

Survey CSV columns: `time_iso, tag_id, lat, lon, distance_m, rssi_dbm, snr_db, seq_gap[, condition]`.

- `condition` is `reference`, `riding` or `submerged`.
- The fit is a censored (Tobit) maximum-likelihood fit: frames lost below sensitivity, counted in `seq_gap`, would otherwise bias n and σ low.
- Mount loss is identified only when the survey includes `reference` rows (antenna in free air).

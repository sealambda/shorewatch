## 12. Coverage modelling pipeline

For each candidate station site, precompute a terrain-aware path-loss raster over the water. The simulator samples it, and it ranks sites before anything is mounted.

- **Elevation data:** Copernicus DEM GLO-30 (30 m, free) for the bounding box of the spot; swissALTI3D is optional where the area is Swiss. `analysis/radio_coverage/fetch_dem.py` downloads and mosaics the tiles.
- **Propagation tool (decision rule):** try Signal-Server (Longley-Rice / ITM) in Docker first. If building it or converting the DEM proves fiddly, implement ITU-R P.526 Bullington knife-edge diffraction over DEM profiles in Python (numpy, rasterio). That is adequate for line of sight over a lake. Record the choice in an ADR.
- **Inputs:** site lat/lon, antenna height above ground, rider antenna height h\_rx ∈ {0.3, 1.0, 1.8} m (in water, vest, helmet while riding), 869.5 MHz, 30 m grid clipped to the water polygon.
- **Outputs:**
  - `analysis/out/<site>-h<h_rx>.tif`: float32 path loss in dB.
  - A PNG overlay and a KML for Google Earth.
  - A summary table: share of the riding area with predicted RSSI ≥ sensitivity + 15 dB margin, per site and height.
- **Simulator hookup:** `model = "raster"` with `coverage_raster` set (section 11.1).
- **First deliverable:** a comparison of 3–5 candidate sites on upper Lake Como, supplied by Giorgio.

### 12.1 Implementation (v0)

- **Engine.** Signal-Server was tried first, as the decision rule asks. Upstream no longer ships source; the maintained fork builds, but it only writes palette images in 10 dB bins. The pipeline therefore uses ITU-R P.526 **delta-Bullington** in numpy: Bullington over the DEM profile plus the spherical-Earth correction, which matters for 0.3–1.8 m antennas over water. Signal-Server remains an optional cross-check (ADR 0040).
- **Configuration.** `analysis/radio_coverage/coverage.toml` holds frequency, rider heights, grid, link budget and ground constants (initial guesses from sections 5 and 11.1). Candidate sites live in a separate TOML.
- **Raster format.** ADR 0007: float32 EPSG:4326 strips, NaN nodata, JSON sidecar. The value excludes antenna gains, cable, mount loss and Xσ, which the simulator adds.
- **Summary threshold.** Sensitivity = −174 + 10 log10(125 kHz) + 6 dB NF − 7.5 dB (SF7) = −124.5 dBm; covered means RSSI ≥ −109.5 dBm. RSSI at the station = 22 dBm + tag gain + station gain − cable − mount loss − path loss.
- **Status.** The pipeline runs end to end on the real Copernicus DEM and on Lake Como's water from the basemap (ADR 0014). `site-a` is the simulation station site; the other sites are **placeholders**. No site ranking until Giorgio's candidate sites arrive.

### 12.2 One engine for the analysis, the station and the website (planned, ADR 0134)

The same model serves four users: the analysis pipeline (12.1), a shore sweep that suggests sites, the coverage layer in the station's Setup page (14.4), and a public coverage planner. To keep them from drifting apart, the model is written once. Browsers never compute: they show images that the station or the build made.

- **Engine.** `rust/coverage/`, package `beacon-coverage`, in the host workspace. It uses std and is not a firmware crate, so the `beacon-core` rules (no_std, no alloc) do not apply. It ports `p526.py` and the per-site profile loop of `model.py` (`site_pathloss`).
  - **Arrays in, arrays out.** In: a DEM height grid with its georeference, a water mask on the same grid, the site, the antenna heights, the propagation and ground parameters of `coverage.toml`. Out: a path-loss grid in dB, NaN outside the mask or the range (ADR 0007 values).
  - **No I/O.** It reads no files and makes no network calls. Each caller loads the DEM and the mask its own way.
- **Builds.**
  - **Python:** a `python` feature with pyo3 and maturin. The `numpy` crate passes arrays without copying, and abi3 means one wheel for every Python ≥ 3.12. `analysis/` takes it as a uv path dependency (`[tool.uv] cache-keys` rebuild it when the Rust changes), and `run.py` and `sweep.py` call it through `model.engine_pathloss`. rasterio and shapely still read and write files.
  - **Elixir:** `beacon_nif` depends on the crate and exposes it on a dirty CPU scheduler, so a raster never blocks the BEAM's normal schedulers.
  - **No WASM build.** Browsers only download finished images, which keeps phones fast and lets the station cache. A WASM build comes only if the public planner must ever compute for places nobody precomputed.
- **Profiles.** A path from the site to a pixel centre has its own max(1, ⌈d / `profile_step_m`⌉ − 1) evenly spaced interior points, independent of any other path. Each point's height is bilinear in the DEM, clamped at its edges; whether it is water is the nearest DEM pixel of the mask. The receiver's ground is the DEM at the pixel, or the water level.
- **Reference.** `p526.py` and `model.py` stay as the reference implementation, the one validated in ADR 0040. The pipeline's engine becomes the Rust crate. Checking runs at two levels:
  - **Path vectors.** Python generates `spec/test-vectors/coverage-v0.json`: explicit profiles with their expected losses. The Rust tests check against it to 1e-6 dB (initial guess), because `log10`, `atan` and `sqrt` may differ in the last bits between platforms. The generator imports only the Python reference, and `just vectors-check` compares numerically, not byte for byte. These are model vectors, not an over-the-air format, so the frozen-bytes rule does not apply.
  - **Grid parity.** A pytest runs the Rust and the Python `site_pathloss` on the synthetic spot and compares every pixel.
- **Site height reference.** A site's antenna height is measured either above the DEM surface (`antenna_height_m`, as today) or above the water (`antenna_above_water_m`). The second takes the water level of the spot (12.1, `rx_ground = "water_level"`) as the base. That is the robust choice on a cliff or a roof, where one 30 m DSM pixel can span tens of metres. The ground under the mast is then the DEM at the site clamped to no higher than the antenna, so the model never buries it. The site files of 12.1 and the station's spot file (14) take exactly one of the two; both or neither is an error. The station's position comes from the installer, from a phone GPS or a pin on the map: the model works at 30 m, so no GNSS on the modem is needed for it.
- **Shore sweep** (closes M3). `analysis/radio_coverage/sweep.py` places candidate sites on land within `shore_m` (200 m, initial guess; `[sweep]` in `coverage.toml`) of the water polygon, one per `step_m` square (150 m, initial guess), the pixel nearest the water. None stands within `shore_m` of a straight edge where `just spot` cut the lake at the spot's box (ADR 0014), because the "land" beyond it is more lake. It runs each at `heights_m` ([3, 6, 12] m above the surface, initial guess) and scores it by `covered_share_pct` at h\_rx 0.3 m, the rider in the water.
  - **Outputs.** A ranked CSV, a map PNG of the scored shore and the candidates as GeoJSON. Giorgio then picks the feasible ones (power, permission, mounting) for the full per-site run of 12.1.
  - **A second station.** A greedy pass scores each candidate by the share it adds to the first station's coverage.
- **Bands.** Every layer shows two bands at h\_rx 0.3 m: *estimated covered* (RSSI ≥ sensitivity + 15 dB, as in 12.1) and *estimated marginal* (between sensitivity and that).
  - They use one hue outside the level colours (green, initial guess), never yellow, orange, red or blue (14.4).
  - Each layer is labelled "Estimated from terrain, not measured. A rider inside the band can still be out of reach: waves, a low or covered tag, boats and weather all cut range". A link next to it gives the assumptions: the model, the heights, the margin, and that it is not calibrated before M8.
- **Measured coverage decides, not the estimate.** Before a station goes into service, the installer and the school run a boat with a tag at 0.3 m along the riding area's edge and across its far side. The run is recorded with Survey (14.8). The school accepts the station on that measured map, which it keeps with the installation record. The estimate only chooses where to mount and where to run the boat. A procedure in `docs/procedures/` comes with the Setup layer.
- **Coverage layer in Setup** (14.4). `just spot` cuts the spot's DEM and water mask into the ADR 0007 GeoTIFF format, and they ship with the spot. The station computes the raster through the NIF and serves it to the browser as a two-band PNG with its corner coordinates, a MapLibre image source.
  - **Cache.** Rasters are files in the station's data directory. They are named by a hash of their inputs: DEM, mask, site, height, h\_rx and the `coverage.toml` parameters. The configured station's raster is computed at start-up if missing. A station holds the rasters for its current spot only.
  - **One at a time.** One computation runs at a time; a newer request replaces a queued one. A raster's computing time on the Pi is measured when this is built, and if it is too long the Setup preview uses a coarser grid.
  - **Trying positions.** The installer drags the station pin and changes the height. The layer recomputes when the pin is dropped, not while it moves. Saving writes the station point and height into the spot config.
  - **Setup only.** It is not on Shorewatch: a median estimate must not tell an operator that a rider in trouble is "in coverage".
- **Public coverage planner.** A static site in `web/planner/`, apart from the station, served from our own host, with no runtime fetch from anyone else. Everything is precomputed with the Python build.
  - **Regions.** We choose the regions. For each, the shore sweep's candidates at its heights produce one PNG overlay each. The basemap is cut locally as for the station (ADR 0028).
  - **Visitors.** A visitor taps the shore, which snaps to the nearest candidate, and picks a height. The planner then shows that candidate's precomputed overlay. A shore outside the regions gets a "request your spot" form instead.
  - **Water types.** Fresh water as in 12.1; sea water εr 70, σ 5 S/m (ITU-R P.527, initial guess) for coastal regions.
  - **Terms.** The planner sells nothing and promises nothing. Its page says the overlay is an estimate for choosing a site, that each installation is measured on the water before use, and that the product is an awareness tool, not a distress device (19).
  - **Data licences**, on the planner and in the station's About:
    - **Copernicus DEM** (WorldDEM-30 licence): free, worldwide. Because our rasters adapt it, the notice is "Produced using Copernicus WorldDEM-30 © DLR e.V. 2010-2014 and © Airbus Defence and Space GmbH 2014-2018 provided under COPERNICUS by the European Union and ESA; all rights reserved". The legal notice adds the licence's sentence that the organisations in charge of the Copernicus programme incur no liability for any use of it. No Copernicus logo.
    - **OpenStreetMap** (ODbL), as the station already credits: "© OpenStreetMap contributors, Protomaps". The water mask derives from it (ADR 0014), so the overlays are Produced Works. The water masks we use are offered under the ODbL on request, and the planner simply publishes them next to the overlays. The basemap extract stays ODbL as it is.
- **Not in this section:** measured coverage from traffic (20.6), which later calibrates the model and is shown beside the estimate.

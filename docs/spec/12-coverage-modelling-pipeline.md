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

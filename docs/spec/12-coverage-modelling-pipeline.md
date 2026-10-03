## 12. Coverage modelling pipeline

For each candidate station site, precompute a terrain-aware path-loss raster over the water. The simulator samples it, and it ranks sites before anything is mounted.

- **Elevation data:** Copernicus DEM GLO-30 (30 m, free) for the bounding box of the spot; swissALTI3D is optional where the area is Swiss. `analysis/coverage/fetch_dem.py` downloads and mosaics the tiles.
- **Propagation tool (decision rule):** try Signal-Server (Longley-Rice / ITM) in Docker first. If building it or converting the DEM proves fiddly, implement ITU-R P.526 Bullington knife-edge diffraction over DEM profiles in Python (numpy, rasterio). That is adequate for line of sight over a lake. Record the choice in an ADR.
- **Inputs:** site lat/lon, antenna height above ground, rider antenna height h\_rx ∈ {0.3, 1.0, 1.8} m (in water, vest, helmet while riding), 869.5 MHz, 30 m grid clipped to the water polygon.
- **Outputs:**
  - `analysis/out/<site>-h<h_rx>.tif`: float32 path loss in dB.
  - A PNG overlay and a KML for Google Earth.
  - A summary table: share of the riding area with predicted RSSI ≥ sensitivity + 15 dB margin, per site and height.
- **Simulator hookup:** `model = "raster"` with `coverage_raster` set (section 11.1).
- **First deliverable:** a comparison of 3–5 candidate sites on upper Lake Como, supplied by Giorgio.

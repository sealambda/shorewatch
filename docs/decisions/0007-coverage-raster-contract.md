# 0007 — Coverage raster contract

Date: 2026-10-03 · Status: Accepted

## Context

The coverage pipeline (spec 12, Python) produces path-loss rasters that the simulator's `raster` channel model (spec 11.1, Rust) samples. The two are built in parallel, so they need a file contract both sides can test against.

## Decision

`analysis/out/<site>-h<h_rx>.tif`, for example `site-a-h1.0.tif`:

- **Format:** a single-band **float32** GeoTIFF. It is **uncompressed or DEFLATE**, with **strips** (no tiles), so the Rust `tiff` crate reads it without GDAL.
- **Georeferencing:** EPSG:4326 (WGS-84 lat/lon degrees), north-up, no rotation. ModelPixelScaleTag (33550) and ModelTiepointTag (33922) carry the georeference, and GeoKeyDirectory sets the geographic CRS 4326. Pixel-is-area: the tie point is the upper-left corner of the upper-left pixel.
- **Value:** median path loss in dB between the station antenna (at `antenna_height_m` above ground at the site) and a rider antenna `h_rx` metres above the water at the pixel centre, at 869.525 MHz.
  - It excludes antenna gains, cable loss, mount loss and shadow fading. The simulator adds those, plus Xσ.
- **No data:** NaN (and GDAL_NODATA tag 42113 = `"nan"`) outside the water polygon or the computed area. The simulator treats NaN as "no link".
- **Sidecar:** `<same name>.json` holding `{"site": {"name","lat","lon","antenna_height_m"}, "h_rx_m", "freq_hz", "model": "itm"|"p526-bullington", "dem": "...", "created"}`.
- `analysis/radio_coverage/` ships a tiny synthetic fixture raster (`tests/fixtures/flat-lake.tif` plus sidecar) generated from a free-space formula. The Rust reader tests against it.

## Consequences

The simulator samples rasters bilinearly, falling back to nearest-neighbour next to NaN pixels. No GDAL is needed in Rust or in CI.

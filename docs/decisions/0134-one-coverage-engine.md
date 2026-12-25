# 0134 — One coverage engine in Rust for Python and the station; browsers only show images

Date: 2026-11-06 · Status: Proposed (station computes, planner precomputed and self-hosted, in this repository, engine code may ship: Giorgio 2026-11-06) · Spec 12.2 · Amends [0040](0040-coverage-propagation-tool.md) (the engine)

## Context

The coverage model of ADR 0040 is numpy plus rasterio, run offline by `analysis/`. Three new uses want the same model:

- **The installer**, placing the station: try a position and a height, see the coverage, keep the best. That belongs in the station's Setup page, offline, often on a phone.
- **M3's open acceptance**, an ADR ranking candidate sites: a sweep along the shore finds them faster than guessing.
- **A public coverage planner** on the commercial website, for prospective schools.

Separate implementations would drift, and only one is validated (ADR 0040: closed-form checks and Signal-Server).

## Decision

- **One engine in Rust:** `rust/coverage/`, package `beacon-coverage`, with std, in the host workspace. It ports `p526.py` and the profile loop of `model.py`. It takes arrays (DEM, georeference, water mask, site, heights, parameters) and returns the path-loss grid of ADR 0007, with no file or network I/O.
- **Two callers:**
  - **Python:** a `python` feature with pyo3 and maturin (`numpy` crate, abi3). The pipeline, the shore sweep and the planner's precompute call it.
  - **Elixir:** `beacon_nif` on a dirty CPU scheduler.
- **Browsers never compute.** The station computes Setup's layer, caches it on disk by a hash of its inputs, and serves a two-band PNG. That is fast on any phone and computed once per position.
- **`p526.py` becomes the reference.** It generates `spec/test-vectors/coverage-v0.json`, which the Rust and NIF tests check to 1e-6 dB. The validated model stays independent of the code that ships.
- **Site height above the water** (`antenna_above_water_m`) joins height above the DEM surface. On a cliff or a roof, the DSM pixel at the site is the largest error in the model's inputs.
- **No GNSS on the modem for this.** The model works on a 30 m grid and disagrees with ITM by 5–10 dB in shadow. A phone GPS or a pin on the map is enough for the position; height comes from a tape or a rangefinder. RTK would need corrections from the internet.
- **The shore sweep** scores land candidates near the water at a few heights by covered share at h\_rx 0.3 m, with a greedy pass for a second station.
- **The Setup layer** shows two bands in one non-level hue, labelled an estimate with its assumptions, in Setup only, never on Shorewatch.
- **A measured map accepts a station, never the estimate.** Before service, a boat runs a tag along the riding area's edge, recorded with Survey. Liability to an injured person cannot be disclaimed under EU or Swiss product liability law, so what protects us is honest presentation and measured coverage. A lawyer reviews the planner, its terms and the sales copy before the planner goes public (spec 19).
- **The public planner** is a static site in `web/planner/`.
  - Precomputed: the shore sweep's candidates and heights for regions we choose, one overlay each.
  - Served from our own host, with no runtime fetch from anyone else.
  - Visitors snap to the nearest candidate. Outside the regions, a "request your spot" form.
  - Data notices: Copernicus WorldDEM-30 (adapted-data notice and its no-liability sentence) and OpenStreetMap (ODbL, the water masks published beside the overlays).

## Alternatives

- **A WASM build, computing in the browser,** for both Setup and the planner. It would put seconds of computing on phones and recompute for every viewer. Shipping the engine's code is acceptable (Giorgio, 2026-11-06). Rejected for now. It returns if the planner must cover places nobody precomputed.
- **A second engine in TypeScript.** Two implementations of a diffraction model, kept in step by hand. Rejected.
- **Precompute the station's layer offline only.** That gives no live trying of positions during installation. Rejected: the station computes, and caching makes it cheap.
- **The planner fetches DEM tiles at runtime from public sources.** It needs no precompute, but depends on third parties and needs the engine in the browser. Rejected.
- **Three wrapper crates** around a core crate. More files for the same result. One feature, plus `beacon_nif`, instead.
- **Rust replaces `p526.py` entirely.** The validated model would then be the code under test. Rejected.
- **High-precision (RTK) GNSS on the modem.** It solves an error the model cannot see. Rejected.
- **The coverage layer on the operator map.** A median estimate would suggest a rider in trouble is "in coverage". Rejected: Setup only.

## Consequences

- Spec 4 (layout, toolchain), 12.2, 14 (Setup, spot file), 17 (M3), 19 (open questions), 20.6 (planner).
- Tooling: maturin pinned in the crate's `pyproject.toml`, which uv fetches and runs with the Nix shell's cargo, so `analysis/` needs no recipe of its own; pyo3 and numpy pinned by `rust/Cargo.lock` (ADR 0145). `just vectors-check` checks the path vectors from Python alone, `rust-host` runs them in Rust, and `analysis-test` the grid parity.
- `beacon-coverage` joins the NIF's Nerves cross-compile. Its computing time on the Pi is measured when it is built; if it is too slow, the Setup preview uses a coarser grid.
- `just coverage-assets` writes the spot's DEM and water mask as raw arrays with a JSON sidecar next to the basemap, shipped the same way (ADR 0028). Raw arrays keep a TIFF decoder out of the NIF.
- The planner's size grows with the regions: about 3 heights × one candidate per 150 m of shore, one small two-band PNG each.
- If a crate's API differs from what spec 12.2 assumes, the code follows the crate and this ADR notes it.

# 0040 — Coverage propagation tool: P.526 delta-Bullington in numpy

Date: 2026-10-03 · Status: Accepted · The engine moves to Rust and `p526.py` becomes its reference, if [0134](0134-one-coverage-engine.md) is accepted

## Context

Spec 12 sets a decision rule: try Signal-Server (Longley-Rice / ITM) in Docker first. If building it or converting the DEM proves fiddly, implement ITU-R P.526 Bullington knife-edge diffraction over DEM profiles in Python. The pipeline must produce the float32 path-loss GeoTIFFs of ADR 0007.

## What the time-boxed Signal-Server attempt found (2026-10-03)

- **Upstream is gone.** `Cloud-RF/Signal-Server` now holds only a README: CloudRF stopped maintaining it in 2023 and points to forks. The most recently maintained fork, `W3AXL/Signal-Server` (2025), builds with CMake in Docker (`analysis/radio_coverage/signal-server/Dockerfile`). It runs ITM on our Copernicus DEM after converting the DEM to an ASCII grid (`-lid`).
- **No numeric output.** The only coverage output is a palette-coloured PPM. With `-dbm`, the default palette has 16 levels in **10 dB bins**. A float32 path-loss raster (ADR 0007) would mean decoding colours into coarse bins, and a custom palette is limited to a few dozen levels.
- **Awkward to feed and to integrate.** The tool takes one receiver height per run and its own tile formats, and it is GPL-2.0 (fine for an offline tool, but one more thing to track for a closed project, ADR 0002).

That meets the spec's "fiddly" condition.

## Decision

The pipeline engine is a vectorised numpy implementation of the **ITU-R P.526-15 §4.5 delta-Bullington** diffraction model, following the equations written out in ITU-R P.452-17 §4.2.1–4.2.3 and §5.1.6.3:

    L = Lbfs + Lbulla + max(Ldsph − Lbulls, 0)

- **Lbulla**: Bullington over the real DEM profile, sampled every 30 m, with k = 4/3 Earth curvature.
- **Lbulls**: Bullington over a smooth profile.
- **Ldsph**: the first-term spherical-Earth diffraction over the least-squares smooth surface. It mixes water and land by the fraction of the path over the water polygon. Fresh water is εr 80, σ 0.01 S/m; land is εr 22, σ 0.003 S/m; polarisation is vertical.

The spherical-Earth term is why the full delta-Bullington form was chosen over plain Bullington. With low rider antennas (0.3–1.8 m above water), ground reflection dominates. Plain Bullington would be optimistic over open water. With a 12 m station it underestimates loss by 7, 14 and 22 dB at 1, 3 and 8 km for a 0.3 m antenna, and by 0.5, 5 and 11 dB for a 1.8 m antenna.

## Validation

- **Closed-form checks** (`analysis/radio_coverage/tests/test_p526.py`):
  - J(0) = 6.03 dB, and a single grazing edge matches the Bullington formula exactly.
  - Clear line of sight between high masts gives 0 dB.
  - Over flat water with a 12 m station, the total loss stays within 3.5 dB of the plane-earth asymptote 40 log d − 20 log h_t − 20 log h_r. This holds for h_r ∈ {0.3, 1.0, 1.8} m and d from 1 to 8 km.
  - A mid-path ridge adds more than 15 dB.
- **Cross-check against Signal-Server ITM** (`coverage/signal_server_compare.py`). Placeholder sites, real Copernicus DEM, all water pixels within 10 km; the differences are ours minus ITM, measured against the ITM bin centre:

  | Site | h_rx | Median difference | IQR | Within one 10 dB bin |
  | --- | --- | --- | --- | --- |
  | site-a | 0.3 m | +3.4 dB | +0.1…+5.4 | 91% |
  | site-a | 1.8 m | +1.6 dB | −1.2…+4.7 | 89% |
  | placeholder-b | 0.3 m | −4.8 dB | −10.4…+4.7 | 67% |
  | placeholder-b | 1.8 m | −4.4 dB | −10.2…+0.9 | 73% |
  | placeholder-c | 0.3 m | +5.6 dB | +2.6…+8.2 | 83% |
  | placeholder-c | 1.8 m | +1.3 dB | −1.3…+3.5 | 95% |

  The models agree to within a bin on open water. They diverge most in deep terrain shadow (placeholder-b behind the Piona headland), where Bullington and ITM are known to differ.

## Consequences

- No GDAL binaries or Docker are needed to run the pipeline; rasterio wheels suffice. A full run over three sites × three heights takes a few seconds.
- The model is a median prediction. The simulator adds Xσ shadow fading (spec 11.1), and M8 field data calibrates it.
- Signal-Server stays available as an optional cross-check (Docker), not a dependency.
- Copernicus GLO-30 is a surface model (DSM): buildings and trees at the site raise the effective antenna base. `antenna_height_m` is therefore measured above the DSM surface, which matches a mast on a roof.

## History

- 2026-11-06: each path gets its own profile points (spec 12.2). Before, a batch of 1024 paths shared the point count of its longest path. The placeholder summary moved by at most 0.1 dB and 0.1 percentage points. The Signal-Server comparison above was not re-run.

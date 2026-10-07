"""Generates the tiny synthetic coverage rasters committed under
`radio_coverage/tests/fixtures/` (ADR 0007), for the simulator's Rust raster
reader and for the Python tests.

- `flat-lake.tif`: uncompressed strips.
- `flat-lake-deflate.tif`: the same data, DEFLATE-compressed.

Values are free-space path loss over the 3-D distance from a fictitious site
(flat-earth, no terrain), NaN outside an elliptical "lake". Each sidecar
lists `checks`: points with the value a correct bilinear sampler must return
(pixel centres, an interior point, a NaN point, and a point whose nearest
pixel is NaN but whose neighbour is not).

    uv run python -m radio_coverage.make_fixture
"""

from __future__ import annotations

import math
import sys
from pathlib import Path

import numpy as np

from .model import haversine_m
from .p526 import fspl_db
from .raster_io import Grid, bilinear, write_pathloss

FIXTURES = Path(__file__).resolve().parent / "tests" / "fixtures"
FREQ_HZ = 869_525_000.0
SITE = {"name": "fixture-site", "lat": 46.165, "lon": 9.29, "antenna_height_m": 12.0}
H_RX = 1.0
GRID = Grid(west=9.30, north=46.16, dlon=0.0005, dlat=0.0004, width=40, height=32)


def fixture_data() -> np.ndarray:
    lat, lon = GRID.centres()
    d = haversine_m(SITE["lat"], SITE["lon"], lat, lon)
    d3 = np.sqrt(d**2 + (SITE["antenna_height_m"] - H_RX) ** 2)
    pl = fspl_db(d3 / 1000.0, FREQ_HZ / 1e9)
    # Elliptical lake centred in the grid; outside is NaN (ADR 0007 nodata).
    w, s, e, n = GRID.bounds
    cx, cy = (w + e) / 2, (s + n) / 2
    inside = ((lon - cx) / ((e - w) * 0.45)) ** 2 + ((lat - cy) / ((n - s) * 0.45)) ** 2 <= 1.0
    return np.where(inside, pl, np.nan).astype(np.float32)


def checks(data: np.ndarray) -> list[dict]:
    out = []
    for row, col in [(16, 20), (10, 8), (20, 30)]:
        lat = GRID.north - (row + 0.5) * GRID.dlat
        lon = GRID.west + (col + 0.5) * GRID.dlon
        out.append(
            {"kind": "pixel_centre", "row": row, "col": col, "lat": lat, "lon": lon, "pl_db": float(data[row, col])}
        )
    lat = GRID.north - 16.25 * GRID.dlat
    lon = GRID.west + 20.75 * GRID.dlon
    out.append({"kind": "bilinear", "lat": lat, "lon": lon, "pl_db": bilinear(data, GRID, lat, lon)})
    out.append(
        {"kind": "nodata", "lat": GRID.north - 0.5 * GRID.dlat, "lon": GRID.west + 0.5 * GRID.dlon, "pl_db": None}
    )
    # At the lake's west shore: the nearest pixel (col 1) is NaN, col 2 is water.
    lat = GRID.north - 16.75 * GRID.dlat
    lon = GRID.west + 1.8 * GRID.dlon
    out.append({"kind": "nodata_neighbour", "lat": lat, "lon": lon, "pl_db": bilinear(data, GRID, lat, lon)})
    return out


def sidecar(data: np.ndarray) -> dict:
    return {
        "site": SITE,
        "h_rx_m": H_RX,
        "freq_hz": FREQ_HZ,
        "model": "free-space-fixture",
        "dem": None,
        "created": "2026-10-03T00:00:00+00:00",
        "fixture": True,
        "note": "Synthetic flat-earth free-space fixture for raster reader tests (ADR 0007). "
        "Bilinear on pixel centres; next to NaN, the valid neighbour with the largest weight.",
        "grid": {
            "west": GRID.west,
            "north": GRID.north,
            "dlon": GRID.dlon,
            "dlat": GRID.dlat,
            "width": GRID.width,
            "height": GRID.height,
        },
        "checks": checks(data),
    }


def generate(out_dir: Path = FIXTURES) -> list[Path]:
    data = fixture_data()
    meta = sidecar(data)
    paths = []
    for name, compress in [("flat-lake.tif", "none"), ("flat-lake-deflate.tif", "deflate")]:
        p = out_dir / name
        write_pathloss(p, GRID, data, meta, compress=compress)
        paths.append(p)
    return paths


def main() -> int:
    for p in generate():
        print(p, p.stat().st_size, "bytes")
    assert math.isfinite(float(fixture_data()[16, 20]))
    return 0


if __name__ == "__main__":
    sys.exit(main())

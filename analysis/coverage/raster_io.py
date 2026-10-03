"""GeoTIFF output per ADR 0007 (single-band float32, EPSG:4326, north-up,
strips, uncompressed or DEFLATE, NaN nodata) plus the JSON sidecar."""

from __future__ import annotations

import datetime as dt
import json
from dataclasses import dataclass
from pathlib import Path

import numpy as np
import rasterio
from rasterio.transform import Affine, from_origin


@dataclass(frozen=True)
class Grid:
    """A north-up EPSG:4326 grid; (west, north) is the upper-left pixel corner."""

    west: float
    north: float
    dlon: float
    dlat: float
    width: int
    height: int

    @classmethod
    def covering(cls, bounds: tuple[float, float, float, float], pixel_m: float) -> Grid:
        """Grid of ~pixel_m metres covering (west, south, east, north)."""
        w, s, e, n = bounds
        lat0 = np.radians((s + n) / 2.0)
        dlat = pixel_m / 111_195.0
        dlon = pixel_m / (111_195.0 * np.cos(lat0))
        width = int(np.ceil((e - w) / dlon))
        height = int(np.ceil((n - s) / dlat))
        return cls(w, n, dlon, dlat, width, height)

    @property
    def transform(self) -> Affine:
        return from_origin(self.west, self.north, self.dlon, self.dlat)

    @property
    def bounds(self) -> tuple[float, float, float, float]:
        return (self.west, self.north - self.height * self.dlat, self.west + self.width * self.dlon, self.north)

    def centres(self) -> tuple[np.ndarray, np.ndarray]:
        """(lat, lon) of every pixel centre, shape (height, width)."""
        lons = self.west + (np.arange(self.width) + 0.5) * self.dlon
        lats = self.north - (np.arange(self.height) + 0.5) * self.dlat
        return np.meshgrid(lats, lons, indexing="ij")


def write_pathloss(path: Path, grid: Grid, data: np.ndarray, sidecar: dict, compress: str = "deflate") -> None:
    """Writes `data` (height, width) as an ADR 0007 GeoTIFF and `<path>.json`."""
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    assert data.shape == (grid.height, grid.width), (data.shape, grid)
    profile = {
        "driver": "GTiff",
        "dtype": "float32",
        "count": 1,
        "width": grid.width,
        "height": grid.height,
        "crs": "EPSG:4326",
        "transform": grid.transform,
        "nodata": float("nan"),
        "tiled": False,
        "interleave": "band",
    }
    if compress == "deflate":
        profile.update(compress="deflate", predictor=1)
    elif compress != "none":
        raise ValueError(f"unsupported compression {compress!r} (ADR 0007: none or deflate)")
    with rasterio.open(path, "w", **profile) as ds:
        ds.write(data.astype(np.float32), 1)
        ds.update_tags(AREA_OR_POINT="Area", UNITS="dB", QUANTITY="median basic transmission loss")
    meta = dict(sidecar)
    meta.setdefault("created", dt.datetime.now(dt.UTC).replace(microsecond=0).isoformat())
    path.with_suffix(".json").write_text(json.dumps(meta, indent=2) + "\n")


def read_pathloss(path: Path) -> tuple[np.ndarray, Grid, dict]:
    with rasterio.open(path) as ds:
        data = ds.read(1)
        t = ds.transform
        grid = Grid(t.c, t.f, t.a, -t.e, ds.width, ds.height)
    side = Path(path).with_suffix(".json")
    meta = json.loads(side.read_text()) if side.exists() else {}
    return data, grid, meta


def bilinear(data: np.ndarray, grid: Grid, lat: float, lon: float) -> float:
    """Reference bilinear sampler matching what the simulator does (ADR 0007):
    bilinear on pixel centres, nearest-neighbour when a neighbour is NaN."""
    x = (lon - grid.west) / grid.dlon - 0.5
    y = (grid.north - lat) / grid.dlat - 0.5
    x0, y0 = int(np.floor(x)), int(np.floor(y))
    fx, fy = x - x0, y - y0
    xs = np.clip([x0, x0 + 1], 0, grid.width - 1)
    ys = np.clip([y0, y0 + 1], 0, grid.height - 1)
    q = data[np.ix_(ys, xs)].astype(float)
    if np.isnan(q).any():
        yi = int(np.clip(round(y), 0, grid.height - 1))
        xi = int(np.clip(round(x), 0, grid.width - 1))
        return float(data[yi, xi])
    return float(q[0, 0] * (1 - fx) * (1 - fy) + q[0, 1] * fx * (1 - fy) + q[1, 0] * (1 - fx) * fy + q[1, 1] * fx * fy)

"""Per-site path-loss rasters over the water: DEM profiles fed to the
delta-Bullington model in `p526`."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

import numpy as np
import rasterio
import rasterio.features
import shapely
from scipy.ndimage import map_coordinates
from shapely.geometry.base import BaseGeometry

from . import p526
from .config import Config, Site
from .raster_io import Grid

EARTH_RADIUS_M = 6_371_008.8


def haversine_m(lat1, lon1, lat2, lon2):
    p1, p2 = np.radians(lat1), np.radians(lat2)
    dp = p2 - p1
    dl = np.radians(np.asarray(lon2) - np.asarray(lon1))
    h = np.sin(dp / 2) ** 2 + np.cos(p1) * np.cos(p2) * np.sin(dl / 2) ** 2
    return 2 * EARTH_RADIUS_M * np.arcsin(np.sqrt(np.clip(h, 0, 1)))


@dataclass
class Dem:
    """A DEM held in memory with its water mask, sampled bilinearly."""

    heights: np.ndarray
    transform: rasterio.Affine
    water: np.ndarray  # bool, same shape: inside the water polygon
    water_level: float
    source: str

    @classmethod
    def load(cls, path: Path, water: BaseGeometry) -> Dem:
        with rasterio.open(path) as ds:
            h = ds.read(1, masked=True).filled(np.nan).astype(np.float64)
            t = ds.transform
        mask = rasterio.features.geometry_mask([water], out_shape=h.shape, transform=t, invert=True)
        level = float(np.nanmedian(h[mask])) if mask.any() else float(np.nanmedian(h))
        h = np.where(np.isnan(h), level, h)
        return cls(h, t, mask, level, str(path))

    def _rc(self, lat, lon):
        inv = ~self.transform
        x, y = np.asarray(lon, dtype=float), np.asarray(lat, dtype=float)
        col = inv.a * x + inv.b * y + inv.c
        row = inv.d * x + inv.e * y + inv.f
        return row - 0.5, col - 0.5

    def height(self, lat, lon):
        r, c = self._rc(lat, lon)
        shape = np.shape(r)
        out = map_coordinates(self.heights, [np.ravel(r), np.ravel(c)], order=1, mode="nearest")
        return out.reshape(shape)

    def is_water(self, lat, lon):
        r, c = self._rc(lat, lon)
        shape = np.shape(r)
        out = map_coordinates(self.water.astype(np.float32), [np.ravel(r), np.ravel(c)], order=0, mode="nearest")
        return out.reshape(shape) > 0.5

    def contains(self, lat, lon) -> bool:
        r, c = self._rc(lat, lon)
        return bool(0 <= r <= self.heights.shape[0] - 1 and 0 <= c <= self.heights.shape[1] - 1)


def water_pixels(grid: Grid, water: BaseGeometry) -> np.ndarray:
    """Boolean (height, width): pixel centre inside the water polygon."""
    lat, lon = grid.centres()
    return shapely.contains_xy(water, lon, lat)


def site_pathloss(
    cfg: Config, site: Site, dem: Dem, grid: Grid, mask: np.ndarray, batch: int = 1024
) -> dict[float, np.ndarray]:
    """Path loss (dB) per rider height over `grid`; NaN outside `mask` or range."""
    if not dem.contains(site.lat, site.lon):
        raise ValueError(f"site {site.name} lies outside the DEM")
    prop = cfg.propagation
    lat, lon = grid.centres()
    d_m = haversine_m(site.lat, site.lon, lat, lon)
    target = mask & (d_m <= prop.max_range_m) & (d_m > 1.0)
    idx = np.flatnonzero(target)
    idx = idx[np.argsort(d_m.ravel()[idx])]
    out = {h: np.full(grid.height * grid.width, np.nan, dtype=np.float64) for h in cfg.h_rx_m}

    g_site = float(dem.height(site.lat, site.lon))
    if site.above_water:
        # The ground under the mast is clamped to the antenna, so a DSM pixel on a cliff never buries it.
        hts_val = dem.water_level + site.antenna_height_m
        g_site = min(g_site, hts_val)
    else:
        hts_val = g_site + site.antenna_height_m
    water = p526.Medium(prop.water.permittivity, prop.water.conductivity_s_per_m)
    land = p526.Medium(prop.land.permittivity, prop.land.conductivity_s_per_m)
    vertical = prop.polarization.lower().startswith("v")

    # Each path has its own interior points, max(1, ceil(d / step) - 1), so a path's loss never
    # depends on its neighbours (spec 12.2). Paths sorted by distance share a count in runs.
    n_pts = np.maximum(1, np.ceil(d_m.ravel()[idx] / prop.profile_step_m).astype(np.int64) - 1)
    edges = np.r_[0, np.flatnonzero(np.diff(n_pts)) + 1, idx.size]
    chunks = [(s, min(s + batch, b)) for a, b in zip(edges[:-1], edges[1:]) for s in range(a, b, batch)]
    for start, end in chunks:
        sel = idx[start:end]
        plat, plon = lat.ravel()[sel], lon.ravel()[sel]
        dist_m = d_m.ravel()[sel]
        n = int(n_pts[start])
        t = np.arange(1, n + 1) / (n + 1)
        qlat = site.lat + t[None, :] * (plat - site.lat)[:, None]
        qlon = site.lon + t[None, :] * (plon - site.lon)[:, None]
        hi = dem.height(qlat, qlon)
        omega = dem.is_water(qlat, qlon).mean(axis=1)
        d_km = dist_m / 1000.0
        di = t[None, :] * d_km[:, None]
        if prop.rx_ground == "water_level":
            g_rx = np.full(sel.size, dem.water_level)
        else:
            g_rx = dem.height(plat, plon)
        h1 = np.full(sel.size, g_site)
        hts = np.full(sel.size, hts_val)
        for h_rx in cfg.h_rx_m:
            loss = p526.path_loss_db(
                d_km,
                di,
                hi,
                h1,
                g_rx,
                hts,
                g_rx + h_rx,
                cfg.freq_hz,
                k_factor=prop.k_factor,
                omega=omega,
                water=water,
                land=land,
                vertical=vertical,
            )
            out[h_rx][sel] = loss
    return {h: v.reshape(grid.height, grid.width) for h, v in out.items()}


def engine_pathloss(cfg: Config, site: Site, dem: Dem, grid: Grid, mask: np.ndarray) -> dict[float, np.ndarray]:
    """`site_pathloss` computed by the Rust engine, `beacon_coverage` (spec 12.2)."""
    import beacon_coverage

    if not dem.contains(site.lat, site.lon):
        raise ValueError(f"site {site.name} lies outside the DEM")
    t, prop = dem.transform, cfg.propagation
    if t.b != 0.0 or t.d != 0.0:
        raise ValueError("the engine takes north-up DEMs only")
    planes = beacon_coverage.site_pathloss(
        heights=np.ascontiguousarray(dem.heights, dtype=np.float64),
        water=np.ascontiguousarray(dem.water, dtype=bool),
        transform=(t.a, t.c, t.e, t.f),
        water_level=dem.water_level,
        grid=(grid.west, grid.north, grid.dlon, grid.dlat, grid.width, grid.height),
        target=np.ascontiguousarray(mask, dtype=bool),
        site=(site.lat, site.lon, site.antenna_height_m, site.above_water),
        h_rx_m=list(cfg.h_rx_m),
        freq_hz=cfg.freq_hz,
        k_factor=prop.k_factor,
        water_medium=(prop.water.permittivity, prop.water.conductivity_s_per_m),
        land_medium=(prop.land.permittivity, prop.land.conductivity_s_per_m),
        vertical=prop.polarization.lower().startswith("v"),
        profile_step_m=prop.profile_step_m,
        max_range_m=prop.max_range_m,
        rx_ground=prop.rx_ground,
    )
    return dict(zip(cfg.h_rx_m, planes, strict=True))

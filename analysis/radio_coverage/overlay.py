"""PNG overlays and KML for Google Earth (spec 12 outputs)."""

from __future__ import annotations

from pathlib import Path
from xml.sax.saxutils import escape

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt  # noqa: E402
import numpy as np  # noqa: E402
from matplotlib import colormaps  # noqa: E402
from shapely.geometry.base import BaseGeometry  # noqa: E402

from .config import Site  # noqa: E402
from .raster_io import Grid  # noqa: E402

RSSI_RANGE = (-130.0, -60.0)


def rssi_rgba(rssi: np.ndarray, vmin=RSSI_RANGE[0], vmax=RSSI_RANGE[1]) -> np.ndarray:
    """RGBA image of RSSI, transparent where NaN."""
    norm = np.clip((rssi - vmin) / (vmax - vmin), 0.0, 1.0)
    rgba = colormaps["turbo"](np.nan_to_num(norm))
    rgba[..., 3] = np.where(np.isnan(rssi), 0.0, 0.75)
    return (rgba * 255).astype(np.uint8)


def write_ground_overlay_png(path: Path, rssi: np.ndarray) -> None:
    """One PNG pixel per raster pixel, for the KML GroundOverlay."""
    plt.imsave(path, rssi_rgba(rssi))


def write_map_png(
    path: Path, rssi: np.ndarray, grid: Grid, site: Site, water: BaseGeometry, required_dbm: float, title: str
) -> None:
    """Human-readable map: RSSI, threshold contour, site and water outline."""
    w, s, e, n = grid.bounds
    lat0 = np.radians((s + n) / 2)
    fig, ax = plt.subplots(figsize=(8, 8 * (n - s) / ((e - w) * np.cos(lat0))), dpi=120)
    im = ax.imshow(
        np.ma.masked_invalid(rssi),
        extent=(w, e, s, n),
        cmap="turbo",
        vmin=RSSI_RANGE[0],
        vmax=RSSI_RANGE[1],
        interpolation="nearest",
    )
    lat, lon = grid.centres()
    if np.isfinite(rssi).any():
        ax.contour(lon, lat, np.nan_to_num(rssi, nan=-999.0), levels=[required_dbm], colors="white", linewidths=1.2)
    for geom in getattr(water, "geoms", [water]):
        x, y = geom.exterior.xy
        ax.plot(x, y, color="black", linewidth=0.8)
    ax.plot(site.lon, site.lat, marker="^", color="black", markersize=10, markeredgecolor="white")
    ax.set_aspect(1 / np.cos(lat0))
    ax.set_title(title, fontsize=10)
    ax.set_xlabel("longitude")
    ax.set_ylabel("latitude")
    cb = fig.colorbar(im, ax=ax, shrink=0.8)
    cb.set_label(f"predicted RSSI at station (dBm); white contour = {required_dbm:.1f} dBm")
    fig.tight_layout()
    fig.savefig(path)
    plt.close(fig)


def write_kml(path: Path, overlay_png: str, grid: Grid, site: Site, name: str, description: str) -> None:
    w, s, e, n = grid.bounds
    kml = f"""<?xml version="1.0" encoding="UTF-8"?>
<kml xmlns="http://www.opengis.net/kml/2.2">
  <Document>
    <name>{escape(name)}</name>
    <description>{escape(description)}</description>
    <GroundOverlay>
      <name>{escape(name)} RSSI</name>
      <Icon><href>{escape(overlay_png)}</href></Icon>
      <LatLonBox>
        <north>{n:.7f}</north>
        <south>{s:.7f}</south>
        <east>{e:.7f}</east>
        <west>{w:.7f}</west>
      </LatLonBox>
    </GroundOverlay>
    <Placemark>
      <name>{escape(site.name)} ({site.antenna_height_m:g} m)</name>
      <Point><coordinates>{site.lon:.6f},{site.lat:.6f},0</coordinates></Point>
    </Placemark>
  </Document>
</kml>
"""
    Path(path).write_text(kml)

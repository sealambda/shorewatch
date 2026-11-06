"""Shore sweep (spec 12.2): candidate station sites on land along the water,
scored by the share of the water covered for a rider in the water, with a
greedy pick of a second station.

    uv run python -m radio_coverage.sweep --out out/sweep
"""

from __future__ import annotations

import argparse
import csv
import json
import sys
from dataclasses import replace
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
import shapely
from scipy.ndimage import distance_transform_edt
from shapely import affinity
from shapely.geometry import box
from shapely.geometry.base import BaseGeometry

from .config import Config, Site, load_config
from .model import Dem, engine_pathloss, water_pixels
from .raster_io import Grid
from .run import summarise

M_PER_DEG = 111_195.0


def cut_edges(water: BaseGeometry) -> list[BaseGeometry]:
    """Where `just spot` cut the lake at the spot's box (ADR 0014): the polygon's
    edges that run along its own bounds. A real shore touches its bounds only at points."""
    edge = water.boundary.intersection(box(*water.bounds).boundary)
    return [g for g in shapely.get_parts(edge) if g.length > 0]


def candidates(dem: Dem, water: BaseGeometry, shore_m: float, step_m: float) -> np.ndarray:
    """(N, 2) lat, lon of DEM land pixels within `shore_m` of the water, one per
    `step_m` square cell: the pixel nearest the water, so masts stay on the shore.
    None near a cut edge, where the "land" beyond is the rest of the lake."""
    t = dem.transform
    rows, cols = dem.heights.shape
    lat_c = t.f + (np.arange(rows) + 0.5) * t.e
    dy = abs(t.e) * M_PER_DEG
    dx = t.a * M_PER_DEG * np.cos(np.radians(lat_c.mean()))
    land = ~dem.water
    dist = distance_transform_edt(land, sampling=(dy, dx))
    r, c = np.nonzero(land & (dist <= shore_m))
    key = np.floor(r * dy / step_m).astype(np.int64) * (cols + 1) + np.floor(c * dx / step_m).astype(np.int64)
    order = np.lexsort((dist[r, c], key))
    _, first = np.unique(key[order], return_index=True)
    pick = order[first]
    lat, lon = lat_c[r[pick]], t.c + (c[pick] + 0.5) * t.a
    cuts = cut_edges(water)
    if cuts:
        kx = dx / t.a  # metres per degree of longitude
        cut = affinity.scale(shapely.union_all(cuts), xfact=kx, yfact=M_PER_DEG, origin=(0, 0))
        far = shapely.distance(cut, shapely.points(lon * kx, lat * M_PER_DEG)) > shore_m + 2 * max(dx, dy)
        lat, lon = lat[far], lon[far]
    return np.column_stack((lat, lon))


def sweep(cfg: Config, dem: Dem, grid: Grid, mask: np.ndarray, cands: np.ndarray) -> list[dict]:
    """One row per candidate and height, with the share a second station adds
    to the best candidate at that height (greedy)."""
    sw = cfg.sweep
    one = replace(cfg, h_rx_m=(sw.h_rx_m,))
    area = int(mask.sum())
    rows, covered = [], []
    for i, (lat, lon) in enumerate(cands):
        if i % 50 == 0:
            print(f"candidate {i}/{len(cands)}", file=sys.stderr)
        for h in sw.heights_m:
            site = Site(f"c{i:04d}", float(lat), float(lon), h)
            loss = engine_pathloss(one, site, dem, grid, mask)[sw.h_rx_m]
            row = summarise(one, site, sw.h_rx_m, loss, grid, mask)
            row.update(lat=round(float(lat), 6), lon=round(float(lon), 6))
            rows.append(row)
            ok = (one.link.rssi_dbm(loss) >= one.link.required_rssi_dbm) & mask
            covered.append(np.packbits(ok[mask]))
    for h in sw.heights_m:
        idx = [k for k, r in enumerate(rows) if r["antenna_height_m"] == h]
        best = max(idx, key=lambda k: rows[k]["covered_share_pct"])
        base = int(np.bitwise_count(covered[best]).sum())
        for k in idx:
            union = int(np.bitwise_count(covered[k] | covered[best]).sum())
            rows[k]["second_gain_pct"] = round(100.0 * (union - base) / area, 1) if area else 0.0
            rows[k]["best_at_height"] = k == best
    rows.sort(key=lambda r: (r["antenna_height_m"], -r["covered_share_pct"]))
    return rows


def write_outputs(out: Path, cfg: Config, rows: list[dict]) -> None:
    out.mkdir(parents=True, exist_ok=True)
    keys = ["site", "lat", "lon", "antenna_height_m", "h_rx_m", "covered_share_pct", "second_gain_pct"]
    keys += [k for k in rows[0] if k not in keys]
    with (out / "sweep.csv").open("w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=keys)
        w.writeheader()
        w.writerows(rows)
    feats = [
        {
            "type": "Feature",
            "properties": {k: v for k, v in r.items() if k not in ("lat", "lon")},
            "geometry": {"type": "Point", "coordinates": [r["lon"], r["lat"]]},
        }
        for r in rows
    ]
    (out / "sweep.geojson").write_text(json.dumps({"type": "FeatureCollection", "features": feats}) + "\n")
    write_map(out / "sweep.png", cfg, rows)


def write_map(path: Path, cfg: Config, rows: list[dict]) -> None:
    heights = cfg.sweep.heights_m
    water = cfg.water_geometry()
    w, s, e, n = water.bounds
    lat0 = np.radians((s + n) / 2)
    fig, axes = plt.subplots(1, len(heights), figsize=(6 * len(heights), 6 * (n - s) / ((e - w) * np.cos(lat0))))
    for ax, h in zip(np.atleast_1d(axes), heights, strict=True):
        at = [r for r in rows if r["antenna_height_m"] == h]
        for geom in getattr(water, "geoms", [water]):
            ax.plot(*geom.exterior.xy, color="black", linewidth=0.6)
        sc = ax.scatter(
            [r["lon"] for r in at],
            [r["lat"] for r in at],
            c=[r["covered_share_pct"] for r in at],
            cmap="viridis",
            vmin=0,
            vmax=100,
            s=14,
        )
        first = at[0]
        second = max(at, key=lambda r: r["second_gain_pct"])
        ax.plot(first["lon"], first["lat"], "k*", markersize=16, markeredgecolor="white")
        ax.plot(second["lon"], second["lat"], "kP", markersize=12, markeredgecolor="white")
        ax.set_aspect(1 / np.cos(lat0))
        ax.set_title(
            f"mast {h:g} m: best {first['site']} {first['covered_share_pct']}% (★), "
            f"second {second['site']} +{second['second_gain_pct']}% (✚)",
            fontsize=9,
        )
    fig.colorbar(sc, ax=axes, shrink=0.8, label=f"estimated covered share, rider antenna {cfg.sweep.h_rx_m:g} m (%)")
    fig.savefig(path, dpi=110)
    plt.close(fig)


def main(argv: list[str] | None = None) -> int:
    here = Path(__file__).parent
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--config", type=Path, default=here / "coverage.toml")
    ap.add_argument("--out", type=Path, default=here.parent / "out" / "sweep")
    args = ap.parse_args(argv)
    cfg = load_config(args.config)
    water = cfg.water_geometry()
    if not cfg.dem.exists():
        raise SystemExit(f"DEM {cfg.dem} missing: run `just dem` (radio_coverage.fetch_dem) first")
    dem = Dem.load(cfg.dem, water)
    grid = Grid.covering(water.bounds, cfg.grid_m)
    mask = water_pixels(grid, water)
    cands = candidates(dem, water, cfg.sweep.shore_m, cfg.sweep.step_m)
    print(
        f"{len(cands)} candidates × {len(cfg.sweep.heights_m)} heights over {mask.sum()} water pixels", file=sys.stderr
    )
    rows = sweep(cfg, dem, grid, mask, cands)
    write_outputs(args.out, cfg, rows)
    for h in cfg.sweep.heights_m:
        top = [r for r in rows if r["antenna_height_m"] == h][:5]
        print(f"mast {h:g} m: " + ", ".join(f"{r['site']} {r['covered_share_pct']}%" for r in top))
    return 0


if __name__ == "__main__":
    sys.exit(main())

"""Download and mosaic Copernicus DEM GLO-30 tiles for a bounding box (spec 12).

Tiles come from the public AWS open-data bucket (no account needed) and are
cached under `analysis/data/dem/tiles/`. The mosaic is cropped to the bbox
and written as `analysis/data/dem/<name>.tif`. Internet is needed only here,
at analysis time; nothing at runtime depends on it.

    uv run python -m radio_coverage.fetch_dem --config radio_coverage/coverage.toml
    uv run python -m radio_coverage.fetch_dem --bbox 9.25 46.07 9.42 46.20 --name upper-como
"""

from __future__ import annotations

import argparse
import math
import shutil
import sys
import urllib.error
import urllib.request
from pathlib import Path

import rasterio
from rasterio.merge import merge

BUCKET = "https://copernicus-dem-30m.s3.amazonaws.com"
DATA = Path(__file__).resolve().parent.parent / "data" / "dem"


def tile_name(lat: int, lon: int) -> str:
    """Copernicus GLO-30 tile for the 1°×1° cell whose south-west corner is (lat, lon)."""
    ns = "N" if lat >= 0 else "S"
    ew = "E" if lon >= 0 else "W"
    return f"Copernicus_DSM_COG_10_{ns}{abs(lat):02d}_00_{ew}{abs(lon):03d}_00_DEM"


def tiles_for_bbox(west: float, south: float, east: float, north: float) -> list[str]:
    names = []
    for lat in range(math.floor(south), math.ceil(north)):
        for lon in range(math.floor(west), math.ceil(east)):
            names.append(tile_name(lat, lon))
    return names


def tile_url(name: str) -> str:
    return f"{BUCKET}/{name}/{name}.tif"


def download(name: str, cache: Path) -> Path | None:
    """Fetches one tile into the cache; returns None for ocean-only cells (404)."""
    dest = cache / f"{name}.tif"
    if dest.exists() and dest.stat().st_size > 0:
        return dest
    cache.mkdir(parents=True, exist_ok=True)
    tmp = dest.with_suffix(".part")
    try:
        with urllib.request.urlopen(tile_url(name), timeout=120) as r, tmp.open("wb") as f:
            shutil.copyfileobj(r, f)
    except urllib.error.HTTPError as e:
        if e.code in (403, 404):
            print(f"{name}: no tile (HTTP {e.code}), assuming sea", file=sys.stderr)
            return None
        raise
    tmp.rename(dest)
    return dest


def mosaic(tiles: list[Path], bbox: tuple[float, float, float, float], out: Path) -> Path:
    """Merges `tiles` and crops to bbox (west, south, east, north)."""
    srcs = [rasterio.open(t) for t in tiles]
    try:
        # A row past the tiles' edge is no data, not sea level (it was filled with 0).
        data, transform = merge(srcs, bounds=bbox, nodata=float("nan"))
        profile = srcs[0].profile.copy()
    finally:
        for s in srcs:
            s.close()
    profile.update(
        driver="GTiff",
        height=data.shape[1],
        width=data.shape[2],
        transform=transform,
        count=1,
        compress="deflate",
        tiled=False,
    )
    profile.pop("blockxsize", None)
    profile.pop("blockysize", None)
    out.parent.mkdir(parents=True, exist_ok=True)
    with rasterio.open(out, "w", **profile) as ds:
        ds.write(data[0], 1)
    return out


def fetch(bbox: tuple[float, float, float, float], name: str, data_dir: Path = DATA) -> Path:
    paths = [p for p in (download(n, data_dir / "tiles") for n in tiles_for_bbox(*bbox)) if p]
    if not paths:
        raise SystemExit("no DEM tiles found for bbox")
    return mosaic(paths, bbox, data_dir / f"{name}.tif")


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--config", type=Path, help="coverage TOML: bbox from the water polygon + margin")
    ap.add_argument("--bbox", type=float, nargs=4, metavar=("WEST", "SOUTH", "EAST", "NORTH"))
    ap.add_argument("--name", help="output name (default: config name)")
    args = ap.parse_args(argv)
    if args.config:
        from .config import load_config

        cfg = load_config(args.config)
        bbox = args.bbox or cfg.dem_bbox()
        out = fetch(tuple(bbox), args.name or cfg.dem.stem, cfg.dem.parent)
    elif args.bbox and args.name:
        out = fetch(tuple(args.bbox), args.name)
    else:
        ap.error("give --config or --bbox with --name")
    print(out)
    return 0


if __name__ == "__main__":
    sys.exit(main())

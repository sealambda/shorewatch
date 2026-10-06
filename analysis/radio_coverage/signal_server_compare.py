"""Cross-check the numpy P.526 model against Signal-Server's ITM (ADR 0040).

Signal-Server only writes palette-coloured PPM images (10 dB bins in its
default .dcf), so this is a coarse sanity check, not a pipeline engine.
Needs Docker and the image from `radio_coverage/signal-server/Dockerfile`:

    docker build -t beacon-signal-server:eval radio_coverage/signal-server
    uv run python -m radio_coverage.signal_server_compare --site site-a --h-rx 1.0
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
import rasterio

from .config import load_config, load_sites
from .raster_io import read_pathloss

IMAGE = "beacon-signal-server:eval"


def run_signal_server(
    dem: Path, lat: float, lon: float, txh: float, rxh: float, work: Path, erp_w: float = 0.158, radius_km: float = 10.0
) -> tuple[np.ndarray, dict, tuple]:
    with rasterio.open(dem) as s:
        prof, a = s.profile, s.read(1)
    prof.update(driver="AAIGrid")
    for k in ("compress", "tiled", "blockxsize", "blockysize", "interleave"):
        prof.pop(k, None)
    with rasterio.open(work / "dem.asc", "w", **prof) as d:
        d.write(a, 1)
    cmd = [
        "docker",
        "run",
        "--rm",
        "-v",
        f"{work}:/w",
        IMAGE,
        "/opt/signal-server/build/signalserverLIDAR",
        "-lid",
        "/w/dem.asc",
        "-lat",
        str(lat),
        "-lon",
        str(lon),
        "-txh",
        str(txh),
        "-rxh",
        str(rxh),
        "-f",
        "869.525",
        "-erp",
        str(erp_w),
        "-m",
        "-dbm",
        "-rt",
        "-140",
        "-R",
        str(radius_km),
        "-pm",
        "1",
        "-o",
        "/w/ss",
    ]
    log = subprocess.run(cmd, capture_output=True, text=True, check=True).stdout
    m = re.search(r"Area boundaries:([\d.\-]+) \| ([\d.\-]+) \| ([\d.\-]+) \| ([\d.\-]+)", log)
    if not m:
        raise RuntimeError("no area boundaries in Signal-Server output:\n" + log)
    bounds = tuple(float(x) for x in m.groups())  # N, E, S, W
    raw = (work / "ss.ppm").read_bytes()
    parts = raw.split(b"\n", 3)
    w, h = map(int, parts[1].split())
    img = np.frombuffer(parts[3], dtype=np.uint8)[: w * h * 3].reshape(h, w, 3)
    pal = {}
    for line in (work / "ss.dcf").read_text().splitlines():
        lv, rgb = line.split(":")
        pal[tuple(int(x) for x in rgb.split(","))] = int(lv)
    return img, pal, bounds


def compare(raster: Path, img: np.ndarray, pal: dict, bounds: tuple, erp_dbm: float = 21.99) -> dict:
    n, e, s, w = bounds
    h, wd = img.shape[:2]
    data, grid, _ = read_pathloss(raster)
    lat, lon = grid.centres()
    m = np.isfinite(data)
    r = np.clip(((n - lat[m]) / (n - s) * h).astype(int), 0, h - 1)
    c = np.clip(((lon[m] - w) / (e - w) * wd).astype(int), 0, wd - 1)
    lv = np.array([pal.get(tuple(x), np.nan) for x in img[r, c]], dtype=float)
    ok = np.isfinite(lv)
    diff = data[m][ok] - (erp_dbm - (lv[ok] + 5.0))  # bin centre
    return {
        "pixels": int(ok.sum()),
        "median_diff_db": round(float(np.median(diff)), 1),
        "iqr_db": [round(float(np.percentile(diff, 25)), 1), round(float(np.percentile(diff, 75)), 1)],
        "within_one_bin_pct": round(100.0 * float(np.mean(np.abs(diff) <= 10.0)), 1),
    }


def main(argv: list[str] | None = None) -> int:
    here = Path(__file__).parent
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--config", type=Path, default=here / "coverage.toml")
    ap.add_argument("--sites", type=Path, default=here / "sites.placeholder.toml")
    ap.add_argument("--out", type=Path, default=here.parent / "out")
    ap.add_argument("--site", default="site-a")
    ap.add_argument("--h-rx", type=float, default=1.0)
    args = ap.parse_args(argv)
    cfg = load_config(args.config)
    site = next(s for s in load_sites(args.sites)[0] if s.name == args.site)
    with tempfile.TemporaryDirectory() as tmp:
        img, pal, bounds = run_signal_server(cfg.dem, site.lat, site.lon, site.antenna_height_m, args.h_rx, Path(tmp))
    print(compare(args.out / f"{site.name}-h{args.h_rx:.1f}.tif", img, pal, bounds))
    return 0


if __name__ == "__main__":
    sys.exit(main())

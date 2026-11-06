"""The station's coverage assets (spec 12.2): the spot's DEM and water mask as
raw arrays, with a sidecar holding everything the station needs to draw the
estimated bands, all taken from `coverage.toml` so the station keeps no copy
of these initial guesses.

    uv run python -m radio_coverage.station_assets --out ../station/priv/basemap/coverage
    uv run python -m radio_coverage.station_assets --area lake-como   # the whole lake

Writes `dem.f32` (row-major little-endian float32 heights, NaN filled with the
water level as `Dem.load` does), `water.u8` (1 inside the water polygon) and
`coverage.json`.
"""

from __future__ import annotations

import argparse
import json
import sys
from dataclasses import replace
from pathlib import Path

import numpy as np

from .config import Config, load_config
from .fetch_dem import fetch
from .model import Dem

FORMAT = 1


def sidecar(cfg: Config, dem: Dem) -> dict:
    t, lk, prop = dem.transform, cfg.link, cfg.propagation
    if t.b != 0.0 or t.d != 0.0:
        raise ValueError("the station takes north-up DEMs only")
    rows, cols = dem.heights.shape
    gain = lk.rssi_dbm(0.0)  # received power at 0 dB path loss
    return {
        "format": FORMAT,
        "rows": rows,
        "cols": cols,
        "transform": [t.a, t.c, t.e, t.f],
        "water_level_m": dem.water_level,
        "dem": Path(cfg.dem).name,
        "h_rx_m": cfg.sweep.h_rx_m,
        "freq_hz": cfg.freq_hz,
        "k_factor": prop.k_factor,
        "profile_step_m": prop.profile_step_m,
        "max_range_m": prop.max_range_m,
        "rx_ground": prop.rx_ground,
        "vertical": prop.polarization.lower().startswith("v"),
        "water_medium": [prop.water.permittivity, prop.water.conductivity_s_per_m],
        "land_medium": [prop.land.permittivity, prop.land.conductivity_s_per_m],
        # Path loss limits of the two bands (spec 12.2, Bands).
        "covered_max_loss_db": gain - lk.required_rssi_dbm,
        "marginal_max_loss_db": gain - lk.sensitivity_dbm,
    }


def write(out: Path, cfg: Config, dem: Dem) -> dict:
    meta = sidecar(cfg, dem)
    out.mkdir(parents=True, exist_ok=True)
    (out / "dem.f32").write_bytes(dem.heights.astype("<f4").tobytes())
    (out / "water.u8").write_bytes(dem.water.astype(np.uint8).tobytes())
    (out / "coverage.json").write_text(json.dumps(meta, indent=1) + "\n")
    return meta


def main(argv: list[str] | None = None) -> int:
    here = Path(__file__).parent
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--config", type=Path, default=here / "coverage.toml")
    ap.add_argument("--out", type=Path, default=here.parents[1] / "station" / "priv" / "basemap" / "coverage")
    ap.add_argument("--area", help="a spot under scenarios/<area>/ with its water.geojson, e.g. lake-como")
    args = ap.parse_args(argv)
    cfg = load_config(args.config)
    if args.area:
        water = here.parents[1] / "scenarios" / args.area / "water.geojson"
        if not water.exists():
            raise SystemExit(f"{water} missing: run `just spot scenarios/{args.area}/spot.toml` first")
        cfg = replace(cfg, water_polygon=water, dem=cfg.dem.parent / f"{args.area}.tif")
    if not cfg.dem.exists():
        print(f"fetching the DEM for {cfg.dem.name} (online, once)", file=sys.stderr)
        fetch(cfg.dem_bbox(), cfg.dem.stem, cfg.dem.parent)
    meta = write(args.out, cfg, Dem.load(cfg.dem, cfg.water_geometry()))
    print(f"wrote {args.out}: {meta['rows']} × {meta['cols']}, water level {meta['water_level_m']:.1f} m")
    return 0


if __name__ == "__main__":
    sys.exit(main())

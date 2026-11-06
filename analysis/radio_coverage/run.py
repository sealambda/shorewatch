"""Coverage pipeline (spec 12): path-loss rasters, overlays, KML and the
site comparison summary.

    uv run python -m radio_coverage.run --config radio_coverage/coverage.toml \
        --sites radio_coverage/sites.placeholder.toml --out out
"""

from __future__ import annotations

import argparse
import csv
import json
import sys
from pathlib import Path

import numpy as np

from . import overlay
from .config import Config, Site, load_config, load_sites
from .model import Dem, engine_pathloss, haversine_m, water_pixels
from .raster_io import Grid, write_pathloss

MODEL_ID = "p526-bullington"  # ADR 0007 enumeration; detail in the sidecar
MODEL_DETAIL = "ITU-R P.526-15 §4.5 delta-Bullington (as written in P.452-17 §4.2) + free space; ADR 0040"


def summarise(cfg: Config, site: Site, h_rx: float, loss: np.ndarray, grid: Grid, mask: np.ndarray) -> dict:
    rssi = cfg.link.rssi_dbm(loss)
    area = mask.sum()
    valid = np.isfinite(rssi) & mask
    ok = valid & (rssi >= cfg.link.required_rssi_dbm)
    lat, lon = grid.centres()
    dist = haversine_m(site.lat, site.lon, lat, lon)
    vals = rssi[valid]
    return {
        "site": site.name,
        "h_rx_m": h_rx,
        "antenna_height_m": site.antenna_height_m,
        "water_pixels": int(area),
        "covered_share_pct": round(100.0 * ok.sum() / area, 1) if area else 0.0,
        "median_rssi_dbm": round(float(np.median(vals)), 1) if vals.size else None,
        "p10_rssi_dbm": round(float(np.percentile(vals, 10)), 1) if vals.size else None,
        "max_covered_distance_m": int(dist[ok].max()) if ok.any() else 0,
        "max_water_distance_m": int(dist[mask].max()) if area else 0,
    }


def run(cfg: Config, sites: list[Site], placeholder: bool, out: Path, compress: str = "deflate") -> list[dict]:
    water = cfg.water_geometry()
    if not cfg.dem.exists():
        raise SystemExit(f"DEM {cfg.dem} missing: run `just dem` (radio_coverage.fetch_dem) first")
    dem = Dem.load(cfg.dem, water)
    grid = Grid.covering(water.bounds, cfg.grid_m)
    mask = water_pixels(grid, water)
    out.mkdir(parents=True, exist_ok=True)
    rows = []
    tag = " [PLACEHOLDER SITE]" if placeholder else ""
    for site in sites:
        print(f"{site.name}: computing {mask.sum()} water pixels × {len(cfg.h_rx_m)} heights", file=sys.stderr)
        losses = engine_pathloss(cfg, site, dem, grid, mask)
        for h_rx, loss in losses.items():
            stem = f"{site.name}-h{h_rx:.1f}"
            sidecar = {
                "site": {
                    "name": site.name,
                    "lat": site.lat,
                    "lon": site.lon,
                    "antenna_height_m": site.antenna_height_m,
                    "above_water": site.above_water,
                },
                "h_rx_m": h_rx,
                "freq_hz": cfg.freq_hz,
                "model": MODEL_ID,
                "model_detail": MODEL_DETAIL,
                "dem": Path(cfg.dem).name,
                "k_factor": cfg.propagation.k_factor,
                "rx_ground": cfg.propagation.rx_ground,
                "water_level_m": round(dem.water_level, 2),
                "placeholder": placeholder,
            }
            write_pathloss(out / f"{stem}.tif", grid, loss, sidecar, compress=compress)
            rssi = cfg.link.rssi_dbm(loss)
            overlay.write_ground_overlay_png(out / f"{stem}.overlay.png", rssi)
            overlay.write_map_png(
                out / f"{stem}.map.png",
                rssi,
                grid,
                site,
                water,
                cfg.link.required_rssi_dbm,
                f"{site.name}{tag}, rider antenna {h_rx:.1f} m — model {MODEL_ID}",
            )
            overlay.write_kml(
                out / f"{stem}.kml",
                f"{stem}.overlay.png",
                grid,
                site,
                f"{stem}{tag}",
                f"Predicted RSSI for a 22 dBm tag at {h_rx:.1f} m. {MODEL_DETAIL}.",
            )
            rows.append(summarise(cfg, site, h_rx, loss, grid, mask))
    write_summary(out, cfg, rows, placeholder)
    return rows


def write_summary(out: Path, cfg: Config, rows: list[dict], placeholder: bool) -> None:
    with (out / "summary.csv").open("w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0].keys()))
        w.writeheader()
        w.writerows(rows)
    lk = cfg.link
    lines = [
        "# Coverage summary" + (" — PLACEHOLDER SITES, not a site ranking" if placeholder else ""),
        "",
        f"Riding area = water polygon `{cfg.water_polygon.name}`. Covered = predicted RSSI ≥ "
        f"sensitivity {lk.sensitivity_dbm:.1f} dBm + {lk.margin_db:.0f} dB margin = {lk.required_rssi_dbm:.1f} dBm "
        f"(noise {lk.noise_dbm:.1f} dBm, SF7 SNR {lk.snr_threshold_db} dB; tag {lk.tag_tx_power_dbm:g} dBm, "
        f"gains {lk.tag_antenna_gain_dbi:g}/{lk.station_antenna_gain_dbi:g} dBi, cable {lk.station_cable_loss_db:g} dB, "
        f"mount {lk.mount_loss_db:g} dB). Model: {MODEL_DETAIL}.",
        "",
        "| Site | Antenna (m) | Rider antenna (m) | Covered share | Median RSSI (dBm) | P10 RSSI (dBm) | Max covered distance (m) |",
        "| --- | --- | --- | --- | --- | --- | --- |",
    ]
    for r in rows:
        lines.append(
            f"| {r['site']} | {r['antenna_height_m']:g} | {r['h_rx_m']:.1f} | {r['covered_share_pct']}% | "
            f"{r['median_rssi_dbm']} | {r['p10_rssi_dbm']} | {r['max_covered_distance_m']} |"
        )
    (out / "summary.md").write_text("\n".join(lines) + "\n")
    (out / "summary.json").write_text(json.dumps({"placeholder": placeholder, "rows": rows}, indent=2) + "\n")


def main(argv: list[str] | None = None) -> int:
    here = Path(__file__).parent
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--config", type=Path, default=here / "coverage.toml")
    ap.add_argument("--sites", type=Path, default=here / "sites.placeholder.toml")
    ap.add_argument("--out", type=Path, default=here.parent / "out")
    ap.add_argument("--compress", choices=["deflate", "none"], default="deflate")
    args = ap.parse_args(argv)
    cfg = load_config(args.config)
    sites, placeholder = load_sites(args.sites)
    rows = run(cfg, sites, placeholder, args.out, args.compress)
    print((args.out / "summary.md").read_text())
    return 0 if rows else 1


if __name__ == "__main__":
    sys.exit(main())

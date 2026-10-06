"""End-to-end pipeline on a synthetic DEM (no downloads)."""

import json
from pathlib import Path
from xml.etree import ElementTree

import numpy as np
import rasterio
from rasterio.transform import from_origin

from radio_coverage import run
from radio_coverage.config import Site, load_config
from radio_coverage.raster_io import bilinear, read_pathloss


def synthetic_spot(tmp: Path) -> Path:
    # 0.06° × 0.04° lake at 200 m; a 400 m ridge island across the middle of it.
    w, n, res = 9.30, 46.16, 1 / 3600
    width, height = int(0.08 / res), int(0.06 / res)
    lat = n - (np.arange(height) + 0.5) * res
    lon = w + (np.arange(width) + 0.5) * res
    la, lo = np.meshgrid(lat, lon, indexing="ij")
    dem = np.full((height, width), 200.0, dtype=np.float32)
    dem[(la < 46.141) & (la > 46.139) & (lo > 9.33) & (lo < 9.36)] = 400.0
    dem[la > 46.155] = 260.0  # shore hill with the site
    (tmp / "data").mkdir()
    with rasterio.open(
        tmp / "data" / "dem.tif",
        "w",
        driver="GTiff",
        width=width,
        height=height,
        count=1,
        dtype="float32",
        crs="EPSG:4326",
        transform=from_origin(w, n, res, res),
    ) as ds:
        ds.write(dem, 1)
    poly = [[9.31, 46.11], [9.37, 46.11], [9.37, 46.152], [9.31, 46.152], [9.31, 46.11]]
    (tmp / "water.geojson").write_text(
        json.dumps(
            {
                "type": "FeatureCollection",
                "features": [
                    {"type": "Feature", "properties": {}, "geometry": {"type": "Polygon", "coordinates": [poly]}}
                ],
            }
        )
    )
    cfg = (Path(run.__file__).parent / "coverage.toml").read_text()
    cfg = cfg.replace('"../../scenarios/upper-como/water.geojson"', '"water.geojson"')
    cfg = cfg.replace('"../data/dem/upper-como.tif"', '"data/dem.tif"').replace(
        'name = "upper-como"', 'name = "synthetic"'
    )
    (tmp / "coverage.toml").write_text(cfg)
    return tmp / "coverage.toml"


def test_pipeline_outputs_and_shadow(tmp_path):
    cfg = load_config(synthetic_spot(tmp_path))
    site = Site("test-site", 46.157, 9.345, 10.0)
    rows = run.run(cfg, [site], True, tmp_path / "out")
    assert len(rows) == 3
    for h in (0.3, 1.0, 1.8):
        stem = tmp_path / "out" / f"test-site-h{h:.1f}"
        for ext in (".tif", ".json", ".overlay.png", ".map.png", ".kml"):
            assert stem.with_name(stem.name + ext).exists(), ext
        ElementTree.parse(stem.with_name(stem.name + ".kml"))
        data, grid, meta = read_pathloss(stem.with_name(stem.name + ".tif"))
        assert meta["placeholder"] is True and meta["h_rx_m"] == h and meta["model"] == "p526-bullington"
        # In front of the ridge vs. the same distance behind it.
        front = bilinear(data, grid, 46.147, 9.345)
        behind = bilinear(data, grid, 46.133, 9.345)
        assert np.isfinite(front) and np.isfinite(behind)
        assert behind > front + 20.0
    summary = (tmp_path / "out" / "summary.md").read_text()
    assert "PLACEHOLDER" in summary
    for r in rows:
        assert 0.0 <= r["covered_share_pct"] <= 100.0
    # Higher rider antennas never see more loss.
    shares = [r["covered_share_pct"] for r in rows]
    assert shares == sorted(shares)

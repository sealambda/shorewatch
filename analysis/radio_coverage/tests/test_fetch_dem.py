"""DEM tile naming and mosaicking, offline."""

import numpy as np
import rasterio
from rasterio.transform import from_origin

from radio_coverage import fetch_dem


def test_tile_names():
    assert fetch_dem.tile_name(46, 9) == "Copernicus_DSM_COG_10_N46_00_E009_00_DEM"
    assert fetch_dem.tile_name(-34, 18) == "Copernicus_DSM_COG_10_S34_00_E018_00_DEM"
    assert fetch_dem.tile_name(45, -1) == "Copernicus_DSM_COG_10_N45_00_W001_00_DEM"
    assert fetch_dem.tile_url("X").startswith("https://copernicus-dem-30m.s3.amazonaws.com/X/X.tif")


def test_tiles_for_bbox_spans_cells():
    assert fetch_dem.tiles_for_bbox(9.25, 46.07, 9.42, 46.20) == [fetch_dem.tile_name(46, 9)]
    names = fetch_dem.tiles_for_bbox(8.9, 45.9, 9.1, 46.1)
    assert len(names) == 4 and fetch_dem.tile_name(45, 8) in names


def test_mosaic_crops_adjacent_tiles(tmp_path):
    paths = []
    for lon0, value in [(9.0, 100.0), (10.0, 300.0)]:
        p = tmp_path / f"t{lon0}.tif"
        with rasterio.open(
            p,
            "w",
            driver="GTiff",
            width=10,
            height=10,
            count=1,
            dtype="float32",
            crs="EPSG:4326",
            transform=from_origin(lon0, 47.0, 0.1, 0.1),
        ) as ds:
            ds.write(np.full((10, 10), value, dtype=np.float32), 1)
        paths.append(p)
    out = fetch_dem.mosaic(paths, (9.5, 46.5, 10.5, 46.9), tmp_path / "m.tif")
    with rasterio.open(out) as ds:
        a = ds.read(1)
        assert ds.width == 10 and ds.height == 4
        assert set(np.unique(a)) == {100.0, 300.0}

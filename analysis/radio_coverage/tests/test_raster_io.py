"""ADR 0007 raster contract: layout, tags, sidecar, sampler and fixtures."""

import json
import struct
from pathlib import Path

import numpy as np
import pytest

from radio_coverage import make_fixture
from radio_coverage.raster_io import Grid, bilinear, read_pathloss, write_pathloss

FIXTURES = Path(__file__).parent / "fixtures"


def tiff_tags(path: Path) -> dict[int, tuple]:
    b = path.read_bytes()
    bo = "<" if b[:2] == b"II" else ">"
    assert struct.unpack(bo + "H", b[2:4])[0] == 42, "classic TIFF, not BigTIFF"
    off = struct.unpack(bo + "I", b[4:8])[0]
    n = struct.unpack(bo + "H", b[off:off + 2])[0]
    tags = {}
    for i in range(n):
        tag, typ, count, val = struct.unpack(bo + "HHII", b[off + 2 + 12 * i: off + 14 + 12 * i])
        tags[tag] = (typ, count, val)
    return tags


@pytest.mark.parametrize("name,compression", [("flat-lake.tif", 1), ("flat-lake-deflate.tif", 8)])
def test_fixture_layout(name, compression):
    tags = tiff_tags(FIXTURES / name)
    assert tags[259][2] & 0xFFFF == compression       # Compression: 1 none, 8 deflate
    assert tags[258][2] & 0xFFFF == 32                # BitsPerSample
    assert tags[339][2] & 0xFFFF == 3                 # SampleFormat: IEEE float
    assert tags[277][2] & 0xFFFF == 1                 # SamplesPerPixel
    assert 273 in tags and 278 in tags                # strips, not tiles
    assert 322 not in tags                            # no TileWidth
    for t in (33550, 33922, 34735, 42113):            # PixelScale, Tiepoint, GeoKeys, GDAL_NODATA
        assert t in tags
    if 317 in tags:
        assert tags[317][2] & 0xFFFF == 1             # no predictor


def test_fixtures_are_current(tmp_path):
    make_fixture.generate(tmp_path)
    for name in ("flat-lake.tif", "flat-lake-deflate.tif"):
        a, ga, ma = read_pathloss(FIXTURES / name)
        b, gb, mb = read_pathloss(tmp_path / name)
        np.testing.assert_array_equal(a, b)
        assert ga == gb
        assert ma == mb
    assert (FIXTURES / "flat-lake.tif").read_bytes() == (tmp_path / "flat-lake.tif").read_bytes()


def test_fixture_checks_and_georeference():
    data, grid, meta = read_pathloss(FIXTURES / "flat-lake.tif")
    g = meta["grid"]
    assert (grid.west, grid.north, grid.width, grid.height) == pytest.approx((g["west"], g["north"], g["width"], g["height"]))
    assert grid.dlon == pytest.approx(g["dlon"]) and grid.dlat == pytest.approx(g["dlat"])
    for c in meta["checks"]:
        v = bilinear(data, grid, c["lat"], c["lon"])
        if c["pl_db"] is None:
            assert np.isnan(v)
        else:
            assert v == pytest.approx(c["pl_db"], abs=1e-4)
    deflate, _, _ = read_pathloss(FIXTURES / "flat-lake-deflate.tif")
    np.testing.assert_array_equal(data, deflate)


def test_write_read_round_trip(tmp_path):
    grid = Grid.covering((9.30, 46.10, 9.32, 46.12), 30.0)
    data = np.random.default_rng(1).uniform(80, 160, (grid.height, grid.width))
    data[0, :] = np.nan
    side = {"site": {"name": "x", "lat": 46.11, "lon": 9.31, "antenna_height_m": 5}, "h_rx_m": 1.0,
            "freq_hz": 869525000, "model": "p526-bullington", "dem": "d.tif"}
    write_pathloss(tmp_path / "x-h1.0.tif", grid, data, side)
    back, g2, meta = read_pathloss(tmp_path / "x-h1.0.tif")
    np.testing.assert_allclose(back, data.astype(np.float32), equal_nan=True)
    assert np.isnan(back[0]).all()
    for k in ("site", "h_rx_m", "freq_hz", "model", "dem", "created"):
        assert k in meta
    assert json.loads((tmp_path / "x-h1.0.json").read_text())["model"] == "p526-bullington"


def test_grid_pixel_size_is_about_30m():
    g = Grid.covering((9.28, 46.095, 9.385, 46.168), 30.0)
    assert g.dlat * 111_195 == pytest.approx(30.0)
    assert g.dlon * 111_195 * np.cos(np.radians(46.13)) == pytest.approx(30.0, rel=1e-3)

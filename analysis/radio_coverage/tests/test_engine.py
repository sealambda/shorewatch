"""The Rust engine against the Python reference, pixel by pixel (spec 12.2, Grid parity)."""

from dataclasses import replace

import numpy as np
import pytest

from radio_coverage.config import Site, load_config
from radio_coverage.model import Dem, engine_pathloss, site_pathloss, water_pixels
from radio_coverage.raster_io import Grid

from .test_pipeline import synthetic_spot


@pytest.mark.parametrize("rx_ground", ["dem", "water_level"])
def test_engine_matches_reference(tmp_path, rx_ground):
    cfg = load_config(synthetic_spot(tmp_path))
    cfg = replace(cfg, propagation=replace(cfg.propagation, rx_ground=rx_ground))
    water = cfg.water_geometry()
    dem = Dem.load(cfg.dem, water)
    grid = Grid.covering(water.bounds, cfg.grid_m)
    mask = water_pixels(grid, water)
    site = Site("test-site", 46.157, 9.345, 10.0)
    ref = site_pathloss(cfg, site, dem, grid, mask)
    got = engine_pathloss(cfg, site, dem, grid, mask)
    for h in cfg.h_rx_m:
        assert got[h].shape == ref[h].shape
        assert np.array_equal(np.isnan(got[h]), np.isnan(ref[h]))
        assert np.isfinite(ref[h]).sum() > 1000
        assert np.nanmax(np.abs(got[h] - ref[h])) < 1e-6


def test_engine_rejects_a_site_outside_the_dem(tmp_path):
    cfg = load_config(synthetic_spot(tmp_path))
    water = cfg.water_geometry()
    dem = Dem.load(cfg.dem, water)
    grid = Grid.covering(water.bounds, cfg.grid_m)
    with pytest.raises(ValueError, match="outside the DEM"):
        engine_pathloss(cfg, Site("far", 47.0, 9.3, 10.0), dem, grid, water_pixels(grid, water))

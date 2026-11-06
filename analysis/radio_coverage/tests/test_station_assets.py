"""The station's coverage assets round-trip to the reference's inputs (spec 12.2)."""

import json

import numpy as np

from radio_coverage import station_assets
from radio_coverage.config import load_config
from radio_coverage.model import Dem

from .test_pipeline import synthetic_spot


def test_assets_round_trip(tmp_path):
    cfg = load_config(synthetic_spot(tmp_path))
    dem = Dem.load(cfg.dem, cfg.water_geometry())
    meta = station_assets.write(tmp_path / "out", cfg, dem)
    on_disk = json.loads((tmp_path / "out" / "coverage.json").read_text())
    assert on_disk == meta and meta["format"] == 1
    rows, cols = meta["rows"], meta["cols"]
    heights = np.frombuffer((tmp_path / "out" / "dem.f32").read_bytes(), dtype="<f4").reshape(rows, cols)
    water = np.frombuffer((tmp_path / "out" / "water.u8").read_bytes(), dtype=np.uint8).reshape(rows, cols)
    assert np.array_equal(heights, dem.heights.astype(np.float32))
    assert np.array_equal(water.astype(bool), dem.water) and water.max() == 1
    a, c, e, f = meta["transform"]
    assert a > 0 and e < 0 and (c, f) == (dem.transform.c, dem.transform.f)
    # 22 dBm + 3 dBi − 1.5 dB − 3 dB against −109.53 and −124.53 dBm (spec 12.1).
    assert np.isclose(meta["covered_max_loss_db"], 130.03, atol=0.01)
    assert np.isclose(meta["marginal_max_loss_db"] - meta["covered_max_loss_db"], 15.0)

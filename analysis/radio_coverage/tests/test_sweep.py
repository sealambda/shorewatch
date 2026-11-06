"""Shore sweep on the synthetic spot of test_pipeline (no downloads)."""

import csv
import json

from shapely.geometry import LineString, Point, Polygon

from radio_coverage import sweep
from radio_coverage.config import load_config
from radio_coverage.model import Dem, water_pixels
from radio_coverage.raster_io import Grid

from .test_pipeline import synthetic_spot

# The synthetic lake, tilted a little so that no edge runs along its bounds,
# as a real shore never does; a ridge island crosses its middle at 46.14 N.
SHORE = [(9.31, 46.112), (9.368, 46.11), (9.37, 46.15), (9.312, 46.152)]
# The same lake cut straight along 46.11 N, as `just spot` cuts a lake at the spot's box.
CUT = [(9.31, 46.11), (9.368, 46.11), (9.37, 46.15), (9.312, 46.152)]


def spot(tmp_path, corners):
    path = synthetic_spot(tmp_path)
    ring = [list(p) for p in corners] + [list(corners[0])]
    geom = {"type": "Polygon", "coordinates": [ring]}
    (tmp_path / "water.geojson").write_text(json.dumps({"type": "Feature", "properties": {}, "geometry": geom}))
    toml = path.read_text().replace("step_m = 150.0", "step_m = 1500.0")
    path.write_text(toml.replace("heights_m = [3.0, 6.0, 12.0]", "heights_m = [6.0]"))
    cfg = load_config(path)
    water = cfg.water_geometry()
    return cfg, water, Dem.load(cfg.dem, water)


def test_sweep_candidates_ranking_and_second_station(tmp_path):
    cfg, water, dem = spot(tmp_path, SHORE)
    assert sweep.cut_edges(water) == []
    grid = Grid.covering(water.bounds, cfg.grid_m)
    mask = water_pixels(grid, water)

    cands = sweep.candidates(dem, water, cfg.sweep.shore_m, cfg.sweep.step_m)
    assert 8 <= len(cands) <= 40
    lake = Polygon(SHORE)
    for lat, lon in cands:
        assert not dem.is_water(lat, lon)
        # Degrees to metres at the longitude scale, cos(46.13°) ≈ 0.69, the looser bound.
        d = lake.exterior.distance(Point(lon, lat)) * sweep.M_PER_DEG * 0.69
        assert 0.0 < d <= cfg.sweep.shore_m + 50.0  # a DEM pixel of slack

    rows = sweep.sweep(cfg, dem, grid, mask, cands)
    assert len(rows) == len(cands)
    shares = [r["covered_share_pct"] for r in rows]
    assert shares == sorted(shares, reverse=True)
    best, second = rows[0], max(rows, key=lambda r: r["second_gain_pct"])
    assert best["best_at_height"] and best["second_gain_pct"] == 0.0
    assert second["second_gain_pct"] > 0.0
    # The ridge shadows the far half: the second station goes across it.
    ridge = 46.14
    assert (best["lat"] - ridge) * (second["lat"] - ridge) < 0

    sweep.write_outputs(tmp_path / "out", cfg, rows)
    with (tmp_path / "out" / "sweep.csv").open() as f:
        assert len(list(csv.DictReader(f))) == len(rows)
    fc = json.loads((tmp_path / "out" / "sweep.geojson").read_text())
    assert len(fc["features"]) == len(rows)
    assert (tmp_path / "out" / "sweep.png").stat().st_size > 0


def test_no_candidates_beyond_a_cut_edge(tmp_path):
    cfg, water, dem = spot(tmp_path, CUT)
    cuts = sweep.cut_edges(water)
    assert len(cuts) == 1 and cuts[0].equals(LineString(CUT[:2]))
    cands = sweep.candidates(dem, water, cfg.sweep.shore_m, cfg.sweep.step_m)
    assert len(cands) > 0
    # South of the cut is more lake, not shore.
    assert (cands[:, 0] > 46.11).all()

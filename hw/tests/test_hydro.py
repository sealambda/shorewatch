import numpy as np
import pyvista as pv

from beacon_hw import hydro


def _box(x, y, z):
    pts = hydro.interior_points(pv.Box((0, x, 0, y, 0, z)).triangulate(), pitch=1.0)
    return pts, np.array([x / 2, y / 2, z / 2])


def test_uniform_slab_floats_flat_at_half_depth():
    pts, centre = _box(60, 40, 10)
    mass = 0.5 * hydro.RHO_FRESH * 60 * 40 * 10
    best = hydro.attitudes(pts, 1.0, mass, centre, n=600)[0]
    assert abs(abs(best.up[2]) - 1) < 0.02  # a thin side faces up
    assert abs(best.draft / (best.draft + best.freeboard) - 0.5) < 0.03
    assert abs(hydro.reserve_buoyancy(pts, 1.0, mass) - 0.5) < 0.02


def test_ballast_turns_the_heavy_side_down():
    pts, centre = _box(60, 40, 10)
    mass = 0.5 * hydro.RHO_FRESH * 60 * 40 * 10
    low = centre - np.array([0, 0, 3])  # weight near z = 0
    best = hydro.attitudes(pts, 1.0, mass, low, n=600)[0]
    assert best.up[2] > 0.98


def test_dense_body_sinks():
    pts, centre = _box(20, 20, 20)
    assert hydro.attitudes(pts, 1.0, 1.1 * hydro.RHO_FRESH * 8000, centre, n=50) == []

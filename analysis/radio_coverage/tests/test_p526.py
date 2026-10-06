"""Propagation model checks against closed-form references."""

import numpy as np
import pytest

from radio_coverage import p526

F = 869.525e6


def flat_path(d_km, ht, hr, n=300, omega=1.0):
    d = np.array([d_km])
    di = np.linspace(0.0, d_km, n + 2)[1:-1][None, :]
    z = np.zeros(1)
    return p526.delta_bullington(d, di, np.zeros_like(di), z, z, np.array([ht]), np.array([hr]), F,
                                 omega=np.array([omega]))[0]


def test_fspl_reference():
    # 1 km at 869.525 MHz: 92.4 + 20 log10(0.869525) = 91.19 dB
    assert p526.fspl_db(1.0, F / 1e9) == pytest.approx(91.19, abs=0.01)


def test_knife_edge_j():
    assert p526.knife_edge_j(np.array([0.0]))[0] == pytest.approx(6.03, abs=0.01)
    assert p526.knife_edge_j(np.array([-0.8]))[0] == 0.0
    # Large ν approaches 13 + 20 log10(ν).
    assert p526.knife_edge_j(np.array([10.0]))[0] == pytest.approx(13.0 + 20.0, abs=0.2)


def test_single_grazing_edge_bullington():
    # Antennas 50 m high, 2 km apart, one edge exactly on the line of sight
    # (Earth curvature removed with a huge effective radius): ν = 0.
    d = np.array([2.0])
    di = np.array([[1.0]])
    hi = np.array([[50.0]])
    lb = p526.bullington(d, di, hi, np.array([50.0]), np.array([50.0]), p526.C / F, 1e12)[0]
    luc = 6.03285
    assert lb == pytest.approx(luc + (1 - np.exp(-luc / 6)) * (10 + 0.02 * 2.0), abs=0.01)


def test_clear_line_of_sight_has_no_diffraction_loss():
    # Two 200 m masts over flat water 1 km apart: no obstruction, no ground effect.
    assert flat_path(1.0, 200.0, 200.0) == pytest.approx(0.0, abs=0.01)


@pytest.mark.parametrize("d_km", [1.0, 2.0, 3.0, 5.0, 8.0])
@pytest.mark.parametrize("hr", [0.3, 1.0, 1.8])
def test_low_antennas_over_water_track_plane_earth(d_km, hr):
    # Beyond the two-ray breakpoint, loss tends to 40 log d − 20 log ht − 20 log hr.
    # The spherical-Earth term of the delta-Bullington model should land
    # within a few dB of that asymptote (ADR 0040).
    ht = 12.0
    total = p526.fspl_db(d_km, F / 1e9) + flat_path(d_km, ht, hr)
    plane = max(40 * np.log10(d_km * 1000) - 20 * np.log10(ht) - 20 * np.log10(hr), p526.fspl_db(d_km, F / 1e9))
    assert abs(total - plane) < 3.5


def test_loss_grows_with_distance_and_shrinks_with_height():
    a = [flat_path(d, 12.0, 0.3) for d in (1, 2, 4, 8)]
    assert all(x < y for x, y in zip(a, a[1:]))
    assert flat_path(3.0, 12.0, 0.3) > flat_path(3.0, 12.0, 1.8)


def test_ridge_shadow_adds_loss():
    d = np.array([3.0, 3.0])
    di = np.linspace(0, 3.0, 102)[1:-1][None, :].repeat(2, axis=0)
    hi = np.full_like(di, 200.0)
    hi[1, 50] = 280.0  # a ridge mid-path on the second profile
    g = np.full(2, 200.0)
    loss = p526.delta_bullington(d, di, hi, g, g, np.full(2, 212.0), np.full(2, 201.0), F)
    assert loss[1] > loss[0] + 15.0

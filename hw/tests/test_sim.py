"""GNSS soft start in ngspice (spec 21.3): the board passes, a bare switch fails."""

import shutil

import pytest

from beacon_hw import sim, tag

pytestmark = pytest.mark.skipif(shutil.which("ngspice") is None, reason="ngspice not installed (spec 4)")


def test_value_parsing_uses_engineering_mega():
    assert sim.value("1M") == 1e6
    assert sim.value("100k") == 1e5
    assert sim.value("10n") == pytest.approx(1e-8)


def test_gnss_soft_start_meets_the_max_m10s_ramp_limit_in_every_corner():
    results = sim.run_all()
    assert len(results) == len(sim.CORNERS)
    assert [p for r in results for p in sim.problems(r)] == []


def test_a_switch_without_soft_start_is_caught(monkeypatch):
    monkeypatch.setitem(tag.PARAMS, "gnss_rg", "100")
    monkeypatch.setitem(tag.PARAMS, "gnss_cgd", "10p")
    result = sim.simulate(sim.Corner(vth=-0.5, load_ohm=280.0, rail_load_a=0.0))
    assert any("faster than" in p for p in sim.problems(result))


@pytest.mark.parametrize("gpio_driven", [True, False], ids=["enable-pin-high", "enable-pin-floating"])
def test_gnss_stays_off_while_3v3_rises(gpio_driven):
    results = sim.run_powerup(gpio_driven=gpio_driven)
    assert len(results) == 3 * len(sim.RAIL_RISE_US)
    assert [p for r in results for p in sim.powerup_problems(r)] == []


def test_a_switch_without_the_gate_source_capacitor_turns_itself_on_as_3v3_rises(monkeypatch):
    """The fault the capacitor prevents (spec 21.7): CGD holds the gate low while the source ramps."""
    monkeypatch.setitem(tag.PARAMS, "gnss_cgs", "0")
    result = sim.simulate_powerup(vth=-0.9, rise_us=200.0, gpio_driven=False)
    assert result.gnss_peak_v > 1.5
    assert sim.powerup_problems(result)

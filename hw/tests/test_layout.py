"""PCB layout and JLC outputs (spec 21.8): the committed board matches the netlist and passes DRC."""

import shutil

import pytest

from beacon_hw import fab, footprints, layout, tag, tag_layout

needs_kicad = pytest.mark.skipif(shutil.which("kicad-cli") is None, reason="kicad-cli not installed (spec 4)")


@pytest.fixture(scope="module")
def board() -> tag.Board:
    return tag.build()


def test_rf_feed_width_is_50_ohm_on_the_jlc_stackup():
    z0 = layout.microstrip_z0(
        tag_layout.RF_TRACK_MM, tag_layout.PREPREG_MM, tag_layout.PREPREG_ER, tag_layout.OUTER_CU_MM
    )
    assert z0 == pytest.approx(50.0, abs=1.0)


def test_every_part_is_placed_and_every_placement_is_a_part(board):
    inp = layout.layout_input(board)
    assert {p["tag"] for p in inp["parts"]} == set(tag_layout.PLACEMENT)


def test_rf_feed_runs_from_gnss_rf_in_to_the_ufl_signal_pad(board):
    feed = layout.layout_input(board)["rf_feed"]
    # MAX pad 11 is at (+4.75, +3.3) from the module centre; the U.FL signal pad at (-1.525, 0).
    gx, gy, _ = tag_layout.PLACEMENT["u_gnss"]
    ux, uy, _ = tag_layout.PLACEMENT["j_gnss_antenna"]
    assert feed["start"] == pytest.approx((gx + 4.75, gy + 3.3))
    assert feed["end"] == pytest.approx((ux - 1.525, uy))
    assert abs(feed["end"][0] - feed["start"][0]) < 5.0  # electrically short at 1575 MHz


@needs_kicad
def test_committed_board_matches_the_netlist(board):
    assert layout.parity(board) == []


@needs_kicad
def test_committed_board_has_no_drc_errors():
    errors, _ = layout.drc()
    assert errors == []


@pytest.fixture(scope="module")
def planted_board(tmp_path_factory):
    """A copy of the committed board whose first CHG_ISET pad (R2.1, R_ISET) claims GND instead."""
    out = tmp_path_factory.mktemp("planted") / "planted.kicad_pcb"
    src = layout.PCB.read_text()
    assert '(net "CHG_ISET")' in src
    out.write_text(src.replace('(net "CHG_ISET")', '(net "GND")', 1))
    shutil.copy(layout.PCB.with_suffix(".kicad_pro"), out.with_suffix(".kicad_pro"))
    return out


def test_parity_catches_a_pad_on_the_wrong_net(board, planted_board):
    problems = layout.parity(board, planted_board)
    assert len(problems) == 1
    assert "PCB net 'GND', netlist net 'CHG_ISET'" in problems[0]


@needs_kicad
def test_drc_catches_a_pad_on_the_wrong_net(planted_board):
    errors, _ = layout.drc(planted_board)
    assert any(e.startswith("shorting_items:") and "GND and CHG_ISET" in e for e in errors)
    # Only the planted fault: the project's rules travelled with the copy.
    assert all("CHG_ISET" in e or "R2" in e for e in errors)


def test_drc_refuses_a_board_without_its_rules(tmp_path):
    lone = tmp_path / "lone.kicad_pcb"
    shutil.copy(layout.PCB, lone)
    with pytest.raises(FileNotFoundError):
        layout.drc(lone)


def test_every_assembled_part_has_a_jlc_offset_that_lands(board):
    assert fab.problems(board) == []


def test_fit_recovers_a_rotation_and_shift():
    ours = [
        footprints.Pad("1", -1.0, 0.0, 0.6, 0.6),
        footprints.Pad("2", 1.0, 0.0, 0.6, 0.6),
        footprints.Pad("3", 0.0, 1.5, 0.6, 0.6),
    ]
    # The same footprint as JLC might draw it: rotated by 90 degrees and with its origin 0.5 mm away.
    theirs = []
    for p in ours:
        x, y = p.x - 0.5, p.y
        rx, ry = fab._rot(x, y, -90)
        theirs.append(footprints.Pad(p.num, rx, ry, 0.6, 0.6))
    theta, dx, dy, err = fab.fit(ours, theirs)
    assert theta == 90
    assert (dx, dy) == pytest.approx((0.5, 0.0), abs=1e-6)
    assert err == pytest.approx(0.0, abs=1e-6)
    assert fab.lands(ours, theirs, theta, dx, dy)


def test_lands_rejects_pads_that_miss():
    ours = [footprints.Pad("1", -1.0, 0.0, 0.4, 0.4), footprints.Pad("2", 1.0, 0.0, 0.4, 0.4)]
    theirs = [footprints.Pad("1", -1.5, 0.0, 0.4, 0.4), footprints.Pad("2", 1.5, 0.0, 0.4, 0.4)]
    assert not fab.lands(ours, theirs, 0, 0.0, 0.0)


def test_cpl_leaves_out_parts_not_fitted(board):
    refs = {r["Designator"] for r in fab.cpl_rows(board)}
    for p in board.circuit.parts:
        if p.tag in ("l_gnss_bias", "r_gnss_bias", "c_gnss_bias", "j_swd", "tp_gnd"):
            assert p.ref not in refs

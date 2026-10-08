"""PCB layout and JLC outputs (spec 21.8): the committed board matches the netlist and passes DRC."""

import json
import shutil

import pytest

from beacon_hw import fab, footprints, layout, parts, tag, tag_layout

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
def test_committed_board_has_no_drc_errors_or_warnings():
    errors, warnings = layout.drc()
    assert errors == []
    assert warnings == []


@needs_kicad
def test_rev_b_board_matches_the_netlist(board):
    assert layout.parity(board, layout.PCB_B) == []


@needs_kicad
def test_rev_b_board_has_no_drc_errors_or_warnings():
    errors, warnings = layout.drc(layout.PCB_B)
    assert errors == []
    assert warnings == []


def test_committed_board_is_where_tag_layout_places_it(board):
    assert layout.positions(board) == []


def test_committed_board_was_laid_out_from_the_current_input(board):
    assert layout.board_digest() == layout.input_digest(layout.layout_input(board))
    assert layout.freshness(board) == []


def _ref(board, tag_name: str) -> str:
    return next(p.ref for p in board.circuit.parts if p.tag == tag_name)


def _footprint_chunks(text: str) -> list[str]:
    """The board file split so that each footprint starts a chunk."""
    head, *rest = text.split("\n\t(footprint ")
    return [head] + ["\n\t(footprint " + c for c in rest]


def _edit_footprint(text: str, ref: str, old: str, new: str) -> str:
    """Replace the first `old` inside the footprint whose reference is `ref`."""
    chunks = _footprint_chunks(text)
    i = next(i for i, c in enumerate(chunks) if f'(property "Reference" "{ref}"' in c)
    assert old in chunks[i]
    chunks[i] = chunks[i].replace(old, new, 1)
    return "".join(chunks)


@pytest.fixture(scope="module")
def planted_board(board, tmp_path_factory):
    """A copy of the committed board whose R_ISET pad 1 claims GND instead of CHG_ISET."""
    out = tmp_path_factory.mktemp("planted") / "planted.kicad_pcb"
    src = layout.PCB.read_text()
    out.write_text(_edit_footprint(src, _ref(board, "r_iset"), '(net "CHG_ISET")', '(net "GND")'))
    shutil.copy(layout.PCB.with_suffix(".kicad_pro"), out.with_suffix(".kicad_pro"))
    return out


@pytest.fixture(scope="module")
def moved_board(board, tmp_path_factory):
    """A copy of the committed board with the LDO 0.5 mm right of where tag_layout places it."""
    out = tmp_path_factory.mktemp("moved") / "moved.kicad_pcb"
    x, y, rot = tag_layout.PLACEMENT["u_ldo"]
    src = layout.PCB.read_text()
    out.write_text(_edit_footprint(src, _ref(board, "u_ldo"), f"(at {x} {y} {rot})", f"(at {x + 0.5} {y} {rot})"))
    shutil.copy(layout.PCB.with_suffix(".kicad_pro"), out.with_suffix(".kicad_pro"))
    return out


def test_positions_catch_a_moved_footprint(board, moved_board):
    problems = layout.positions(board, moved_board)
    assert len(problems) == 1
    assert problems[0].startswith(f"{_ref(board, 'u_ldo')}: PCB at")


def test_freshness_catches_a_placement_changed_without_a_layout(board, monkeypatch):
    x, y, rot = tag_layout.PLACEMENT["r_led"]
    monkeypatch.setitem(tag_layout.PLACEMENT, "r_led", (x + 1.0, y, rot))
    assert layout.freshness(board) != []


def test_input_digest_ignores_machine_specific_paths(board):
    inp = layout.layout_input(board)
    moved = json.loads(json.dumps(inp))
    moved["footprint_root"] = "/elsewhere/footprints"
    for part in moved["parts"]:
        part["lib_dir"] = "/elsewhere/" + part["fp_name"]
    assert layout.input_digest(moved) == layout.input_digest(inp)


def test_cpl_reads_positions_from_the_board(board, moved_board):
    ref = _ref(board, "u_ldo")
    x, _, _ = tag_layout.PLACEMENT["u_ldo"]
    row = next(r for r in fab.cpl_rows(board, moved_board) if r["Designator"] == ref)
    assert float(row["Mid X"]) == pytest.approx(x + 0.5, abs=0.01)


def test_parity_catches_a_pad_on_the_wrong_net(board, planted_board):
    problems = layout.parity(board, planted_board)
    assert len(problems) == 1
    assert "PCB net 'GND', netlist net 'CHG_ISET'" in problems[0]


@needs_kicad
def test_drc_catches_a_pad_on_the_wrong_net(planted_board):
    errors, _ = layout.drc(planted_board)
    assert any(e.startswith("shorting_items:") and "CHG_ISET" in e and "GND" in e for e in errors)
    # Only the planted fault: the project's rules travelled with the copy.
    assert all("CHG_ISET" in e or "R2" in e for e in errors)
    assert errors


@needs_kicad
def test_drc_catches_a_track_thinner_than_the_signal_class(tmp_path):
    src = layout.PCB.read_text()
    signal = f"(width {tag_layout.RULES['track_mm']})"
    assert signal in src
    thin = tmp_path / "thin.kicad_pcb"
    thin.write_text(src.replace(signal, "(width 0.095)", 1))
    shutil.copy(layout.PCB.with_suffix(".kicad_pro"), thin.with_suffix(".kicad_pro"))
    errors, _ = layout.drc(thin)
    assert any(e.startswith("track_width:") for e in errors)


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


def test_rev_b_cpl_places_every_assembled_part_on_the_top(board):
    fitted = {p.ref for p in board.circuit.parts if parts.bom_state(p) == "fit"}
    assert {r["Designator"] for r in fab.cpl_rows(board, layout.PCB_B)} == fitted
    assert fab.bottom_parts(board, layout.PCB_B) == []


def test_bottom_parts_catches_an_assembled_part_flipped(board, tmp_path):
    ref = _ref(board, "u_ldo")
    flipped = tmp_path / "flipped.kicad_pcb"
    flipped.write_text(_edit_footprint(layout.PCB_B.read_text(), ref, '(layer "F.Cu")', '(layer "B.Cu")'))
    assert fab.bottom_parts(board, flipped) == [f"{ref}: assembled but on the bottom"]

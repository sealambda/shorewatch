"""Enclosure checks (spec 23, ADR 0084): the shells are valid solids, nothing inside them collides, and the
sealed tag floats lid up, alone and with a mount left on its socket."""

import functools
import xml.etree.ElementTree as ET

import pytest
from build123d import Box, Pos

from beacon_hw import drawing, enclosure


@functools.cache
def _tag():
    return enclosure.build()


def test_shells_are_valid_solids():
    t = _tag()
    assert t.base.is_valid and t.lid.is_valid
    assert t.base.volume > 0 and t.lid.volume > 0


def test_nothing_collides():
    assert enclosure.interference(_tag()) == []


def test_a_planted_collision_is_caught():
    t = _tag()
    bb = t.base.bounding_box()
    centre = ((bb.min.X + bb.max.X) / 2, (bb.min.Y + bb.max.Y) / 2, 0.5)
    stray = enclosure.Item("stray", Pos(*centre) * Box(4, 4, 1))  # inside the floor
    found = enclosure.interference(enclosure.Tag(t.base, t.lid, t.outer, [stray]))
    assert any("stray overlaps the base" in f for f in found)


@pytest.mark.parametrize("mount", [False, True])
def test_floats_lid_up(mount):
    extra = enclosure.load()["parts"]["mount_left_on"]["mass"] if mount else 0.0
    r = enclosure.float_check(_tag(), extra=extra)
    assert r["floats"] and r["reserve"] >= 0.1, r  # E2, with margin for the model's estimates
    assert r["lid_tilt_deg"] <= 45, r


def test_a_part_moved_onto_the_board_is_caught():
    t = _tag()
    button = next(i for i in t.items if i.name == "button")
    board = next(i for i in t.items if i.name == "board")
    dx = board.solid.center().X - button.solid.center().X  # the button's axis over the board
    moved = [enclosure.Item("button", Pos(dx, 0, 0) * button.solid), board]
    found = enclosure.interference(enclosure.Tag(t.base, t.lid, t.outer, moved))
    assert any("button overlaps board" in f for f in found), found


def test_parts_closer_than_the_gap_are_caught():
    a = enclosure.Item("a", Pos(0, 0, 0) * Box(2, 2, 2))
    b = enclosure.Item("b", Pos(2.3, 0, 0) * Box(2, 2, 2))  # 0.3 mm apart
    t = _tag()
    found = enclosure.interference(enclosure.Tag(t.base, t.lid, t.outer, [a, b]), gap=0.5)
    assert any("a is 0.30 mm from b" in f for f in found), found


def test_socket_and_strap_bars_stay_outside_the_seal():
    t = _tag()
    assert t.report["seal_wall_mm"] >= 1.5, t.report  # spec 23.2's local wall minimum: no leak path into the cavity
    assert t.report["socket_depth_mm"] >= enclosure.load()["parts"]["socket"]["screw_reach"], t.report


def test_bottom_is_flat():
    assert abs(_tag().base.bounding_box().min.Z) < 1e-6  # nothing hangs below the outer bottom


def test_drawing_is_an_svg_with_every_view():
    svg = drawing.build(_tag())
    ET.fromstring(svg)  # well-formed
    for label in ("BOTTOM", "FRONT", "TOP", "END", "SECTION A–A", "SECTION B–B", "DETAIL C", "DETAIL D"):
        assert label in svg, label


def test_assembly_puts_kicads_board_where_the_model_does():
    """tag-assembly.step (ADR 0084): KiCad's own board lands on the model's board, outline and height alike."""
    board = next(c for c in enclosure.assembly(_tag()).children if c.label == "board")
    pcb = next(c for c in board.children if c.label.endswith("_PCB")).moved(board.location).bounding_box()
    ref = next(i for i in _tag().items if i.name == "board").solid.bounding_box()
    # KiCad's body leaves out the outer copper and mask (1.51 of 1.6 mm), so its top is not compared.
    assert (pcb.min - ref.min).length < 0.01, (pcb, ref)
    assert abs(pcb.max.X - ref.max.X) < 0.01 and abs(pcb.max.Y - ref.max.Y) < 0.01, (pcb, ref)

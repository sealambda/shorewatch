import shutil

import pytest

from beacon_hw import images, sexp

needs_kicad = pytest.mark.skipif(shutil.which("kicad-cli") is None, reason="kicad-cli not installed (spec 4)")
# Tests stay offline: the models are fetched once by `just hw-images` and never committed (ADR 0133), so CI lacks them.
needs_models = pytest.mark.skipif(
    not (images.CACHE / "rak4630" / "3D_RAK4630.stp").exists()
    or not all((images.CACHE / lcsc / "clean.step").exists() for lcsc, _ in images.LCSC.values()),
    reason="3D models not fetched into hw/.cache/3d (run just hw-images once)",
)

STEP = """DATA;
#1 = CARTESIAN_POINT ( '', ( 0., 0., 0. ) ) ;
#2 = CARTESIAN_POINT ( '', ( 1., 1., 1. ) ) ;
#3 = CARTESIAN_POINT ( '', ( 0., 0., 2.2 ) ) ;
#4 = CARTESIAN_POINT ( '', ( 0.5, 1.E-1, 2.2 ) ) ;
#5 = CLOSED_SHELL ( '', ( #1, #2 ) ) ;
#6 = CLOSED_SHELL ( '', ( #3, #4 ) ) ;
#7 = MANIFOLD_SOLID_BREP ( 'body', #5 ) ;
#8 = MANIFOLD_SOLID_BREP ( 'logo', #6 ) ;
#9 = ADVANCED_BREP_SHAPE_REPRESENTATION ( 'part', ( #7, #8, #10 ), #11 ) ;
ENDSEC;
"""


def test_strip_flat_drops_only_the_flat_solid():
    out = images.strip_flat(STEP)
    assert "'part', (#7, #10), #11" in out
    assert "#8 = MANIFOLD_SOLID_BREP" in out  # left as an orphan; only the representation forgets it


@needs_kicad
@needs_models
def test_board_copy_gives_every_modelless_part_a_model(tmp_path, monkeypatch):
    monkeypatch.setattr(images, "WORK", tmp_path)
    root = sexp.parse(images.board_copy().read_text())
    for fp in sexp.find_all(root, "footprint"):
        name = str(fp[1]).split(":")[-1]
        models = [str(m[1]) for m in sexp.find_all(fp, "model")]
        assert all(images._resolves(m) for m in models), name
        if name in images.MODELS:
            assert models, name


def test_paste_places_pads_like_kicad():
    from beacon_hw import board3d

    b = board3d.read()
    assert (b.x0, b.y1) == (0, 0)  # the outline's top-left corner, wherever the board sits on KiCad's page
    assert b.corner == 1.0  # read from the outline's rounded rectangle
    pads = images.paste()
    assert len(pads) > 100
    assert all(b.x0 < p["x"] < b.x1 and b.y0 < p["y"] < b.y1 for p in pads)
    # C8 sits at (159.25, 89.15) turned 90, the outline's corner at (130, 84.4): its pad 1, at (-0.48, 0) in the
    # footprint, lands 0.48 mm below the part's origin on the page, at y = -(4.75 + 0.48).
    assert any(abs(p["x"] - 29.25) < 1e-6 and abs(p["y"] + 5.23) < 1e-6 and p["angle"] == 90 for p in pads)


def test_stamp_changes_with_any_input(monkeypatch, tmp_path):
    files = [tmp_path / "hw" / f"in{i}" for i in range(2)]
    files[0].parent.mkdir()
    for f in files:
        f.write_text("x")
    monkeypatch.setattr(images.env, "HW_DIR", tmp_path / "hw")
    monkeypatch.setattr(images, "INPUTS", files)
    before = images.stamp()
    assert before == images.stamp() and before.endswith("  hw/in1\n")
    files[1].write_text("y")
    assert images.stamp() != before


def _luma(c):
    return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]


def test_traces_show_through_coloured_ink_and_barely_through_black():
    for mask in ("Green", "Red", "Blue", "Purple"):  # dark inks: the copper under them is markedly lighter
        p = images.palette(mask)
        assert _luma(p["over_copper"]) > 1.5 * _luma(p["over_laminate"]), mask
    for mask in ("Yellow", "White"):  # bright inks: the copper shifts the hue, towards orange or pink
        p = images.palette(mask)
        assert p["over_copper"][0] / p["over_copper"][1] > 1.02 * p["over_laminate"][0] / p["over_laminate"][1], mask
    black = images.palette("Black")
    assert 0 < _luma(black["over_copper"]) - _luma(black["over_laminate"]) < 0.03
    assert images.palette("White")["silk"] < images.palette("White")["over_laminate"]  # black legend on white ink
    assert images.palette("Green")["silk"] > images.palette("Green")["over_copper"]


def test_mask_colour_comes_from_the_stackup(tmp_path):
    assert images.mask_colour() == "Green"  # rev B's stack-up names no colour yet
    text = images.board3d.PCB.read_text()
    marker = '(type "Top Solder Mask")'
    assert text.count(marker) == 1
    for colour, expected in (("Blue", "Blue"), ("Chartreuse", "Green")):
        pcb = tmp_path / f"{colour}.kicad_pcb"
        pcb.write_text(text.replace(marker, f'{marker}\n\t\t\t\t(color "{colour}")'))
        assert images.mask_colour(pcb) == expected


def test_vias_are_tented_rings_with_dark_plugs():
    b = images.board3d.read()
    vias = images.vias()
    assert len(vias) > 100
    assert all(b.x0 < v["x"] < b.x1 and b.y0 < v["y"] < b.y1 and v["drill"] < v["size"] for v in vias)
    assert all(v["drill"] <= 0.4 for v in vias)  # JLC tents holes up to 0.4 mm reliably (pcb-via-covering)
    for mask in images.MASKS:
        p = images.palette(mask)
        assert _luma(p["via_hole"]) < _luma(p["over_laminate"]) <= _luma(p["via_ring"]) + 0.2, mask

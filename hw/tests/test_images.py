import pytest

from beacon_hw import __main__, images, sexp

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


def test_board_references_every_fetched_model():
    root = sexp.parse(images.board3d.PCB.read_text())
    seen = set()
    for fp in sexp.find_all(root, "footprint"):
        name = str(fp[1]).split(":")[-1]
        if name in images.MODELS:
            assert [str(m[1]) for m in sexp.find_all(fp, "model")] == [images.model_ref(name)], (
                f"{name}: run just hw-models"
            )
            seen.add(name)
    assert seen == set(images.MODELS)


def test_with_models_replaces_or_adds_one_model():
    model = '\t\t(model "a.step"\n\t\t\t(offset\n\t\t\t\t(xyz 0 0 0)\n\t\t\t)\n\t\t)'
    board = (
        '(kicad_pcb\n\t(footprint "lib:A"\n\t\t(layer "F.Cu")\n' + model.replace("a.step", "old.step") + "\n\t)\n"
        '\t(footprint "lib:B"\n\t\t(layer "F.Cu")\n\t)\n\t(footprint "lib:C"\n\t\t(layer "F.Cu")\n'
        + model
        + "\n\t)\n)\n"
    )
    out = images.with_models(board, {"A": model, "B": model.replace("a.step", "b.step")})
    assert out.count("(model ") == 3 and "old.step" not in out
    assert '(footprint "lib:B"\n\t\t(layer "F.Cu")\n\t\t(model "b.step"' in out
    assert out.endswith(model + "\n\t)\n)\n")  # C untouched
    assert images.with_models(out, {"A": model}) == out


def test_paste_places_pads_like_kicad():
    from beacon_hw import board3d

    b = board3d.read()
    assert (b.x0, b.y1) == (0, 0)  # the outline's top-left corner, wherever the board sits on KiCad's page
    assert b.corner == 2.755  # read from the outline's rounded rectangle
    pads = images.paste()
    assert len(pads) > 100
    assert all(b.x0 < p["x"] < b.x1 and b.y0 < p["y"] < b.y1 for p in pads)
    # C8 sits at (154.25, 79.75) turned 90, the outline's corner at (125, 75): its pad 1, at (-0.48, 0) in the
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


@pytest.mark.parametrize(
    ("version", "ok"), [("5.2.9", False), ("5.3.0", True), ("5.3.1", True), ("5.10.0", True), ("", False)]
)
def test_blender_is_a_minimum(tmp_path, monkeypatch, version, ok):
    exe = tmp_path / "blender"
    exe.write_text(f"#!/bin/sh\necho '{version and 'Blender ' + version}'\n")
    exe.chmod(0o755)
    monkeypatch.setenv("BEACON_BLENDER", str(exe))
    assert __main__._blender_ok() is ok


@pytest.mark.parametrize(
    ("version", "ok"),
    [
        ("10.0.7", False),
        ("10.0.8", True),
        ("10.0.10", True),
        ("10.0.9~ubuntu24.04.1", True),
        ("11.0.0", True),
        ("", False),
    ],
)
def test_kicad_is_a_minimum(tmp_path, monkeypatch, version, ok):
    exe = tmp_path / "kicad-cli"
    exe.write_text(f"#!/bin/sh\necho '{version}'\n")
    exe.chmod(0o755)
    monkeypatch.setenv("PATH", str(tmp_path), prepend=":")
    assert (__main__.cmd_tools() == 0) is ok

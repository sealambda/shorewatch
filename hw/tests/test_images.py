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
    pads = images.paste()
    assert len(pads) > 100
    assert all(b.x0 < p["x"] < b.x1 and b.y0 < p["y"] < b.y1 for p in pads)
    # C14 sits at (17.5, 33) turned -90: its pad 1, at (-0.48, 0) in the footprint, lands at y = -(33 - 0.48).
    assert any(abs(p["x"] - 17.5) < 1e-6 and abs(p["y"] + 32.52) < 1e-6 and p["angle"] == 270 for p in pads)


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

"""Rev B's board and JLC outputs (spec 21.8, 21.9): the board matches the netlist and passes DRC."""

import json
import re
import shutil

import pytest

from beacon_hw import board3d, checks, env, export, fab, footprints, layout, parts, sexp, tag

needs_kicad = pytest.mark.skipif(shutil.which("kicad-cli") is None, reason="kicad-cli not installed (spec 4)")


@pytest.fixture(scope="module")
def board() -> tag.Board:
    return tag.build()


def test_rf_feed_width_is_50_ohm_on_the_jlc_stackup():
    z0 = layout.microstrip_z0(layout.RF_TRACK_MM, layout.PREPREG_MM, layout.PREPREG_ER, layout.OUTER_CU_MM)
    assert z0 == pytest.approx(50.0, abs=1.0)


@needs_kicad
def test_committed_board_matches_the_netlist(board):
    assert layout.parity(board) == []


def test_committed_board_has_its_decoupling_near_its_pins(board):
    assert layout.decoupling(board) == []


def test_decoupling_is_measured_to_the_named_pin(board, monkeypatch):
    """The flash's capacitor named for the IMU's VDD_IO, on the same rail across the board."""
    flash_cap = next(p for p in board.circuit.parts if p.tag == "c_flash")
    imu = next(p for p in board.circuit.parts if p.tag == "u_imu")
    monkeypatch.setattr(flash_cap, "serves", imu[5], raising=False)
    assert any(p.startswith(f"{flash_cap.ref} (c_flash) is ") for p in layout.decoupling(board))


def test_committed_board_keeps_its_capacitors_off_the_edges(board):
    assert layout.edges(board) == []


def test_a_capacitor_by_a_rail_edge_is_caught(board, monkeypatch):
    """C1 sits 2.9 mm from the top edge, inside the rail rule's 3.2 mm: only its accepted entry lets it pass."""
    monkeypatch.setattr(layout, "EDGE_ACCEPTED", {})
    assert any(p.startswith("C1 is 2.89 mm from a rail edge") for p in layout.edges(board))


def test_accepted_entries_are_bounded_both_ways(board, monkeypatch):
    """An accepted part that drifts past its bound fails, and so does an entry its part no longer needs."""
    monkeypatch.setattr(layout, "EDGE_ACCEPTED", {**layout.EDGE_ACCEPTED, "C1": (3.0, ""), "C2": (1.0, "")})
    found = layout.edges(board)
    assert "C1 is 2.89 mm from an edge, nearer than accepted (3.0 mm)" in found
    assert "C2 now meets the edge rules: drop it from EDGE_ACCEPTED" in found
    monkeypatch.setattr(layout, "DECOUPLING_ACCEPTED", {**layout.DECOUPLING_ACCEPTED, "C1": (1.2, ""), "C2": (2, "")})
    found = layout.decoupling(board)
    assert "C1 (c_chg_in) is 1.56 mm from U1.13 IN, farther than accepted (1.2 mm)" in found
    assert any(p.startswith("C2 (") and p.endswith("drop it from DECOUPLING_ACCEPTED") for p in found)


def test_a_battery_fed_capacitor_near_an_edge_is_caught(board, monkeypatch):
    """C2 (VSYS) is 3.5 mm from the right edge: a 4 mm rule catches it, a 3.2 mm rail rule does not."""
    monkeypatch.setattr(layout, "BATTERY_EDGE_MM", 4.0)
    assert [p for p in layout.edges(board) if p.startswith("C2 ")] == ["C2 is battery-fed and 3.53 mm from an edge"]


def test_docs_state_the_board_size():
    """README, spec 21 and the schematic's notes give the outline; the review sheet has the rest of the board's numbers."""
    b = board3d.read()
    size = f"{b.x1 - b.x0:g} × {b.y1 - b.y0:g} mm"
    root = env.HW_DIR.parent
    for doc in ("README.md", "docs/spec/21-custom-boards.md", "hw/beacon_hw/schematic_layout.py"):
        assert size in (root / doc).read_text(), (doc, size)


@needs_kicad
def test_committed_board_has_no_drc_errors_or_warnings():
    errors, warnings = layout.drc()
    assert errors == []
    assert warnings == []


def test_planes_become_power_layers_for_freerouting(tmp_path):
    dsn = tmp_path / "board.dsn"
    dsn.write_text("(layer In1.Cu\n      (type signal)\n(layer In2.Cu\n      (type signal)\n(layer F.Cu (type signal)")
    layout._planes_as_power(dsn)
    text = dsn.read_text()
    assert text.count("(type power)") == 2
    assert "(layer F.Cu (type signal)" in text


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
    _copy_rules(out)
    return out


def _at(x: float, y: float, rot: float) -> str:
    """A footprint's `(at ...)` as KiCad writes it: no trailing zeros, no zero angle."""
    return f"(at {x:g} {y:g}" + (f" {rot:g})" if rot else ")")


def test_cpl_reads_positions_from_the_board(board, tmp_path):
    ref = _ref(board, "u_ldo")
    x, y, rot = layout.pcb_footprints()[ref]
    moved = tmp_path / "moved.kicad_pcb"
    moved.write_text(_edit_footprint(layout.PCB.read_text(), ref, _at(x, y, rot), _at(x + 0.5, y, rot)))
    row = next(r for r in fab.cpl_rows(board, moved) if r["Designator"] == ref)
    before = next(r for r in fab.cpl_rows(board) if r["Designator"] == ref)
    assert float(row["Mid X"]) == pytest.approx(float(before["Mid X"]) + 0.5, abs=0.01)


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
    signal = "(width 0.127)"  # the signal class (spec 21.8)
    assert signal in src
    thin = tmp_path / "thin.kicad_pcb"
    thin.write_text(src.replace(signal, "(width 0.095)", 1))
    _copy_rules(thin)
    errors, _ = layout.drc(thin)
    assert any(e.startswith("track_width:") for e in errors)


@pytest.mark.parametrize("keep", [".kicad_pro", ".kicad_dru", None])
def test_drc_refuses_a_board_without_its_rules(tmp_path, keep):
    lone = tmp_path / "lone.kicad_pcb"
    shutil.copy(layout.PCB, lone)
    if keep:
        shutil.copy(layout.PCB.with_suffix(keep), lone.with_suffix(keep))
    with pytest.raises(FileNotFoundError):
        layout.drc(lone)


# JLCPCB's multilayer capabilities (jlcpcb.com/capabilities/pcb-capabilities, read 2026-11-15; spec 21.8): the
# Board Setup minimums may be stricter, never looser.
JLC_MIN = {
    "min_clearance": 0.09,
    "min_track_width": 0.09,
    "min_through_hole_diameter": 0.15,
    "min_via_diameter": 0.25,
    "min_via_annular_width": 0.15,  # PTH pads; KiCad applies one ring minimum to vias and pads
    "min_hole_clearance": 0.28,
    "min_hole_to_hole": 0.2,
    "min_copper_edge_clearance": 0.4,  # V-cut rails
    "min_text_height": 1.0,
    "min_text_thickness": 0.15,
}


def test_board_setup_is_not_looser_than_jlc():
    rules = json.loads(layout.PCB.with_suffix(".kicad_pro").read_text())["board"]["design_settings"]["rules"]
    looser = {k: (rules[k], v) for k, v in JLC_MIN.items() if rules[k] < v}
    assert looser == {}
    web = re.search(r"\(solder_mask_min_width ([\d.]+)\)", layout.PCB.read_text())
    assert web and float(web[1]) >= 0.13  # black and white mask; 0.10 for green


def test_every_smd_pad_meets_jlc_minimum():
    """JLC's smallest SMD pad is 0.25 x 0.25 mm; DRC has no rule for it."""
    sizes = re.findall(r"\(pad \"[^\"]*\" smd \w+\s*\(at [^)]*\)\s*\(size ([\d.]+) ([\d.]+)\)", layout.PCB.read_text())
    assert sizes
    assert min(min(float(w), float(h)) for w, h in sizes) >= 0.25


def _copy_rules(pcb):
    for suffix in (".kicad_pro", ".kicad_dru"):
        shutil.copy(layout.PCB.with_suffix(suffix), pcb.with_suffix(suffix))


def _plant_silk_near_a_pad(text: str) -> str:
    """A J1 silkscreen line 0.075 mm from pad 1 (1.7 mm square at the footprint origin)."""
    line = '(fp_line (start 0 0.925) (end 1 0.925) (stroke (width 0.15) (type solid)) (layer "F.SilkS"))\n\t\t'
    return _edit_footprint(text, "J1", '(pad "1" thru_hole', line + '(pad "1" thru_hole')


def _plant_wider_hole(text: str) -> str:
    """J1 pad 2's drill at 1.52 mm. The pad has no ring on the inner layers and the planes stand 0.70 mm off its
    0.7 mm hole, so the hole comes 0.29 mm from them: past the 0.28 mm board rule, inside 0.3 mm (the ring also
    drops under 0.15 mm, a second violation the test ignores)."""
    return _edit_footprint(
        text,
        "J1",
        "(at 3.7 0 180)\n\t\t\t(size 1.7 1.7)\n\t\t\t(drill 0.7)",
        "(at 3.7 0 180)\n\t\t\t(size 1.7 1.7)\n\t\t\t(drill 1.52)",
    )


PLANTED = {  # rule in tag-rev-b.kicad_dru -> a copy of the board that breaks only it
    "NPTH hole": lambda t: t.replace("(drill 0.9906)", "(drill 0.45)", 1),  # a Tag-Connect leg, NPTH
    "pad hole to hole": lambda t: _edit_footprint(t, "J1", "(at 3.7 0 180)", "(at 1.1 0 180)"),  # holes 0.4 mm apart
    "inner PTH hole to copper": _plant_wider_hole,
    "silk to pad": _plant_silk_near_a_pad,
}


@needs_kicad
@pytest.mark.parametrize("rule", PLANTED)
def test_each_custom_rule_catches_its_planted_fault(tmp_path, rule):
    """kicad-cli drops a unitless rule, or a malformed .kicad_dru, without a word: prove each rule still runs."""
    assert f'(rule "{rule}"' in layout.PCB.with_suffix(".kicad_dru").read_text()
    planted = tmp_path / "planted.kicad_pcb"
    planted.write_text(PLANTED[rule](layout.PCB.read_text()))
    _copy_rules(planted)
    errors, warnings = layout.drc(planted)
    assert any(f"rule '{rule}'" in v for v in errors + warnings), errors + warnings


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


def test_renumber_turns_a_swapped_part_the_right_way_round():
    # Ours: pad 1 = cathode on the left. JLC's: the same copper, but its pad 1 is the anode (right).
    ours = [footprints.Pad("1", -0.8, 0.0, 0.8, 0.8), footprints.Pad("2", 0.8, 0.0, 0.8, 0.8)]
    theirs = [footprints.Pad("1", 0.8, 0.0, 0.8, 0.8), footprints.Pad("2", -0.8, 0.0, 0.8, 0.8)]
    # Matching by number alone turns it round: placed reversed (validation F-002).
    assert fab.fit(ours, theirs)[0] == 180
    assert fab.fit(ours, fab.renumber(theirs, {"1": "2", "2": "1"}))[0] == 0


def test_fit_matches_the_ufl_ground_pads_as_a_set():
    # Pad centres of KiCad's U.FL_Hirose_U.FL-R-SMT-1_Vertical and of C88374's EasyEDA footprint.
    ours = [
        footprints.Pad("1", -1.525, 0.0, 1.05, 1.0),
        footprints.Pad("2", 0.0, -1.475, 2.2, 1.05),
        footprints.Pad("2", 0.0, 1.475, 2.2, 1.05),
    ]
    theirs = [
        footprints.Pad("3", 1.47, -0.76, 1.05, 2.2),
        footprints.Pad("2", -1.47, -0.76, 1.05, 2.2),
        footprints.Pad("1", 0.0, 0.76, 1.0, 1.05),
    ]
    theirs = fab.renumber(theirs, parts.load("ufl").extra["jlc_pads"])
    theta, dx, dy, err = fab.fit(ours, theirs)
    # Keeping one ground pad per number gave 180 degrees and 1.6 mm off: placed 90 degrees wrong.
    assert theta == 270
    assert (dx, dy) == pytest.approx((-0.76, 0.0), abs=0.01)
    assert err < 0.01
    assert fab.lands(ours, theirs, theta, dx, dy)


def test_the_led_table_maps_jlc_pads():
    assert parts.load("led_red").extra["jlc_pads"] == {"1": "2", "2": "1"}


def test_lands_rejects_pads_that_miss():
    ours = [footprints.Pad("1", -1.0, 0.0, 0.4, 0.4), footprints.Pad("2", 1.0, 0.0, 0.4, 0.4)]
    theirs = [footprints.Pad("1", -1.5, 0.0, 0.4, 0.4), footprints.Pad("2", 1.5, 0.0, 0.4, 0.4)]
    assert not fab.lands(ours, theirs, 0, 0.0, 0.0)


def test_lands_checks_the_mounting_tabs():
    # J2's land, and two EasyEDA footprints for it: XUNPU C3029440, and hanxia C22461285 with pins 1 and 2 swapped.
    ours = footprints.copper_pads(checks.footprint_path(parts.load("jst_ph2").footprint))
    xunpu = [("1", -1.0, -2.85), ("2", 1.0, -2.85), ("3", -3.35, 2.85), ("4", 3.35, 2.85)]
    hanxia = [("1", 1.0, -2.95), ("2", -1.0, -2.95), ("3", -3.41, 2.95), ("4", 3.41, 2.95)]
    for pads, ok in ((xunpu, True), (hanxia, False)):
        theirs = [footprints.Pad(n, x, y, 1.0, 3.5) for n, x, y in pads]
        theta, dx, dy, err = fab.fit(ours, theirs)
        assert err < 0.01  # the numbered pads fit either way: only the tabs tell them apart
        assert fab.lands(ours, theirs, theta, dx, dy) is ok


HAND = ("u_gnss", "j_gnss_antenna", "bz_buzzer", "j_battery")  # soldered by hand (spec 21.6)


def test_parts_soldered_by_hand_stay_out_of_the_jlc_order(board):
    hand = {p.ref for p in board.circuit.parts if parts.bom_state(p) == "hand"}
    assert hand == {_ref(board, t) for t in HAND}
    assert not hand & {r["Designator"] for r in fab.cpl_rows(board)}
    assert not hand & {ref for r in export.bom_rows(board) for ref in r["Designator"].split(",")}


def test_a_part_too_weak_for_jlc_reflow_is_caught(board, monkeypatch):
    monkeypatch.setattr(fab, "REFLOW_PEAK_C", 261)  # one degree above what the charger allows
    assert any(p.startswith(f"{_ref(board, 'u_charger')} BQ24073RGTR: rated for a 260 C") for p in fab.problems(board))


def test_parts_without_a_published_reflow_limit_are_listed(board):
    unknown = " ".join(fab.reflow_unknown(board))
    assert "B39162B4300F210" in unknown and "RAK4630" in unknown
    assert "MAX-M10S" not in unknown and "BQ24073" not in unknown


def test_cpl_leaves_out_parts_not_fitted(board):
    refs = {r["Designator"] for r in fab.cpl_rows(board)}
    for p in board.circuit.parts:
        if p.tag in ("l_gnss_bias", "r_gnss_bias", "c_gnss_bias", "j_swd", "tp_gnd"):
            assert p.ref not in refs


def test_cpl_places_every_assembled_part_on_the_top(board):
    fitted = {p.ref for p in board.circuit.parts if parts.bom_state(p) == "fit"}
    assert {r["Designator"] for r in fab.cpl_rows(board)} == fitted
    assert fab.bottom_parts(board) == []


def test_bottom_parts_catches_an_assembled_part_flipped(board, tmp_path):
    ref = _ref(board, "u_ldo")
    flipped = tmp_path / "flipped.kicad_pcb"
    flipped.write_text(_edit_footprint(layout.PCB.read_text(), ref, '(layer "F.Cu")', '(layer "B.Cu")'))
    assert fab.bottom_parts(board, flipped) == [f"{ref}: assembled but on the bottom"]


def test_gerber_copy_drops_paste_only_on_parts_jlc_leaves_empty(board, tmp_path):
    root = sexp.parse(fab.without_unplaced_paste(board, layout.PCB, tmp_path / "plot.kicad_pcb").read_text())
    pasted = {}
    for fp in sexp.find_all(root, "footprint"):
        ref = next(str(p[2]) for p in sexp.find_all(fp, "property") if p[1] == "Reference")
        dnp = "dnp" in (sexp.find(fp, "attr") or [])[1:]
        pasted[ref] = (dnp, any("F.Paste" in (sexp.find(pad, "layers") or []) for pad in sexp.find_all(fp, "pad")))
    assert pasted["L1"] == (True, False)  # the unfitted bias-T inductor
    assert pasted["U6"] == (False, True)
    assert not any(has for dnp, has in pasted.values() if dnp)
    assert not any(pasted[_ref(board, t)][1] for t in HAND)
    assert all(pasted[r["Designator"]][1] for r in fab.cpl_rows(board))


def test_stitching_distance_runs_along_the_copper_not_across_a_gap():
    import numpy as np

    g = 0.1
    mask = np.zeros((40, 40), bool)
    mask[0:5, :] = mask[:, 35:40] = mask[35:40, :] = True  # a U: top arm, right side, bottom arm
    seeds = np.zeros_like(mask)
    seeds[2, 0] = True  # a via at the top arm's free end
    d = layout.geodesic(mask, seeds, g)
    # The bottom arm's free end is 3.5 mm straight down, but about 10 mm round the U.
    assert d[37, 0] == pytest.approx(10.1, abs=0.3)
    assert np.isinf(d[20, 10])  # not copper


def test_a_via_in_a_solder_pad_is_caught(tmp_path):
    assert layout.vias_in_pads() == []
    o = layout._pcb_pad_outlines(layout.PCB)[("U3", "35")][0]
    x, y = sum(p[0] for p in o) / 4, sum(p[1] for p in o) / 4 + 0.6  # just inside the pad's end, as F-067's was
    via = f'(via (at {x} {y}) (size 0.6) (drill 0.3) (layers "F.Cu" "B.Cu") (net "GND"))'
    pcb = tmp_path / "planted.kicad_pcb"
    pcb.write_text(layout.PCB.read_text().rstrip().removesuffix(")") + via + ")")
    assert [p.split(":")[0] for p in layout.vias_in_pads(pcb)] == ["U3.35"]


def _drop_gnd_vias(text: str, near: tuple[float, float], radius: float) -> str:
    def far(m):
        x, y = map(float, re.search(r"\(at ([-\d.]+) ([-\d.]+)\)", m[0]).groups())
        return '(net "GND")' not in m[0] or (x - near[0]) ** 2 + (y - near[1]) ** 2 > radius**2

    return re.sub(r"\n\t\(via\b.*?\n\t\)", lambda m: m[0] if far(m) else "", text, flags=re.S)


def test_stitching_catches_vias_removed_from_a_corner():
    # On the saved fills, so no kicad-cli: removing the GND vias in the bottom-right corner leaves pour far from one.
    text = layout.PCB.read_text()

    def beyond(t):
        return sum(p["beyond"] for p in layout.stitch_report(t) if p["layer"] == "F.Cu")

    x0, y0 = board3d.read().origin
    assert beyond(_drop_gnd_vias(text, (x0 + 36.0, y0 + 31.6), 6.0)) > beyond(text) + 20


def test_stitching_map_is_drawn_and_leaves_the_report_alone(tmp_path):
    text = layout.PCB.read_text()
    png = tmp_path / "out" / "stitching.png"
    assert layout.stitch_report(text, png) == layout.stitch_report(text)
    assert png.read_bytes()[:8] == b"\x89PNG\r\n\x1a\n"


@needs_kicad
def test_refill_rebuilds_the_outer_ground_fills(tmp_path):
    # kicad-cli fails quietly elsewhere (spec 21.8): a copy stripped of its fills must come back filled.
    bare = tmp_path / layout.PCB.name
    bare.write_text(re.sub(r"\n\t\t\(filled_polygon\b.*?\n\t\t\)", "", layout.PCB.read_text(), flags=re.S))
    _copy_rules(bare)
    assert layout.stitch_report(bare.read_text()) == []
    assert {p["layer"] for p in layout.stitch_report(layout.refilled(bare)) if p["area"] > 500} == {"F.Cu", "B.Cu"}

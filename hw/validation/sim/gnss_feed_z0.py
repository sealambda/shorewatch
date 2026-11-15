# /// script
# requires-python = ">=3.12,<3.13"
# dependencies = ["emerge==2.8.9"]
# ///
"""GNSS RF feed impedance with the EMerge field solver (PCB_VALIDATION_PLAN 5.2, ADR 0132).

The feed (spec 21.8): 0.36 mm on F.Cu over the In1 plane, prepreg 0.2104 mm, Er 4.4
(JLC04161H-7628), the narrowest and widest gap to the top pour read from the board
(`layout_checks.rf_feed`, as out/layout.md reports them). A port-mode solve of a short extruded
cross-section at 1575.42 MHz gives Z0 and the effective permittivity.

EMerge's Z0 depends on its definition (power-voltage PV, power-current PI); on this mesh the
two bracket the true value, so the report gives both. Self-checks before any result:
- microstrip, zero thickness: Hammerstad-Jensen lies inside [PV, PI] and the effective
  permittivity matches it within 0.5 %;
- microstrip, 35 µm: Hammerstad-Jensen with its own thickness correction lies inside
  [PV, PI] widened by 1 %;
- every case: refining the mesh one step moves PV and PI by under 0.5 Ohm.

Model limits: the top pour reaches the box walls, which are ground, so the GCPW cases assume
the pour is stitched to In1 near the feed; the report counts the GND vias within 1 mm that do
it. The microstrip cases are the other bound. Mask values are assumptions, not JLC's.

    uv run --script hw/validation/sim/gnss_feed_z0.py   (just hw-em)
"""

import math
import sys
from pathlib import Path

import emerge as em

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from footprints import BOARD, parse
from layout_checks import RF_NETS, STACKUP, board_items, gcpw_z0, microstrip_z0, rf_feed

OUT = Path(__file__).resolve().parent / "gnss_feed_z0.md"
F = 1575.42e6
W = 0.36  # track width, mm (spec 21.8)
_, _SEGS, _VIAS, _ZONES = board_items(parse(BOARD.read_text()))
_FEED = [rf_feed(net, _SEGS, _VIAS, _ZONES) for net in RF_NETS]
_G = [g for feed, _ in _FEED for _, g, _ in feed]
GAPS = (round(min(_G), 2), round(max(_G), 2))  # narrowest and widest gap to the top pour along the feed, mm
VIAS = len({(v["x"], v["y"]) for _, near in _FEED for v in near})  # GND vias within 1 mm of the feed
MASK = {"t": 0.015, "er": 3.8}  # assumed LPI solder mask: 15 um, Er 3.8 (not from JLC)
BOX_W, BOX_H, LEN = 8.0, 4.0, 0.5  # box width, air height, extrusion, mm: walls far enough to move Z0 < 0.05 Ohm
MESHES = ((0.15, 0.012), (0.12, 0.008))  # (resolution in wavelengths, conductor edge size in mm); the last is reported
STRIP = 0.1  # width of the refined pour strip along each gap, mm
MM = 1e-3


def solve(gap, t, mask, imp, res, edge):
    """(Z0, effective permittivity) of the cross-section; gap None means microstrip."""
    h, er = STACKUP["h_prepreg"], STACKUP["er"]
    m = em.Simulation("gnss_feed")
    em.geo.Box(LEN * MM, BOX_W * MM, h * MM, position=(0, -BOX_W / 2 * MM, -h * MM)).set_material(em.Material(er=er))
    em.geo.Box(LEN * MM, BOX_W * MM, BOX_H * MM, position=(0, -BOX_W / 2 * MM, 0))
    # (y from, y to, refine) of each conductor on F.Cu. Only the trace and a strip of each pour along the
    # gap are refined: refining the whole pour floods the port with unknowns and ARPACK finds spurious modes.
    spans = [(-W / 2, W / 2, True)]
    if gap is not None:
        a = W / 2 + gap
        spans += [
            (a, a + STRIP, True),
            (a + STRIP, BOX_W / 2, False),
            (-a - STRIP, -a, True),
            (-BOX_W / 2, -a - STRIP, False),
        ]
    if mask:
        # Fills the gaps up to the copper top plus the mask: an upper bound for the mask's effect.
        em.geo.Box(LEN * MM, BOX_W * MM, (t + MASK["t"]) * MM, position=(0, -BOX_W / 2 * MM, 0)).set_material(
            em.Material(er=MASK["er"])
        ).prio_up()
    refined = []
    for y0, y1, refine in spans:
        if t > 0:
            c = em.geo.Box(LEN * MM, (y1 - y0) * MM, t * MM, position=(0, y0 * MM, 0))
        else:
            c = em.geo.Plate((0, y0 * MM, 0), (LEN * MM, 0, 0), (0, (y1 - y0) * MM, 0))
        c.set_material(em.lib.PEC).prio_up().prio_up()
        if refine:
            refined.append(c)
    m.commit_geometry()
    m.mw.set_frequency(F)
    m.mw.set_resolution(res)
    for c in refined:
        m.mesher.set_boundary_size(c, edge * MM)
    m.generate_mesh()
    port = m.mw.bc.ModalPort(
        m.select.face.inplane(0, 0, 0, (1, 0, 0)), 1, modetype="TEM", mixed_materials=True, impedance_definition=imp
    )
    m.mw.modal_analysis(port, 1, direct=False, target_neff=1.8)
    k0 = 2 * math.pi * F / 299792458
    z0, eeff = float(port.get_modes(k0)[0].Z0), float((port.get_beta(k0) / k0).real ** 2)
    # Sign off now: a late __del__ would detach the next simulation's state.
    m.clean()
    return z0, eeff


def bracket(gap, t, mask):
    """[PV, PI] Z0 and the effective permittivity on the reported mesh, after the convergence check."""
    runs = [[solve(gap, t, mask, imp, *mesh) for imp in ("PV", "PI")] for mesh in MESHES]
    (pv0, _), (pi0, _) = runs[0]
    (pv, eeff), (pi, _) = runs[-1]
    assert abs(pv - pv0) < 0.5 and abs(pi - pi0) < 0.5, f"mesh not converged: {runs}"
    return min(pv, pi), max(pv, pi), eeff


def main() -> int:
    h, er, t = STACKUP["h_prepreg"], STACKUP["er"], STACKUP["t"]
    rows = []

    lo, hi, eeff = bracket(None, 0, False)
    hj = microstrip_z0(W, h, er, 0)
    hj_eeff = (microstrip_z0(W, h, 1, 0) / hj) ** 2
    assert lo <= hj <= hi, f"Hammerstad-Jensen {hj:.2f} outside [{lo:.2f}, {hi:.2f}]"
    assert abs(eeff / hj_eeff - 1) < 0.005, f"εeff {eeff:.3f} vs Hammerstad-Jensen {hj_eeff:.3f}"
    rows.append(
        ("Check: microstrip, zero thickness", lo, hi, eeff, f"Hammerstad-Jensen {hj:.1f} Ω, εeff {hj_eeff:.2f}")
    )

    lo, hi, eeff = bracket(GAPS[0], 0, False)
    wz, we = gcpw_z0(W, GAPS[0], h, er)
    rows.append((f"Check: GCPW, gap {GAPS[0]} mm, zero thickness", lo, hi, eeff, f"Wadell {wz:.1f} Ω, εeff {we:.2f}"))

    for mask in (False, True):
        tag = ", mask" if mask else ""
        lo, hi, eeff = bracket(None, t, mask)
        ref = ""
        if not mask:
            # Hammerstad-Jensen's own thickness correction; widened 1 % for the formula's accuracy.
            dw1 = t / math.pi * math.log(1 + 4 * math.e / (t / h / math.tanh(math.sqrt(6.517 * W / h)) ** 2))
            hjt = microstrip_z0(W + dw1 * (1 + 1 / math.cosh(math.sqrt(er - 1))) / 2, h, er, 0)
            assert 0.99 * lo <= hjt <= 1.01 * hi, f"Hammerstad-Jensen {hjt:.2f} outside [{lo:.2f}, {hi:.2f}] ± 1 %"
            ref = f"Hammerstad-Jensen, its thickness correction {hjt:.1f} Ω"
        rows.append((f"Microstrip, 35 µm{tag}", lo, hi, eeff, ref))
        for gap in GAPS:
            lo, hi, eeff = bracket(gap, t, mask)
            rows.append((f"GCPW, gap {gap} mm, 35 µm{tag}", lo, hi, eeff, ""))

    lines = [
        "# GNSS feed impedance (generated by sim/gnss_feed_z0.py, EMerge 2.8.9)",
        "",
        f"Track {W} mm on F.Cu, prepreg {h} mm, Er {er}, {F / 1e6:.2f} MHz. Z0 as EMerge's PV and PI definitions, "
        f"which bracket the true value. Gaps {GAPS[0]}–{GAPS[1]} mm, read from the board. GCPW assumes the pour is "
        f"stitched to In1 near the feed: the board has {VIAS} GND vias within 1 mm of it. "
        f"Mask: {MASK['t'] * 1000:.0f} µm, Er {MASK['er']}, assumed, filling the gaps (upper bound of its effect).",
        "",
        "| Case | Z0 (Ω) | εeff | Formula |",
        "| --- | --- | --- | --- |",
    ]
    lines += [f"| {c} | {lo:.1f}–{hi:.1f} | {e:.2f} | {ref} |" for c, lo, hi, e, ref in rows]
    OUT.write_text("\n".join(lines) + "\n")
    print("\n".join(lines))
    return 0


if __name__ == "__main__":
    sys.exit(main())

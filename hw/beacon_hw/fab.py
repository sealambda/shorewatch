"""Fabrication outputs for JLCPCB (spec 21.6): Gerbers, drill, BOM and a corrected CPL.

JLCPCB places each part using its own (EasyEDA) footprint, rotated and centred
by the CPL. Where that footprint's zero orientation or origin differs from the
KiCad footprint used here, the parts land rotated or shifted: the most common
pre-order failure. `jlc_offsets()` (online, `just hw-jlc`) imports the EasyEDA
footprint of every assembled LCSC part, matches its pads to ours by number,
and records the rotation and centroid offset that maps one onto the other, with
the residual. `cpl_rows()` applies them to each part's position read from the
board file, the same file the Gerbers come from (ADR 0064). A large residual
means the footprints disagree, which is itself worth a look before ordering.
"""

import csv
import dataclasses
import io
import math
import shutil
import subprocess
import tomllib
import zipfile
from pathlib import Path

from beacon_hw import checks, env, export, footprints, layout, parts, sexp, tag

OFFSETS = env.HW_DIR / "parts" / "jlc_cpl.toml"
EASYEDA_CACHE = env.HW_DIR / ".cache" / "easyeda"
FAB_OUT = env.OUT_DIR / "fab"
# JLC Economic's reflow, 255 +/- 5 C and not adjustable; Standard is 245 at most (jlcpcb.com/capabilities/
# pcb-assembly-capabilities, read 2026-10-15; spec 21.6).
REFLOW_PEAK_C = 260


def _rot(x: float, y: float, deg: float) -> tuple[float, float]:
    """KiCad's visual counter-clockwise rotation in y-down board coordinates."""
    a = math.radians(deg)
    return x * math.cos(a) + y * math.sin(a), -x * math.sin(a) + y * math.cos(a)


def _by_num(pads: list[footprints.Pad]) -> dict[str, list[footprints.Pad]]:
    """Copper pads grouped by number: several pads may share one (a connector's ground pads)."""
    out: dict[str, list[footprints.Pad]] = {}
    for p in pads:
        if p.num not in ("", "MP"):
            out.setdefault(p.num, []).append(p)
    return out


def lands(ours: list[footprints.Pad], theirs: list[footprints.Pad], theta: int, tx: float, ty: float) -> bool:
    """After the fit, does every one of JLC's pad centres fall on a copper pad of ours with its number?

    A pad whose number we lack (a connector's mounting tabs: JLC's 3 and 4, our MP) must fall on any of ours:
    with its two pins swapped, a connector fits at 180 degrees with the tabs on bare board."""
    a = _by_num(ours)
    for q in theirs:
        x, y = _rot(q.x, q.y, theta)
        x, y = x + tx, y + ty
        if not any(
            abs(x - m.x) <= footprints._extent(m)[0] and abs(y - m.y) <= footprints._extent(m)[1]
            for m in a.get(q.num, ours)
        ):
            return False
    return True


def fit(ours: list[footprints.Pad], theirs: list[footprints.Pad]) -> tuple[int, float, float, float]:
    """Rotation (0/90/180/270) and translation mapping `theirs` onto `ours`, and the worst pad error.

    Pads sharing a number are matched as a set: the centroids of the numbers both sides have equally
    often set the shift, and each of JLC's pads is scored against the nearest of ours with its number."""
    a, b = _by_num(ours), _by_num(theirs)
    common = sorted(set(a) & set(b))
    even = [n for n in common if len(a[n]) == len(b[n])]
    if not even:
        raise ValueError("no pad numbers in common")
    k = sum(len(a[n]) for n in even)
    best = None
    for theta in (0, 90, 180, 270):
        moved = {n: [_rot(q.x, q.y, theta) for q in b[n]] for n in common}
        tx = sum(sum(p.x for p in a[n]) - sum(x for x, _ in moved[n]) for n in even) / k
        ty = sum(sum(p.y for p in a[n]) - sum(y for _, y in moved[n]) for n in even) / k
        err = max(min(math.hypot(p.x - x - tx, p.y - y - ty) for p in a[n]) for n in common for x, y in moved[n])
        if best is None or err < best[3] - 1e-9:
            best = (theta, round(tx, 4), round(ty, 4), round(err, 4))
    return best


def renumber(theirs: list[footprints.Pad], jlc_pads: dict[str, str]) -> list[footprints.Pad]:
    """JLC's pads under our pin numbers, where the part table says the two footprints number them
    differently (`jlc_pads`, JLC pad -> our pad). The fit matches pads by number, so without this a
    part whose numbering is swapped is placed rotated by 180 degrees: reversed, if it is polarized."""
    return [dataclasses.replace(p, num=jlc_pads.get(p.num, p.num)) for p in theirs]


def _our_pads(part) -> list[footprints.Pad]:
    return footprints.copper_pads(checks.footprint_path(part.footprint))


def jlc_offsets(board: tag.Board) -> dict:
    """Import EasyEDA footprints (online, cached) and compute the CPL offset per LCSC part."""
    EASYEDA_CACHE.mkdir(parents=True, exist_ok=True)
    result = {}
    for part in board.circuit.parts:
        if parts.bom_state(part) != "fit":
            continue
        lcsc = part.fields["LCSC"]
        if lcsc in result:
            continue
        out = EASYEDA_CACHE / lcsc
        if not out.with_suffix(".pretty").exists():
            subprocess.run(
                ["easyeda2kicad", "--footprint", f"--lcsc_id={lcsc}", "--output", str(out)],
                capture_output=True,
                text=True,
                check=False,
            )
        mods = sorted(out.with_suffix(".pretty").glob("*.kicad_mod"))
        if not mods:
            raise RuntimeError(f"easyeda2kicad gave no footprint for {lcsc}")
        spec = parts.spec_of(part)
        theirs = renumber(footprints.copper_pads(mods[0]), spec.extra.get("jlc_pads", {}) if spec else {})
        ours = _our_pads(part)
        theta, dx, dy, err = fit(ours, theirs)
        ok = lands(ours, theirs, theta, dx, dy)
        result[lcsc] = {"part": part.fields["MPN"], "rot": theta, "dx": dx, "dy": dy, "residual": err, "lands": ok}
    return result


def write_offsets(offsets: dict) -> None:
    lines = [
        "# JLCPCB CPL corrections per LCSC part: EasyEDA footprint -> our KiCad footprint (hw/beacon_hw/fab.py).",
        "# Generated by `just hw-jlc` (online). rot is added to the KiCad rotation; (dx, dy) is the",
        "# EasyEDA origin in our footprint's frame, in mm; residual is the worst pad-centre error after",
        "# the fit; lands says every JLC pad centre falls on our copper pad.",
        "",
    ]
    for lcsc in sorted(offsets, key=lambda c: int(c[1:])):
        o = offsets[lcsc]
        lines.append(f"[{lcsc}]")
        lines.append(f'part = "{o["part"]}"')
        lines.append(f"rot = {o['rot']}")
        lines.append(f"dx = {o['dx']}")
        lines.append(f"dy = {o['dy']}")
        lines.append(f"residual = {o['residual']}")
        lines.append(f"lands = {'true' if o['lands'] else 'false'}")
        lines.append("")
    OFFSETS.write_text("\n".join(lines))


def load_offsets() -> dict:
    return tomllib.loads(OFFSETS.read_text()) if OFFSETS.exists() else {}


def cpl_rows(board: tag.Board, pcb: Path = layout.PCB) -> list[dict]:
    """JLCPCB CPL rows: centre and rotation of JLC's footprint, in KiCad position-file coordinates (y up).

    Positions come from the board file, so they always match the Gerbers.
    """
    offsets = load_offsets()
    placed = layout.pcb_footprints(pcb)
    rows = []
    for part in board.circuit.parts:
        if parts.bom_state(part) != "fit":
            continue
        x, y, rot = placed[part.ref]
        o = offsets.get(part.fields["LCSC"], {"rot": 0, "dx": 0.0, "dy": 0.0})
        ox, oy = _rot(o["dx"], o["dy"], rot)
        rows.append(
            {
                "Designator": part.ref,
                "Mid X": f"{x + ox:.4f}",
                "Mid Y": f"{-(y + oy):.4f}",
                "Layer": "Top",
                "Rotation": f"{(rot + o['rot']) % 360:.1f}",
            }
        )
    return sorted(
        rows,
        key=lambda r: (
            r["Designator"].rstrip("0123456789"),
            int("0" + r["Designator"].lstrip("ABCDEFGHIJKLMNOPQRSTUVWXYZ")),
        ),
    )


def problems(board: tag.Board) -> list[str]:
    """Every part JLC places has an offset that lands, and no published reflow limit below JLC's peak."""
    offsets = load_offsets()
    out = []
    for part in board.circuit.parts:
        if parts.bom_state(part) != "fit":
            continue
        if 0 < parts.reflow_c(part) < REFLOW_PEAK_C:
            out.append(
                f"{part.ref} {part.fields['MPN']}: rated for a {parts.reflow_c(part)} C reflow peak, and JLC's reaches "
                f"{REFLOW_PEAK_C} C: solder it by hand (`hand=True`, spec 21.6)"
            )
        o = offsets.get(part.fields["LCSC"])
        if o is None:
            out.append(f"{part.ref} {part.fields['LCSC']}: no JLC CPL offset (run `just hw-jlc`)")
        elif not o["lands"]:
            out.append(f"{part.ref} {part.fields['LCSC']}: JLC's pads would miss ours (residual {o['residual']} mm)")
    return sorted(set(out))


def reflow_unknown(board: tag.Board) -> list[str]:
    """Parts JLC places whose maker publishes no reflow limit; procedure 09 says which to settle before ordering."""
    return [
        f"{p.ref} {p.fields['MPN']}"
        for p in board.circuit.parts
        if parts.bom_state(p) == "fit" and not parts.reflow_c(p)
    ]


def bottom_parts(board: tag.Board, pcb: Path = layout.PCB) -> list[str]:
    """Assembled parts on the bottom: the CPL is top-only, as Economic PCBA is (ADR 0067)."""
    on_bottom = set()
    for node in footprints._sexp(pcb.read_text()):
        if not (isinstance(node, list) and node and node[0] == "footprint"):
            continue
        ref = next((i[2] for i in node if isinstance(i, list) and i[:2] == ["property", "Reference"]), "")
        if ["layer", "B.Cu"] in node:
            on_bottom.add(ref)
    return [
        f"{p.ref}: assembled but on the bottom"
        for p in board.circuit.parts
        if parts.bom_state(p) == "fit" and p.ref in on_bottom
    ]


def release_problems(board: tag.Board, pcb: Path = layout.PCB) -> list[str]:
    """What stops `just hw-fab`: the ordered board's DRC and parity, the JLC offsets, bottom-side parts."""
    errors, warnings = layout.drc(pcb)
    return (
        [f"[drc] {e}" for e in errors]
        + [f"[drc warning] {w}" for w in warnings]
        + [f"[parity] {p}" for p in layout.parity(board, pcb)]
        + [f"[jlc] {p}" for p in problems(board)]
        + [f"[side] {p}" for p in bottom_parts(board, pcb)]
    )


def without_unplaced_paste(board: tag.Board, pcb: Path, out: Path) -> Path:
    """A copy of the board for the Gerbers: no paste on the footprints JLC leaves empty (not fitted, or soldered by hand).

    KiCad plots paste for every footprint. Paste on an empty 0.5 mm LGA land reflows into
    bumps that can bridge neighbouring nets (ADR 0139), and a module soldered by hand does not
    sit flat on them. The board itself keeps its library footprints, so DRC's library check stays clean.
    """
    empty = {p.ref for p in board.circuit.parts if parts.bom_state(p) in ("dnp", "hand")}
    root = sexp.parse(pcb.read_text())
    for fp in sexp.find_all(root, "footprint"):
        ref = next((str(p[2]) for p in sexp.find_all(fp, "property") if p[1] == "Reference"), "")
        if ref not in empty:
            continue
        for pad in sexp.find_all(fp, "pad"):
            layers = sexp.find(pad, "layers")
            if layers is not None:
                layers[:] = [x for x in layers if x != "F.Paste"]
    out.write_text(sexp.dump(root) + "\n")
    shutil.copy(pcb.with_suffix(".kicad_pro"), out.with_suffix(".kicad_pro"))
    return out


def write_fab(board: tag.Board, pcb_path: Path = layout.PCB) -> Path:
    """Gerbers and drill files zipped, the BOM and the corrected CPL, in a fresh hw/out/fab/."""
    shutil.rmtree(FAB_OUT, ignore_errors=True)
    gerbers = FAB_OUT / "gerbers"
    gerbers.mkdir(parents=True)
    pcb = str(pcb_path)
    name = pcb_path.stem
    layers = "F.Cu,In1.Cu,In2.Cu,B.Cu,F.Paste,F.Silkscreen,B.Silkscreen,F.Mask,B.Mask,Edge.Cuts"
    # JLCPCB's KiCad guide: Protel extensions (kicad-cli's default) and silkscreen subtracted at the
    # solder mask; Excellon in mm, decimal, absolute origin, with a drill map.
    plotted = without_unplaced_paste(board, pcb_path, FAB_OUT / pcb_path.name)
    subprocess.run(
        [
            "kicad-cli",
            "pcb",
            "export",
            "gerbers",
            "--subtract-soldermask",
            "-l",
            layers,
            "-o",
            str(gerbers) + "/",
            str(plotted),
        ],
        check=True,
    )
    plotted.unlink()
    plotted.with_suffix(".kicad_pro").unlink()
    subprocess.run(
        [
            "kicad-cli",
            "pcb",
            "export",
            "drill",
            "--format",
            "excellon",
            "--excellon-units",
            "mm",
            "--excellon-zeros-format",
            "decimal",
            "--drill-origin",
            "absolute",
            "--generate-map",
            "--map-format",
            "gerberx2",
            "-o",
            str(gerbers) + "/",
            pcb,
        ],
        check=True,
    )
    with zipfile.ZipFile(FAB_OUT / f"{name}-gerbers.zip", "w", zipfile.ZIP_DEFLATED) as z:
        for f in sorted(gerbers.iterdir()):
            z.write(f, f.name)
    (FAB_OUT / f"{name}-bom.csv").write_text(export.bom_csv(board))
    buf = io.StringIO()
    writer = csv.DictWriter(buf, fieldnames=["Designator", "Mid X", "Mid Y", "Layer", "Rotation"])
    writer.writeheader()
    writer.writerows(cpl_rows(board, pcb_path))
    (FAB_OUT / f"{name}-cpl.csv").write_text(buf.getvalue())
    return FAB_OUT

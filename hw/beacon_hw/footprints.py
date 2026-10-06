"""Footprints: generated from datasheet dimensions, and pad geometry checks (spec 21.2).

The EasyEDA footprint for the RAK4630 (LCSC C32315253, easyeda2kicad 1.0.1)
is wrong: its side pads are 1.3 mm long along the edge at a 1.2 mm pitch, so
neighbours overlap, and every pad sits 0.13 mm off RAK's land pattern. This
module writes that footprint from RAK's drawing instead, and checks the copper
pads of every footprint the board uses, imported or from KiCad's library.
"""

import math
from dataclasses import dataclass
from pathlib import Path

from beacon_hw import env

FP_DIR = env.LIB_DIR / "beacon.pretty"


@dataclass(frozen=True)
class Pad:
    num: str
    x: float
    y: float
    w: float
    h: float
    rot: float = 0.0


def rak4630_pads() -> list[Pad]:
    """RAK4630 land pattern, origin at the module centre, KiCad axes (y down).

    Source: RAK4630 datasheet, "Mechanical Drawing" and "Recommended PCB
    footprint" (https://docs.rakwireless.com/product-categories/wisduo/rak4630-module/datasheet/).
    Module 23 x 15 mm; 44 edge pads at 1.2 mm pitch, 0.9 x 1.3 mm, reaching
    0.52 mm past the outline; pad 1 top right, numbered anticlockwise. Top row:
    the leftmost pad (13) is 5.30 mm from the left edge. Bottom row: pad 23 is
    2.80 mm from the left edge. Left column: pad 14 is 2.09 mm from the top.
    Right column: pad 44 is 2.15 mm from the top. Each side column skips one
    pitch (pads 15-16 and 37-38 are 2.4 mm apart).
    """
    half_w, half_h, pitch, w, length, overhang = 11.5, 7.5, 1.2, 0.9, 1.3, 0.52
    inset = length / 2 - overhang  # pad centre inside the outline
    pads: list[Pad] = []
    # Top row, pads 1-13, right to left.
    x13 = -half_w + 5.30
    for i in range(13):
        pads.append(Pad(str(1 + i), round(x13 + (12 - i) * pitch, 3), -(half_h - inset), w, length))
    # Left column, pads 14-22, top to bottom, gap after pad 15.
    y = -half_h + 2.09
    for i in range(9):
        pads.append(Pad(str(14 + i), -(half_w - inset), round(y, 3), length, w))
        y += 2 * pitch if i == 1 else pitch
    # Bottom row, pads 23-35, left to right.
    x23 = -half_w + 2.80
    for i in range(13):
        pads.append(Pad(str(23 + i), round(x23 + i * pitch, 3), half_h - inset, w, length))
    # Right column, pads 36-44, bottom to top, gap after pad 37.
    y = half_h - 2.05
    for i in range(9):
        pads.append(Pad(str(36 + i), half_w - inset, round(y, 3), length, w))
        y -= 2 * pitch if i == 1 else pitch
    return pads


def mlt8540h_pads() -> list[Pad]:
    """MLT-8540H buzzer, 8.5 x 8.5 mm, top view.

    Source: MLT-8540H specification, section 2 "Dimensions" (LCSC C95298).
    The bottom view shows the dummy leads on the top corners, the minus lead
    bottom left and the plus lead bottom right, so seen from the top plus is
    bottom left. The 2.4 mm corner lands at +/-3.6 mm follow the EasyEDA
    footprint for this part; the dummy leads are unnumbered mechanical pads.
    """
    c, size = 3.6, 2.4
    return [
        Pad("1", -c, c, size, size),
        Pad("2", c, c, size, size),
        Pad("", -c, -c, size, size),
        Pad("", c, -c, size, size),
    ]


def _extent(p: Pad) -> tuple[float, float]:
    """Half-extents of a pad's axis-aligned bounding box, with its rotation."""
    a = math.radians(p.rot)
    hx = abs(p.w / 2 * math.cos(a)) + abs(p.h / 2 * math.sin(a))
    hy = abs(p.w / 2 * math.sin(a)) + abs(p.h / 2 * math.cos(a))
    return hx, hy


def overlaps(pads: list[Pad], clearance: float = 0.1) -> list[tuple[str, str]]:
    """Pairs of differently numbered copper pads closer than `clearance`.

    Bounding boxes are compared, which is exact for pads rotated by multiples
    of 90 degrees and conservative otherwise.
    """
    bad = []
    for i, a in enumerate(pads):
        ax, ay = _extent(a)
        for b in pads[i + 1 :]:
            if a.num == b.num and a.num:
                continue
            bx, by = _extent(b)
            gap_x = abs(a.x - b.x) - ax - bx
            gap_y = abs(a.y - b.y) - ay - by
            if max(gap_x, gap_y) < clearance:
                bad.append((a.num, b.num))
    return bad


def _sexp(text: str) -> list:
    """A minimal S-expression reader for .kicad_mod files."""
    tokens, i, n = [], 0, len(text)
    while i < n:
        ch = text[i]
        if ch in "()":
            tokens.append(ch)
            i += 1
        elif ch.isspace():
            i += 1
        elif ch == '"':
            j = i + 1
            while text[j] != '"':
                j += 2 if text[j] == "\\" else 1
            tokens.append(text[i + 1 : j])
            i = j + 1
        else:
            j = i
            while j < n and not text[j].isspace() and text[j] not in "()":
                j += 1
            tokens.append(text[i:j])
            i = j
    stack: list[list] = [[]]
    for t in tokens:
        if t == "(":
            stack.append([])
        elif t == ")":
            done = stack.pop()
            stack[-1].append(done)
        else:
            stack[-1].append(t)
    return stack[0][0]


def copper_pads(path: Path) -> list[Pad]:
    """Copper pads of a footprint file (paste-only and mask-only pads skipped)."""
    pads = []
    for node in _sexp(path.read_text()):
        if not (isinstance(node, list) and node and node[0] == "pad"):
            continue
        fields = {item[0]: item[1:] for item in node if isinstance(item, list) and item}
        layers = fields.get("layers", [])
        if not any(layer.endswith(".Cu") for layer in layers):
            continue
        at, size = fields["at"], fields.get("size", ["0", "0"])
        rot = float(at[2]) if len(at) > 2 else 0.0
        pads.append(Pad(node[1], float(at[0]), float(at[1]), float(size[0]), float(size[1]), rot))
    return pads


def _kicad_mod(name: str, descr: str, pads: list[Pad], body: tuple[float, float], model: str) -> str:
    bw, bh = body
    xs = [abs(p.x) + p.w / 2 for p in pads] + [bw / 2]
    ys = [abs(p.y) + p.h / 2 for p in pads] + [bh / 2]
    cx, cy = round(max(xs) + 0.25, 2), round(max(ys) + 0.25, 2)
    lines = [
        f'(footprint "{name}"',
        "  (version 20240108)",
        '  (generator "beacon_hw")',
        '  (layer "F.Cu")',
        f'  (descr "{descr}")',
        "  (attr smd)",
        f'  (fp_text reference "REF**" (at 0 {-cy - 1}) (layer "F.SilkS") (effects (font (size 1 1) (thickness 0.15))))',
        f'  (fp_text value "{name}" (at 0 {cy + 1}) (layer "F.Fab") (effects (font (size 1 1) (thickness 0.15))))',
        f'  (fp_rect (start {-bw / 2} {-bh / 2}) (end {bw / 2} {bh / 2}) (stroke (width 0.1) (type solid)) (layer "F.Fab") (fill none))',
        f'  (fp_rect (start {-cx} {-cy}) (end {cx} {cy}) (stroke (width 0.05) (type solid)) (layer "F.CrtYd") (fill none))',
    ]
    first = pads[0]
    lines.append(
        f"  (fp_circle (center {first.x} {round(first.y - first.h / 2 - 0.5, 2)}) (end {first.x + 0.2} {round(first.y - first.h / 2 - 0.5, 2)})"
        ' (stroke (width 0.2) (type solid)) (layer "F.SilkS") (fill solid))'
    )
    for p in pads:
        lines.append(
            f'  (pad "{p.num}" smd rect (at {p.x} {p.y}) (size {p.w} {p.h}) (layers "F.Cu" "F.Paste" "F.Mask"))'
        )
    if model:
        lines.append(f'  (model "{model}" (offset (xyz 0 0 0)) (scale (xyz 1 1 1)) (rotate (xyz 0 0 0)))')
    lines.append(")")
    return "\n".join(lines) + "\n"


GENERATED = {
    "RAK4630": lambda: _kicad_mod(
        "RAK4630",
        "RAK4630 stamp module, 23 x 15 mm, 44 pads at 1.2 mm (RAK4630 datasheet land pattern)",
        rak4630_pads(),
        (23.0, 15.0),
        "",
    ),
    "MLT-8540H": lambda: _kicad_mod(
        "MLT-8540H",
        "MLT-8540H magnetic buzzer, 8.5 x 8.5 mm; pad 1 plus, pad 2 minus (MLT-8540H specification)",
        mlt8540h_pads(),
        (8.5, 8.5),
        "",
    ),
}


def write_all(check: bool = False) -> list[str]:
    """Write every generated footprint; with `check`, report stale files instead."""
    FP_DIR.mkdir(parents=True, exist_ok=True)
    stale = []
    for name, render in GENERATED.items():
        path = FP_DIR / f"{name}.kicad_mod"
        text = render()
        if check:
            if not path.exists() or path.read_text() != text:
                stale.append(str(path))
        else:
            path.write_text(text)
    return stale

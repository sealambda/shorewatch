"""Rev B's mechanical envelope, read from the board file (ADR 0084).

Frame: x right and y up as seen from the top (component) side, so y = -y_kicad; z = 0 at the board's bottom
face; (0, 0) is the outline's top-left corner wherever the board sits on KiCad's page (`Board.origin`). Every footprint becomes a keep-out: its courtyard's bounding box, raised to the part's height on its
own side (`hw/parts/enclosure.toml`, [heights]).
"""

import math
import tomllib
from dataclasses import dataclass
from pathlib import Path

from beacon_hw import env, sexp

PCB = env.HW_DIR / "tag" / "tag-rev-b.kicad_pcb"
PARTS = env.HW_DIR / "parts" / "enclosure.toml"
THICKNESS = 1.6


@dataclass
class Keepout:
    ref: str
    x0: float
    x1: float
    y0: float
    y1: float
    z0: float
    z1: float


@dataclass
class Board:
    x0: float
    x1: float
    y0: float
    y1: float
    corner: float  # outline corner radius
    holes: list[tuple[float, float, float]]  # x, y, drill
    keepouts: list[Keepout]
    at: dict[str, tuple[float, float]]  # reference -> footprint origin
    origin: tuple[float, float]  # the outline's top-left corner in KiCad's page coordinates

    @property
    def centre(self) -> tuple[float, float]:
        return ((self.x0 + self.x1) / 2, (self.y0 + self.y1) / 2)


def _xy(node, key):
    n = sexp.find(node, key)
    return (float(n[1]), float(n[2])) if n else None


def _shape_points(item) -> list[tuple[float, float]]:
    pts = [p for k in ("start", "end", "mid", "center") if (p := _xy(item, k))]
    if item[0] in ("fp_circle", "gr_circle"):
        (cx, cy), (ex, ey) = _xy(item, "center"), _xy(item, "end")
        r = math.hypot(ex - cx, ey - cy)
        pts = [(cx - r, cy - r), (cx + r, cy + r)]
    if poly := sexp.find(item, "pts"):
        pts += [(float(p[1]), float(p[2])) for p in sexp.find_all(poly, "xy")]
    return pts


def read(pcb: Path = PCB) -> Board:
    heights = tomllib.loads(PARTS.read_text())["heights"]
    root = sexp.parse(pcb.read_text())
    edge = [
        p
        for item in root
        if isinstance(item, list) and str(item[0]).startswith("gr_") and sexp.find(item, "layer")[1] == "Edge.Cuts"
        for p in _shape_points(item)
    ]
    radii = [
        math.dist(_xy(item, "start"), _xy(item, "end")) / math.sqrt(2)  # quarter-circle corners
        for item in root
        if isinstance(item, list) and item[0] == "gr_arc" and sexp.find(item, "layer")[1] == "Edge.Cuts"
    ] + [  # KiCad 10's rounded rectangle
        float(r[1])
        for item in root
        if isinstance(item, list) and item[0] == "gr_rect" and sexp.find(item, "layer")[1] == "Edge.Cuts"
        if (r := sexp.find(item, "radius"))
    ]
    ox, oy = min(p[0] for p in edge), min(p[1] for p in edge)
    xs, ys = [p[0] - ox for p in edge], [oy - p[1] for p in edge]
    holes, keepouts, at = [], [], {}
    for fp in sexp.find_all(root, "footprint"):
        ref = next(i[2] for i in fp if isinstance(i, list) and i[:2] == ["property", "Reference"])
        side = sexp.find(fp, "layer")[1]
        a = sexp.find(fp, "at")
        x, y, rot = float(a[1]) - ox, float(a[2]) - oy, math.radians(float(a[3]) if len(a) > 3 else 0.0)
        at[ref] = (x, -y)
        local = [
            p
            for item in fp
            if isinstance(item, list)
            and str(item[0]).startswith("fp_")
            and (lay := sexp.find(item, "layer"))
            and lay[1].endswith("CrtYd")
            for p in _shape_points(item)
        ]

        # KiCad: angles counter-clockwise on screen with y down.
        def place(u, v, x=x, y=y, rot=rot):
            return (x + u * math.cos(rot) + v * math.sin(rot), -(y - u * math.sin(rot) + v * math.cos(rot)))

        glob = [place(u, v) for u, v in local]
        for pad in sexp.find_all(fp, "pad"):
            if pad[2] == "np_thru_hole":
                holes.append((*place(*_xy(pad, "at")), float(sexp.find(pad, "drill")[1])))
        if not glob:
            continue
        top = side == "F.Cu"
        h = heights.get(ref, heights["default_top" if top else "default_bottom"])
        z0, z1 = (THICKNESS, THICKNESS + h) if top else (-h, 0.0)
        gx, gy = [p[0] for p in glob], [p[1] for p in glob]
        keepouts.append(Keepout(ref, min(gx), max(gx), min(gy), max(gy), z0, z1))
        # Through-hole wire pads also need room for the solder fillet on the far side.
        if any(p[2] == "thru_hole" for p in sexp.find_all(fp, "pad")):
            keepouts.append(
                Keepout(ref + "~", min(gx), max(gx), min(gy), max(gy), -heights["through_hole_fillet"], 0.0)
            )
    return Board(min(xs), max(xs), min(ys), max(ys), max(radii, default=0.0), holes, keepouts, at, (ox, oy))

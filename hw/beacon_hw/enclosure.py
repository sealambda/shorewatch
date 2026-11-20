"""Tag enclosure as code (spec 23, ADR 0083, 0084): a base tray and a lid, sealed by a face O-ring.

Frame: rev B's board frame (board3d): x right, y up seen from the lid, z = 0 at the base's outer bottom.
The base holds the board (on its three M2 holes) and the cell beside it; the lid carries the antennas,
the SOS button and the vent. Four screws go down through the lid's corners, outside the seal, into
inserts in short bosses that hang from the base's corners above the board and the cell.

Every dimension is in `hw/parts/enclosure.toml`. `build()` returns the parts and the placed keep-outs.
"""

import copy
import math
import subprocess
import tempfile
import tomllib
from dataclasses import dataclass, field
from pathlib import Path

from build123d import (
    Align,
    Axis,
    Box,
    Circle,
    Color,
    Compound,
    Cylinder,
    Keep,
    Kind,
    Plane,
    Pos,
    RectangleRounded,
    RegularPolygon,
    Solid,
    extrude,
    fillet,
    import_step,
    offset,
    split,
)

from beacon_hw import board3d

CFG = board3d.PARTS


@dataclass
class Item:
    """A purchased part or board keep-out, placed as a box, with its mass for the float check."""

    name: str
    solid: Solid
    mass: float = 0.0
    side: str = "base"  # which shell it is fixed to; "lid" items move with the lid
    on_board: bool = False  # a footprint keep-out or a plug on the board: sits on the board's faces


@dataclass
class Tag:
    base: Solid
    lid: Solid
    outer: Solid  # the sealed envelope: everything the water cannot enter
    items: list[Item] = field(default_factory=list)
    report: dict = field(default_factory=dict)


def _box(x0, x1, y0, y1, z0, z1) -> Solid:
    return Pos(x0, y0, z0) * Box(x1 - x0, y1 - y0, z1 - z0, align=Align.MIN)


def _cyl(x, y, z0, z1, d) -> Solid:
    return Pos(x, y, z0) * Cylinder(d / 2, z1 - z0, align=(Align.CENTER, Align.CENTER, Align.MIN))


def load() -> dict:
    return tomllib.loads(CFG.read_text())


def build(cfg: dict | None = None) -> Tag:
    cfg = cfg or load()
    e, p = cfg["enclosure"], cfg["parts"]
    brd = board3d.read()
    # The plinth lifts everything but the cell, leaving a band over the floor for the socket and the strap bars.
    pl = e["plinth"]
    c, w, H, zp = e["clearance"], e["wall"], e["height"] + pl, e["parting"] + pl
    zb = e["board_z"] + pl  # board bottom face
    roof = H - e["roof"]  # the roof's inner face
    items: list[Item] = []

    # --- Base: the board, the cell beside it, and the gap between them -----------------------------
    items.append(Item("board", _box(brd.x0, brd.x1, brd.y0, brd.y1, zb, zb + board3d.THICKNESS), p["board"]["mass"]))
    for k in brd.keepouts:
        items.append(Item(k.ref, _box(k.x0, k.x1, k.y0, k.y1, zb + k.z0, zb + k.z1), on_board=True))
    j2 = next(k for k in brd.keepouts if k.ref == "J2")
    items.append(
        Item(
            "j2_plug",
            _box(brd.x1, brd.x1 + p["j2_plug"]["reach"], j2.y0, j2.y1, zb + j2.z0, zb + j2.z0 + p["j2_plug"]["h"]),
            on_board=True,
        )
    )

    gap = e["plug_gap"]
    gx = brd.x1 + gap / 2  # centre line of the gap: USB-C and button
    cell = p["cell"]
    cx0, cy0 = brd.x1 + gap, brd.y0
    items.append(
        Item(
            "cell",
            _box(cx0, cx0 + cell["w"], cy0, cy0 + cell["l"], e["floor"], e["floor"] + cell["t"] + cell["swell"]),
            cell["mass"],
        )
    )

    # --- Lid: LoRa strip across the middle band, button column in the gap, GNSS patch over the cell -
    x0, y0 = brd.x0 - c, brd.y0 - c
    y1 = max(brd.y1, cy0 + cell["l"]) + c
    b = p["button"]
    bx, by = gx, b["y"]
    panel = H - b["recess"]  # outer face of the panel the button clamps
    button = _cyl(bx, by, panel, panel + b["flange_t"], b["flange_d"])
    button += _cyl(bx, by, panel + b["flange_t"], panel + b["flange_t"] + b["actuator_h"], b["actuator_d"])
    button += _cyl(bx, by, panel - b["depth"] - b["wires"], panel, b["cutout_d"] - 0.2)
    button += _cyl(bx, by, panel - e["roof"] - b["nut_t"], panel - e["roof"], b["nut_ac"])
    items.append(Item("button", button, b["mass"], "lid"))
    well_r = b["recess_d"] / 2 + w

    # The LoRa strip runs the full length, so it keeps out of the corner screw tubes' band along the -y wall.
    lo = p["lora"]
    corner = e["boss_inset"] + e["boss_d"] / 2 - w + c
    ly0 = y0 + corner
    g = p["gnss"]
    gx0 = max(cx0, bx + well_r + c)
    gy0 = ly0 + lo["w"] + c  # beside the strip, clear of the seal land around the +x+y corner
    items.append(
        Item(
            "gnss",
            _box(gx0, gx0 + g["size"], gy0, gy0 + g["size"], roof - g["air"] - g["h"], roof - g["air"]),
            g["mass"],
            "lid",
        )
    )
    x1 = max(cx0 + cell["w"], gx0 + g["size"]) + c
    if x1 - x0 < lo["l"] + 2 * c:
        x1 = x0 + lo["l"] + 2 * c
    lx = (x0 + x1) / 2
    items.append(
        Item(
            "lora",
            _box(lx - lo["l"] / 2, lx + lo["l"] / 2, ly0, ly0 + lo["w"], roof - lo["t"], roof),
            lo["mass"],
            "lid",
        )
    )

    bl = p["ble"]
    items.append(
        Item(
            "ble", _box(bl["x"], bl["x"] + bl["w"], bl["y"], bl["y"] + bl["l"], roof - bl["t"], roof), bl["mass"], "lid"
        )
    )
    m = p["motor"]
    items.append(Item("motor", _cyl(m["x"], m["y"], roof - m["t"], roof, m["d"]), m["mass"], "lid"))
    v = p["vent"]
    vx, vy = v["x"], v["y"]
    items.append(Item("vent", _cyl(vx, vy, roof - v["t"], roof, v["od"]), v["mass"], "lid"))

    # --- USB-C: GCT USB4730 on a port board in the gap, its gasket against the -y wall --------------
    u = p["usb_c"]
    uz = e["usb_z"] + pl
    fy = y0 + u["gasket"]  # receptacle front face
    bz1 = uz - u["rec_h"] / 2  # port board top
    usb = _box(gx - u["rec_w"] / 2, gx + u["rec_w"] / 2, fy, fy + u["rec_l"], bz1, bz1 + u["rec_h"])
    usb += _box(gx - u["board_w"] / 2, gx + u["board_w"] / 2, fy, fy + u["board_l"], bz1 - u["board_t"], bz1)
    usb += _box(
        gx - u["board_w"] / 2,
        gx + u["board_w"] / 2,
        fy + u["board_l"],
        fy + u["board_l"] + u["leads"],
        bz1 - u["board_t"],
        bz1 + u["rec_h"],
    )
    usb += _box(gx - u["gasket_w"] / 2, gx + u["gasket_w"] / 2, y0, fy, uz - u["gasket_h"] / 2, uz + u["gasket_h"] / 2)
    items.append(Item("usb_c", usb, u["mass"]))

    # --- Outline -------------------------------------------------------------------------------------
    L, W = x1 - x0 + 2 * w, y1 - y0 + 2 * w
    mx, my = (x0 + x1) / 2, (y0 + y1) / 2
    outer = Pos(mx, my, 0) * Box(L, W, H, align=(Align.CENTER, Align.CENTER, Align.MIN))
    outer = fillet(outer.edges().filter_by(Axis.Z), e["corner_r"])
    outer = fillet(outer.edges().group_by(Axis.Z)[-1], e["fillet_top"])
    outer = fillet(outer.edges().group_by(Axis.Z)[0], e["fillet_bottom"])

    # Seal path: a rounded rectangle inside the outline, stepping in around the corner bosses.
    bi = e["boss_inset"]
    bosses = [(mx + sx * (L / 2 - bi), my + sy * (W / 2 - bi)) for sx in (-1, 1) for sy in (-1, 1)]
    inset = e["land_out"] + e["groove_w"] / 2
    path = Pos(mx, my) * RectangleRounded(L - 2 * inset, W - 2 * inset, max(e["corner_r"] - inset, 1.0))
    path = path - [Pos(x, y) * Circle(e["boss_d"] / 2 + inset) for x, y in bosses]
    rim_inner = offset(path, -(e["groove_w"] / 2 + e["land_in"]), kind=Kind.ARC)
    groove_in = offset(path, -e["groove_w"] / 2, kind=Kind.ARC)
    groove = offset(path, e["groove_w"] / 2, kind=Kind.ARC) - groove_in
    main = Pos(mx, my) * RectangleRounded(L - 2 * w, W - 2 * w, e["inner_r"])

    # --- Base ------------------------------------------------------------------------------------------
    base_void = Plane.XY.offset(e["floor"]) * extrude(main, zp - e["rim_band"] - e["floor"])
    base_void += Plane.XY.offset(zp - e["rim_band"]) * extrude(rim_inner, e["rim_band"] + 1)
    base = split(outer, Plane.XY.offset(zp), keep=Keep.BOTTOM) - base_void
    base = base + [_cyl(x, y, zp - e["boss_depth"], zp, e["boss_d"]) & outer for x, y in bosses]
    base -= Plane.XY.offset(zp) * extrude(groove, -e["groove_d"])
    nut = RegularPolygon(e["nut_af"] / math.sqrt(3), 6)
    for x, y in bosses:
        base -= _cyl(x, y, zp - e["boss_depth"] - 1, zp + 1, e["screw_clear_d"])
        base -= Pos(x, y, zp - e["boss_depth"] - 1) * extrude(nut, e["nut_h"] + 1)

    for hx, hy, d in brd.holes:
        if d < 2.0:
            continue  # the Tag-Connect legs
        base += _cyl(hx, hy, e["floor"] - 0.1, zb, e["standoff_d"])
        base -= _cyl(hx, hy, e["floor"] + 0.6, zb + 1, e["standoff_pilot_d"])

    # USB-C: an outer pocket so the plug reaches the receptacle, the plug's opening, and the port board's standoffs.
    s0 = y0 - w
    base -= _box(
        gx - u["pocket_w"] / 2,
        gx + u["pocket_w"] / 2,
        s0 - 1,
        s0 + w - u["port_wall"],
        uz - u["pocket_h"] / 2,
        uz + u["pocket_h"] / 2,
    )
    base -= _box(gx - u["cut_w"] / 2, gx + u["cut_w"] / 2, s0 - 1, y0 + 1, uz - u["cut_h"] / 2, uz + u["cut_h"] / 2)
    for sx in (-1, 1):
        px, py = gx + sx * (u["board_w"] / 2 - u["standoff_d"] / 2), fy + u["board_l"] - u["standoff_d"] / 2
        base += _cyl(px, py, e["floor"] - 0.1, bz1 - u["board_t"], u["standoff_d"])
        base -= _cyl(px, py, e["floor"] + 0.6, bz1, u["pilot_d"])

    # Camera-style 1/4"-20 socket, flush in the flat bottom, outside the seal. From the plate face up: a shelf
    # the nut bears on when the screw pulls, then the nut's pocket. The nut goes in through a hex opening in the
    # bottom face beside the socket and slides along -x -> +x over a detent onto the shelf. A housing walls the
    # pocket off from the cavity.
    sk = p["socket"]
    sx, pz = sk["x"], sk["shelf"]  # pz: the pocket floor, where the nut sits
    ex = sx - sk["slide"]  # the entry opening's axis
    ac = sk["pocket_af"] / math.sqrt(3)  # the pocket's corner radius: the nut's corners point along x
    af2 = sk["pocket_af"] / 2
    hex_ = RegularPolygon(ac, 6)
    housings = [_box(ex - ac - w, sx + ac + w, my - af2 - w, my + af2 + w, 0, pz + sk["pocket_h"] + sk["cap"])]
    cuts = _box(ex, sx, my - af2, my + af2, pz, pz + sk["pocket_h"])
    cuts += [Pos(x, my, pz) * extrude(hex_, sk["pocket_h"]) for x in (ex, sx)]
    cuts += Pos(ex, my, -1) * extrude(hex_, pz + 1.1)  # the entry, through the shelf
    cuts += _cyl(sx, my, -1, pz + 0.1, sk["bore_d"])
    rx = (ex + ac + sx - ac) / 2  # the detent, between the entry and the seat
    detent = _box(rx - 0.3, rx + 0.3, my - af2, my + af2, pz, pz + sk["detent"])
    nut = Pos(sx, my, pz) * extrude(RegularPolygon(sk["nut_af"] / math.sqrt(3), 6), sk["nut_h"])
    items.append(Item("socket_nut", nut, sk["nut_mass"]))

    # Strap bars: at each long side's bottom edge the strap (or a lark's-headed rope loop) goes up behind a
    # bar and out through a window in the side wall. Housings wall both paths off from the cavity.
    sb = p["strap_bar"]
    t, g, hw_ = sb["bar"], sb["gap"], sb["w"] / 2
    for s in (-1, 1):
        face = my + s * W / 2

        def band(u0, u1, z0, z1, x=hw_, _face=face, _s=s):  # a box u0..u1 in from this side's outer face
            ya, yb = _face - _s * u0, _face - _s * u1
            return _box(sx - x, sx + x, min(ya, yb), max(ya, yb), z0, z1)

        housings.append(band(0, t + g + w, 0, t + g + w, hw_ + w))
        cuts += band(t, t + g, -1, t + g) + band(-1, t + g, t, t + g)
    housings = [h & outer for h in housings]
    base = base + housings - cuts + detent

    # --- Lid ---------------------------------------------------------------------------------------------
    lid_void = Plane.XY.offset(zp - 1) * extrude(rim_inner, e["lid_band"] + 1)
    lid_void += Plane.XY.offset(zp + e["lid_band"]) * extrude(main, roof - zp - e["lid_band"])
    lid = split(outer, Plane.XY.offset(zp), keep=Keep.TOP) - lid_void
    lid = lid + [_cyl(x, y, zp, H, e["boss_d"]) & outer for x, y in bosses]
    for x, y in bosses:
        lid -= _cyl(x, y, zp - 1, H + 1, e["screw_clear_d"])
        lid -= _cyl(x, y, zp + e["lid_under_head"], H + 1, e["head_d"] + 2 * e["counterbore_clear"])
    # The button sits in a well: the recess is the strap guard, its floor the panel the button clamps.
    lid += _cyl(bx, by, panel - e["roof"], H, b["recess_d"] + 2 * w) & outer
    lid -= _cyl(bx, by, panel, H + 1, b["recess_d"])
    lid -= _cyl(bx, by, panel - e["roof"] - 1, panel + 1, b["cutout_d"])
    lid -= _cyl(vx, vy, roof - 1, H + 1, v["hole_d"])

    envelope = outer - _cyl(bx, by, panel, H + 1, b["recess_d"]) - cuts  # the socket and the bars flood
    stretch = e["o_ring_stretch"]
    inner_len = groove_in.faces()[0].outer_wire().length
    report = {
        "outer_mm": (round(L, 1), round(W, 1), H),
        "section_y": round(by, 1),
        "socket_y": round(my, 1),
        "seal_path_mm": round(path.faces()[0].outer_wire().length, 1),
        "o_ring_id_mm": round(inner_len / math.pi / (1 + stretch), 1),
        "socket_depth_mm": round(pz + sk["pocket_h"], 2),  # plate face to the cap: the longest screw that fits
        "seal_wall_mm": round(cuts.distance_to(base_void - housings), 2),  # outside cuts to the sealed cavity
    }
    return Tag(base, lid, envelope, items, report)


def assembly(tag: Tag) -> Compound:
    """Base, lid, rev B as KiCad exports it with its part models, and the purchased parts, in place: one STEP to
    review in FreeCAD (ADR 0084). Needs kicad-cli; the part models come from `just hw-models`."""
    ox, oy = board3d.read().origin  # KiCad's STEP then lands in board3d's frame, the board's bottom at z = 0
    with tempfile.TemporaryDirectory() as tmp:
        step = Path(tmp) / "board.step"
        subprocess.run(["kicad-cli", "pcb", "export", "step", str(board3d.PCB), "-o", str(step), "-f",
                        "--subst-models", "--user-origin", f"{ox}x{oy}mm"], check=True, capture_output=True)  # fmt: skip
        board = import_step(str(step))
    board = Pos(0, 0, next(i for i in tag.items if i.name == "board").solid.bounding_box().min.Z) * board
    board.label = "board"
    shells = []
    for name, solid in (("base", tag.base), ("lid", tag.lid)):
        s = copy.copy(solid)  # label and colour a copy: the Tag's shells stay as built
        s.label, s.color = name, Color(0.95, 0.75, 0.1)  # high-visibility resin (spec 23 E5)
        shells.append(s)
    parts = []
    for it in tag.items:
        if not (it.on_board or it.name == "board"):  # footprint keep-outs: the board's own models stand in for them
            s = copy.copy(it.solid)
            s.label = it.name
            parts.append(s)
    return Compound(label="tag", children=[*shells, board, Compound(label="parts", children=parts)])


def _mesh(solid: Solid):
    import numpy as np
    import pyvista as pv

    verts, tris = solid.tessellate(0.05, 0.3)
    v = np.array([(p.X, p.Y, p.Z) for p in verts])
    return pv.PolyData(v, np.hstack([[3, *t] for t in tris]))


def render(tag: Tag, path, view: str = "iso", explode: float = 0.0, section: float | None = None) -> None:
    """A PNG of the tag: shells translucent, contents opaque. `section` cuts at that y."""
    import pyvista as pv

    pl = pv.Plotter(off_screen=True, window_size=(1400, 1000))
    pl.set_background("white")
    shells = [(tag.base, "#ff7a00", 0.0), (tag.lid, "#ffb000", explode)]
    for s, colour, dz in shells:
        m = _mesh(Pos(0, 0, dz) * s)
        if section is not None:
            m = m.clip(normal=(0, 1, 0), origin=(0, section, 0), invert=False)
        pl.add_mesh(m, color=colour, opacity=0.35 if section is None else 1.0, smooth_shading=True)
    palette = {"board": "#1a7f37", "cell": "#5a6b7d", "usb_c": "#888888"}
    for it in tag.items:
        m = _mesh(Pos(0, 0, explode if it.side == "lid" else 0) * it.solid)
        if section is not None:
            m = m.clip(normal=(0, 1, 0), origin=(0, section, 0), invert=False)
            if m.n_points == 0:
                continue
        pl.add_mesh(m, color=palette.get(it.name, "#3060c0"), opacity=1.0)
    if view == "top":
        pl.view_xy()
    elif view == "front":
        pl.view_xz()
    elif view == "under":
        pl.view_vector((-1, -1.2, -1.1), viewup=(0, 0, 1))
    else:
        pl.view_isometric()
    pl.camera.zoom(1.3)
    pl.screenshot(str(path))


def interference(tag: Tag, gap: float | None = None, tol: float = 1e-3) -> list[str]:
    """Every clash: an item overlapping a shell, two items overlapping, or two items closer than `gap`.

    Items may touch the shells (they sit on the floor, the roof or a wall). Board keep-outs may touch the
    board and each other (KiCad's DRC owns courtyards); everything else keeps `gap` from everything else,
    the board included, because prints vary by +-0.3 mm (spec 23.2).
    """
    gap = load()["enclosure"]["part_gap"] if gap is None else gap
    found = []
    for it in tag.items:
        for name, shell in (("base", tag.base), ("lid", tag.lid)):
            v = (it.solid & shell).volume
            if v > tol:
                found.append(f"{it.name} overlaps the {name} by {v:.2f} mm³")
    for i, a in enumerate(tag.items):
        for b in tag.items[i + 1 :]:
            if (a.on_board or a.name == "board") and (b.on_board or b.name == "board"):
                continue
            ba, bb = a.solid.bounding_box(), b.solid.bounding_box()
            near = all(
                getattr(ba.min, k) - gap < getattr(bb.max, k) and getattr(bb.min, k) - gap < getattr(ba.max, k)
                for k in "XYZ"
            )
            if not near:
                continue
            if (a.solid & b.solid).volume > tol:
                found.append(f"{a.name} overlaps {b.name}")
            elif (d := a.solid.distance_to(b.solid)) < gap - 1e-6:
                found.append(f"{a.name} is {d:.2f} mm from {b.name}, under {gap} mm")
    return found


def mass_model(tag: Tag, cfg: dict | None = None) -> tuple[float, tuple[float, float, float]]:
    """Total mass (g) and centre of mass: shells from their volume and density, items from the table."""
    cfg = cfg or load()
    rho = cfg["enclosure"]["shell_density"] / 1000.0  # g/cm³ -> g/mm³
    parts = [(s.volume * rho, tuple(s.center())) for s in (tag.base, tag.lid)]
    parts += [(it.mass, tuple(it.solid.center())) for it in tag.items if it.mass]
    parts += [(m, tuple(tag.base.center())) for m in cfg["parts"].get("loose", {}).values()]
    total = sum(m for m, _ in parts)
    g = [sum(m * c[k] for m, c in parts) / total for k in range(3)]
    return total, (g[0], g[1], g[2])


def float_check(tag: Tag, cfg: dict | None = None, extra: float = 0.0, pitch: float = 1.0) -> dict:
    """Where the sealed tag floats (spec 23.1, E2). `extra` adds a mass (g) below the socket: what stays on it."""
    import numpy as np

    from beacon_hw import hydro

    cfg = cfg or load()
    mass, g = mass_model(tag, cfg)
    envelope = tag.outer
    pts = hydro.interior_points(_mesh(envelope).clean(tolerance=1e-4, absolute=True).triangulate(), pitch)
    cog = np.array(g)
    if extra:
        bb = envelope.bounding_box()
        bottom = np.array([(bb.min.X + bb.max.X) / 2, (bb.min.Y + bb.max.Y) / 2, bb.min.Z - 8.0])
        cog = (cog * mass + bottom * extra) / (mass + extra)
        mass += extra
    found = hydro.attitudes(pts, pitch**3, mass, cog)
    out = {
        "mass_g": round(mass, 1),
        "volume_cm3": round(len(pts) * pitch**3 / 1000, 1),
        "reserve": round(hydro.reserve_buoyancy(pts, pitch**3, mass), 3),
        "floats": bool(found),
    }
    if found:
        best = found[0]
        out["lid_tilt_deg"] = round(math.degrees(math.acos(max(-1.0, min(1.0, best.up[2])))), 1)
        out["freeboard_mm"] = round(best.freeboard, 1)
        out["draft_mm"] = round(best.draft, 1)
        out["stable_attitudes"] = len(found)
    return out

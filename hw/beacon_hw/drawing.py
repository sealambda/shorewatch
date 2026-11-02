"""Engineering drawing of the tag enclosure (spec 23.12), drawn from the CAD model by hidden-line removal.

One A3 sheet in first-angle projection: bottom, front, top and end views at 1:1; section A-A through the
socket channel; section B-B across the strap bars with detail C of the mount at 2:1; an isometric view from
below; notes and a title block. Hidden lines are omitted, and purchased parts are grey boxes.
"""

from build123d import Align, Box, Compound, GeomType, Pos

from beacon_hw import enclosure

W, H = 420.0, 297.0  # A3 landscape, mm
THICK, THIN = 0.5, 0.25  # ISO 128 line widths
FONT = "DejaVu Sans, Helvetica, Arial, sans-serif"

# Viewport direction, up vector, and the world -> 2D mapping project_to_viewport uses for each.
VIEWS = {
    "front": ((0, -1000, 0), (0, 0, 1), lambda x, y, z: (x, z)),
    "top": ((0, 0, 1000), (0, 1, 0), lambda x, y, z: (x, y)),
    "bottom": ((0, 0, -1000), (0, -1, 0), lambda x, y, z: (x, -y)),
    "end": ((-1000, 0, 0), (0, 0, 1), lambda x, y, z: (-y, z)),
}
ISO = ((-1000, -1100, -800), (0, 0, 1))  # from below the -x, -y corner: socket, nut channel, strap window
GREY = {"board": "#555", "socket_nut": "url(#steel)"}  # other purchased parts: light grey


def _polyline(edge, step=0.2):
    if edge.geom_type == GeomType.LINE:
        ts = [0.0, 1.0]
    else:
        n = max(8, int(edge.length / step))
        ts = [i / n for i in range(n + 1)]
    return [(p.X, p.Y) for p in (edge.position_at(t) for t in ts)]


def _visible(shape, origin, up):
    vis, _ = shape.project_to_viewport(origin, up, (0, 0, 0))
    return [_polyline(e) for e in vis]


class Place:
    """Puts a view's 2D coordinates on the sheet: (u, v) at (uc, vc) lands on (cx, cy), scaled by s."""

    def __init__(self, cx, cy, s, uc, vc, mapping=None):
        self.cx, self.cy, self.s, self.uc, self.vc, self.m = cx, cy, s, uc, vc, mapping

    def uv(self, u, v):
        return self.cx + self.s * (u - self.uc), self.cy - self.s * (v - self.vc)

    def w(self, x, y, z):
        return self.uv(*self.m(x, y, z))


class Sheet:
    def __init__(self):
        self.el: list[str] = []

    def add(self, s: str) -> None:
        self.el.append(s)

    def lines(self, pls, place, width=THICK, extra=""):
        d = " ".join("M" + " L".join("{:.2f},{:.2f}".format(*place.uv(*p)) for p in pl) for pl in pls if len(pl) > 1)
        if d:
            self.add(
                f'<path d="{d}" fill="none" stroke="#000" stroke-width="{width}" stroke-linejoin="round" {extra}/>'
            )

    def line(self, x1, y1, x2, y2, width=THIN, extra=""):
        self.add(
            f'<line x1="{x1:.2f}" y1="{y1:.2f}" x2="{x2:.2f}" y2="{y2:.2f}" stroke="#000" stroke-width="{width}" {extra}/>'
        )

    def text(self, x, y, s, size=3.5, anchor="middle", rot=0, weight="normal"):
        tr = f' transform="rotate({rot} {x:.2f} {y:.2f})"' if rot else ""
        self.add(
            f'<text x="{x:.2f}" y="{y:.2f}" font-size="{size}" font-weight="{weight}" text-anchor="{anchor}"{tr}>{s}</text>'
        )

    def centre(self, x1, y1, x2, y2):
        self.line(x1, y1, x2, y2, extra='stroke-dasharray="6 1 1 1"')

    def dim_h(self, xa, xb, ya, yb, y, label):
        """Horizontal dimension between (xa, ya) and (xb, yb), its line at sheet height y."""
        for x, yf in ((xa, ya), (xb, yb)):
            self.line(x, yf + (1 if y > yf else -1), x, y + (1.5 if y > yf else -1.5))
        self._arrows(xa, y, xb, y)
        self.text((xa + xb) / 2, y - 1, label)

    def dim_v(self, ya, yb, xa, xb, x, label):
        """Vertical dimension between (xa, ya) and (xb, yb), its line at sheet x."""
        for yf, xf in ((ya, xa), (yb, xb)):
            self.line(xf + (1 if x > xf else -1), yf, x + (1.5 if x > xf else -1.5), yf)
        self._arrows(x, ya, x, yb)
        self.text(x - 1, (ya + yb) / 2, label, rot=-90)

    def _arrows(self, x1, y1, x2, y2):
        n = abs(x2 - x1) + abs(y2 - y1)
        if n >= 7:
            self.line(x1, y1, x2, y2, extra='marker-start="url(#arr)" marker-end="url(#arr)"')
            return
        # Too short for arrows inside: arrows outside, pointing in.
        dx, dy = (x2 - x1) / n, (y2 - y1) / n
        self.line(x1, y1, x2, y2)
        self.line(x1 - 4 * dx, y1 - 4 * dy, x1, y1, extra='marker-end="url(#arr)"')
        self.line(x2 + 4 * dx, y2 + 4 * dy, x2, y2, extra='marker-end="url(#arr)"')

    def leader(self, x, y, tx, ty, label, anchor="start"):
        self.line(x, y, tx, ty, extra='marker-start="url(#dot)"')
        self.line(tx, ty, tx + (12 if anchor == "start" else -12), ty)
        self.text(tx + (13 if anchor == "start" else -13), ty + 1.2, label, anchor=anchor)

    def svg(self) -> str:
        defs = """<defs>
<marker id="arr" viewBox="0 0 10 10" refX="10" refY="5" markerUnits="userSpaceOnUse" markerWidth="3" markerHeight="3"
 orient="auto-start-reverse"><path d="M0,1.8 L10,5 L0,8.2 z"/></marker>
<marker id="dot" viewBox="0 0 10 10" refX="5" refY="5" markerUnits="userSpaceOnUse" markerWidth="1.2" markerHeight="1.2">
<circle cx="5" cy="5" r="5"/></marker>
<pattern id="hatch" width="1.6" height="1.6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
<rect width="1.6" height="1.6" fill="#fff"/><line x1="0" y1="0" x2="0" y2="1.6" stroke="#000" stroke-width="0.18"/></pattern>
<pattern id="hatch2" width="1.6" height="1.6" patternUnits="userSpaceOnUse" patternTransform="rotate(-45)">
<rect width="1.6" height="1.6" fill="#fff"/><line x1="0" y1="0" x2="0" y2="1.6" stroke="#000" stroke-width="0.18"/></pattern>
<pattern id="steel" width="0.8" height="0.8" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
<rect width="0.8" height="0.8" fill="#fff"/><line x1="0" y1="0" x2="0" y2="0.8" stroke="#000" stroke-width="0.15"/></pattern>
</defs>"""
        return (
            f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}mm" height="{H}mm" viewBox="0 0 {W} {H}" '
            f'font-family="{FONT}">{defs}<rect width="{W}" height="{H}" fill="#fff"/>{"".join(self.el)}</svg>\n'
        )


def _half(axis: str, at: float):
    """The half-space kept by a section at `axis` = `at`: the side away from the viewer."""
    o = {"x": Pos(at, -500, -500), "y": Pos(-500, at, -500)}[axis]
    return o * Box(1000, 1000, 1000, align=Align.MIN)


def _cut_faces(solid, axis: str, at: float):
    k = axis.upper()
    return [
        f
        for f in solid.faces()
        if abs(getattr(f.center(), k) - at) < 1e-4 and abs(abs(getattr(f.normal_at(), k)) - 1) < 1e-6
    ]


def _face_path(face, place) -> str:
    parts = []
    for w in (face.outer_wire(), *face.inner_wires()):
        n = max(24, int(w.length / 0.2))
        pts = (w.position_at(i / n) for i in range(n))
        parts.append("M" + " L".join("{:.2f},{:.2f}".format(*place.w(p.X, p.Y, p.Z)) for p in pts) + " Z")
    return " ".join(parts)


def _section(sh, tag, axis, at, view, place, clip=None):
    """Hatched cut faces of the shells, filled cut faces of the parts, and the visible edges beyond."""
    half = _half(axis, at)
    cut = {"base": tag.base & half, "lid": tag.lid & half}
    for it in tag.items:
        c = it.solid & half
        if c.volume > 1e-6:
            cut[it.name] = c
    g = f'<g clip-path="url(#{clip})">' if clip else "<g>"
    sh.add(g)
    for name, s in cut.items():
        fill = {"base": "url(#hatch)", "lid": "url(#hatch2)"}.get(name, GREY.get(name, "#ddd"))
        for f in _cut_faces(s, axis, at):
            sh.add(f'<path d="{_face_path(f, place)}" fill="{fill}" fill-rule="evenodd" stroke="none"/>')
    o, up, _ = VIEWS[view]
    sh.lines(_visible(Compound(list(cut.values())), o, up), place)
    sh.add("</g>")


def build(tag=None) -> str:
    tag = tag or enclosure.build()
    cfg = enclosure.load()
    e, p = cfg["enclosure"], cfg["parts"]
    sk, sb = p["socket"], p["strap_bar"]
    bb = tag.outer.bounding_box()
    X0, X1, Y0, Y1, Ht = bb.min.X, bb.max.X, bb.min.Y, bb.max.Y, bb.max.Z
    mx, my = (X0 + X1) / 2, (Y0 + Y1) / 2
    sx = sk["x"]
    zp = e["parting"] + e["plinth"]
    pz = sk["shelf"]
    ztop = pz + sk["pocket_h"]
    items = {it.name: it for it in tag.items}
    btn = items["button"].solid.bounding_box()
    bx, by = btn.center().X, btn.center().Y
    sh = Sheet()
    num = lambda v: f"{v:.1f}".rstrip("0").rstrip(".")  # noqa: E731

    # Frame (ISO 5457: 20 mm filing margin on the left, 10 mm elsewhere).
    sh.add(f'<rect x="20" y="10" width="{W - 30}" height="{H - 20}" fill="none" stroke="#000" stroke-width="0.7"/>')

    shell = Compound([tag.base, tag.lid, items["button"].solid])
    cx = 100.0  # the column of bottom, front, top views and section A-A

    def view(name, cx_, cy_):
        """Draws a view of the closed tag; returns its placement and its extent on the sheet."""
        o, up, m = VIEWS[name]
        pl = Place(cx_, cy_, 1.0, *m(mx, my, Ht / 2), m)
        pls = _visible(shell, o, up)
        sh.lines(pls, pl)
        pts = [pl.uv(*q) for p_ in pls for q in p_]
        return pl, (min(q[0] for q in pts), min(q[1] for q in pts), max(q[0] for q in pts), max(q[1] for q in pts))

    # --- Bottom view (above the front view in first angle: the front face is at its top) ------------
    bot, (xl, yt, xr, yb) = view("bottom", cx, 52)
    ax, ay = bot.w(sx, my, 0)
    sh.centre(ax - 9, ay, ax + 9, ay)
    sh.centre(ax, ay - 9, ax, ay + 9)
    sh.dim_h(xl, ax, yb, ay + 4, yb + 7, num(sx - X0))  # socket from the -x end
    s0, s1 = bot.w(sx - sb["w"] / 2, Y0, 0)[0], bot.w(sx + sb["w"] / 2, Y0, 0)[0]
    sh.dim_h(s0, s1, yt, yt, yt - 6, num(sb["w"]))
    sh.leader(ax + 2.5, ay - 2.5, xr - 30, yt + 12, '1/4"-20 UNC, captive A4 nut')
    nx, ny = bot.w(sx - sk["slide"], my, 0)
    sh.leader(nx - 2, ny + 3, nx - 8, ny + 14, "nut entry")
    sh.leader(s1 - 3, yt + 1, xr - 22, yt - 6, "strap slot, both sides")
    sh.text(xl, yb + 16, "BOTTOM", size=4.5, anchor="start", weight="bold")

    # --- Front view (from -y) ----------------------------------------------------------------------------
    fr, _ = view("front", cx, 122)
    fl, fb = fr.w(X0, 0, 0)
    _, ft = fr.w(X1, 0, Ht)
    sh.dim_v(fb, ft, fl, fl, fl - 16, num(Ht))
    _, zpy = fr.w(0, 0, zp)
    sh.dim_v(fb, zpy, fl, fl, fl - 8, num(zp))
    sh.leader(fl + 1, zpy, fl + 14, ft - 5, "seal plane")
    sh.text(fl, fb + 9, "FRONT (−Y)", size=4.5, anchor="start", weight="bold")

    # --- Top view (below the front view), with the cutting planes A-A and B-B -----------------------
    tp, _ = view("top", cx, 182)
    tl, tt = tp.w(X0, Y1, Ht)
    tr, tb = tp.w(X1, Y0, Ht)
    sh.dim_h(tl, tr, tb, tb, tb + 7, num(X1 - X0))
    sh.dim_v(tb, tt, tl, tl, tl - 8, num(Y1 - Y0))
    bxs, bys = tp.w(bx, by, Ht)
    sh.centre(bxs - 13, bys, bxs + 13, bys)
    sh.centre(bxs, bys - 13, bxs, bys + 13)
    sh.leader(bxs + 6, bys - 6, bxs + 18, tt - 5, "SOS button in Ø22 well")
    ya = tp.w(0, my, 0)[1]
    sh.line(tl - 5, ya, tr + 5, ya, width=0.35, extra='stroke-dasharray="8 1.5 1.5 1.5"')
    for x in (tl - 5, tr + 5):
        sh.line(x, ya, x, ya - 5, width=0.5, extra='marker-end="url(#arr)"')
        sh.text(x, ya + 4.5, "A", size=4.5, weight="bold")
    xb = tp.w(sx, 0, 0)[0]
    sh.line(xb, tt - 5, xb, tb + 3, width=0.35, extra='stroke-dasharray="8 1.5 1.5 1.5"')
    for y in (tt - 5, tb + 3):
        sh.line(xb, y, xb + 5, y, width=0.5, extra='marker-end="url(#arr)"')
        sh.text(xb - 3, y + 1.5, "B", size=4.5, weight="bold")
    sh.text(tl, tb + 14, "TOP", size=4.5, anchor="start", weight="bold")

    # --- End view (from -x, right of the front view in first angle) -----------------------------------
    en, _ = view("end", 205, 122)
    el, eb = en.w(0, Y1, 0)
    sh.text(el, eb + 9, "END (−X)", size=4.5, anchor="start", weight="bold")

    # --- Section A-A (through the socket and its nut entry, from -y), and detail D at 2:1 -------------
    m_fr = VIEWS["front"][2]
    aa = Place(cx, 248, 1.0, *m_fr(mx, my, Ht / 2), m_fr)
    _section(sh, tag, "y", my, "front", aa)
    al, ab = aa.w(X0, 0, 0)
    sax, _ = aa.w(sx, 0, 0)
    sh.dim_h(al, sax, ab, ab, ab + 9, num(sx - X0))
    sh.text(al, ab + 16, "SECTION A–A", size=4.5, anchor="start", weight="bold")
    ac = sk["pocket_af"] / 3**0.5
    ex = sx - sk["slide"]
    d0, d1, dz2 = ex - ac - 4, sx + ac + 4, ztop + sk["cap"] + 2
    r0, rt = aa.w(d0, 0, dz2)
    r1, _ = aa.w(d1, 0, 0)
    sh.add(
        f'<rect x="{r0:.2f}" y="{rt:.2f}" width="{r1 - r0:.2f}" height="{ab - rt + 2:.2f}" rx="3" '
        f'fill="none" stroke="#000" stroke-width="{THIN}" stroke-dasharray="3 1"/>'
    )
    sh.text(r1 + 3.5, ab + 5.5, "D", size=4.5, weight="bold")

    dd = Place(207, 52, 2.0, *m_fr((d0 + d1) / 2, my, dz2 / 2), m_fr)
    q0, qt = dd.w(d0, 0, dz2)
    q1, qb = dd.w(d1, 0, -1)
    sh.add(
        f'<clipPath id="detailD"><rect x="{q0:.2f}" y="{qt:.2f}" width="{q1 - q0:.2f}" height="{qb - qt:.2f}"/></clipPath>'
    )
    _section(sh, tag, "y", my, "front", dd, clip="detailD")
    ux, uz0 = dd.w(sx, 0, 0)
    exs, _ = dd.w(ex, 0, 0)
    sh.centre(ux, qb + 2, ux, qt - 2)
    sh.centre(exs, qb + 2, exs, qt - 2)
    sh.dim_h(exs, ux, qb, qb, qb + 7, num(sk["slide"]))
    e0, _ = dd.w(ex - ac, 0, 0)
    e1, _ = dd.w(ex + ac, 0, 0)
    sh.dim_h(e0, e1, uz0, uz0, qb + 14, f"{num(2 * ac)} entry")
    rx = (ex + ac + sx - ac) / 2
    dx_, dy_ = dd.w(rx, 0, pz + sk["detent"])
    sh.leader(dx_, dy_, q0 + 30, qt - 6, f"{num(sk['detent'])} detent")
    _, zt = dd.w(0, 0, ztop)
    sh.dim_v(uz0, zt, q1, q1, q1 + 6, num(ztop))
    sh.text(q0, qb + 22, "DETAIL D (2:1)", size=4.5, anchor="start", weight="bold")

    # --- Section B-B (across the strap bars, from -x), and detail C at 2:1 ---------------------------
    m_end = VIEWS["end"][2]
    bbp = Place(205, 180, 1.0, *m_end(mx, my, Ht / 2), m_end)
    _section(sh, tag, "x", sx, "end", bbp)
    bl, bbot = bbp.w(0, Y1, 0)
    br, _ = bbp.w(0, Y0, 0)
    sh.text(bl, bbot + 13, "SECTION B–B", size=4.5, anchor="start", weight="bold")
    # the detail's boundary on B-B
    dz = ztop + sk["cap"] + 2.5
    _, dtop = bbp.w(0, 0, dz)
    sh.add(
        f'<rect x="{bl - 2:.2f}" y="{dtop:.2f}" width="{br - bl + 4:.2f}" height="{bbot - dtop + 2:.2f}" rx="3" '
        f'fill="none" stroke="#000" stroke-width="{THIN}" stroke-dasharray="3 1"/>'
    )
    sh.text(br + 5, dtop + 2, "C", size=4.5, weight="bold")

    dc = Place(318, 52, 2.0, *m_end(mx, my, dz / 2 - 0.5), m_end)
    dl, db = dc.w(0, Y1 + 1, -1)
    dr, dt = dc.w(0, Y0 - 1, dz)
    sh.add(
        f'<clipPath id="detail"><rect x="{dl:.2f}" y="{dt:.2f}" width="{dr - dl:.2f}" height="{db - dt:.2f}"/></clipPath>'
    )
    _section(sh, tag, "x", sx, "end", dc, clip="detail")
    # socket stack on its axis
    ux, _ = dc.w(0, my, 0)
    sh.centre(ux, db + 2, ux, dt - 2)
    _, z0 = dc.w(0, 0, 0)
    _, z1 = dc.w(0, 0, pz)
    _, z2 = dc.w(0, 0, ztop)
    _, z3 = dc.w(0, 0, ztop + sk["cap"])
    xn = dc.w(0, my - sk["pocket_af"] / 2, 0)[0]
    for ya_, yb_, lab in ((z0, z1, num(pz)), (z1, z2, num(sk["pocket_h"])), (z2, z3, num(sk["cap"]))):
        sh.dim_v(ya_, yb_, xn, xn, xn + 9, lab)
    b0, _ = dc.w(0, my + sk["bore_d"] / 2, 0)
    b1, _ = dc.w(0, my - sk["bore_d"] / 2, 0)
    sh.dim_h(b0, b1, z0, z0, z0 + 7, f"Ø{num(sk['bore_d'])}")
    # the -y strap bar (right on the sheet): bar, strap path, housing
    t, g = sb["bar"], sb["gap"]
    fx = dc.w(0, Y0, 0)[0]
    _, zb1 = dc.w(0, 0, t)
    _, zb2 = dc.w(0, 0, t + g)
    sh.dim_v(z0, zb1, fx, fx, fx + 7, num(t))
    sh.dim_v(zb1, zb2, fx, fx, fx + 7, num(g))
    i1 = dc.w(0, Y0 + t, 0)[0]
    i2 = dc.w(0, Y0 + t + g, 0)[0]
    sh.dim_h(i2, i1, z0, z0, z0 + 7, num(g))
    sh.dim_h(i1, fx, z0, z0, z0 + 7, num(t))
    sh.leader((i1 + fx) / 2, (z0 + zb1) / 2 - 0.3, fx - 8, dt - 6, "strap bar", anchor="end")
    sh.text(dl, db + 15, "DETAIL C (2:1)", size=4.5, anchor="start", weight="bold")

    # --- Isometric from below -----------------------------------------------------------------------
    o, up = ISO
    pls = _visible(Compound([tag.base, tag.lid]), o, up)
    us = [q[0] for pl in pls for q in pl]
    vs = [q[1] for pl in pls for q in pl]
    iso = Place(330, 140, 0.9, (min(us) + max(us)) / 2, (min(vs) + max(vs)) / 2)
    sh.lines(pls, iso, width=0.35)
    sh.text(285, 182, "FROM BELOW (scale 0.9:1)", size=4.5, anchor="start", weight="bold")

    # --- Notes and title block ----------------------------------------------------------------------
    notes = [
        "NOTES",
        "1. Dimensions in mm. Hidden lines omitted. Purchased parts shown grey, simplified.",
        '2. Socket: 1/4"-20 UNC on a captive 316 (A4) hex nut, ASME B18.2.2, 7/16" AF × 7/32". The nut',
        "    goes in through the hex entry, slides over the detent onto the shelf. No printed thread.",
        f"3. Strap bars on both long sides: {num(sb['w'])} × {num(g)} slots for a 25 mm strap or a rope loop.",
        "4. Every outside cut keeps ≥ 1.5 mm from the sealed cavity (2.0 as drawn).",
        "5. Face seal: EPDM 70 O-ring, 2.0 mm cord, in the base (spec 23.2).",
        "6. Initial guesses until the fit print (spec 23.9). Print tolerance ±0.3.",
    ]
    for i, n in enumerate(notes):
        sh.text(252, 198 + i * 5.2, n, size=3.2 if i else 3.8, anchor="start", weight="bold" if i == 0 else "normal")

    tx, ty, tw, th = 250.0, 245.0, 160.0, 42.0
    sh.add(f'<rect x="{tx}" y="{ty}" width="{tw}" height="{th}" fill="none" stroke="#000" stroke-width="0.7"/>')
    for yy in (ty + 14, ty + 24, ty + 33):
        sh.line(tx, yy, tx + tw, yy, width=0.35)
    for xx in (tx + 45, tx + 90, tx + 125):
        sh.line(xx, ty + 14, xx, ty + 24, width=0.35)
    sh.text(tx + 3, ty + 6.5, "TAG ENCLOSURE · BASE AND LID", size=5.5, anchor="start", weight="bold")
    sh.text(tx + 3, ty + 11.5, "beacon · rev B board · spec 23.8, 23.12 · ADR 0083", size=3.2, anchor="start")
    cells = [("SCALE", "1:1 (C, D 2:1)"), ("UNITS", "mm"), ("SHEET", "A3"), ("PROJECTION", "")]
    for (k, v), x in zip(cells, (tx, tx + 45, tx + 90, tx + 125), strict=True):
        sh.text(x + 2, ty + 17.5, k, size=2.2, anchor="start")
        sh.text(x + 2, ty + 22, v, size=3.5, anchor="start")
    # first-angle symbol: the cone's side view left, its end view right (ISO 5456-2)
    px, py = tx + 147, ty + 21
    sh.add(
        f'<path d="M{px - 11},{py - 1.7} L{px - 3},{py - 3} L{px - 3},{py + 3} L{px - 11},{py + 1.7} Z" '
        f'fill="none" stroke="#000" stroke-width="0.3"/>'
    )
    sh.add(f'<circle cx="{px + 5}" cy="{py}" r="3" fill="none" stroke="#000" stroke-width="0.3"/>')
    sh.add(f'<circle cx="{px + 5}" cy="{py}" r="1.7" fill="none" stroke="#000" stroke-width="0.3"/>')
    sh.text(
        tx + 2,
        ty + 29.5,
        "MATERIAL  SLA resin, translucent high-visibility (prototype, spec 23.2)",
        size=2.8,
        anchor="start",
    )
    sh.text(
        tx + 2,
        ty + 38.5,
        "Generated by just hw-enclosure from hw/beacon_hw/enclosure.py. Do not edit: change the model.",
        size=2.6,
        anchor="start",
    )
    return sh.svg()

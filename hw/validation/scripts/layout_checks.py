"""Layout measurements on the board file (PCB_VALIDATION_PLAN 5.1–5.4).

Writes out/layout.md:
- the coordinate check: track ends that land on a pad of their net (proves the pad
  transform below is right before anything else is measured with it);
- decoupling: every capacitor between a supply net and GND, its nearest IC supply pad on
  that net (pad edge to pad edge), and its nearest GND via;
- track widths per supply net with an IPC-2221 current estimate (a first estimate, not
  IPC-2152; inner layers are taken as half the external capacity);
- the GNSS RF feed: width, length, layers, vias, the gap to coplanar ground on its layer,
  and its impedance as microstrip and as grounded coplanar waveguide (Wadell). The fab's
  calculator is the authority (UNVERIFIED until checked there);
- every keep-out rule area: layer, what it forbids, bounding box.

    python3 -I hw/validation/scripts/layout_checks.py [board.kicad_pcb]
"""

import math
import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from footprints import BOARD, OUT, find, one, parse

GND = "GND"
# Supply nets and the peak current each carries (mA), from validation/POWER_BUDGET.md.
SUPPLY_PEAK_MA = {
    "VBUS": 500,
    "VSYS": 600,
    "VBAT": 600,
    "BATT_CONN": 600,
    "BATT_MEAS": 600,
    "3V3_LDO": 350,
    "3V3": 350,
    "GNSS_3V3": 110,
    "GNSS_SW": 110,
    "VDD_NRF": 30,
    "VBUS_NRF": 10,
    "GNSS_VCC_RF": 50,
    "CHG_CE": 1,
}
RF_NETS = ("GNSS_ANT", "GNSS_SAW", "GNSS_RF")  # U.FL -> 47 pF -> SAW -> RF_IN (ADR 0124)
STACKUP = {"h_prepreg": 0.2104, "er": 4.4, "t": 0.035}  # JLC04161H-7628 (spec 21.8)
PASSIVE = ("R", "C", "L", "JP", "TP", "H", "D")


def rot(x, y, deg):
    a = math.radians(deg)
    return x * math.cos(a) + y * math.sin(a), -x * math.sin(a) + y * math.cos(a)


def board_items(tree):
    pads = []
    for fp in find(tree, "footprint"):
        ref = next((pr[2] for pr in find(fp, "property") if pr[1] == "Reference"), "?")
        at = one(fp, "at")
        fx, fy, fr = float(at[1]), float(at[2]), float(at[3]) if len(at) > 3 else 0.0
        for p in find(fp, "pad"):
            pat = one(p, "at")
            dx, dy = rot(float(pat[1]), float(pat[2]), fr)
            prot = float(pat[3]) if len(pat) > 3 else 0.0
            size = one(p, "size")
            net = one(p, "net")
            layers = one(p, "layers")[1:]
            pads.append(
                {
                    "ref": ref,
                    "num": p[1],
                    "x": fx + dx,
                    "y": fy + dy,
                    "rot": prot,
                    "w": float(size[1]),
                    "h": float(size[2]),
                    "net": net[-1] if net and len(net) > 1 else "",
                    "layers": layers,
                    "kind": p[2],
                }
            )
    segs = []
    for s in find(tree, "segment"):
        segs.append(
            {
                "a": tuple(map(float, one(s, "start")[1:3])),
                "b": tuple(map(float, one(s, "end")[1:3])),
                "w": float(one(s, "width")[1]),
                "layer": one(s, "layer")[1],
                "net": one(s, "net")[1],
            }
        )
    vias = [
        {
            "x": float(one(v, "at")[1]),
            "y": float(one(v, "at")[2]),
            "net": one(v, "net")[1],
            "size": float(one(v, "size")[1]),
        }
        for v in find(tree, "via")
    ]
    zones = []
    for z in find(tree, "zone"):
        layer = one(z, "layer")
        layers = [layer[1]] if layer else (one(z, "layers") or ["layers"])[1:]
        net = one(z, "net")
        fills = [
            (one(fp, "layer")[1], [tuple(map(float, xy[1:3])) for xy in one(fp, "pts")[1:]])
            for fp in find(z, "filled_polygon")
        ]
        poly = one(z, "polygon")
        pts = [tuple(map(float, xy[1:3])) for xy in one(poly, "pts")[1:]] if poly else []
        zones.append(
            {
                "net": net[1] if net else "",
                "layers": layers,
                "keepout": one(z, "keepout"),
                "name": (one(z, "name") or ["", ""])[1],
                "fills": fills,
                "outline": pts,
            }
        )
    return pads, segs, vias, zones


def corners(p):
    hw, hh = p["w"] / 2, p["h"] / 2
    out = []
    for cx, cy in ((-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)):
        dx, dy = rot(cx, cy, p["rot"])
        out.append((p["x"] + dx, p["y"] + dy))
    return out


def pt_seg(p, a, b):
    ax, ay = a
    bx, by = b
    dx, dy = bx - ax, by - ay
    L = dx * dx + dy * dy
    t = 0 if L == 0 else max(0, min(1, ((p[0] - ax) * dx + (p[1] - ay) * dy) / L))
    return math.hypot(p[0] - ax - t * dx, p[1] - ay - t * dy)


def poly_dist(P, Q):
    """Distance between two convex polygons' outlines (0 if they touch; overlap not detected)."""
    best = min(pt_seg(p, Q[i], Q[(i + 1) % len(Q)]) for p in P for i in range(len(Q)))
    return min(best, min(pt_seg(q, P[i], P[(i + 1) % len(P)]) for q in Q for i in range(len(P))))


def agm(a, b):
    for _ in range(40):
        a, b = (a + b) / 2, math.sqrt(a * b)
    return a


def K(k):
    return math.pi / (2 * agm(1, math.sqrt(1 - k * k)))


def gcpw_z0(w, s, h, er):
    """Grounded coplanar waveguide (conductor-backed CPW), zero thickness (Wadell 3.4.3)."""
    k = w / (w + 2 * s)
    k1 = math.tanh(math.pi * w / (4 * h)) / math.tanh(math.pi * (w + 2 * s) / (4 * h))
    r = K(k) / K(math.sqrt(1 - k * k))
    r1 = K(k1) / K(math.sqrt(1 - k1 * k1))
    eeff = (1 + er * r1 / r) / (1 + r1 / r)
    return 60 * math.pi / math.sqrt(eeff) / (r + r1), eeff


def microstrip_z0(w, h, er, t):
    """Hammerstad-Jensen with Wheeler thickness correction (as hw/beacon_hw/layout.py)."""
    if t > 0:
        w = w + t / math.pi * (1 + math.log(4 * math.e / math.sqrt((t / h) ** 2 + (1 / math.pi / (w / t + 1.1)) ** 2)))
    u = w / h
    a = 1 + math.log((u**4 + (u / 52) ** 2) / (u**4 + 0.432)) / 49 + math.log(1 + (u / 18.1) ** 3) / 18.7
    b = 0.564 * ((er - 0.9) / (er + 3)) ** 0.053
    eeff = (er + 1) / 2 + (er - 1) / 2 * (1 + 10 / u) ** (-a * b)
    f = 6 + (2 * math.pi - 6) * math.exp(-((30.666 / u) ** 0.7528))
    return 60 / math.sqrt(eeff) * math.log(f / u + math.sqrt(1 + (2 / u) ** 2))


def ipc2221_amps(width_mm, oz=1.0, dt=10.0, external=True):
    area_mil2 = width_mm / 0.0254 * oz * 1.378
    return (0.048 if external else 0.024) * dt**0.44 * area_mil2**0.725


def rf_feed(net, segs, vias, zones):
    """([(segment, gap to the nearest other copper pour on its layer, that pour's net)], GND vias within 1 mm)."""
    ns = [s for s in segs if s["net"] == net]
    out = []
    for s in ns:
        gaps = []
        for z in zones:
            if z["net"] == net:
                continue
            for layer, poly in z["fills"]:
                if layer != s["layer"]:
                    continue
                for i in range(len(poly)):
                    a, b = poly[i], poly[(i + 1) % len(poly)]
                    for t in (0.25, 0.5, 0.75):
                        m = (s["a"][0] + t * (s["b"][0] - s["a"][0]), s["a"][1] + t * (s["b"][1] - s["a"][1]))
                        gaps.append((pt_seg(m, a, b) - s["w"] / 2, z["net"]))
        out.append((s, *(min(gaps) if gaps else (float("nan"), ""))))
    near = [v for v in vias if v["net"] == GND and any(pt_seg((v["x"], v["y"]), s["a"], s["b"]) < 1.0 for s in ns)]
    return out, near


def main() -> int:
    board = Path(sys.argv[1]) if len(sys.argv) > 1 else BOARD
    pads, segs, vias, zones = board_items(parse(board.read_text()))
    lines = [
        "# Layout measurements (generated by scripts/layout_checks.py)",
        "",
        f"Board: `{board.relative_to(board.parents[2])}`",
        "",
    ]

    # 1. Coordinate check.
    ends = [(s["a"], s["net"]) for s in segs] + [(s["b"], s["net"]) for s in segs]
    on_pad = sum(any(p["net"] == n and math.hypot(p["x"] - e[0], p["y"] - e[1]) < 0.01 for p in pads) for e, n in ends)
    on_wrong = [
        (e, n, p["ref"], p["num"], p["net"])
        for e, n in ends
        for p in pads
        if p["net"] and p["net"] != n and math.hypot(p["x"] - e[0], p["y"] - e[1]) < 0.01
    ]
    lines += [
        "## Coordinate check",
        "",
        f"{on_pad} of {len(ends)} track ends sit on a pad centre of their own net; "
        f"{len(on_wrong)} sit on a pad centre of another net.",
        "",
    ]
    lines += [f"- track end {e} of net {n} on {r}.{num} ({pn})" for e, n, r, num, pn in on_wrong]

    # 2. Decoupling.
    lines += [
        "## Decoupling",
        "",
        "Edge = pad edge to pad edge. GND via = centre of the capacitor's GND pad to the nearest GND via.",
        "",
        "| Cap | Net | Nearest IC supply pad | Edge (mm) | Centre (mm) | GND via (mm) |",
        "| --- | --- | --- | --- | --- | --- |",
    ]
    by_ref = defaultdict(list)
    for p in pads:
        by_ref[p["ref"]].append(p)
    gnd_vias = [v for v in vias if v["net"] == GND]
    decoupling = []
    for ref, ps in sorted(
        by_ref.items(), key=lambda kv: (kv[0][0], int("0" + kv[0].lstrip("ABCDEFGHIJKLMNOPQRSTUVWXYZ")))
    ):
        if not ref.startswith("C") or len(ps) != 2:
            continue
        nets = {p["net"] for p in ps}
        if GND not in nets or len(nets) != 2:
            continue
        net = (nets - {GND}).pop()
        cp = next(p for p in ps if p["net"] == net)
        gp = next(p for p in ps if p["net"] == GND)
        ics = [p for p in pads if p["net"] == net and not p["ref"].startswith(PASSIVE) and p["kind"] == "smd"]
        if not ics:
            lines.append(f"| {ref} | {net} | none (no IC pad on the net) | | | |")
            continue
        best = min(ics, key=lambda q: poly_dist(corners(cp), corners(q)))
        edge = poly_dist(corners(cp), corners(best))
        centre = math.hypot(cp["x"] - best["x"], cp["y"] - best["y"])
        via = min((math.hypot(gp["x"] - v["x"], gp["y"] - v["y"]) for v in gnd_vias), default=float("nan"))
        decoupling.append((ref, net, edge))
        lines.append(f"| {ref} | {net} | {best['ref']}.{best['num']} | {edge:.2f} | {centre:.2f} | {via:.2f} |")

    # 3. Track widths.
    lines += [
        "",
        "## Supply track widths",
        "",
        "IPC-2221, 1 oz outer / 0.5 oz inner, 10 °C rise. A first estimate.",
        "",
        "| Net | Peak (mA) | Narrowest track (mm) | Layer | Capacity (mA) | Segments | Vias |",
        "| --- | --- | --- | --- | --- | --- | --- |",
    ]
    for net, peak in SUPPLY_PEAK_MA.items():
        ns = [s for s in segs if s["net"] == net]
        if not ns:
            lines.append(
                f"| {net} | {peak} | no tracks (plane, zone or absent) | | | 0 | {sum(v['net'] == net for v in vias)} |"
            )
            continue
        s = min(ns, key=lambda s: s["w"])
        ext = s["layer"] in ("F.Cu", "B.Cu")
        cap = ipc2221_amps(s["w"], 1.0 if ext else 0.5, external=ext) * 1000
        lines.append(
            f"| {net} | {peak} | {s['w']} | {s['layer']} | {cap:.0f} | {len(ns)} | {sum(v['net'] == net for v in vias)} |"
        )

    # 4. RF feed.
    lines += ["", "## RF feeds", ""]
    for net in RF_NETS:
        ns = [s for s in segs if s["net"] == net]
        length = sum(math.hypot(s["b"][0] - s["a"][0], s["b"][1] - s["a"][1]) for s in ns)
        layers = sorted({s["layer"] for s in ns})
        nvias = sum(v["net"] == net for v in vias)
        widths = sorted({s["w"] for s in ns})
        lines.append(
            f"- **{net}**: {len(ns)} segments, {length:.2f} mm, widths {widths} mm, layers {layers}, {nvias} vias."
        )
        feed, near = rf_feed(net, segs, vias, zones)
        for s, gap, gnet in feed:
            h, er, t = STACKUP["h_prepreg"], STACKUP["er"], STACKUP["t"]
            zm = microstrip_z0(s["w"], h, er, t)
            zc, eeff = gcpw_z0(s["w"], gap, h, er) if gap == gap and gap > 0 else (float("nan"), float("nan"))
            lines.append(
                f"  - segment {s['a']}→{s['b']} w {s['w']} mm on {s['layer']}: nearest other copper {gap:.3f} mm ({gnet}); "
                f"Z0 as microstrip {zm:.1f} Ω, as grounded CPW {zc:.1f} Ω (εeff {eeff:.2f})"
            )
        lines.append(f"  - GND vias within 1 mm of the feed: {len(near)}")

    # 4b. Reference planes: every track must have its plane under it along its whole length.
    # F.Cu and In1 GND; B.Cu and In2 3V3 (spec 21.8). Fills are fractured polygons: even-odd works.
    def fills_on(layer, net):
        return [poly for z in zones if z["net"] == net for lay, poly in z["fills"] if lay == layer]

    def inside(pt, poly):
        x, y, c = pt[0], pt[1], False
        for i in range(len(poly)):
            (x1, y1), (x2, y2) = poly[i], poly[(i + 1) % len(poly)]
            if (y1 > y) != (y2 > y) and x < x1 + (y - y1) * (x2 - x1) / (y2 - y1):
                c = not c
        return c

    lines += [
        "",
        "## Reference planes under tracks",
        "",
        "Samples every 0.2 mm along each track, skipping each via's and hole's own clearance hole in the plane (0.6 mm around a via, half the pad size + 0.6 mm around a hole); a sample is uncovered when no fill of the plane net on the adjacent layer contains it.",
        "",
        "| Track layer | Plane | Tracks | Samples | Uncovered samples | Nets with uncovered samples |",
        "| --- | --- | --- | --- | --- | --- |",
    ]
    # (x, y, radius of the plane's clearance hole to skip): vias 0.6 mm, a hole's pad half its size + 0.6 mm.
    holes = [(v["x"], v["y"], 0.6) for v in vias] + [
        (p["x"], p["y"], max(p["w"], p["h"]) / 2 + 0.6) for p in pads if p["kind"] in ("thru_hole", "np_thru_hole")
    ]
    for layer, plane_layer, plane_net in (("F.Cu", "In1.Cu", GND), ("B.Cu", "In2.Cu", "3V3"), ("B.Cu", "In1.Cu", GND)):
        polys = fills_on(plane_layer, plane_net)
        ts = [s for s in segs if s["layer"] == layer]
        n = bad = 0
        bad_nets = defaultdict(int)
        for s in ts:
            L = math.hypot(s["b"][0] - s["a"][0], s["b"][1] - s["a"][1])
            k = max(1, int(L / 0.2))
            for i in range(k + 1):
                pt = (s["a"][0] + (s["b"][0] - s["a"][0]) * i / k, s["a"][1] + (s["b"][1] - s["a"][1]) * i / k)
                # A via's or hole's own antipad is not a gap the track crosses.
                if any(math.hypot(pt[0] - h[0], pt[1] - h[1]) < h[2] for h in holes):
                    continue
                n += 1
                if not any(inside(pt, p) for p in polys):
                    bad += 1
                    bad_nets[s["net"]] += 1
        worst = ", ".join(f"{k} {v}" for k, v in sorted(bad_nets.items(), key=lambda kv: -kv[1])[:12])
        lines.append(f"| {layer} | {plane_net} on {plane_layer} | {len(ts)} | {n} | {bad} | {worst} |")

    # 5. Keep-outs.
    lines += [
        "",
        "## Keep-out rule areas",
        "",
        "| Name | Layers | Forbids | Bounding box x, y (mm) |",
        "| --- | --- | --- | --- |",
    ]
    for z in zones:
        if not z["keepout"]:
            continue
        forbids = ", ".join(k[0] for k in z["keepout"][1:] if isinstance(k, list) and k[1] == "not_allowed")
        xs = [p[0] for p in z["outline"]]
        ys = [p[1] for p in z["outline"]]
        lines.append(
            f"| {z['name'] or '(unnamed)'} | {' '.join(z['layers'])} | {forbids} | {min(xs):.2f}–{max(xs):.2f}, {min(ys):.2f}–{max(ys):.2f} |"
        )

    (OUT / "layout.md").write_text("\n".join(lines) + "\n")
    print(
        f"layout: {on_pad}/{len(ends)} track ends on own-net pads, {len(on_wrong)} on other nets; "
        f"{len(decoupling)} decoupling caps, {sum(e > 1.0 for _, _, e in decoupling)} over 1 mm -> {OUT}/layout.md"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())

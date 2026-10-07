"""Build the unrouted board from layout JSON. Runs under KiCad's own Python (pcbnew).

Usage: pcb_build.py input.json out.kicad_pcb out.dsn

Connectivity comes only from the JSON (the netlist). Nets are looked up by name
on the board right before use: holding NETINFO_ITEM proxies across board
changes assigned the wrong nets in testing.
"""

import json
import math
import sys

import pcbnew

mm = pcbnew.FromMM


def v(x, y):
    return pcbnew.VECTOR2I(mm(x), mm(y))


def layer(name):
    return {"F.Cu": pcbnew.F_Cu, "In1.Cu": pcbnew.In1_Cu, "In2.Cu": pcbnew.In2_Cu, "B.Cu": pcbnew.B_Cu}[name]


def rect_outline(zone, x0, y0, x1, y1):
    outline = zone.Outline()
    outline.NewOutline()
    for x, y in ((x0, y0), (x1, y0), (x1, y1), (x0, y1)):
        outline.Append(mm(x), mm(y))


def _box(bb):
    """A BOX2I as (x0, y0, x1, y1) in mm."""
    to_mm = pcbnew.ToMM
    return (to_mm(bb.GetLeft()), to_mm(bb.GetTop()), to_mm(bb.GetRight()), to_mm(bb.GetBottom()))


def _box_gap(a, b):
    """Distance between two boxes; 0 when they touch or overlap."""
    return math.hypot(max(b[0] - a[2], a[0] - b[2], 0.0), max(b[1] - a[3], a[1] - b[3], 0.0))


def _box_overlap(a, b):
    return a[0] < b[2] and b[0] < a[2] and a[1] < b[3] and b[1] < a[3]


def _seg_box_gap(x0, y0, x1, y1, box):
    """Distance from a segment to a box, sampled every 0.05 mm."""
    n = max(2, int(math.hypot(x1 - x0, y1 - y0) / 0.05))
    best = float("inf")
    for i in range(n + 1):
        px, py = x0 + (x1 - x0) * i / n, y0 + (y1 - y0) * i / n
        best = min(best, math.hypot(max(box[0] - px, 0.0, px - box[2]), max(box[1] - py, 0.0, py - box[3])))
    return best


class Silkscreen:
    """Places silkscreen text clear of copper pads, other silkscreen, part bodies and the board edge.

    Every pad label, part label and reference designator tries positions around
    its anchor, nearest first and horizontal before vertical, and keeps the first
    that fits (ADR 0064). One that fits nowhere is reported: a label is an
    error, a reference designator is hidden on the silkscreen (it stays on the
    fab layer and in the CPL).
    """

    def __init__(self, b, inp):
        self.b = b
        self.s = inp["silk"]
        self.w, self.h = inp["board"]["w"], inp["board"]["h"]
        self.pads, self.boxes, self.segs, self.bodies = [], [], [], []
        to_mm = pcbnew.ToMM
        for fp in b.GetFootprints():
            for pad in fp.Pads():
                self.pads.append(_box(pad.GetBoundingBox()))
            for item in fp.GraphicalItems():
                if item.GetLayer() != pcbnew.F_SilkS:
                    continue
                if isinstance(item, pcbnew.PCB_SHAPE) and item.GetShape() == pcbnew.SHAPE_T_SEGMENT:
                    s, e = item.GetStart(), item.GetEnd()
                    self.segs.append((to_mm(s.x), to_mm(s.y), to_mm(e.x), to_mm(e.y), to_mm(item.GetWidth())))
                else:
                    self.boxes.append(_box(item.GetBoundingBox()))
            court = fp.GetCourtyard(pcbnew.F_CrtYd)
            if court.OutlineCount() and not fp.IsExcludedFromPosFiles():
                self.bodies.append(_box(court.BBox()))

    def anchor(self, fp):
        """The footprint's copper and silkscreen extent (its text excluded)."""
        boxes = [_box(pad.GetBoundingBox()) for pad in fp.Pads()]
        boxes += [_box(i.GetBoundingBox()) for i in fp.GraphicalItems() if i.GetLayer() == pcbnew.F_SilkS]
        if not boxes:
            x, y = pcbnew.ToMM(fp.GetPosition().x), pcbnew.ToMM(fp.GetPosition().y)
            return (x, y, x, y)
        return (min(b[0] for b in boxes), min(b[1] for b in boxes), max(b[2] for b in boxes), max(b[3] for b in boxes))

    def fits(self, box, avoid_bodies):
        s, e = self.s, self.s["edge_gap_mm"]
        if box[0] < e or box[1] < e or box[2] > self.w - e or box[3] > self.h - e:
            return False
        if any(_box_gap(box, p) < s["pad_gap_mm"] for p in self.pads):
            return False
        if any(_box_gap(box, o) < s["silk_gap_mm"] for o in self.boxes):
            return False
        if any(_seg_box_gap(x0, y0, x1, y1, box) < s["silk_gap_mm"] + wd / 2 for x0, y0, x1, y1, wd in self.segs):
            return False
        return not (avoid_bodies and any(_box_overlap(box, body) for body in self.bodies))

    def place(self, text, anchor, angles=(0, 90)):
        """Move `text` (a PCB_TEXT or PCB_FIELD) to the first free spot around `anchor`; False if none."""
        text.SetLayer(pcbnew.F_SilkS)
        text.SetTextSize(pcbnew.VECTOR2I(mm(self.s["text_mm"]), mm(self.s["text_mm"])))
        text.SetTextThickness(mm(self.s["thickness_mm"]))
        text.SetHorizJustify(pcbnew.GR_TEXT_H_ALIGN_CENTER)
        text.SetVertJustify(pcbnew.GR_TEXT_V_ALIGN_CENTER)
        x0, y0, x1, y1 = anchor
        cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
        rounds = [(d, a) for d in (0.15, 0.45, 0.85) for a in angles[:1]]
        rounds += [(d, a) for d in (0.15, 0.45, 0.85) for a in angles[1:]]
        rounds += [(d, a) for d in (1.35, 2.0) for a in angles]
        for avoid_bodies in (True, False):
            for d, angle in rounds:
                text.SetTextAngleDegrees(angle)
                text.SetPosition(v(cx, cy))
                tb = _box(text.GetBoundingBox())
                hw, hh = (tb[2] - tb[0]) / 2, (tb[3] - tb[1]) / 2
                spots = [
                    (cx, y0 - d - hh),
                    (cx, y1 + d + hh),
                    (x1 + d + hw, cy),
                    (x0 - d - hw, cy),
                    (x0 - d - hw, y0 - d - hh),
                    (x1 + d + hw, y0 - d - hh),
                    (x0 - d - hw, y1 + d + hh),
                    (x1 + d + hw, y1 + d + hh),
                ]
                for x, y in spots:
                    text.SetPosition(v(x, y))
                    box = _box(text.GetBoundingBox())
                    if self.fits(box, avoid_bodies):
                        self.boxes.append(box)
                        return True
        return False

    def label(self, text, anchor, angles=(0,)):
        t = pcbnew.PCB_TEXT(self.b)
        self.b.Add(t)
        t.SetText(text)
        if not self.place(t, anchor, angles):
            raise SystemExit(f"no room on the silkscreen for the label {text!r}")


def place_silkscreen(b, inp):
    """Pad labels, then part labels, then reference designators (big parts first)."""
    silk = Silkscreen(b, inp)
    by_ref = {p["ref"]: p for p in inp["parts"]}
    fps = {fp.GetReference(): fp for fp in b.GetFootprints()}
    for p in inp["parts"]:
        fp = fps[p["ref"]]
        for pad in fp.Pads():
            text = p.get("pad_labels", {}).get(pad.GetNumber())
            if text:
                silk.label(text, _box(pad.GetBoundingBox()))
    for p in inp["parts"]:
        if p.get("label"):
            silk.label(p["label"], silk.anchor(fps[p["ref"]]))
    shown = [fp for ref, fp in fps.items() if ref in by_ref and fp.Reference().IsVisible()]

    def size(fp):
        x0, y0, x1, y1 = silk.anchor(fp)
        return (x1 - x0) * (y1 - y0)

    for fp in sorted(shown, key=lambda fp: (-size(fp), fp.GetReference())):
        ref = fp.Reference()
        ref.SetKeepUpright(False)
        if not silk.place(ref, silk.anchor(fp)):
            ref.SetVisible(False)
            print(f"reference {fp.GetReference()} hidden on the silkscreen: no room")


def _rect_distance(px, py, x0, y0, x1, y1):
    dx = max(x0 - px, 0, px - x1)
    dy = max(y0 - py, 0, py - y1)
    return math.hypot(dx, dy)


def plane_fanout(b, inp, net, placed, blocked=()):
    """Give every pad of a plane net (GND, 3V3) a short track to a through via on its inner plane.

    Each via is placed outward from its footprint's centre, at the first
    candidate position that keeps clearance to every pad of another net, to
    the vias already laid (`placed`: the escapes and the other fan-outs, as
    (x, y, net)), to the boxes in `blocked` (the escapes' tracks), to the board
    edge and out of the keepouts. Exposed thermal pads get a via in the pad.
    Vias and tracks are locked, so the autorouter keeps them.
    """
    r = inp["rules"]
    via_d, drill = r["via_diameter_mm"], r["via_drill_mm"]
    clr = r["clearance_mm"] + 0.03
    track_w = 0.3
    w, h = inp["board"]["w"], inp["board"]["h"]
    edge = r["edge_clearance_mm"]
    keep = [(k["x0"], k["y0"], k["x1"], k["y1"]) for k in inp["keepouts"]]
    to_mm = pcbnew.ToMM
    for z in b.Zones():
        if z.GetIsRuleArea() and z.GetDoNotAllowVias():
            bb = z.GetBoundingBox()
            keep.append((to_mm(bb.GetLeft()), to_mm(bb.GetTop()), to_mm(bb.GetRight()), to_mm(bb.GetBottom())))
    others = list(blocked)
    gnd_pads = []
    for fp in b.GetFootprints():
        for pad in fp.Pads():
            if not pad.IsOnCopperLayer():
                continue  # paste-only apertures and bare holes
            bb = pad.GetBoundingBox()
            box = (to_mm(bb.GetLeft()), to_mm(bb.GetTop()), to_mm(bb.GetRight()), to_mm(bb.GetBottom()))
            if (
                pad.GetNetname() == net
                and pad.IsOnLayer(pcbnew.F_Cu)
                and pad.GetAttribute()
                in (
                    pcbnew.PAD_ATTRIB_SMD,
                    pcbnew.PAD_ATTRIB_CONN,
                )
            ):
                gnd_pads.append((fp, pad, box))
            elif pad.GetNetname() != net:
                others.append(box)
            else:
                others.append(None)
    # `placed` holds (x, y, net) of every fan-out via so far, across nets.

    def clear(x, y):
        if not (edge + via_d / 2 <= x <= w - edge - via_d / 2 and edge + via_d / 2 <= y <= h - edge - via_d / 2):
            return False
        if any(k[0] - via_d / 2 < x < k[2] + via_d / 2 and k[1] - via_d / 2 < y < k[3] + via_d / 2 for k in keep):
            return False
        if any(box and _rect_distance(x, y, *box) < via_d / 2 + clr for box in others):
            return False
        return all(math.hypot(x - vx, y - vy) >= via_d + 0.2 for vx, vy, _n in placed)

    def track_clear(x0, y0, x1, y1):
        n = max(2, int(math.hypot(x1 - x0, y1 - y0) / 0.1))
        for i in range(n + 1):
            t = i / n
            px, py = x0 + (x1 - x0) * t, y0 + (y1 - y0) * t
            if any(box and _rect_distance(px, py, *box) < track_w / 2 + clr for box in others):
                return False
            if any(vn != net and math.hypot(px - vx, py - vy) < via_d / 2 + track_w / 2 + clr for vx, vy, vn in placed):
                return False
        return True

    missing = []
    for fp, pad, box in gnd_pads:
        cx, cy = (box[0] + box[2]) / 2, (box[1] + box[3]) / 2
        if box[2] - box[0] >= 1.2 and box[3] - box[1] >= 1.2 and clear_in_pad(cx, cy, keep):
            # An exposed thermal pad: a 2 x 2 grid of vias when it fits (the charger's 1.675 mm
            # pad dissipates about 0.5 W while charging; TI's layout guidance asks for several
            # thermal vias), else one in the centre.
            half = min(box[2] - box[0], box[3] - box[1]) / 2
            step = 0.45 if half - 0.45 >= via_d / 2 else 0.0
            for dx, dy in ((-step, -step), (step, -step), (-step, step), (step, step)) if step else ((0.0, 0.0),):
                add_via(b, cx + dx, cy + dy, via_d, drill, net)
                placed.append((cx + dx, cy + dy, net))
            continue
        # A pin of a part with a grounded exposed pad (the charger's QFN) ties inward to that pad,
        # which keeps the ring around the package free for the other nets.
        ep = [
            o
            for o in fp.Pads()
            if o.GetNetname() == net
            and o.GetNumber() != pad.GetNumber()
            and min(to_mm(o.GetSize().x), to_mm(o.GetSize().y)) >= 1.2
        ]
        if ep:
            # Aim at the nearest point inside the exposed pad, so the tie runs straight in from
            # the pin, between its neighbours, rather than diagonally towards the pad's centre.
            eb = ep[0].GetBoundingBox()
            ex0, ey0, ex1, ey1 = to_mm(eb.GetLeft()), to_mm(eb.GetTop()), to_mm(eb.GetRight()), to_mm(eb.GetBottom())
            ox = min(max(cx, ex0 + 0.25), ex1 - 0.25)
            oy = min(max(cy, ey0 + 0.25), ey1 - 0.25)
            if track_clear_except(cx, cy, ox, oy, others, track_w, clr):
                add_track(b, cx, cy, ox, oy, 0.2, net)
                continue
        fx, fy = to_mm(fp.GetPosition().x), to_mm(fp.GetPosition().y)
        base = math.atan2(cy - fy, cx - fx) if math.hypot(cx - fx, cy - fy) > 0.05 else 0.0
        reach = max(box[2] - box[0], box[3] - box[1]) / 2
        # Fine-pitch pads (the LGA sensors, 0.35 mm wide) leave with a narrower track.
        track_w = 0.2 if min(box[2] - box[0], box[3] - box[1]) < 0.5 else 0.3
        done = False
        for dist in (0.55, 0.75, 1.0, 1.3, 1.7, 2.2, 2.7, 3.2):
            for off in (0, 30, -30, 60, -60, 90, -90, 135, -135, 180):
                a = base + math.radians(off)
                vx, vy = cx + math.cos(a) * (reach + dist), cy + math.sin(a) * (reach + dist)
                if clear(vx, vy) and track_clear(cx, cy, vx, vy):
                    add_via(b, vx, vy, via_d, drill, net)
                    add_track(b, cx, cy, vx, vy, track_w, net)
                    placed.append((vx, vy, net))
                    done = True
                    break
            if done:
                break
        if not done:
            # Fall back to a short track to another GND pad of the same footprint (a QFN pin to its
            # exposed pad, for example).
            for other in fp.Pads():
                if other.GetNumber() == pad.GetNumber() or other.GetNetname() != net:
                    continue
                ox, oy = to_mm(other.GetPosition().x), to_mm(other.GetPosition().y)
                if math.hypot(ox - cx, oy - cy) < 2.0 and track_clear_except(cx, cy, ox, oy, others, track_w, clr):
                    add_track(b, cx, cy, ox, oy, 0.2, net)
                    done = True
                    break
        if not done:
            missing.append(f"{fp.GetReference()}.{pad.GetNumber()}")
    if missing:
        print(f"{net} fan-out found no via position for: " + ", ".join(missing))


def track_clear_except(x0, y0, x1, y1, others, track_w, clr):
    n = max(2, int(math.hypot(x1 - x0, y1 - y0) / 0.05))
    for i in range(n + 1):
        t = i / n
        px, py = x0 + (x1 - x0) * t, y0 + (y1 - y0) * t
        if any(box and _rect_distance(px, py, *box) < 0.1 + clr for box in others):
            return False
    return True


def bridge_neighbours(b):
    """Join adjacent pads of one footprint that share a non-ground net (the charger's paired BAT and
    OUT pins) with a short track: the autorouter tends to leave the second pin of a pair unconnected."""
    for fp in b.GetFootprints():
        pads = [p for p in fp.Pads() if p.IsOnCopperLayer() and p.GetNetname() not in ("", "GND")]
        for i, a in enumerate(pads):
            for c in pads[i + 1 :]:
                if a.GetNetname() != c.GetNetname():
                    continue
                ax, ay = pcbnew.ToMM(a.GetPosition().x), pcbnew.ToMM(a.GetPosition().y)
                cx, cy = pcbnew.ToMM(c.GetPosition().x), pcbnew.ToMM(c.GetPosition().y)
                if math.hypot(cx - ax, cy - ay) <= 0.65:
                    t = pcbnew.PCB_TRACK(b)
                    b.Add(t)
                    t.SetStart(v(ax, ay))
                    t.SetEnd(v(cx, cy))
                    t.SetWidth(mm(0.2))
                    t.SetLayer(pcbnew.F_Cu)
                    t.SetNet(b.FindNet(a.GetNetname()))
                    t.SetLocked(True)


def hole_keepouts(b):
    """No copper near bare (NPTH) holes: the Tag-Connect legs and the mounting holes.

    KiCad's DSN export does not carry NPTH holes as obstacles, so without these
    rule areas the autorouter drops vias on them.
    """
    for fp in b.GetFootprints():
        for pad in fp.Pads():
            if pad.GetAttribute() != pcbnew.PAD_ATTRIB_NPTH:
                continue
            x, y = pcbnew.ToMM(pad.GetPosition().x), pcbnew.ToMM(pad.GetPosition().y)
            r = pcbnew.ToMM(max(pad.GetDrillSize().x, pad.GetDrillSize().y)) / 2 + 0.4
            z = pcbnew.ZONE(b)
            z.SetIsRuleArea(True)
            z.SetDoNotAllowTracks(True)
            z.SetDoNotAllowVias(True)
            z.SetDoNotAllowZoneFills(False)
            z.SetDoNotAllowPads(False)
            z.SetDoNotAllowFootprints(False)
            z.SetLayerSet(pcbnew.LSET.AllCuMask())
            rect_outline(z, x - r, y - r, x + r, y + r)
            b.Add(z)


def clear_in_pad(x, y, keep):
    return not any(k[0] < x < k[2] and k[1] < y < k[3] for k in keep)


def add_via(b, x, y, d, drill, net="GND"):
    via = pcbnew.PCB_VIA(b)
    b.Add(via)
    via.SetPosition(v(x, y))
    via.SetWidth(mm(d))
    via.SetDrill(mm(drill))
    via.SetNet(b.FindNet(net))
    via.SetLocked(True)


def add_track(b, x0, y0, x1, y1, width, net="GND"):
    t = pcbnew.PCB_TRACK(b)
    b.Add(t)
    t.SetStart(v(x0, y0))
    t.SetEnd(v(x1, y1))
    t.SetWidth(mm(width))
    t.SetLayer(pcbnew.F_Cu)
    t.SetNet(b.FindNet(net))
    t.SetLocked(True)


def main(inp_path, pcb_path, dsn_path):
    inp = json.load(open(inp_path))
    b = pcbnew.BOARD()
    b.SetCopperLayerCount(4)
    ds = b.GetDesignSettings()
    r = inp["rules"]

    # Rules and net classes.
    # No track below the signal class: DRC catches any the router thins (JLCPCB's floor is 0.09 mm).
    ds.m_TrackMinWidth = mm(r["track_mm"])
    ds.m_MinClearance = mm(0.09)
    ds.m_MinThroughDrill = mm(0.15)
    ds.m_ViasMinSize = mm(0.25)
    ds.m_CopperEdgeClearance = mm(r["edge_clearance_mm"])
    ds.m_HoleToHoleMin = mm(0.2)
    ns = ds.m_NetSettings
    default = ns.GetDefaultNetclass()
    default.SetTrackWidth(mm(r["track_mm"]))
    default.SetClearance(mm(r["clearance_mm"]))
    default.SetViaDrill(mm(r["via_drill_mm"]))
    default.SetViaDiameter(mm(r["via_diameter_mm"]))
    for name, nc in inp["net_classes"].items():
        cls = pcbnew.NETCLASS(name)
        cls.SetTrackWidth(mm(nc["track_mm"]))
        cls.SetClearance(mm(nc["clearance_mm"]))
        cls.SetViaDrill(mm(r["via_drill_mm"]))
        cls.SetViaDiameter(mm(r["via_diameter_mm"]))
        ns.SetNetclass(name, cls)
        for net in nc["nets"]:
            ns.SetNetclassPatternAssignment(net, name)

    for name in inp["nets"]:
        b.Add(pcbnew.NETINFO_ITEM(b, name))

    # Outline.
    w, h = inp["board"]["w"], inp["board"]["h"]
    corners = [(0, 0), (w, 0), (w, h), (0, h)]
    for i in range(4):
        seg = pcbnew.PCB_SHAPE(b)
        seg.SetShape(pcbnew.SHAPE_T_SEGMENT)
        seg.SetStart(v(*corners[i]))
        seg.SetEnd(v(*corners[(i + 1) % 4]))
        seg.SetLayer(pcbnew.Edge_Cuts)
        seg.SetWidth(mm(0.1))
        b.Add(seg)

    # Footprints.
    for p in inp["parts"]:
        fp = pcbnew.FootprintLoad(p["lib_dir"], p["fp_name"])
        if fp is None:
            raise SystemExit(f"footprint {p['fp_name']} not found in {p['lib_dir']}")
        b.Add(fp)
        fp.SetReference(p["ref"])
        fp.SetValue(p["value"])
        fp.SetPosition(v(p["x"], p["y"]))
        fp.SetOrientationDegrees(p["rot"])
        for key, value in p["fields"].items():
            if value:
                fp.SetField(key, value)
        # Silkscreen carries only small references; values and fields stay in the file, not on the board.
        for field in fp.GetFields():
            if field.GetName() != "Reference":
                field.SetVisible(False)
        # References only where bring-up needs them (not on R/C/L or the test pads); place_silkscreen
        # positions them.
        fp.Reference().SetVisible(p["ref"].rstrip("0123456789") not in ("R", "C", "L", "TP"))
        if p["bom"] == "dnp":
            fp.SetDNP(True)
            fp.SetExcludedFromBOM(True)
        if p["bom"] == "board":
            fp.SetExcludedFromBOM(True)
            fp.SetExcludedFromPosFiles(True)
        for pad in fp.Pads():
            net = p["pads"].get(pad.GetNumber())
            if net:
                pad.SetNet(b.FindNet(net))

    for i, (x, y) in enumerate(inp["mounting_holes"], start=1):
        hole = pcbnew.FootprintLoad(inp["footprint_root"] + "/MountingHole.pretty", "MountingHole_2.2mm_M2")
        b.Add(hole)
        hole.SetReference(f"H{i}")
        hole.Reference().SetVisible(False)
        hole.SetPosition(v(x, y))
        hole.SetExcludedFromBOM(True)
        hole.SetExcludedFromPosFiles(True)

    place_silkscreen(b, inp)
    hole_keepouts(b)
    bridge_neighbours(b)
    for esc in inp.get("escapes", []):
        vx, vy = esc["via"]
        via = pcbnew.PCB_VIA(b)
        b.Add(via)
        via.SetPosition(v(vx, vy))
        via.SetWidth(mm(r["via_diameter_mm"]))
        via.SetDrill(mm(r["via_drill_mm"]))
        via.SetNet(b.FindNet(esc["net"]))
        via.SetLocked(True)
        for px, py in esc["pads"]:
            t = pcbnew.PCB_TRACK(b)
            b.Add(t)
            # Leave the pad along its own axis first, then meet the via on its row.
            t.SetStart(v(px, py))
            t.SetEnd(v(px, vy))
            t.SetWidth(mm(0.2))
            t.SetLayer(pcbnew.F_Cu)
            t.SetNet(b.FindNet(esc["net"]))
            t.SetLocked(True)
            t2 = pcbnew.PCB_TRACK(b)
            b.Add(t2)
            t2.SetStart(v(px, vy))
            t2.SetEnd(v(vx, vy))
            t2.SetWidth(mm(0.2))
            t2.SetLayer(pcbnew.F_Cu)
            t2.SetNet(b.FindNet(esc["net"]))
            t2.SetLocked(True)
    # The escapes are laid first; the fan-out keeps its vias and tracks clear of them.
    placed = [(e["via"][0], e["via"][1], e["net"]) for e in inp.get("escapes", [])]
    blocked = []
    for esc in inp.get("escapes", []):
        vx, vy = esc["via"]
        for px, py in esc["pads"]:
            half = 0.1  # the escape tracks are 0.2 mm wide
            blocked.append((min(px, vx) - half, min(py, vy) - half, max(px, vx) + half, max(py, vy) + half))
    for plane in inp["planes"]:
        plane_fanout(b, inp, plane["net"], placed, blocked)

    # Inner planes over the whole board: In1 ground, In2 3V3.
    for plane in inp["planes"]:
        z = pcbnew.ZONE(b)
        z.SetLayer(layer(plane["layer"]))
        z.SetNet(b.FindNet(plane["net"]))
        z.SetLocalClearance(mm(0.2))
        z.SetMinThickness(mm(0.2))
        rect_outline(z, 0.2, 0.2, w - 0.2, h - 0.2)
        b.Add(z)

    # Keepouts under module bodies.
    for k in inp["keepouts"]:
        z = pcbnew.ZONE(b)
        z.SetIsRuleArea(True)
        z.SetDoNotAllowTracks(True)
        z.SetDoNotAllowVias(True)
        z.SetDoNotAllowZoneFills(True)
        z.SetDoNotAllowPads(False)
        z.SetDoNotAllowFootprints(False)
        z.SetLayer(layer(k["layer"]))
        rect_outline(z, k["x0"], k["y0"], k["x1"], k["y1"])
        b.Add(z)

    # The RF feed, locked, so the autorouter leaves it alone.
    feed = inp["rf_feed"]
    t = pcbnew.PCB_TRACK(b)
    b.Add(t)
    t.SetStart(v(*feed["start"]))
    t.SetEnd(v(*feed["end"]))
    t.SetWidth(mm(feed["width_mm"]))
    t.SetLayer(pcbnew.F_Cu)
    t.SetNet(b.FindNet(feed["net"]))
    t.SetLocked(True)
    feed_y = feed["start"][1]
    for sx, sy in feed.get("stubs", []):
        stub = pcbnew.PCB_TRACK(b)
        b.Add(stub)
        stub.SetStart(v(sx, sy))
        stub.SetEnd(v(sx, feed_y))
        stub.SetWidth(mm(0.2))
        stub.SetLayer(pcbnew.F_Cu)
        stub.SetNet(b.FindNet(feed["net"]))
        stub.SetLocked(True)

    pcbnew.SaveBoard(pcb_path, b)
    if not pcbnew.ExportSpecctraDSN(b, dsn_path):
        raise SystemExit("DSN export failed")


if __name__ == "__main__":
    main(*sys.argv[1:4])

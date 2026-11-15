"""Generated KiCad schematic for review (spec 21.2, ADRs 0065 and 0103).

`tag.py` stays the source of truth. This module draws the same SKiDL circuit
as the netlist, into rev B's project: three A4 sheets (`SHEETS`), each drawing its
blocks (`Group`s in `tag.py`), each under its title with its parts in creation
order; blocks fill the page around the title block (`_flow`). Test points share one cell. GND and the rails are power symbols. A 2-pin part that is the only
other member of a net on a part's side pin is wired to it in line; other 2-pin
parts join a wire from their box's pin, hanging upright (decoupling, pulls and
straps, to GND or a rail) or in series at its end, where the wire carries on
from the far pin. Every other connected
pin carries a label on a short stub, local when its net stays on the sheet and
global otherwise. Pins left open by design carry no-connect flags.
Grid cells never overlap, and a wired part goes only where it overlaps nothing
in its cell, so two nets cannot touch.

Pin positions come from the symbol text that is embedded in the sheet, never
from a second copy of the geometry. The output is repeatable byte for byte:
UUIDs derive from stable names and there is no date.
"""

import json
import subprocess
import tempfile
import uuid
from dataclasses import dataclass, field
from itertools import groupby, pairwise
from pathlib import Path

from beacon_hw import env, parts, sexp, symbols, tag
from beacon_hw.sexp import Q

SCH_DIR = env.HW_DIR / "tag"
PROJECT = "tag-rev-b"  # rev B's project, beside its board (ADR 0066), where work now happens
SCH = SCH_DIR / f"{PROJECT}.kicad_sch"
SYM_LIB_TABLE = SCH_DIR / "sym-lib-table"
FP_LIB_TABLE = SCH_DIR / "fp-lib-table"
PDF = env.OUT_DIR / f"{PROJECT}-schematic.pdf"
TITLE = "Rescue beacon tag, rev B"
VERSION = "20260306"  # KiCad 10.0 schematic format

# Nets KiCad's ERC cannot see as driven: fed from off the board, or through a passive part (a
# jumper, resistor or FET). A PWR_FLAG on the top sheet says so; the netlist has no such part.
POWER_FLAGS = {
    "GND": "return of every supply",
    "VBUS": "dock connector, from the USB host",
    "3V3": "LDO output through solder jumper JP2",
    "GNSS_3V3": "soft-start P-FET through solder jumper JP3",
    "VBUS_NRF": "VBUS through the 2.2 Ohm filter (R6)",
}

# Nets drawn as power symbols: ground and the supply rails. Every other net is a label, local when
# the net stays on one sheet and global when it crosses sheets.
POWER_NETS = ("GND", *tag.RAILS, "VBAT", "VBUS_NRF", "VDD_NRF", "3V3_LDO")

# Sheets after the top one: blocks (each `Group` in `tag.py`, titled in `tag.BLOCKS`) drawn together,
# each under its title, packed around the title block (`_flow`).
SHEETS = {
    "power": ("Power: dock, charger, battery and 3.3 V", ("usb_charger", "battery_3v3")),
    "mcu": ("RAK4630, GNSS, flash and debug", ("mcu", "gnss", "flash", "debug")),
    "io": ("Sensors and rider interface", ("sensors", "rider")),
}

_NS = uuid.UUID("6f1f9a52-4f0e-4c55-9a43-2d0c3b7f6a10")
GRID = 1.27
FONT = 1.27
# Labels on neighbouring pins (2.54 mm apart): a global label's outline reaches half its height
# below the line, and a local label's text stands above its own; at 1 mm the two clear each other.
LABEL_FONT = 1.0
CHAR_W = 1.1  # generous width of one character at FONT, for clearances
GAP = 5.08  # clearance between grid cells
# Every sheet prints on A4 landscape; the margin keeps the frame and the title block clear.
PAPER = ("A4", 297.0, 210.0)
MARGIN = 15.24
# KiCad's default drawing sheet (template/pagelayout_default.kicad_wks): a 10 mm border and a title
# block 108 x 32 mm in its bottom-right corner; from the margin, rounded up to the grid.
TITLE_BLOCK_W = 106.68
TITLE_BLOCK_H = 30.48
PADS_PER_COLUMN = 3  # test points stack in columns of this many
HEADING = 7.62  # a block's title above its first row
STUB = 2.54  # wire from a pin end to its label, clear of the pin number
RAIL_TIP = 3.556  # power:VCC's value text, from its pin end (KiCad's power library)


def _uuid(*key: str) -> Q:
    return Q(str(uuid.uuid5(_NS, "/".join(key))))


def _snap(v: float) -> float:
    return round(round(v / GRID) * GRID, 4)


def _snap_up(v: float) -> float:
    return round(-(-round(v / GRID, 6) // 1) * GRID, 4)


def _font(justify: str = "", hide: bool = False, size: float = FONT) -> list:
    effects = ["effects", ["font", ["size", size, size]]]
    if justify:
        effects.append(["justify", *justify.split()])
    if hide:
        effects.append(["hide", "yes"])
    return effects


# --- Symbols --------------------------------------------------------------------------------


@dataclass(frozen=True)
class SymPin:
    num: str
    x: float  # library coordinates: y up
    y: float
    angle: int  # direction from the pin end towards the body, library convention
    hidden: bool


@dataclass
class Symbol:
    lib_id: str
    sexp: list  # the library symbol, renamed to lib_id, for `lib_symbols`
    pins: dict[str, SymPin]
    # Body extent in library coordinates (y up): left, bottom, right, top.
    box: tuple[float, float, float, float]
    power: bool = False


def _symbol(lib_id: str, node: list) -> Symbol:
    pins: dict[str, SymPin] = {}
    xs: list[float] = []
    ys: list[float] = []
    for unit in sexp.find_all(node, "symbol"):
        _, u, style = str(unit[1]).rsplit("_", 2)
        if u not in ("0", "1") or style not in ("0", "1"):
            continue
        for item in unit:
            if not isinstance(item, list):
                continue
            if item[0] == "pin":
                at = sexp.find(item, "at")
                num = str(sexp.find(item, "number")[1])
                hidden = "hide" in item or sexp.find(item, "hide") == ["hide", "yes"]
                pins.setdefault(num, SymPin(num, float(at[1]), float(at[2]), int(float(at[3])), hidden))
                xs.append(float(at[1]))
                ys.append(float(at[2]))
            elif item[0] == "rectangle":
                for key in ("start", "end"):
                    pt = sexp.find(item, key)
                    xs.append(float(pt[1]))
                    ys.append(float(pt[2]))
            elif item[0] == "polyline":
                for pt in sexp.find_all(sexp.find(item, "pts"), "xy"):
                    xs.append(float(pt[1]))
                    ys.append(float(pt[2]))
    renamed = [node[0], Q(lib_id), *node[2:]]
    power = sexp.find(node, "power") is not None
    box = (min(xs), min(ys), max(xs), max(ys)) if xs else (0.0, 0.0, 0.0, 0.0)
    return Symbol(lib_id, renamed, pins, box, power)


def _library(path: Path) -> dict[str, list]:
    return {str(s[1]): s for s in sexp.find_all(sexp.parse(path.read_text()), "symbol")}


class Symbols:
    """Symbols by lib_id: the generated `beacon` library and KiCad's `Device` and `power`."""

    def __init__(self):
        self._libs = {
            symbols.LIB_NAME: {str(s[1]): s for s in sexp.find_all(sexp.parse(symbols.library()), "symbol")},
        }
        self._cache: dict[str, Symbol] = {}
        self._refs: dict[str, int] = {}

    def next_ref(self, prefix: str) -> str:
        """Power-symbol references, numbered across the whole project in drawing order."""
        self._refs[prefix] = self._refs.get(prefix, 0) + 1
        return f"{prefix}{self._refs[prefix]:03}"

    def get(self, lib_id: str) -> Symbol:
        if lib_id not in self._cache:
            lib, name = lib_id.split(":", 1)
            if lib not in self._libs:
                self._libs[lib] = _library(env.kicad_shared_dir() / "symbols" / f"{lib}.kicad_sym")
            self._cache[lib_id] = _symbol(lib_id, self._libs[lib][name])
        return self._cache[lib_id]


def lib_id_of(part) -> str:
    key = part.fields.get("beacon_key", "")
    if key.startswith("board:"):
        return f"{symbols.LIB_NAME}:{key.removeprefix('board:')}"
    if parts.spec_of(part) is not None:
        return f"{symbols.LIB_NAME}:{parts.spec_of(part).mpn}"
    return f"Device:{part.name}"


# --- Geometry -------------------------------------------------------------------------------


def _rotate(x: float, y: float, rot: int) -> tuple[float, float]:
    """Library point (y up) to sheet offset (y down) for a symbol placed at `rot` degrees."""
    for _ in range(rot // 90):
        x, y = -y, x  # 90 degrees anticlockwise, y up
    return x, -y


def _outward(pin: SymPin, rot: int) -> int:
    """Direction from the pin end away from the body, library convention (0 right, 90 up)."""
    return (pin.angle + 180 + rot) % 360


@dataclass
class Box:
    left: float = 0.0
    top: float = 0.0
    right: float = 0.0
    bottom: float = 0.0

    def add(self, x0: float, y0: float, x1: float, y1: float) -> None:
        self.left = min(self.left, x0, x1)
        self.right = max(self.right, x0, x1)
        self.top = min(self.top, y0, y1)
        self.bottom = max(self.bottom, y0, y1)

    @property
    def w(self) -> float:
        return self.right - self.left

    @property
    def h(self) -> float:
        return self.bottom - self.top


def _ray(x: float, y: float, outward: int, length: float, half: float = 1.27) -> tuple[float, ...]:
    """Rectangle covering `length` mm from (x, y) in the `outward` direction (sheet coordinates)."""
    if outward == 0:
        return x, y - half, x + length, y + half
    if outward == 180:
        return x - length, y - half, x, y + half
    if outward == 90:
        return x - half, y - length, x + half, y
    return x - half, y, x + half, y + length


def _label_len(text: str) -> float:
    """A label with its wire stub."""
    return STUB + len(text) * CHAR_W + 3.81


# --- Parts on a sheet -----------------------------------------------------------------------

Rect = tuple[float, float, float, float]  # left, top, right, bottom, relative to a part's origin


@dataclass
class Placed:
    part: object
    sym: Symbol
    rot: int
    wired: set[str] = field(default_factory=set)  # pins wired to a satellite: no label on them
    sats: list["Placed"] = field(default_factory=list)  # 2-pin parts wired to this part's side pins
    wires: list[Rect] = field(default_factory=list)  # wire end points (x0, y0, x1, y1)
    # A label or rail symbol at the far end of a wire that parts hang off: (net, x, y, outward, shape).
    ends: list[tuple[str, float, float, int, str]] = field(default_factory=list)
    junctions: list[tuple[float, float]] = field(default_factory=list)
    cell: Box = field(default_factory=Box)
    x: float = 0.0  # on the sheet; for a satellite, from its anchor's origin
    y: float = 0.0
    text_left: bool = False  # an upright 2-pin part's text on its left, away from its anchor


def _net_of(pin) -> str | None:
    """Net name, "" for a pin left open by design (SKiDL's NC net), None if unconnected."""
    if pin.is_connected():
        return pin.net.name
    if any(type(n).__name__ == "NCNet" for n in pin.nets):
        return ""
    return None


def _body(p: Placed) -> Rect:
    left, bottom, right, top = p.sym.box
    (x0, y0), (x1, y1) = (_rotate(x, y, p.rot) for x, y in ((left, bottom), (right, top)))
    return min(x0, x1), min(y0, y1), max(x0, x1), max(y0, y1)


def _ref_text_layout(p: Placed) -> tuple[tuple[float, float, str], tuple[float, float, str]]:
    """Reference and value text positions relative to the symbol origin, with justification."""
    if len(p.sym.pins) == 2:
        # Centred text: KiCad applies justification in the rotated frame, centring is the same in any.
        x0, y0, x1, y1 = _body(p)
        if x1 - x0 >= y1 - y0:  # horizontal: one line above the body, so wires can pass below it
            cx, ty = (x0 + x1) / 2, min(y0, -1.016) - FONT
            wr, wv = len(p.part.ref) * CHAR_W, len(str(p.part.value)) * CHAR_W
            return (cx - wr / 2 - 1.27, ty, ""), (cx + wv / 2 + 1.27, ty, "")
        w = max(len(p.part.ref), len(str(p.part.value))) * CHAR_W  # vertical: beside the body
        cx = min(x0, -1.27) - 1.27 - w / 2 if p.text_left else max(x1, 1.27) + 1.27 + w / 2
        cy = (y0 + y1) / 2
        return (cx, cy - FONT, ""), (cx, cy + FONT, "")
    left, bottom, right, top = p.sym.box
    if len(p.sym.pins) == 1:  # a test point: its reference beside it, so pads stack (`_stack_pads`)
        return (right + 1.27, 0.0, "left"), (right + 1.27, 0.0, "left")
    # Box: text above the top-left corner, clear of the pins and their labels.
    return (left - 1.27, -top - 3.81, "right bottom"), (left - 1.27, -top - 1.27, "right bottom")


def _end_rect(net: str | None, x: float, y: float, out: int, box: bool) -> Rect:
    """What sits on a pin end: a power symbol, a label or a no-connect flag. A rail on the top or
    bottom of a box (`box`) has its name turned along the pin, clear of its neighbours'."""
    if not net:
        return x - 1.27, y - 1.27, x + 1.27, y + 1.27
    if net == "GND":
        return _ray(x, y, out, 5.08)
    if net in POWER_NETS:
        w = len(net) * CHAR_W
        if out in (90, 270) and not box:
            return _ray(x, y, out, RAIL_TIP + FONT, max(w / 2, 1.27))
        return _ray(x, y, out, RAIL_TIP + w + 1.27)
    return _ray(x, y, out, _label_len(net))


def _wire_rect(w: Rect) -> Rect:
    """A horizontal or vertical wire, thickened across but not past its ends, which touch pins."""
    x0, y0, x1, y1 = w
    if y0 == y1:
        return min(x0, x1), y0 - 0.25, max(x0, x1), y0 + 0.25
    return x0 - 0.25, min(y0, y1), x0 + 0.25, max(y0, y1)


def _shift(r: Rect, dx: float, dy: float) -> Rect:
    return r[0] + dx, r[1] + dy, r[2] + dx, r[3] + dy


def _overlap(a: Rect, b: Rect) -> bool:
    e = 0.01  # touching is not overlapping
    return a[0] < b[2] - e and b[0] < a[2] - e and a[1] < b[3] - e and b[1] < a[3] - e


def _elements(p: Placed) -> list[Rect]:
    """Everything the part draws, relative to its origin: body, text, pin ends, satellites, wires."""
    rects = [_body(p)]
    (rx, ry, rj), (vx, vy, vj) = _ref_text_layout(p)
    texts = [(rx, ry, p.part.ref, rj), (vx, vy, str(p.part.value), vj)][: 1 if len(p.sym.pins) == 1 else 2]
    for tx, ty, text, just in texts:
        w = len(text) * CHAR_W
        x0 = tx - w if "right" in just else tx - w / 2 if "left" not in just else tx
        y0 = ty - FONT if "bottom" in just else ty - FONT / 2 - 0.25
        rects.append((x0, y0, x0 + w, y0 + FONT + 0.25))
    for pin in p.part.pins:
        if pin.num not in p.wired:
            sp = p.sym.pins[pin.num]
            rects.append(_end_rect(_net_of(pin), *_rotate(sp.x, sp.y, p.rot), _outward(sp, p.rot), len(p.sym.pins) > 2))
    for s in p.sats:
        rects += [_shift(r, s.x, s.y) for r in _elements(s)]
    rects += [_end_rect(net, x, y, out, False) for net, x, y, out, _ in p.ends]
    return rects + [_wire_rect(w) for w in p.wires]


def _measure(p: Placed) -> None:
    """The part's cell: body, pins, labels, text and satellites, relative to its origin."""
    box = Box()
    for r in _elements(p):
        box.add(*r)
    p.cell = box


def _turn(sym: Symbol, a: str, b: str, side: str) -> int | None:
    """A rotation that puts pin `a` to the "left", to the "right" or "above" pin `b`."""
    for rot in (90, 270, 0, 180):
        ax, ay = _rotate(sym.pins[a].x, sym.pins[a].y, rot)
        bx, by = _rotate(sym.pins[b].x, sym.pins[b].y, rot)
        if (ax == bx and ay < by) if side == "above" else (ay == by and (ax < bx) == (side == "left")):
            return rot
    return None


def _attach(anchor: Placed, free: dict[str, Symbol]) -> None:
    """Wire to the anchor's side pins the 2-pin parts in `free` that are the only other member of
    the pin's net, in line with the pin and as close as their text and the neighbouring labels allow.
    A part that finds no room stays in `free` and keeps its labels."""
    for pin in anchor.part.pins:
        sp = anchor.sym.pins[pin.num]
        out = _outward(sp, anchor.rot)
        net = _net_of(pin)
        if sp.hidden or out not in (0, 180) or not net or net in POWER_NETS or len(pin.net.pins) != 2:
            continue
        other = next(q for q in pin.net.pins if q is not pin)
        if other.part.ref not in free:
            continue
        sym = free[other.part.ref]
        far = next(q.num for q in other.part.pins if q is not other)
        sat = Placed(other.part, sym, _turn(sym, other.num, far, "left" if out == 0 else "right"), {other.num})
        x, y = _rotate(sp.x, sp.y, anchor.rot)
        ax, ay = _rotate(sym.pins[other.num].x, sym.pins[other.num].y, sat.rot)
        anchor.wired.add(pin.num)
        taken = _elements(anchor)
        d = 1 if out == 0 else -1
        for k in range(1, 13):
            end = x + d * k * 2.54
            sat.x, sat.y = round(end - ax, 4), round(y - ay, 4)
            wire = (x, y, end, y)
            new = [_shift(r, sat.x, sat.y) for r in _elements(sat)] + [_wire_rect(wire)]
            if not any(_overlap(a, b) for a in new for b in taken):
                anchor.sats.append(sat)
                anchor.wires.append(wire)
                del free[other.part.ref]
                break
        else:
            anchor.wired.discard(pin.num)


def _options(part, sym: Symbol) -> list[tuple[object, object, int | None]]:
    """How a free 2-pin part joins a wire on the net of its `on` pin: (on, far, rotation). With a
    rotation it hangs upright off the wire, down to GND or up to a rail: decoupling (rail to GND) or
    a pull or strap (signal to a rail or GND). Without one it ends the wire in line (a series part),
    and its far pin carries on. A pull-up hangs off its signal, never off the rail."""
    if len(part.pins) != 2:
        return []
    found = []
    for on, far in (part.pins, part.pins[::-1]):
        net, to = _net_of(on), _net_of(far)
        if not net or not to or net == to or net == "GND" or (net in POWER_NETS and to not in POWER_NETS):
            continue
        rot = None
        if to == "GND" or (to in POWER_NETS and net not in POWER_NETS):
            rot = _turn(sym, on.num, far.num, "above") if to == "GND" else _turn(sym, far.num, on.num, "above")
        found.append((on, far, rot))
    return found


@dataclass
class Start:
    """Where a wire leaves: a box's pin, or the free pin of a part already wired (`owner`)."""

    owner: Placed
    pin: object
    x: float  # pin end, in the box's frame
    y: float
    out: int
    hangs: list = field(default_factory=list)  # (part, on, far, rotation)
    end: tuple | None = None  # (part, on, far)


def _starts(root: Placed, net: str) -> list[Start]:
    """Pins on `net` a wire can leave from: the box's side pins, and for a rail its top pins too,
    supply pins (`pwr_*`) first; then the free pins of its wired satellites."""
    spec = parts.spec_of(root.part)
    found = []
    for pin in root.part.pins:
        sp = root.sym.pins[pin.num]
        out = _outward(sp, root.rot)
        if sp.hidden or pin.num in root.wired or _net_of(pin) != net:
            continue
        if out in (0, 180) or (out == 90 and net in POWER_NETS):
            supply = net in POWER_NETS and spec is not None and spec.pin(pin.num).role.startswith("pwr")
            found.append((not supply, Start(root, pin, *_rotate(sp.x, sp.y, root.rot), out)))
    found += [(True, s) for sat in root.sats if (s := _free_end(sat, net))]
    return [s for _, s in sorted(found, key=lambda f: f[0])]


def _free_end(sat: Placed, net: str) -> Start | None:
    """A wired satellite's other pin, if it is on `net` and points sideways."""
    for pin in sat.part.pins:
        sp = sat.sym.pins[pin.num]
        out = _outward(sp, sat.rot)
        if pin.num not in sat.wired and _net_of(pin) == net and out in (0, 180):
            x, y = _rotate(sp.x, sp.y, sat.rot)
            return Start(sat, pin, round(sat.x + x, 4), round(sat.y + y, 4), out)
    return None


def _fits(sat: Placed, x: float, y: float, a: tuple[float, float], avoid: list[Rect]) -> list[Rect] | None:
    """Put `sat` with its pin offset `a` at (x, y); its rectangles if they overlap nothing in `avoid`."""
    sat.x, sat.y = round(x - a[0], 4), round(y - a[1], 4)
    new = [_shift(r, sat.x, sat.y) for r in _elements(sat)]
    return None if any(_overlap(r, b) for r in new for b in avoid) else new


def _chain(root: Placed, start: Start, free: dict[str, Symbol]) -> Placed | None:
    """Wire `start`'s pin to its hanging parts, each upright at a junction, then to its end part in
    line, if any. The net's label or rail symbol ends the wire, or with an end part stands up from a
    junction before it; a net whose every pin is on the wire needs none (rails always have one). A
    top pin's wire rises clear of its neighbours, then turns to the nearer side. Of the layouts that
    overlap nothing in the cell, the shortest wins. A hanging part that finds no room keeps its
    labels; so does every part when the wire finds none. Returns the end part, placed."""
    owner, pin, net = start.owner, start.pin, _net_of(start.pin)
    if start.out == 90:
        left, _, right, _ = _body(root)
        d, rises = (1 if start.x >= (left + right) / 2 else -1), [k * 2.54 for k in range(1, 13)]
    else:
        d, rises = (1 if start.out == 0 else -1), [0.0]
    along = 0 if d > 0 else 180
    sp = owner.sym.pins[pin.num]
    stacked = {q for q, o in owner.sym.pins.items() if (o.x, o.y) == (sp.x, sp.y)} - owner.wired
    owner.wired |= stacked
    taken = _elements(root)
    members = {(q.part.ref, q.num) for q in pin.net.pins}
    shape = _shape(owner.part, pin)
    best = None
    for rise in rises:
        y = round(start.y - rise, 4)
        group = [_wire_rect((start.x, start.y, start.x, y))] if rise else []
        drawn = {(owner.part.ref, q) for q in stacked}
        hung, last = [], 0

        for part, on, _, rot in start.hangs:
            sat = Placed(part, free[part.ref], rot, {on.num}, text_left=d < 0)
            ax, ay = _rotate(sat.sym.pins[on.num].x, sat.sym.pins[on.num].y, rot)
            for k in range(last + 1, 25):
                if (new := _fits(sat, start.x + d * k * 2.54, y, (ax, ay), taken + group)) is not None:
                    group += new
                    last = k
                    hung.append((sat, round(start.x + d * k * 2.54, 4)))
                    drawn.add((part.ref, on.num))
                    break
        tail = None  # (sat, x) of the end part
        name = None
        if start.end:
            part, on, far = start.end
            sym = free[part.ref]
            rot = next((r for r in (90, 270, 0, 180) if _outward(sym.pins[on.num], r) == (180 + along) % 360), None)
            if rot is not None:
                named = net in POWER_NETS or not members <= drawn | {(part.ref, on.num)}
                k0 = last
                if named:
                    for k0 in range(last + 1, 25):
                        nx = round(start.x + d * k0 * 2.54, 4)
                        rect = _end_rect(net, nx, y, 90, False)
                        if not any(_overlap(rect, b) for b in taken + group):
                            name, group = (net, nx, y, 90, shape), group + [rect]
                            break
                if name or not named:
                    sat = Placed(part, sym, rot, {on.num})
                    ax, ay = _rotate(sym.pins[on.num].x, sym.pins[on.num].y, rot)
                    for k in range(k0 + 1, 25):
                        if _fits(sat, start.x + d * k * 2.54, y, (ax, ay), taken + group) is not None:
                            tail = (sat, round(start.x + d * k * 2.54, 4))
                            drawn.add((part.ref, on.num))
                            break
                if tail is None:
                    name, group = None, group[:-1] if name else group
        if tail is None and (net in POWER_NETS or not members <= drawn):
            for k in range(last + 1, 25):
                ex = round(start.x + d * k * 2.54, 4)
                rect = _end_rect(net, ex, y, along, False)
                if not any(_overlap(rect, b) for b in taken + group):
                    name = (net, ex, y, along, shape)
                    break
            else:
                continue
        xs = [x for _, x in hung] + ([name[1]] if name else []) + ([tail[1]] if tail else [])
        if not xs:
            continue
        xs.sort(key=lambda x: d * x)
        wires = ([(start.x, start.y, start.x, y)] if rise else []) + [(a, y, b, y) for a, b in pairwise([start.x, *xs])]
        if any(_overlap(_wire_rect(w), b) for w in wires for b in taken):
            continue
        cost = rise + abs(xs[-1] - start.x)
        if best is None or cost < best[0]:
            dots = [(x, y) for x in xs[:-1]]  # where the wire runs on past a part or a name
            best = (cost, hung, tail, name, wires, dots)
    if best is None:
        owner.wired -= stacked
        return None
    _, hung, tail, name, wires, dots = best
    for sat, _ in hung + ([tail] if tail else []):
        root.sats.append(sat)
        del free[sat.part.ref]
    root.wires += wires
    root.junctions += dots
    if name:
        root.ends.append(name)
    return tail[0] if tail else None


def _beside(root: Placed, part, sym: Symbol, rot: int, near: tuple[float, float]) -> Placed:
    """A hanging part that found no room on its wire: unwired, upright with its own symbols, at the
    free spot in its box's cell nearest the pin it would hang off."""
    taken = _elements(root)
    box = Box()
    for r in taken:
        box.add(*r)
    sat = Placed(part, sym, rot)
    spots = []
    for i in range(int((box.right - box.left) / 2.54) + 9):
        for j in range(int((box.bottom - box.top) / 2.54) + 9):
            x, y = _snap(box.left + i * 2.54), _snap(box.top + j * 2.54)
            spots.append((abs(x - near[0]) + abs(y - near[1]), x, y))
    for _, x, y in sorted(spots):
        sat.x, sat.y = x, y
        if not any(_overlap(_shift(a, x, y), b) for a in _elements(sat) for b in taken):
            break
    root.sats.append(sat)
    return sat


def _standalone(part, sym: Symbol) -> Placed:
    """A part with no satellites: a box upright; a 2-pin part between a rail and GND vertical, rail on
    top; any other 2-pin part horizontal, pin 1 on the left."""
    if len(part.pins) != 2:
        return Placed(part, sym, 0)
    (a, na), (b, nb) = ((pin.num, _net_of(pin)) for pin in part.pins)
    rot = None
    if na in POWER_NETS and nb == "GND":
        rot = _turn(sym, a, b, "above")
    elif nb in POWER_NETS and na == "GND":
        rot = _turn(sym, b, a, "above")
    if rot is None:
        rot = _turn(sym, a, b, "left")
    return Placed(part, sym, 90 if rot is None else rot)


def _cluster(block: list, syms: Symbols) -> list[Placed]:
    """One block's parts in creation order, each 2-pin part wired to a box where it can be: in line
    as a lone neighbour (`_attach`), or on a wire from a pin (`_chain`), hanging or in series; else
    to another 2-pin part (a resistor in series with an LED)."""
    for part in block:
        _check_stacks(part, syms.get(lib_id_of(part)))
    free = {part.ref: syms.get(lib_id_of(part)) for part in block if len(part.pins) == 2}
    anchors = {}
    for part in block:
        if len(part.pins) > 2:
            anchors[part.ref] = Placed(part, syms.get(lib_id_of(part)), 0)
            _attach(anchors[part.ref], free)
    # Free 2-pin parts join a wire from the box created last before them with a pin on their net
    # (tag.py creates decoupling right after its IC), else the first one after them.
    order = [p.ref for p in block]
    by_ref = {p.ref: p for p in block}
    boxes = [anchors[r] for r in order if r in anchors]
    starts: dict[tuple[str, str], tuple[Placed, Start]] = {}
    wanted: dict[str, tuple[Placed, Start, int]] = {}  # hanging parts, for `_beside`
    for i, part in enumerate(block):
        if part.ref not in free:
            continue
        before = [a for a in boxes if order.index(a.part.ref) < i]
        placed = False
        for a in [*reversed(before), *(a for a in boxes if a not in before)]:
            for on, far, rot in _options(part, free[part.ref]):
                serves = getattr(part, "serves", None)
                for s in _starts(a, _net_of(on)):
                    if serves is not None and s.pin is not serves:
                        continue
                    root, start = starts.setdefault((s.owner.part.ref, s.pin.num), (a, s))
                    if rot is not None:
                        start.hangs.append((part, on, far, rot))
                        wanted[part.ref] = (root, start, rot)
                    elif start.end is None:
                        start.end = (part, on, far)
                    else:
                        continue
                    placed = True
                    break
                if placed:
                    break
            if placed:
                break
        if not placed and getattr(part, "serves", None) is not None:
            raise ValueError(
                f"{part.ref} decouples {part.serves.part.ref}.{part.serves.num}, but no wire can leave that pin"
            )
    claimed = {p.ref for _, s in starts.values() for p, *_ in s.hangs + ([s.end] if s.end else [])}

    def nearest_side_first(item) -> tuple[bool, float]:
        """Top pins' wires nest: the pin nearest the side they turn to rises least, so goes first."""
        root, s = item
        if s.out != 90:
            return False, 0.0
        left, _, right, _ = _body(root)
        return True, -(1 if s.x >= (left + right) / 2 else -1) * s.x

    for root, start in sorted(starts.values(), key=nearest_side_first):
        tail = _chain(root, start, free)
        while tail is not None:  # a series part's far pin carries the wire on
            net = _net_of(next(q for q in tail.part.pins if q.num not in tail.wired))
            nxt = _free_end(tail, net) if net and net not in POWER_NETS else None
            if nxt is None:
                break
            for ref in [r for r in free if r not in claimed]:
                for on, f, rot in _options(by_ref[ref], free[ref]):
                    if _net_of(on) == net and rot is not None:
                        nxt.hangs.append((by_ref[ref], on, f, rot))
                    elif _net_of(on) == net and nxt.end is None:
                        nxt.end = (by_ref[ref], on, f)
            if not nxt.hangs and nxt.end is None:
                break
            tail = _chain(root, nxt, free)
    for ref, (root, start, rot) in wanted.items():
        if ref in free:
            sym = free.pop(ref)
            _beside(root, by_ref[ref], sym, rot, (start.x, start.y))
    for part in block:
        if part.ref in free or len(part.pins) < 2:
            anchors[part.ref] = _standalone(part, free.pop(part.ref, None) or syms.get(lib_id_of(part)))
            _attach(anchors[part.ref], free)
    placed = [anchors[part.ref] for part in block if part.ref in anchors]
    for p in placed:
        _measure(p)
    return _stack_pads(placed)


def _rows(placed: list[Placed], width: float) -> tuple[float, float]:
    """Place cells left to right in rows no wider than `width`, from (0, 0); return the width used
    and the height."""
    x = y = row_h = used = 0.0
    for p in placed:
        w = p.cell.w + GAP
        if x > 0 and x + w > width:
            x, y, row_h = 0.0, y + row_h, 0.0
        p.x = _snap_up(x - p.cell.left)
        p.y = _snap_up(y - p.cell.top)
        x = p.x + p.cell.right + GAP
        used = max(used, x)
        row_h = max(row_h, p.y + p.cell.bottom + GAP - y)
    return used, y + row_h


def _flow(sheet: str, blocks: dict[str, list[Placed]]) -> list[tuple[float, float]]:
    """Each block's heading position on the A4 page (`PAPER`), its parts in rows below (`_rows`).
    Blocks go in order, each where its heading sits highest, then leftmost, on the skyline the
    blocks before it leave; of the row widths that fit there, the shortest layout wins. Left of
    the title block the page runs to the bottom margin. A block that fits nowhere is an error."""
    _, pw, ph = PAPER
    width, height = pw - 2 * MARGIN, ph - 2 * MARGIN
    sky = [(0.0, width, 0.0)]  # (left, right, top of the free space below)
    heads = []
    for name, placed in blocks.items():
        best = None
        for wrap in [GRID * i for i in range(1, int(width / GRID) + 1)]:
            w, h = _rows(placed, wrap)
            h += HEADING
            for x in sorted({left for left, _, _ in sky}):
                y = max(top for left, right, top in sky if left < x + w - 0.01 and right > x + 0.01)
                room = height if x + w <= width - TITLE_BLOCK_W else height - TITLE_BLOCK_H
                if x + w <= width and y + h <= room and (best is None or (y, x, h) < best[:3]):
                    best = (y, x, h, w, wrap)
        if best is None:
            raise ValueError(f"block {name!r} does not fit on sheet {sheet!r} (A4): move it in SHEETS")
        y, x, h, w, wrap = best
        _rows(placed, wrap)
        for p in placed:
            p.x, p.y = p.x + x, p.y + y + HEADING
        heads.append((x, y))
        right, bottom = _snap_up(x + w), _snap_up(y + h)
        sky = sorted(
            [(left, min(r, x), top) for left, r, top in sky if left < x]
            + [(max(left, right), r, top) for left, r, top in sky if r > right]
            + [(x, right, bottom)]
        )
    return heads


def _stack_pads(placed: list[Placed]) -> list[Placed]:
    """A run of one-pin parts (test points) shares one cell: the first anchors the rest, in columns
    of `PADS_PER_COLUMN`, instead of a cell each."""
    out: list[Placed] = []
    for single, run in groupby(placed, key=lambda p: len(p.part.pins) == 1):
        run = list(run)
        if not single:
            out += run
            continue
        head = run[0]
        dx = _snap_up(max(p.cell.right for p in run) - min(p.cell.left for p in run) + GAP)
        dy = _snap_up(max(p.cell.h for p in run) + GAP / 2)
        for i, p in enumerate(run[1:], start=1):
            p.x, p.y = (i // PADS_PER_COLUMN) * dx, (i % PADS_PER_COLUMN) * dy
            head.sats.append(p)
        _measure(head)
        out.append(head)
    return out


# --- Emitters -------------------------------------------------------------------------------


def _prop(name: str, value: str, x: float, y: float, justify: str = "", hide: bool = False, angle: int = 0) -> list:
    return ["property", Q(name), Q(value), ["at", x, y, angle], _font(justify, hide)]


def _instances(path: str, ref: str) -> list:
    return ["instances", ["project", Q(PROJECT), ["path", Q(path), ["reference", Q(ref)], ["unit", 1]]]]


class Sheet:
    def __init__(self, key: str, path: str, symbols_: Symbols):
        self.key = key
        self.path = path  # instance path: "/<root uuid>" or "/<root uuid>/<sheet uuid>"
        self.syms = symbols_
        self.items: list[list] = []
        self.used: dict[str, Symbol] = {}

    def _use(self, sym: Symbol) -> None:
        self.used[sym.lib_id] = sym

    def symbol(self, sym: Symbol, x: float, y: float, rot: int, ident: str, ref: str, props: list, **flags) -> None:
        self._use(sym)
        bom = flags.get("in_bom", True)
        item = [
            "symbol",
            ["lib_id", Q(sym.lib_id)],
            ["at", x, y, rot],
            ["unit", 1],
            ["exclude_from_sim", "yes" if sym.power else "no"],
            ["in_bom", "yes" if bom else "no"],
            ["on_board", "yes" if flags.get("on_board", True) else "no"],
            ["dnp", "yes" if flags.get("dnp", False) else "no"],
            ["uuid", _uuid(self.key, ident)],
            *props,
            *[["pin", Q(num), ["uuid", _uuid(self.key, ident, "pin", num)]] for num in sym.pins],
            _instances(self.path, ref),
        ]
        self.items.append(item)

    def power(self, name: str, x: float, y: float, rot: int, ident: str, net: str = "", along: bool = False) -> None:
        """A power symbol. Its value names the net: shown at the tip for a rail (`net`), hidden for
        GND and PWR_FLAG, whose shape says what they are. The name reads across the sheet, or along
        the symbol with `along`."""
        sym = self.syms.get(f"power:{name}")
        ref = self.syms.next_ref("#FLG" if name == "PWR_FLAG" else "#PWR")
        across = rot in (0, 180) and not along
        tip = RAIL_TIP + (0 if across else len(net) * CHAR_W / 2 + 0.635)
        tx, ty = _rotate(0, tip, rot)
        angle = (rot + 90) % 360 if along else rot  # KiCad turns field text with the symbol
        props = [
            _prop("Reference", ref, x, y, hide=True),
            _prop("Value", net or name, round(x + tx, 4), round(y + ty, 4), hide=not net, angle=angle),
            _prop("Footprint", "", x, y, hide=True),
            _prop("Datasheet", "", x, y, hide=True),
        ]
        self.symbol(sym, x, y, rot, ident, ref, props, in_bom=False)

    def rail(self, net: str, x: float, y: float, outward: int, ident: str, box: bool = False) -> None:
        """GND or a supply rail on a pin end, pointing away from the body (`box`: see `_end_rect`)."""
        if net == "GND":
            self.power("GND", x, y, (outward - 270) % 360, ident)
        else:
            self.power("VCC", x, y, (outward - 90) % 360, ident, net, along=box and outward in (90, 270))

    def wire(self, x0: float, y0: float, x1: float, y1: float, ident: str) -> None:
        self.items.append(
            [
                "wire",
                ["pts", ["xy", x0, y0], ["xy", x1, y1]],
                ["stroke", ["width", 0], ["type", "default"]],
                ["uuid", _uuid(self.key, ident)],
            ]
        )

    def label(self, net: str, x: float, y: float, outward: int, shape: str, ident: str, local: bool = False) -> None:
        """A global label, or a local one for a net that stays on this sheet."""
        justify = "left" if outward in (0, 90) else "right"
        if local:
            item = ["label", Q(net), ["at", x, y, outward], _font(f"{justify} bottom", size=LABEL_FONT)]
        else:
            item = ["global_label", Q(net), ["shape", shape], ["at", x, y, outward], _font(justify, size=LABEL_FONT)]
        self.items.append([*item, ["uuid", _uuid(self.key, ident)]])

    def junction(self, x: float, y: float, ident: str) -> None:
        self.items.append(
            ["junction", ["at", x, y], ["diameter", 0], ["color", 0, 0, 0, 0], ["uuid", _uuid(self.key, ident)]]
        )

    def no_connect(self, x: float, y: float, ident: str) -> None:
        self.items.append(["no_connect", ["at", x, y], ["uuid", _uuid(self.key, ident)]])

    def text(self, body: str, x: float, y: float, ident: str, size: float = FONT) -> None:
        effects = ["effects", ["font", ["size", size, size]], ["justify", "left", "top"]]
        self.items.append(["text", Q(body), ["at", x, y, 0], effects, ["uuid", _uuid(self.key, ident)]])

    def document(self, root_uuid: Q, paper: str, title: str, page: str, extra: list | None = None) -> str:
        doc = [
            "kicad_sch",
            ["version", VERSION],
            ["generator", Q("beacon_hw")],
            ["generator_version", Q("10.0")],
            ["uuid", root_uuid],
            ["paper", Q(paper)],
            [
                "title_block",
                ["title", Q(title)],
                ["rev", Q("B")],
                ["comment", 1, Q("Generated by `just hw-schematic` from hw/beacon_hw/tag.py. Do not edit.")],
                ["comment", 2, Q(f"Page {page}")],
            ],
            ["lib_symbols", *[s.sexp for _, s in sorted(self.used.items())]],
            *self.items,
            *(extra or []),
        ]
        return sexp.dump(doc) + "\n"


_SHAPES = {"in": "input", "out": "output", "od": "output", "io": "bidirectional"}


def _shape(part, pin) -> str:
    spec = parts.spec_of(part)
    if spec is None:
        return "passive"
    return _SHAPES.get(spec.pin(pin.num).role, "passive")


def _draw_part(sheet: Sheet, p: Placed, x0: float, y0: float, local: set[str]) -> None:
    """The part with its origin at (x0, y0), then its wires and satellites."""
    part, sym = p.part, p.sym
    ident = f"part/{part.tag}"
    (rx, ry, rj), (vx, vy, vj) = _ref_text_layout(p)
    # KiCad turns field text with the symbol, so a field on a rotated symbol carries the same angle;
    # upside down (180) it would read upside down, so it stays level.
    angle = 0 if p.rot == 180 else p.rot
    props = [
        _prop("Reference", part.ref, round(x0 + rx, 4), round(y0 + ry, 4), rj, angle=angle),
        # A test point's value says what its symbol shows: hidden, so pads stack tight.
        _prop("Value", str(part.value), round(x0 + vx, 4), round(y0 + vy, 4), vj, len(sym.pins) == 1, angle),
        _prop("Footprint", part.footprint, x0, y0, hide=True),
        _prop("Datasheet", part.fields.get("Datasheet", ""), x0, y0, hide=True),
    ]
    for name in ("MPN", "LCSC", "JLC"):
        if part.fields.get(name):
            props.append(_prop(name, part.fields[name], x0, y0, hide=True))
    state = parts.bom_state(part)
    sheet.symbol(sym, x0, y0, p.rot, ident, part.ref, props, in_bom=state != "board", dnp=state == "dnp")
    for pin in part.pins:
        sp = sym.pins[pin.num]
        if sp.hidden or pin.num in p.wired:
            continue  # stacked behind a visible pin, which carries the label; or wired
        dx, dy = _rotate(sp.x, sp.y, p.rot)
        x, y = round(x0 + dx, 4), round(y0 + dy, 4)
        out = _outward(sp, p.rot)
        net = _net_of(pin)
        pin_id = f"{ident}/{pin.num}"
        if net == "":
            sheet.no_connect(x, y, pin_id)
        elif net:
            _draw_end(sheet, net, x, y, out, _shape(part, pin), pin_id, local, box=len(sym.pins) > 2)
    for i, (wx0, wy0, wx1, wy1) in enumerate(p.wires):
        sheet.wire(round(x0 + wx0, 4), round(y0 + wy0, 4), round(x0 + wx1, 4), round(y0 + wy1, 4), f"{ident}/wire/{i}")
    for i, (net, ex, ey, out, shape) in enumerate(p.ends):
        _draw_end(sheet, net, round(x0 + ex, 4), round(y0 + ey, 4), out, shape, f"{ident}/end/{i}", local)
    for i, (jx, jy) in enumerate(p.junctions):
        sheet.junction(round(x0 + jx, 4), round(y0 + jy, 4), f"{ident}/junction/{i}")
    for sat in p.sats:
        _draw_part(sheet, sat, round(x0 + sat.x, 4), round(y0 + sat.y, 4), local)


def _draw_end(
    sheet: Sheet, net: str, x: float, y: float, out: int, shape: str, ident: str, local: set[str], box: bool = False
) -> None:
    """A rail symbol, or a label on a stub, at a pin end or a wire end pointing `out`."""
    if net in POWER_NETS:
        sheet.rail(net, x, y, out, ident, box=box)
        return
    ex, ey = _rotate(STUB, 0, out)
    ex, ey = round(x + ex, 4), round(y + ey, 4)
    sheet.wire(x, y, ex, ey, f"{ident}/stub")
    sheet.label(net, ex, ey, out, shape, ident, local=net in local)


def _check_stacks(part, sym: Symbol) -> None:
    """Stacked pins share one label, so they must share one net."""
    by_pos: dict[tuple[float, float], set] = {}
    for pin in part.pins:
        sp = sym.pins[pin.num]
        by_pos.setdefault((sp.x, sp.y), set()).add(_net_of(pin))
    for pos, nets in by_pos.items():
        if len(nets) > 1:
            raise ValueError(f"{part.ref}: stacked pins at {pos} carry different nets {sorted(map(str, nets))}")


def _blocks(board) -> dict[str, list]:
    """Parts per block (`Group` in tag.py), in creation order."""
    out: dict[str, list] = {key: [] for key in tag.BLOCKS}
    for part in board.circuit.parts:
        name = part.hiertuple[-1] if len(part.hiertuple) > 1 else ""
        # SKiDL makes group names unique by appending a number ("usb_charger1", "battery_3v3_1").
        key = max((k for k in tag.BLOCKS if name.startswith(k)), key=len, default="")
        if not key:
            raise ValueError(f"{part.ref} is in group {name!r}; put it in a Group listed in tag.BLOCKS")
        out[key].append(part)
    drawn = [b for _, blocks in SHEETS.values() for b in blocks]
    if sorted(drawn) != sorted(tag.BLOCKS):
        raise ValueError(f"schematic.SHEETS draws blocks {sorted(drawn)}, tag.BLOCKS lists {sorted(tag.BLOCKS)}")
    return out


def render(board) -> dict[str, str]:
    """File name -> text for the top sheet and every block sheet of `board` (from `tag.build()`)."""
    syms = Symbols()
    root = _uuid("root")
    blocks = _blocks(board)
    sheet_of = {b: key for key, (_, bs) in SHEETS.items() for b in bs}
    spans: dict[str, set[str]] = {}
    for b, block in blocks.items():
        for part in block:
            for pin in part.pins:
                if pin.is_connected():
                    spans.setdefault(pin.net.name, set()).add(sheet_of[b])
    local = {net for net, keys in spans.items() if len(keys) == 1}
    files: dict[str, str] = {}

    top = Sheet("top", f"/{root}", syms)
    sheet_items = []
    sx, sy = MARGIN + 10.16, MARGIN + 20.32
    for page, (key, (title, keys)) in enumerate(SHEETS.items(), start=2):
        sheet_uuid = _uuid("sheet", key)
        sheet = Sheet(key, f"/{root}/{sheet_uuid}", syms)
        drawn = {b: _cluster(blocks[b], syms) for b in keys}
        heads = _flow(key, drawn)
        for (b, placed), (hx, hy) in zip(drawn.items(), heads, strict=True):
            sheet.text(tag.BLOCKS[b], _snap(MARGIN + hx), _snap(MARGIN + hy), f"heading/{b}", size=2.0)
            for p in placed:
                _draw_part(sheet, p, _snap(p.x + MARGIN), _snap(p.y + MARGIN), local)
        filename = f"{PROJECT}_{key}.kicad_sch"
        files[filename] = sheet.document(_uuid("file", key), PAPER[0], f"{TITLE}: {title}", f"{page}")
        w, h = 50.8, 10.16
        y = sy + (page - 2) * (h + 7.62)
        sheet_items.append(
            [
                "sheet",
                ["at", sx, y],
                ["size", w, h],
                ["exclude_from_sim", "no"],
                ["in_bom", "yes"],
                ["on_board", "yes"],
                ["dnp", "no"],
                ["stroke", ["width", 0.1524], ["type", "solid"]],
                ["fill", ["color", 0, 0, 0, 0.0]],
                ["uuid", sheet_uuid],
                _prop("Sheetname", title, sx, y - 0.7112, "left bottom"),
                _prop("Sheetfile", filename, sx, y + h + 0.5842, "left top"),
                ["instances", ["project", Q(PROJECT), ["path", Q(f"/{root}"), ["page", Q(str(page))]]]],
            ]
        )

    # Power flags, each a PWR_FLAG with its net's label, and the reason beside it.
    fx, fy = sx + 101.6, sy
    top.text("Power flags: nets KiCad's ERC cannot see as driven.", fx, fy - 10.16, "flags/title")
    for i, (net, why) in enumerate(POWER_FLAGS.items()):
        x, y = fx, fy + i * 10.16
        top.power("PWR_FLAG", x, y, 0, f"flag/{net}")
        # A global label, not a power symbol: KiCad 10's ERC reports a PWR_FLAG on a power symbol
        # as unconnected. The label joins the power net of the same name.
        top.label(net, x, y, 180, "passive", f"flag/{net}/label")
        top.text(f"{net}: {why}", x + 5.08, y - 1.27, f"flag/{net}/why")

    files[f"{PROJECT}.kicad_sch"] = top.document(
        root,
        PAPER[0],
        TITLE,
        "1",
        sheet_items + [["sheet_instances", ["path", Q("/"), ["page", Q("1")]]]],
    )
    return files


def sym_lib_table() -> str:
    return (
        "(sym_lib_table\n"
        "\t(version 7)\n"
        f'\t(lib (name "{symbols.LIB_NAME}") (type "KiCad") (uri "${{KIPRJMOD}}/../lib/beacon.kicad_sym")'
        ' (options "") (descr "Generated from hw/parts (just hw-schematic)"))\n'
        ")\n"
    )


def fp_lib_table() -> str:
    return (
        "(fp_lib_table\n"
        "\t(version 7)\n"
        '\t(lib (name "beacon") (type "KiCad") (uri "${KIPRJMOD}/../lib/beacon.pretty")'
        ' (options "") (descr "Project footprints: generated, imported or fixed copies (spec 21.2)"))\n'
        ")\n"
    )


def write(board, check: bool = False) -> list[str]:
    """Write the sheets and the library tables; with `check`, report stale files instead."""
    outputs = {SCH_DIR / name: text for name, text in render(board).items()}
    outputs[SYM_LIB_TABLE] = sym_lib_table()
    outputs[FP_LIB_TABLE] = fp_lib_table()
    stale = []
    for path, text in outputs.items():
        if check:
            if not path.exists() or path.read_text() != text:
                stale.append(str(path))
        else:
            path.write_text(text)
    if not check:
        for old in SCH_DIR.glob(f"{PROJECT}_*.kicad_sch"):
            if old not in outputs:
                old.unlink()
    return stale


# --- Checks ---------------------------------------------------------------------------------

# ERC warnings accepted on the generated schematic, by type, with the reason.
ERC_ACCEPTED: dict[str, str] = {}


def _kicad_cli(*args: str) -> subprocess.CompletedProcess:
    return subprocess.run(["kicad-cli", *args], capture_output=True, text=True, check=False)


def netlist_pins(sch: Path = SCH) -> dict[tuple[str, str], str]:
    """(ref, pin) -> KiCad's full net name ("/<sheet>/<name>" for a local label), from its own
    netlist export of the schematic."""
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp) / "sch.net"
        run = _kicad_cli("sch", "export", "netlist", "--format", "kicadsexpr", "-o", str(out), str(sch))
        if run.returncode != 0 or not out.exists():
            raise RuntimeError(f"kicad-cli sch export netlist failed: {run.stderr.strip()}")
        tree = sexp.parse(out.read_text())
    pins = {}
    for net in sexp.find_all(sexp.find(tree, "nets"), "net"):
        name = str(sexp.find(net, "name")[1])
        if _short(name).startswith("unconnected-"):
            name = ""
        for node in sexp.find_all(net, "node"):
            pins[(str(sexp.find(node, "ref")[1]), str(sexp.find(node, "pin")[1]))] = name
    return pins


def _short(name: str) -> str:
    return name.rsplit("/", 1)[-1]


def parity(board, sch: Path = SCH) -> list[str]:
    """Every pad's net on the schematic must be its net in the SKiDL circuit (open pins: none)."""
    want = {}
    for part in board.circuit.parts:
        for pin in part.pins:
            want[(part.ref, pin.num)] = pin.net.name if pin.is_connected() else ""
    full = {k: v for k, v in netlist_pins(sch).items() if not k[0].startswith("#")}
    problems = []
    # Nets compare by name without the sheet path, so one name must be one KiCad net: local labels
    # of one name on two sheets would be two nets that read the same.
    spelled: dict[str, set[str]] = {}
    for name in full.values():
        spelled.setdefault(_short(name), set()).add(name)
    for short, names in sorted(spelled.items()):
        if short and len(names) > 1:
            problems.append(f"[schematic] {short} is split into {len(names)} nets: {', '.join(sorted(names))}")
    have = {k: _short(v) for k, v in full.items()}
    # A wire between two pins with no label makes an unnamed net ("Net-(R2-Pad1)"). It takes the
    # netlist's name only when it joins exactly that net's pins.
    unnamed: dict[str, set] = {}
    for key, name in full.items():
        if _short(name).startswith("Net-("):
            unnamed.setdefault(name, set()).add(key)
    for keys in unnamed.values():
        names = {want.get(k) for k in keys}
        name = names.pop() if len(names) == 1 else None
        if name and keys == {k for k, v in want.items() if v == name}:
            have.update(dict.fromkeys(keys, name))
    for key in sorted(set(want) | set(have)):
        w, h = want.get(key), have.get(key, "")
        if key not in want:
            problems.append(f"[schematic] {key[0]} pin {key[1]} is not in the netlist")
        elif w != h:
            problems.append(f"[schematic] {key[0]} pin {key[1]}: netlist {w or 'open'}, schematic {h or 'open'}")
    return problems


def erc(sch: Path = SCH) -> list[str]:
    """KiCad ERC on the schematic: every error, and every warning not in ERC_ACCEPTED."""
    with tempfile.TemporaryDirectory() as tmp:
        report = Path(tmp) / "erc.json"
        _kicad_cli("sch", "erc", "--format", "json", "--severity-all", "-o", str(report), str(sch))
        if not report.exists():
            return ["[erc] kicad-cli sch erc wrote no report"]
        data = json.loads(report.read_text())
    problems = []
    for sheet in data.get("sheets", []):
        for v in sheet.get("violations", []):
            if v.get("severity") != "error" and v["type"] in ERC_ACCEPTED:
                continue
            items = "; ".join(i.get("description", "") for i in v.get("items", []))
            problems.append(f"[erc] {v['severity']} {v['type']} on {sheet.get('path', '/')}: {items}")
    return problems


def pdf(out: Path = PDF) -> Path:
    out.parent.mkdir(exist_ok=True)
    run = _kicad_cli("sch", "export", "pdf", "-o", str(out), str(SCH))
    if run.returncode != 0:
        raise RuntimeError(f"kicad-cli sch export pdf failed: {run.stderr.strip()}")
    return out


def checks(board) -> list[str]:
    """Stale files, netlist parity and ERC, for `just hw-check`."""
    stale = [f"[stale] {p} (run `just hw-schematic`)" for p in symbols.write(check=True) + write(board, check=True)]
    if stale:
        return stale
    return parity(board) + erc()

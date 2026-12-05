"""Generated KiCad schematic for review (spec 21.2, ADRs 0065, 0103 and 0141).

`tag.py` stays the source of truth for the circuit; `schematic_layout.py` says
how it is drawn, as a person would draw it: where each part sits, which
connections are wires and where the labels and power symbols go. This module
draws the SKiDL circuit from that layout into rev B's project: a top sheet with
notes and three A4 sheets. Every connected pin that no wire, label or power
symbol reaches gets one: GND hangs down, a rail stands up, a signal gets a
label on a short stub (local when its net stays on the sheet, global
otherwise). Pins left open by design carry no-connect flags. A part the layout
does not place, or a wire that runs through a pin, stops the build; netlist
parity and KiCad's ERC (`checks`) catch any wrong connection.

Pin positions come from the symbol text that is embedded in the sheet, never
from a second copy of the geometry. The output is repeatable byte for byte:
UUIDs derive from stable names and the date is the fixed release date (`DATE`).
"""

import json
import subprocess
import tempfile
import uuid
from dataclasses import dataclass
from pathlib import Path

from beacon_hw import env, parts, schematic_layout, sexp, symbols, tag
from beacon_hw.sexp import Q

SCH_DIR = env.HW_DIR / "tag"
PROJECT = "tag-rev-b"  # rev B's project, beside its board (ADR 0066), where work now happens
SCH = SCH_DIR / f"{PROJECT}.kicad_sch"
SYM_LIB_TABLE = SCH_DIR / "sym-lib-table"
FP_LIB_TABLE = SCH_DIR / "fp-lib-table"
PDF = env.OUT_DIR / f"{PROJECT}-schematic.pdf"
TITLE = "Shorewatch tag, rev B"  # the public name (ADR 0002)
DATE = "2026-11-29"  # rev B's release date, set by hand at each release, never the build date (spec 21.2)
AUTHOR = "Giorgio Azzinnaro"
COMPANY = "Sealambda GmbH"
VERSION = "20260306"  # KiCad 10.0 schematic format

# Nets KiCad's ERC cannot see as driven: fed from off the board, or through a passive part (a jumper,
# resistor or FET). The layout puts a PWR_FLAG on each, where the net starts; the netlist has no such part.
POWER_FLAGS = {
    "GND": "return of every supply",
    "VBUS": "dock connector, from the USB host",
    "3V3": "LDO output through solder jumper JP2",
    "GNSS_3V3": "soft-start P-FET through solder jumper JP3",
    "GNSS_VIO": "GNSS_3V3 through the 0 Ohm link (R20)",
    "VBUS_NRF": "VBUS through the 2.2 Ohm filter (R6)",
}

# Nets drawn as power symbols: ground and the supply rails. Every other net is a label, local when
# the net stays on one sheet and global when it crosses sheets.
POWER_NETS = ("GND", *tag.RAILS, "VBAT", "VBUS_NRF", "VDD_NRF", "3V3_LDO")

_NS = uuid.UUID("6f1f9a52-4f0e-4c55-9a43-2d0c3b7f6a10")
GRID = 1.27
FONT = 1.27
CHAR_W = 1.0  # width of one character at FONT, for placing text beside a part
LABEL_FONT = 1.0  # labels on neighbouring pins, 2.54 mm apart, clear each other at 1 mm
PAPER = "A4"
STUB = 2.54  # wire from a pin end to its label or side-pin power symbol, clear of the pin number
RAIL_TIP = 3.556  # power:VCC's value text, from its pin end (KiCad's power library)


def _uuid(*key: str) -> Q:
    return Q(str(uuid.uuid5(_NS, "/".join(key))))


def _r(v: float) -> float:
    return round(v, 4)


def _on_grid(v: float) -> bool:
    return abs(v / GRID - round(v / GRID)) < 1e-6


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
    name: str
    x: float  # library coordinates: y up
    y: float
    angle: int  # direction from the pin end towards the body, library convention
    hidden: bool


@dataclass
class Symbol:
    lib_id: str
    sexp: list  # the library symbol, flattened and renamed to lib_id, for `lib_symbols`
    pins: dict[str, SymPin]
    # Body extent in library coordinates (y up): left, bottom, right, top.
    box: tuple[float, float, float, float]
    fields: dict[str, tuple[float, float]]  # Reference and Value positions, library coordinates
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
                name = str(sexp.find(item, "name")[1])
                hidden = "hide" in item or sexp.find(item, "hide") == ["hide", "yes"]
                pins.setdefault(num, SymPin(num, name, float(at[1]), float(at[2]), int(float(at[3])), hidden))
            elif item[0] == "circle":  # a transistor's circle: its text must clear the rim, not the centre
                (_, cx, cy), (_, r) = sexp.find(item, "center"), sexp.find(item, "radius")
                xs += [float(cx) - float(r), float(cx) + float(r)]
                ys += [float(cy) - float(r), float(cy) + float(r)]
            elif item[0] in ("rectangle", "arc"):
                for key in ("start", "end", "mid"):
                    pt = sexp.find(item, key)
                    if pt:
                        xs.append(float(pt[1]))
                        ys.append(float(pt[2]))
            elif item[0] == "polyline":
                for pt in sexp.find_all(sexp.find(item, "pts"), "xy"):
                    xs.append(float(pt[1]))
                    ys.append(float(pt[2]))
    for p in pins.values():  # pin lines are part of the body for spacing
        xs.append(p.x)
        ys.append(p.y)
    fields = {}
    for prop in sexp.find_all(node, "property"):
        if str(prop[1]) in ("Reference", "Value"):
            at = sexp.find(prop, "at")
            fields[str(prop[1])] = (float(at[1]), float(at[2]))
    renamed = [node[0], Q(lib_id), *node[2:]]
    power = sexp.find(node, "power") is not None
    box = (min(xs), min(ys), max(xs), max(ys)) if xs else (0.0, 0.0, 0.0, 0.0)
    return Symbol(lib_id, renamed, pins, box, fields, power)


def _flatten(lib: dict[str, list], name: str) -> list:
    """A derived symbol (`extends`) as one self-contained symbol, as KiCad embeds it in a sheet."""
    node = lib[name]
    ext = sexp.find(node, "extends")
    if ext is None:
        return node
    base = _flatten(lib, str(ext[1]))
    own = {str(p[1]): p for p in sexp.find_all(node, "property")}
    out = [base[0], Q(name)]
    props_end = max(i for i, item in enumerate(base) if isinstance(item, list) and item[0] == "property")
    for i, item in enumerate(base[2:], start=2):
        if isinstance(item, list) and item[0] == "property" and str(item[1]) in own:
            out.append(own.pop(str(item[1])))
        elif isinstance(item, list) and item[0] == "symbol":  # units are named after their symbol
            out.append([item[0], Q(name + str(item[1])[len(str(base[1])) :]), *item[2:]])
        else:
            out.append(item)
        if i == props_end:
            out += own.values()  # properties only the derived symbol has
    return out


def _library(path: Path) -> dict[str, list]:
    return {str(s[1]): s for s in sexp.find_all(sexp.parse(path.read_text()), "symbol")}


class Symbols:
    """Symbols by lib_id: the generated `beacon` library of IC boxes and KiCad's own libraries."""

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
            self._cache[lib_id] = _symbol(lib_id, _flatten(self._libs[lib], name))
        return self._cache[lib_id]


def lib_id_of(part) -> str:
    key = part.fields.get("beacon_key", "")
    if key.startswith("board:"):
        return parts.BOARD_ONLY[key.removeprefix("board:")].symbol
    spec = parts.spec_of(part)
    if spec is not None:
        return spec.extra.get("symbol") or f"{symbols.LIB_NAME}:{spec.mpn}"
    if str(part.value).startswith("NTC"):
        return "Device:Thermistor_NTC"
    return f"Device:{part.name}"


# --- Geometry -------------------------------------------------------------------------------


def _xform(x: float, y: float, rot: int, mirror: bool = False) -> tuple[float, float]:
    """Library point (y up) to sheet offset (y down) for a symbol at `rot` degrees, mirrored left to right."""
    if mirror:
        x = -x
    for _ in range(rot // 90):
        x, y = -y, x  # 90 degrees anticlockwise, y up
    return x, -y


def _outward(pin: SymPin, rot: int, mirror: bool = False) -> int:
    """Direction from the pin end away from the body, library convention (0 right, 90 up)."""
    angle = (180 - pin.angle) % 360 if mirror else pin.angle
    return (angle + 180 + rot) % 360


def _step(x: float, y: float, outward: int, length: float) -> tuple[float, float]:
    """The point `length` mm from (x, y) towards `outward`, on the sheet (y down)."""
    dx, dy = {0: (length, 0), 90: (0, -length), 180: (-length, 0), 270: (0, length)}[outward]
    return _r(x + dx), _r(y + dy)


# --- Layout ---------------------------------------------------------------------------------


@dataclass
class Placed:
    part: object
    sym: Symbol
    x: float
    y: float
    rot: int
    mirror: bool
    text: str  # where the reference and value go: "right", "left", "above", "below" ("split" for two pins)
    value: str  # the value shown: the part's own, or the layout's plainer name for a pad or connector

    def pin_ref(self, ref: str) -> str:
        """A pin number from its number or, on an IC, its name (the first visible pin of that name)."""
        if ref in self.sym.pins:
            return ref
        named = [p for p in self.sym.pins.values() if p.name == ref and not p.hidden]
        if not named:
            raise KeyError(f"{self.part.ref} ({self.part.tag}) has no pin {ref}")
        return min(named, key=lambda p: int(p.num) if p.num.isdigit() else 0).num

    def end(self, num: str) -> tuple[float, float]:
        sp = self.sym.pins[num]
        dx, dy = _xform(sp.x, sp.y, self.rot, self.mirror)
        return _r(self.x + dx), _r(self.y + dy)

    def body(self) -> tuple[float, float, float, float]:
        left, bottom, right, top = self.sym.box
        (x0, y0), (x1, y1) = (_xform(x, y, self.rot, self.mirror) for x, y in ((left, bottom), (right, top)))
        return self.x + min(x0, x1), self.y + min(y0, y1), self.x + max(x0, x1), self.y + max(y0, y1)


def _point(spec, placed: dict[str, Placed]) -> tuple[float, float]:
    """A layout point: (x, y), "tag.pin" (that pin's end) or ("tag.pin", dx, dy)."""
    if isinstance(spec, str):
        spec = (spec, 0, 0)
    if isinstance(spec[0], str):
        tag_, _, pin = spec[0].partition(".")
        p = placed[tag_]
        x, y = p.end(p.pin_ref(pin))
        return _r(x + spec[1]), _r(y + spec[2])
    return _r(spec[0]), _r(spec[1])


def _place(layout: dict, by_tag: dict, syms: Symbols, placed: dict[str, Placed]) -> None:
    """Every part of one sheet, in layout order: absolute, or with one of its pins on a point (`on`)."""
    for tag_, at in layout["parts"].items():
        part = by_tag[tag_]
        sym = syms.get(lib_id_of(part))
        rot, mirror = at.get("rot", 0), at.get("mirror", False)
        if mirror and rot % 180:
            raise ValueError(f"{tag_}: mirror only at 0 or 180 degrees")
        p = Placed(part, sym, 0.0, 0.0, rot, mirror, at.get("text", ""), at.get("value") or str(part.value))
        if "on" in at:  # this part's pin `pin` lands on the point
            tx, ty = _point(at["on"], placed)
            px, py = p.end(p.pin_ref(str(at["pin"])))
            p.x, p.y = _r(tx - px), _r(ty - py)
        else:
            p.x, p.y = _r(at["x"]), _r(at["y"])
        for num in sym.pins:
            if not all(map(_on_grid, p.end(num))):
                raise ValueError(f"{tag_} pin {num} at {p.end(num)} is off the 1.27 mm grid")
        placed[tag_] = p


def _segments(paths: list, placed: dict[str, Placed]) -> list[tuple[float, float, float, float]]:
    """Wire paths as straight segments; between two points not in line, the wire runs across, then up or down."""
    segs = []
    for path in paths:
        pts = [_point(s, placed) for s in path]
        for (x0, y0), (x1, y1) in zip(pts, pts[1:], strict=False):
            corner = [(x1, y0)] if x0 != x1 and y0 != y1 else []
            chain = [(x0, y0), *corner, (x1, y1)]
            segs += [(*a, *b) for a, b in zip(chain, chain[1:], strict=False) if a != b]
    return segs


def _inside(seg: tuple[float, float, float, float], pt: tuple[float, float]) -> bool:
    """`pt` on the segment, not at either end."""
    x0, y0, x1, y1 = seg
    x, y = pt
    if (x, y) in ((x0, y0), (x1, y1)):
        return False
    if x0 == x1 == x:
        return min(y0, y1) < y < max(y0, y1)
    if y0 == y1 == y:
        return min(x0, x1) < x < max(x0, x1)
    return False


def _split(segs: list, points: set) -> list:
    """Segments cut at every point that lands inside one (a T joint), so every joint is a wire end."""
    out = []
    for seg in segs:
        cuts = sorted((p for p in points if _inside(seg, p)), key=lambda p: abs(p[0] - seg[0]) + abs(p[1] - seg[1]))
        chain = [seg[:2], *cuts, seg[2:]]
        out += [(*a, *b) for a, b in zip(chain, chain[1:], strict=False)]
    return out


def _text_layout(p: Placed) -> tuple[tuple[float, float], tuple[float, float]]:
    """Centres of the reference and value text, on the sheet."""
    ref, value = p.part.ref, p.value
    x0, y0, x1, y1 = p.body()
    if len(p.sym.pins) == 2 and not p.sym.lib_id.startswith(("Connector", "Device:Buzzer")):
        w = max(len(ref), len(value)) * CHAR_W
        cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
        side = p.text or ("right" if y1 - y0 > x1 - x0 else "above")
        gap = 2.54 if parts.bom_state(p.part) == "dnp" else 1.27  # KiCad's not-fitted cross overhangs the body
        if side == "right":
            return (x1 + gap + w / 2, cy - 1.27), (x1 + gap + w / 2, cy + 1.27)
        if side == "left":
            return (x0 - gap - w / 2, cy - 1.27), (x0 - gap - w / 2, cy + 1.27)
        if side == "above":
            return (cx, y0 - gap - 2.54), (cx, y0 - gap)
        if side == "split":  # reference above, value below: a part between two close wires
            return (cx, y0 - gap - 0.635), (cx, y1 + gap + 0.635)
        return (cx, y1 + gap), (cx, y1 + gap + 2.54)
    # Others: the library's own field positions, turned with the symbol.
    (rx, ry), (vx, vy) = (_xform(*p.sym.fields[k], p.rot, p.mirror) for k in ("Reference", "Value"))
    if p.text == "above":  # both over the body, the way IC references often sit
        return (x0 + len(ref) * CHAR_W / 2, y0 - 3.81), (x0 + len(value) * CHAR_W / 2, y0 - 1.27)
    if p.text == "below":
        return (x0 + len(ref) * CHAR_W / 2, y1 + 1.27), (x0 + len(value) * CHAR_W / 2, y1 + 3.81)
    if p.text in ("right", "left"):
        w = max(len(ref), len(value)) * CHAR_W
        cx = x1 + 1.27 + w / 2 if p.text == "right" else x0 - 1.27 - w / 2
        cy = (y0 + y1) / 2
        return (cx, cy - 1.27), (cx, cy + 1.27)
    lib = p.sym.lib_id.startswith(symbols.LIB_NAME + ":")
    if lib:  # our IC boxes: left-justified at the corner in the library; centre the text there instead
        rx, vx = rx + len(ref) * CHAR_W / 2, vx + len(value) * CHAR_W / 2
    return (p.x + rx, p.y + ry), (p.x + vx, p.y + vy)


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
            *([["mirror", "y"]] if flags.get("mirror") else []),
            ["unit", 1],
            ["exclude_from_sim", "no"],
            ["in_bom", "yes" if bom else "no"],
            ["on_board", "yes" if flags.get("on_board", True) else "no"],
            ["dnp", "yes" if flags.get("dnp", False) else "no"],
            ["uuid", _uuid(self.key, ident)],
            *props,
            *[["pin", Q(num), ["uuid", _uuid(self.key, ident, "pin", num)]] for num in sym.pins],
            _instances(self.path, ref),
        ]
        self.items.append(item)

    def power(self, name: str, x: float, y: float, rot: int, ident: str, net: str = "") -> None:
        """A power symbol. Its value names the net: shown at the tip for a rail (`net`), hidden for
        GND and PWR_FLAG, whose shape says what they are. The name always reads across the sheet."""
        sym = self.syms.get(f"power:{name}")
        ref = self.syms.next_ref("#FLG" if name == "PWR_FLAG" else "#PWR")
        tip = RAIL_TIP + (0 if rot in (0, 180) else len(net) * CHAR_W / 2 + 0.635)
        tx, ty = _xform(0, tip, rot)
        angle = 90 if rot in (90, 270) else 0  # KiCad turns field text with the symbol: this keeps it level
        props = [
            _prop("Reference", ref, x, y, hide=True),
            _prop("Value", net or name, _r(x + tx), _r(y + ty), hide=not net, angle=angle),
            _prop("Footprint", "", x, y, hide=True),
            _prop("Datasheet", "", x, y, hide=True),
        ]
        self.symbol(sym, x, y, rot, ident, ref, props, in_bom=False)

    def rail(self, net: str, x: float, y: float, pointing: int, ident: str) -> None:
        """GND or a supply rail with its pin at (x, y), the symbol pointing `pointing` (270 down, 90 up)."""
        if net == "GND":
            self.power("GND", x, y, (pointing - 270) % 360, ident)
        else:
            self.power("VCC", x, y, (pointing - 90) % 360, ident, net)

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

    def box(self, x0: float, y0: float, x1: float, y1: float, ident: str) -> None:
        """A dashed frame around a functional block, as a person groups a sheet."""
        self.items.append(
            [
                "rectangle",
                ["start", x0, y0],
                ["end", x1, y1],
                ["stroke", ["width", 0], ["type", "dash"]],
                ["fill", ["type", "none"]],
                ["uuid", _uuid(self.key, ident)],
            ]
        )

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
                ["date", Q(DATE)],
                ["rev", Q("B")],
                ["company", Q(COMPANY)],
                ["comment", 1, Q(f"Author: {AUTHOR}")],
                ["comment", 2, Q("Generated by `just hw-schematic` from hw/beacon_hw/tag.py and schematic_layout.py.")],
                ["comment", 3, Q(f"Page {page}")],
            ],
            ["lib_symbols", *[s.sexp for _, s in sorted(self.used.items())]],
            *self.items,
            *(extra or []),
        ]
        return sexp.dump(doc) + "\n"


_SHAPES = {"in": "input", "out": "output", "od": "output", "io": "bidirectional"}


def _net_of(pin) -> str | None:
    """Net name, "" for a pin left open by design (SKiDL's NC net), None if unconnected."""
    if pin.is_connected():
        return pin.net.name
    if any(type(n).__name__ == "NCNet" for n in pin.nets):
        return ""
    return None


def _shape(net: str, here: list) -> str:
    """A global label's shape seen from this sheet: output where the net's driver is here, input where only
    its inputs are, bidirectional for a bus line, passive otherwise."""
    roles = set()
    for part in here:
        spec = parts.spec_of(part)
        for pin in part.pins:
            if spec is not None and pin.is_connected() and pin.net.name == net:
                roles.add(spec.pin(pin.num).role)
    if "io" in roles:
        return "bidirectional"
    if roles & {"out", "od"}:
        return "output"
    return "input" if "in" in roles else "passive"


def _draw_symbol(sheet: "Sheet", p: Placed) -> None:
    part, sym = p.part, p.sym
    (rx, ry), (vx, vy) = _text_layout(p)
    angle = 90 if p.rot in (90, 270) else 0  # KiCad turns field text with the symbol: this keeps it level
    hide_value = sym.lib_id == "Connector:TestPoint"  # a test point's net says it all
    props = [
        _prop("Reference", part.ref, _r(rx), _r(ry), angle=angle),
        _prop("Value", p.value, _r(vx), _r(vy), hide=hide_value, angle=angle),
        _prop("Footprint", part.footprint, p.x, p.y, hide=True),
        _prop("Datasheet", part.fields.get("Datasheet", ""), p.x, p.y, hide=True),
    ]
    for name in ("MPN", "LCSC", "JLC"):
        if part.fields.get(name):
            props.append(_prop(name, part.fields[name], p.x, p.y, hide=True))
    state = parts.bom_state(part)
    flags = {"in_bom": state != "board", "dnp": state == "dnp", "mirror": p.mirror}
    sheet.symbol(sym, p.x, p.y, p.rot, f"part/{part.tag}", part.ref, props, **flags)


def _auto_end(sheet: "Sheet", net: str, x: float, y: float, out: int, shape: str, ident: str, local: bool) -> None:
    """A pin no wire reaches: GND hangs down and a rail stands up (off a stub on a side pin), a signal gets a label."""
    if net in POWER_NETS:
        want = 270 if net == "GND" else 90
        if out in (0, 180):
            sx, sy = _step(x, y, out, STUB)
            sheet.wire(x, y, sx, sy, f"{ident}/stub")
            sheet.rail(net, sx, sy, want, ident)
        else:  # straight off a top or bottom pin, whichever way it points
            sheet.rail(net, x, y, out, ident)
        return
    sx, sy = _step(x, y, out, STUB)
    sheet.wire(x, y, sx, sy, f"{ident}/stub")
    sheet.label(net, sx, sy, out, shape, ident, local=local)


def _draw_sheet(sheet: "Sheet", layout: dict, by_tag: dict, syms: Symbols, spans: dict[str, set[str]]) -> None:
    placed: dict[str, Placed] = {}
    _place(layout, by_tag, syms, placed)
    here = [p.part for p in placed.values()]
    for p in placed.values():
        _draw_symbol(sheet, p)

    ends: dict[tuple[str, str], tuple[float, float, int]] = {}
    for tag_, p in placed.items():
        for num, sp in p.sym.pins.items():
            if not sp.hidden:
                ends[(tag_, num)] = (*p.end(num), _outward(sp, p.rot, p.mirror))
    pin_pts: dict[tuple[float, float], int] = {}
    for x, y, _ in ends.values():
        pin_pts[(x, y)] = pin_pts.get((x, y), 0) + 1

    def net_pt(item):
        net, pt, *d = item
        return net, _point(pt, placed), (d[0] if d else None)

    powers = [net_pt(i) for i in layout.get("power", [])]
    labels = [net_pt(i) for i in layout.get("labels", [])]
    flags = [net_pt(i) for i in layout.get("flags", [])]
    segs = _segments(layout.get("wires", []), placed)
    for seg in segs:
        for pt in pin_pts:
            if _inside(seg, pt):
                raise ValueError(f"sheet {sheet.key}: a wire runs through the pin end at {pt}")
    marks = {pt for _, pt, _ in powers + labels + flags}
    joints = {s[:2] for s in segs} | {s[2:] for s in segs} | marks
    segs = _split(segs, joints)
    wired = {s[:2] for s in segs} | {s[2:] for s in segs}

    stubs: dict[tuple[float, float], str] = {}
    for (tag_, num), (x, y, out) in ends.items():
        part = placed[tag_].part
        pin = next(pin for pin in part.pins if pin.num == num)
        net = _net_of(pin)
        ident = f"part/{tag_}/{num}"
        if (x, y) in wired or (x, y) in marks or pin_pts[(x, y)] > 1:
            if net == "":
                raise ValueError(f"{part.ref} pin {num} is open by design but drawn connected")
            continue
        if net == "":
            sheet.no_connect(x, y, ident)
        elif net:
            tip = _step(x, y, out, STUB)  # where its stub would end: on another pin, the two need a wire
            if tip in pin_pts or tip in wired or tip in stubs:
                raise ValueError(
                    f"{part.ref} pin {num}: its label stub ends on {stubs.get(tip, 'a pin or wire')}; draw a wire"
                )
            stubs[tip] = f"{part.ref} pin {num}"
            _auto_end(sheet, net, x, y, out, _shape(net, here), ident, spans[net] == {sheet.key})

    for i, seg in enumerate(segs):
        sheet.wire(*seg, f"wire/{i}")
    for i, (net, (x, y), d) in enumerate(powers):
        sheet.rail(net, x, y, d if d is not None else (270 if net == "GND" else 90), f"power/{i}")
    for i, (net, (x, y), d) in enumerate(labels):
        sheet.label(net, x, y, d if d is not None else 0, _shape(net, here), f"label/{i}", spans[net] == {sheet.key})
    for net, (x, y), d in flags:
        if net not in POWER_FLAGS:
            raise ValueError(f"PWR_FLAG on {net}, which POWER_FLAGS does not list")
        sheet.power("PWR_FLAG", x, y, ((d if d is not None else 90) - 90) % 360, f"flag/{net}")
    # A dot wherever three or more wire ends and pins meet (power symbols and flags have pins too).
    degree: dict[tuple[float, float], int] = dict(pin_pts)
    for s in segs:
        for pt in (s[:2], s[2:]):
            degree[pt] = degree.get(pt, 0) + 1
    for _, pt, _ in powers + flags:
        degree[pt] = degree.get(pt, 0) + 1
    for i, (pt, n) in enumerate(sorted(degree.items())):
        if n >= 3 and pt in wired:
            sheet.junction(*pt, f"junction/{i}")
    for i, (body, at, *size) in enumerate(layout.get("texts", [])):
        x, y = _point(at, placed)
        sheet.text(body, x, y, f"text/{i}", size=size[0] if size else FONT)
    for i, (x0, y0, x1, y1) in enumerate(layout.get("boxes", [])):
        sheet.box(x0, y0, x1, y1, f"box/{i}")


def render(board) -> dict[str, str]:
    """File name -> text for the top sheet and every block sheet of `board` (from `tag.build()`)."""
    syms = Symbols()
    root = _uuid("root")
    by_tag = {p.tag: p for p in board.circuit.parts}
    sheets = schematic_layout.SHEETS
    drawn = [t for s in sheets.values() for t in s["parts"]]
    if sorted(drawn) != sorted(by_tag):
        missing, extra = sorted(set(by_tag) - set(drawn)), sorted(set(drawn) - set(by_tag))
        twice = sorted({t for t in drawn if drawn.count(t) > 1})
        raise ValueError(f"schematic_layout: not placed {missing}, unknown {extra}, placed twice {twice}")
    sheet_of = {t: key for key, s in sheets.items() for t in s["parts"]}
    spans: dict[str, set[str]] = {}
    for part in board.circuit.parts:
        for pin in part.pins:
            if pin.is_connected():
                spans.setdefault(pin.net.name, set()).add(sheet_of[part.tag])
    files: dict[str, str] = {}

    top = Sheet("top", f"/{root}", syms)
    sheet_items = []
    for page, (key, layout) in enumerate(sheets.items(), start=2):
        sheet_uuid = _uuid("sheet", key)
        sheet = Sheet(key, f"/{root}/{sheet_uuid}", syms)
        _draw_sheet(sheet, layout, by_tag, syms, spans)
        filename = f"{PROJECT}_{key}.kicad_sch"
        files[filename] = sheet.document(_uuid("file", key), PAPER, f"{TITLE}: {layout['title']}", f"{page}")
        sx, sy, w, h = schematic_layout.TOP["sheets"][key]
        sheet_items.append(
            [
                "sheet",
                ["at", sx, sy],
                ["size", w, h],
                ["exclude_from_sim", "no"],
                ["in_bom", "yes"],
                ["on_board", "yes"],
                ["dnp", "no"],
                ["stroke", ["width", 0.1524], ["type", "solid"]],
                ["fill", ["color", 0, 0, 0, 0.0]],
                ["uuid", sheet_uuid],
                _prop("Sheetname", layout["title"], sx, _r(sy - 0.7112), "left bottom"),
                _prop("Sheetfile", filename, sx, _r(sy + h + 0.5842), "left top"),
                ["instances", ["project", Q(PROJECT), ["path", Q(f"/{root}"), ["page", Q(str(page))]]]],
            ]
        )
    for i, (body, (x, y), *size) in enumerate(schematic_layout.TOP["texts"]):
        top.text(body, x, y, f"text/{i}", size=size[0] if size else FONT)
    files[f"{PROJECT}.kicad_sch"] = top.document(
        root, PAPER, TITLE, "1", sheet_items + [["sheet_instances", ["path", Q("/"), ["page", Q("1")]]]]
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
    run = _kicad_cli("sch", "export", "pdf", "--no-background-color", "-o", str(out), str(SCH))  # white, for review
    if run.returncode != 0:
        raise RuntimeError(f"kicad-cli sch export pdf failed: {run.stderr.strip()}")
    return out


def checks(board) -> list[str]:
    """Stale files, netlist parity and ERC, for `just hw-check`."""
    stale = [f"[stale] {p} (run `just hw-schematic`)" for p in symbols.write(check=True) + write(board, check=True)]
    if stale:
        return stale
    return parity(board) + erc()

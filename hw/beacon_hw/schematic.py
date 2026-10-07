"""Generated KiCad schematic for review (spec 21.2, ADR 0065).

`tag.py` stays the source of truth. This module draws the same SKiDL circuit
as the netlist: one sheet per `Group` in `tag.py`, parts on a grid in creation
order, and no wires. Every connected pin carries a global label (GND a ground
symbol) exactly at its pin end; every pin left open by design carries a
no-connect flag. Grid cells hold each part with its pins and labels and never
overlap, so two nets cannot touch.

Pin positions come from the symbol text that is embedded in the sheet, never
from a second copy of the geometry. The output is repeatable byte for byte:
UUIDs derive from stable names and there is no date.
"""

import json
import subprocess
import tempfile
import uuid
from dataclasses import dataclass, field
from pathlib import Path

from beacon_hw import env, parts, sexp, symbols, tag
from beacon_hw.sexp import Q

SCH_DIR = env.HW_DIR / "tag"
PROJECT = "tag-rev-a"
SCH = SCH_DIR / f"{PROJECT}.kicad_sch"
SYM_LIB_TABLE = SCH_DIR / "sym-lib-table"
FP_LIB_TABLE = SCH_DIR / "fp-lib-table"
PDF = env.OUT_DIR / f"{PROJECT}-schematic.pdf"
TITLE = "Rescue beacon tag, rev A"
VERSION = "20260306"  # KiCad 10.0 schematic format

# Nets KiCad's ERC cannot see as driven: fed from off the board, or through a passive part (a
# jumper, resistor or FET). A PWR_FLAG on the top sheet says so; the netlist has no such part.
POWER_FLAGS = {
    "GND": "return of every supply",
    "VBUS": "dock connector, from the USB host",
    "3V3": "LDO output through solder jumper JP2",
    "GNSS_3V3": "soft-start P-FET through solder jumper JP3",
    "VBUS_NRF": "VBUS through the 10 Ohm filter",
}

_NS = uuid.UUID("6f1f9a52-4f0e-4c55-9a43-2d0c3b7f6a10")
GRID = 1.27
FONT = 1.27
CHAR_W = 1.1  # generous width of one character at FONT, for clearances
GAP = 5.08  # clearance between grid cells
# Paper sizes (landscape) tried in order; the margin keeps the frame and the title block clear.
PAPERS = (("A4", 297.0, 210.0), ("A3", 420.0, 297.0), ("A2", 594.0, 420.0))
MARGIN = 15.24
TITLE_BLOCK_H = 40.64


def _uuid(*key: str) -> Q:
    return Q(str(uuid.uuid5(_NS, "/".join(key))))


def _snap(v: float) -> float:
    return round(round(v / GRID) * GRID, 4)


def _snap_up(v: float) -> float:
    return round(-(-round(v / GRID, 6) // 1) * GRID, 4)


def _font(justify: str = "", hide: bool = False) -> list:
    effects = ["effects", ["font", ["size", FONT, FONT]]]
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
    return len(text) * CHAR_W + 3.81


# --- Parts on a sheet -----------------------------------------------------------------------


@dataclass
class Placed:
    part: object
    sym: Symbol
    rot: int
    cell: Box = field(default_factory=Box)
    x: float = 0.0
    y: float = 0.0


def _net_of(pin) -> str | None:
    """Net name, "" for a pin left open by design (SKiDL's NC net), None if unconnected."""
    if pin.is_connected():
        return pin.net.name
    if any(type(n).__name__ == "NCNet" for n in pin.nets):
        return ""
    return None


def _ref_text_layout(p: Placed) -> tuple[tuple[float, float, str], tuple[float, float, str]]:
    """Reference and value text positions relative to the symbol origin, with justification."""
    left, bottom, right, top = p.sym.box
    if len(p.sym.pins) == 2:
        # Two-pin part, turned horizontal: text above and below the body, whose height on the
        # sheet is the library symbol's width.
        # Centred text: KiCad applies justification in the rotated frame, centring is the same in any.
        off = max(abs(left), abs(right), 1.27) + FONT
        return (0.0, -off, ""), (0.0, off, "")
    # Box: text above the top-left corner, clear of the pins and their labels.
    return (left - 1.27, -top - 3.81, "right bottom"), (left - 1.27, -top - 1.27, "right bottom")


def _measure(p: Placed) -> None:
    """The part's cell: body, pins, labels and text, relative to its origin."""
    box = Box()
    left, bottom, right, top = p.sym.box
    corners = [_rotate(x, y, p.rot) for x, y in ((left, bottom), (right, top))]
    box.add(corners[0][0], corners[0][1], corners[1][0], corners[1][1])
    for pin in p.part.pins:
        sp = p.sym.pins[pin.num]
        x, y = _rotate(sp.x, sp.y, p.rot)
        net = _net_of(pin)
        if net:
            length = 7.62 if net == "GND" else _label_len(net)
            box.add(*_ray(x, y, _outward(sp, p.rot), length))
        else:
            box.add(x - 1.27, y - 1.27, x + 1.27, y + 1.27)
    value = str(p.part.value)
    (rx, ry, rj), (vx, vy, vj) = _ref_text_layout(p)
    for tx, ty, text, just in ((rx, ry, p.part.ref, rj), (vx, vy, value, vj)):
        w = len(text) * CHAR_W
        x0 = tx - w if "right" in just else tx - w / 2 if "left" not in just else tx
        box.add(x0, ty - FONT, x0 + w, ty + FONT)
    p.cell = box


def _flow(placed: list[Placed], width: float) -> float:
    """Place cells left to right in rows no wider than `width`; return the total height."""
    x = y = row_h = 0.0
    for p in placed:
        w = p.cell.w + GAP
        if x > 0 and x + w > width:
            x, y, row_h = 0.0, y + row_h, 0.0
        p.x = _snap_up(x - p.cell.left)
        p.y = _snap_up(y - p.cell.top)
        x = p.x + p.cell.right + GAP
        row_h = max(row_h, p.y + p.cell.bottom + GAP - y)
    return y + row_h


def _paper(placed: list[Placed]) -> tuple[str, float, float]:
    for name, w, h in PAPERS:
        usable_w = w - 2 * MARGIN
        if _flow(placed, usable_w) <= h - 2 * MARGIN - TITLE_BLOCK_H:
            return name, w, h
    name, w, h = PAPERS[-1]
    _flow(placed, w - 2 * MARGIN)
    return name, w, h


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

    def power(self, name: str, x: float, y: float, rot: int, ident: str) -> None:
        """A power symbol; its value names the net, so the text is hidden (the shape says GND)."""
        sym = self.syms.get(f"power:{name}")
        ref = self.syms.next_ref("#FLG" if name == "PWR_FLAG" else "#PWR")
        props = [
            _prop("Reference", ref, x, y, hide=True),
            _prop("Value", name, x, y, hide=True),
            _prop("Footprint", "", x, y, hide=True),
            _prop("Datasheet", "", x, y, hide=True),
        ]
        self.symbol(sym, x, y, rot, ident, ref, props, in_bom=False)

    def wire(self, x0: float, y0: float, x1: float, y1: float, ident: str) -> None:
        self.items.append(
            [
                "wire",
                ["pts", ["xy", x0, y0], ["xy", x1, y1]],
                ["stroke", ["width", 0], ["type", "default"]],
                ["uuid", _uuid(self.key, ident)],
            ]
        )

    def label(self, net: str, x: float, y: float, outward: int, shape: str, ident: str) -> None:
        justify = "left" if outward in (0, 90) else "right"
        self.items.append(
            [
                "global_label",
                Q(net),
                ["shape", shape],
                ["at", x, y, outward],
                _font(justify),
                ["uuid", _uuid(self.key, ident)],
            ]
        )

    def no_connect(self, x: float, y: float, ident: str) -> None:
        self.items.append(["no_connect", ["at", x, y], ["uuid", _uuid(self.key, ident)]])

    def text(self, body: str, x: float, y: float, ident: str) -> None:
        self.items.append(["text", Q(body), ["at", x, y, 0], _font("left top"), ["uuid", _uuid(self.key, ident)]])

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
                ["rev", Q("A")],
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


def _draw_part(sheet: Sheet, p: Placed) -> None:
    part, sym = p.part, p.sym
    ident = f"part/{part.tag}"
    (rx, ry, rj), (vx, vy, vj) = _ref_text_layout(p)
    # KiCad turns field text with the symbol, so a field on a rotated symbol carries the same angle.
    props = [
        _prop("Reference", part.ref, p.x + rx, p.y + ry, rj, angle=p.rot),
        _prop("Value", str(part.value), p.x + vx, p.y + vy, vj, angle=p.rot),
        _prop("Footprint", part.footprint, p.x, p.y, hide=True),
        _prop("Datasheet", part.fields.get("Datasheet", ""), p.x, p.y, hide=True),
    ]
    for name in ("MPN", "LCSC", "JLC"):
        if part.fields.get(name):
            props.append(_prop(name, part.fields[name], p.x, p.y, hide=True))
    state = parts.bom_state(part)
    sheet.symbol(sym, p.x, p.y, p.rot, ident, part.ref, props, in_bom=state != "board", dnp=state == "dnp")
    for pin in part.pins:
        sp = sym.pins[pin.num]
        if sp.hidden:
            continue  # stacked behind a visible pin, which carries the label
        dx, dy = _rotate(sp.x, sp.y, p.rot)
        x, y = round(p.x + dx, 4), round(p.y + dy, 4)
        out = _outward(sp, p.rot)
        net = _net_of(pin)
        pin_id = f"{ident}/{pin.num}"
        if net == "GND":
            sheet.power("GND", x, y, (out - 270) % 360, pin_id)
        elif net:
            sheet.label(net, x, y, out, _shape(part, pin), pin_id)
        elif net == "":
            sheet.no_connect(x, y, pin_id)


def _check_stacks(part, sym: Symbol) -> None:
    """Stacked pins share one label, so they must share one net."""
    by_pos: dict[tuple[float, float], set] = {}
    for pin in part.pins:
        sp = sym.pins[pin.num]
        by_pos.setdefault((sp.x, sp.y), set()).add(_net_of(pin))
    for pos, nets in by_pos.items():
        if len(nets) > 1:
            raise ValueError(f"{part.ref}: stacked pins at {pos} carry different nets {sorted(map(str, nets))}")


def _groups(board) -> dict[str, list]:
    """Parts per sheet key, in creation order; "" is the top sheet."""
    out: dict[str, list] = {key: [] for key in tag.SHEETS}
    out[""] = []
    for part in board.circuit.parts:
        name = part.hiertuple[-1] if len(part.hiertuple) > 1 else ""
        # SKiDL makes group names unique by appending a number ("usb_charger1", "battery_3v3_1").
        key = max((k for k in tag.SHEETS if name.startswith(k)), key=len, default="")
        if name and not key:
            raise ValueError(f"{part.ref} is in group {name!r}, which tag.SHEETS does not list")
        out[key].append(part)
    return out


def render(board) -> dict[str, str]:
    """File name -> text for the top sheet and every block sheet of `board` (from `tag.build()`)."""
    syms = Symbols()
    root = _uuid("root")
    groups = _groups(board)
    if groups[""]:
        raise ValueError(f"{groups[''][0].ref} is in no group; add a Group in tag.py and a sheet in tag.SHEETS")
    files: dict[str, str] = {}

    top = Sheet("top", f"/{root}", syms)
    sheet_items = []
    sx, sy = MARGIN + 10.16, MARGIN + 20.32
    for page, (key, title) in enumerate(tag.SHEETS.items(), start=2):
        sheet_uuid = _uuid("sheet", key)
        sheet = Sheet(key, f"/{root}/{sheet_uuid}", syms)
        placed = []
        for part in groups[key]:
            sym = syms.get(lib_id_of(part))
            _check_stacks(part, sym)
            p = Placed(part, sym, 90 if len(sym.pins) == 2 else 0)
            _measure(p)
            placed.append(p)
        paper, _, _ = _paper(placed)
        for p in placed:
            p.x, p.y = _snap(p.x + MARGIN), _snap(p.y + MARGIN)
            _draw_part(sheet, p)
        filename = f"{PROJECT}_{key}.kicad_sch"
        files[filename] = sheet.document(_uuid("file", key), paper, f"{TITLE}: {title}", f"{page}")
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
        top.label(net, x, y, 180, "passive", f"flag/{net}/label")
        top.text(f"{net}: {why}", x + 5.08, y - 1.27, f"flag/{net}/why")

    files[f"{PROJECT}.kicad_sch"] = top.document(
        root,
        "A4",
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
        ' (options "") (descr "Generated and checked footprints (hw/beacon_hw/footprints.py)"))\n'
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
    """(ref, pin) -> net name, from KiCad's own netlist export of the schematic."""
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp) / "sch.net"
        run = _kicad_cli("sch", "export", "netlist", "--format", "kicadsexpr", "-o", str(out), str(sch))
        if run.returncode != 0 or not out.exists():
            raise RuntimeError(f"kicad-cli sch export netlist failed: {run.stderr.strip()}")
        tree = sexp.parse(out.read_text())
    pins = {}
    for net in sexp.find_all(sexp.find(tree, "nets"), "net"):
        name = str(sexp.find(net, "name")[1]).lstrip("/")
        if name.startswith("unconnected-"):
            name = ""
        for node in sexp.find_all(net, "node"):
            pins[(str(sexp.find(node, "ref")[1]), str(sexp.find(node, "pin")[1]))] = name
    return pins


def parity(board, sch: Path = SCH) -> list[str]:
    """Every pad's net on the schematic must be its net in the SKiDL circuit (open pins: none)."""
    want = {}
    for part in board.circuit.parts:
        for pin in part.pins:
            want[(part.ref, pin.num)] = pin.net.name if pin.is_connected() else ""
    have = {k: v for k, v in netlist_pins(sch).items() if not k[0].startswith("#")}
    problems = []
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

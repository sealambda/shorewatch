"""Schematic symbols for the ICs, generated from their part tables (spec 21.2).

The pin table is the symbol: `hw/lib/beacon.kicad_sym` is written from
`hw/parts/*.toml`, never drawn by hand, and `just hw-check` fails when it is
stale. Each IC is a box; its table's `[sides]` lists the pins on each side in
drawing order (top to bottom, left to right), with "" for a one-pin gap, so the
pins face the parts they connect to. A name appears once per pin, so every pin
is drawn and none is stacked or hidden (ADR 0141). Pin ends sit on the 2.54 mm
grid so wires and labels connect. Every other part
(passives, discretes, connectors) uses KiCad's own symbol, named by its table
or by `parts.BOARD_ONLY`.
"""

from beacon_hw import env, parts

SYM_LIB = env.LIB_DIR / "beacon.kicad_sym"
LIB_NAME = "beacon"

GRID = 2.54
PIN_LEN = 5.08  # its number, drawn mid-pin, clears a no-connect flag at the end
# Rough text width per character at 1.27 mm font, for sizing the box.
CHAR_W = 1.0

# Pin roles mapped to KiCad electrical types, with the meaning parts.ROLES gives SKiDL.
KICAD_TYPES = {
    "pwr_in": "power_in",
    "pwr_out": "power_out",
    "gnd": "power_in",
    "io": "bidirectional",
    "in": "input",
    "out": "output",
    "od": "open_collector",
    "analog": "passive",
    "passive": "passive",
    "rf": "passive",
    "nc": "no_connect",
}


def _snap_up(v: float) -> float:
    return GRID * -(-round(v / GRID, 6) // 1)


def _fmt(v: float) -> str:
    text = f"{v:.4f}".rstrip("0").rstrip(".")
    return "0" if text in ("-0", "") else text


def _q(s: str) -> str:
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def _sides(pins: list[parts.PinSpec], sides: dict) -> dict[str, list[parts.PinSpec | None]]:
    """Pins per side in drawing order, None for a gap. Pins sharing a name take its places in table order."""
    named: dict[str, list[parts.PinSpec]] = {}
    for p in pins:
        named.setdefault(p.name, []).append(p)
    for name, same in named.items():
        if len({p.role for p in same}) > 1:
            raise ValueError(f"pins named {name} have different roles")
    out: dict[str, list[parts.PinSpec | None]] = {}
    for side in ("left", "right", "top", "bottom"):
        out[side] = []
        for name in sides.get(side, []):
            if name and not named.get(name):
                raise ValueError(f"{name} is listed more often than it has pins")
            out[side].append(named[name].pop(0) if name else None)
    left = sorted(name for name, rest in named.items() if rest)
    if left:
        raise ValueError(f"pins on no side: {left}")
    return out


def _property(name: str, value: str, x: float, y: float, hide: bool = False, justify: str = "") -> str:
    effects = "(effects (font (size 1.27 1.27))"
    effects += f" (justify {justify})" if justify else ""
    effects += " (hide yes))" if hide else ")"
    return f"    (property {_q(name)} {_q(value)} (at {_fmt(x)} {_fmt(y)} 0) {effects})\n"


def _pin(p: parts.PinSpec, x: float, y: float, angle: int, repeat: bool = False) -> str:
    # The first pin of a name keeps its type, the rest are passive: ERC would call two power outputs a conflict.
    kind = "passive" if repeat else KICAD_TYPES[p.role]
    return (
        f"      (pin {kind} line (at {_fmt(x)} {_fmt(y)} {angle}) (length {_fmt(PIN_LEN)})"
        f" (name {_q(p.name)} (effects (font (size 1.27 1.27))))"
        f" (number {_q(p.num)} (effects (font (size 1.27 1.27)))))\n"
    )


def _name_len(pins: list) -> int:
    return max((len(p.name) for p in pins if p), default=0)


def symbol(name: str, prefix: str, footprint: str, datasheet: str, pins: list[parts.PinSpec], sides: dict) -> str:
    """One IC box in KiCad 10 symbol-library syntax, its pins placed from the top-left corner."""
    sides = _sides(pins, sides)
    rows = max(len(sides["left"]), len(sides["right"]), 1)
    cols = max(len(sides["top"]), len(sides["bottom"]), 0)
    name_w = _name_len(sides["left"]) + _name_len(sides["right"])
    half_w = _snap_up(max(name_w * CHAR_W + 2 * GRID, (cols + 1) * GRID) / 2)
    # Names on the top and bottom edges read vertically into the box: the side rows start below them.
    top_off = _snap_up(_name_len(sides["top"]) * CHAR_W) if sides["top"] else 0
    bot_off = _snap_up(_name_len(sides["bottom"]) * CHAR_W) if sides["bottom"] else 0
    height = top_off + (rows + 1) * GRID + bot_off
    half_h = _snap_up(height / 2)  # pin ends stay on the grid
    first = {p.name: p.num for p in reversed(pins)}
    body = []
    for side, x, angle in (("left", -half_w - PIN_LEN, 0), ("right", half_w + PIN_LEN, 180)):
        for i, p in enumerate(sides[side]):
            if p:
                body.append(_pin(p, x, half_h - top_off - (i + 1) * GRID, angle, p.num != first[p.name]))
    for side, y, angle in (("top", half_h + PIN_LEN, 270), ("bottom", -half_h - PIN_LEN, 90)):
        for i, p in enumerate(sides[side]):
            if p:
                body.append(_pin(p, -half_w + (i + 1) * GRID, y, angle, p.num != first[p.name]))
    out = f"  (symbol {_q(name)}\n    (pin_names (offset 0.508))\n"
    out += "    (exclude_from_sim no) (in_bom yes) (on_board yes)\n"
    out += _property("Reference", prefix, half_w + 0.508, half_h + 1.27, justify="left")
    out += _property("Value", name, half_w + 0.508, -half_h - 1.27, justify="left")
    out += _property("Footprint", footprint, 0, 0, hide=True)
    out += _property("Datasheet", datasheet, 0, 0, hide=True)
    out += f"    (symbol {_q(name + '_0_1')}\n"
    out += (
        f"      (rectangle (start {_fmt(-half_w)} {_fmt(half_h)}) (end {_fmt(half_w)} {_fmt(-half_h)})"
        " (stroke (width 0.254) (type default)) (fill (type background)))\n"
    )
    out += "    )\n"
    out += f"    (symbol {_q(name + '_1_1')}\n" + "".join(body) + "    )\n"
    out += "  )\n"
    return out


def library() -> str:
    """The whole `beacon.kicad_sym` text."""
    blocks = []
    for path in sorted(parts.table_dir().glob("*.toml")):
        if path.stem in parts.NOT_PARTS:
            continue
        spec = parts.load(path.stem)
        if "symbol" not in spec.extra:
            blocks.append(
                symbol(spec.mpn, spec.prefix, spec.footprint, spec.datasheet, list(spec.pins), spec.extra["sides"])
            )
    return (
        '(kicad_symbol_lib (version 20251024) (generator "beacon_hw") (generator_version "10.0")\n'
        + "".join(blocks)
        + ")\n"
    )


def write(check: bool = False) -> list[str]:
    """Write the library; with `check`, report it as stale instead."""
    text = library()
    if check:
        return [] if SYM_LIB.exists() and SYM_LIB.read_text() == text else [str(SYM_LIB)]
    SYM_LIB.write_text(text)
    return []

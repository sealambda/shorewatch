"""Schematic symbols generated from the part tables (spec 21.2).

The pin table is the symbol: `hw/lib/beacon.kicad_sym` is written from
`hw/parts/*.toml` and the board-only parts in `parts.BOARD_ONLY`, never drawn
by hand, and `just hw-check` fails when it is stale. Each symbol is a box with
power inputs on top, grounds at the bottom, inputs on the left and outputs on
the right; a table's `sides` places a pin by name (a transistor's gate left,
drain right); the remaining pins balance the two sides in table order. Pin ends
sit on the 2.54 mm grid so wires and labels connect.
"""

from beacon_hw import env, parts

SYM_LIB = env.LIB_DIR / "beacon.kicad_sym"
LIB_NAME = "beacon"

GRID = 2.54
PIN_LEN = 2.54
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

_SIDE_OF_ROLE = {
    "pwr_in": "top",
    "gnd": "bottom",
    "in": "left",
    "pwr_out": "right",
    "out": "right",
    "od": "right",
}


def _snap_up(v: float) -> float:
    return GRID * -(-round(v / GRID, 6) // 1)


def _fmt(v: float) -> str:
    text = f"{v:.4f}".rstrip("0").rstrip(".")
    return "0" if text in ("-0", "") else text


def _q(s: str) -> str:
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def _sides(pins: list[parts.PinSpec], by_name: dict[str, str]) -> dict[str, list[list[parts.PinSpec]]]:
    """Pin stacks per side. Pins sharing a name and role form one stack (one position)."""
    stacks: dict[tuple[str, str], list[parts.PinSpec]] = {}
    for p in pins:
        stacks.setdefault((p.name, p.role), []).append(p)
    sides: dict[str, list[list[parts.PinSpec]]] = {"left": [], "right": [], "top": [], "bottom": []}
    rest = []
    for stack in stacks.values():
        side = by_name.get(stack[0].name) or _SIDE_OF_ROLE.get(stack[0].role)
        if side not in (None, "left", "right", "top", "bottom"):
            raise ValueError(f"pin {stack[0].name}: unknown side {side!r}")
        if side:
            sides[side].append(stack)
        else:
            rest.append(stack)
    for stack in rest:
        side = "left" if len(sides["left"]) <= len(sides["right"]) else "right"
        sides[side].append(stack)
    return sides


def _two_pin(pins: list[parts.PinSpec]) -> bool:
    return len(pins) == 2


def _property(name: str, value: str, x: float, y: float, hide: bool = False, justify: str = "") -> str:
    effects = "(effects (font (size 1.27 1.27))"
    effects += f" (justify {justify})" if justify else ""
    effects += " (hide yes))" if hide else ")"
    return f"    (property {_q(name)} {_q(value)} (at {_fmt(x)} {_fmt(y)} 0) {effects})\n"


def _pin(p: parts.PinSpec, x: float, y: float, angle: int, stacked: bool = False) -> str:
    # KiCad's convention for stacked pins: the first keeps its type, the rest are hidden and passive.
    kind = "passive" if stacked else KICAD_TYPES[p.role]
    hide = " (hide yes)" if stacked else ""
    return (
        f"      (pin {kind} line (at {_fmt(x)} {_fmt(y)} {angle}) (length {_fmt(PIN_LEN)}){hide}"
        f" (name {_q(p.name)} (effects (font (size 1.27 1.27))))"
        f" (number {_q(p.num)} (effects (font (size 1.27 1.27)))))\n"
    )


def _stack(stack: list[parts.PinSpec], x: float, y: float, angle: int) -> list[str]:
    return [_pin(p, x, y, angle, stacked=i > 0) for i, p in enumerate(stack)]


def _name_len(stacks: list[list[parts.PinSpec]]) -> int:
    return max((len(s[0].name) for s in stacks), default=0)


def symbol(
    name: str, prefix: str, footprint: str, datasheet: str, pins: list[parts.PinSpec], sides: dict | None = None
) -> str:
    """One `(symbol ...)` block in KiCad 10 symbol-library syntax."""
    if _two_pin(pins):
        # Vertical, like Device:R: pin 1 on top, pin 2 at the bottom, numbers and names hidden.
        a, b = pins
        half_w, half_h = GRID / 2, GRID
        body = [_pin(a, 0, half_h + PIN_LEN, 270), _pin(b, 0, -half_h - PIN_LEN, 90)]
        hide_names = True
    else:
        sides = _sides(pins, sides or {})
        rows = max(len(sides["left"]), len(sides["right"]), 1)
        cols = max(len(sides["top"]), len(sides["bottom"]), 0)
        name_w = _name_len(sides["left"]) + _name_len(sides["right"])
        half_w = _snap_up(max(name_w * CHAR_W + 2 * GRID, (cols + 1) * GRID) / 2)
        # Names on the top and bottom edges read vertically, so they need height, not width.
        top_extra = _name_len(sides["top"]) * CHAR_W + GRID if sides["top"] else 0
        bot_extra = _name_len(sides["bottom"]) * CHAR_W + GRID if sides["bottom"] else 0
        half_h = _snap_up(max((rows + 1) * GRID, 2 * max(top_extra, bot_extra) + rows * GRID) / 2)
        body = []
        for side, x, angle in (("left", -half_w - PIN_LEN, 0), ("right", half_w + PIN_LEN, 180)):
            group = sides[side]
            y0 = GRID * ((len(group) - 1) // 2)
            for i, stack in enumerate(group):
                body += _stack(stack, x, y0 - i * GRID, angle)
        for side, y, angle in (("top", half_h + PIN_LEN, 270), ("bottom", -half_h - PIN_LEN, 90)):
            group = sides[side]
            x0 = -GRID * ((len(group) - 1) // 2)
            for i, stack in enumerate(group):
                body += _stack(stack, x0 + i * GRID, y, angle)
        hide_names = False
    pin_opts = "    (pin_numbers (hide yes))\n    (pin_names (offset 0) (hide yes))\n" if hide_names else ""
    pin_opts = pin_opts or "    (pin_names (offset 0.508))\n"
    out = f"  (symbol {_q(name)}\n{pin_opts}"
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
        data_key = path.stem
        if data_key in parts.NOT_PARTS:
            continue
        spec = parts.load(data_key)
        sides = spec.extra.get("sides", {})
        blocks.append(symbol(spec.mpn, spec.prefix, spec.footprint, spec.datasheet, list(spec.pins), sides))
    for name, b in sorted(parts.BOARD_ONLY.items()):
        pins = [parts.PinSpec(str(i + 1), n, "passive", "", 0.0) for i, n in enumerate(b.pins)]
        blocks.append(symbol(name, b.prefix, b.footprint, "", pins))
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

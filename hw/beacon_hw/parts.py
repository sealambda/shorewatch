"""Parts defined from datasheet pin tables (spec 21.2).

Each active part is a TOML file under `hw/parts/`, transcribed from its
datasheet and citing it. The table is the symbol: pin numbers, names, roles and
absolute-maximum voltages all come from it, never from an imported symbol.
Passives come from `hw/parts/passives.toml`, keyed by kind, value and package.
Board-only footprints (test pads, solder jumpers, wire pads, the Tag-Connect
pads) are copper on the PCB with no part to place, so they carry no BOM line.

`jlc` is JLCPCB's library class: "basic" and "preferred" parts load for free,
"extended" ones cost a loading fee per unique part and order (spec 21.6).
`reflow_c` is the reflow peak the maker allows, in degrees C; 0 when it publishes none.
"""

import tomllib
from dataclasses import dataclass, field
from functools import cache
from pathlib import Path

from skidl import SKIDL, TEMPLATE, Part, Pin

from beacon_hw import env

PARTS_DIR = env.HW_DIR / "parts"

# Pin roles used in the tables, mapped to SKiDL's electrical types for its ERC.
ROLES = {
    "pwr_in": Pin.types.PWRIN,
    "pwr_out": Pin.types.PWROUT,
    "gnd": Pin.types.PWRIN,
    "io": Pin.types.BIDIR,
    "in": Pin.types.INPUT,
    "out": Pin.types.OUTPUT,
    "od": Pin.types.OPENCOLL,
    "analog": Pin.types.PASSIVE,
    "passive": Pin.types.PASSIVE,
    "rf": Pin.types.PASSIVE,
    "nc": Pin.types.NOCONNECT,
}


JLC_CLASSES = ("basic", "preferred", "extended")

# Tables in hw/parts/ that are not single parts.
NOT_PARTS = ("passives", "jlc_cpl", "enclosure")


@dataclass(frozen=True)
class PinSpec:
    num: str
    name: str
    role: str
    signal: str
    vmax: float


@dataclass(frozen=True)
class PartSpec:
    key: str
    mpn: str
    lcsc: str
    jlc: str
    prefix: str
    footprint: str
    datasheet: str
    pins: tuple[PinSpec, ...]
    extra: dict = field(default_factory=dict, compare=False, hash=False)

    def pin(self, name_or_num: str) -> PinSpec:
        for p in self.pins:
            if name_or_num in (p.name, p.num):
                return p
        raise KeyError(f"{self.key}: no pin {name_or_num}")


def _row_to_pin(row: list, io_vmax: float) -> PinSpec:
    num, name, role, signal, vmax = row
    if role not in ROLES:
        raise ValueError(f"unknown pin role {role!r} on pin {num} {name}")
    if not vmax and role in ("io", "in", "out", "od", "analog"):
        vmax = io_vmax
    return PinSpec(str(num), name, role, signal, float(vmax))


@cache
def load(key: str) -> PartSpec:
    """Read `hw/parts/<key>.toml`."""
    data = tomllib.loads((PARTS_DIR / f"{key}.toml").read_text())
    io_vmax = float(data.get("io_vmax", 0))
    pins = tuple(_row_to_pin(r, io_vmax) for r in data["pins"])
    nums = [p.num for p in pins]
    if len(nums) != len(set(nums)):
        raise ValueError(f"{key}: duplicate pin numbers")
    known = {"key", "mpn", "lcsc", "jlc", "prefix", "footprint", "datasheet", "io_vmax", "pins"}
    if data["jlc"] not in JLC_CLASSES:
        raise ValueError(f"{key}: jlc must be one of {JLC_CLASSES}")
    return PartSpec(
        key=data["key"],
        mpn=data["mpn"],
        lcsc=data["lcsc"],
        jlc=data["jlc"],
        prefix=data["prefix"],
        footprint=data["footprint"],
        datasheet=data["datasheet"],
        pins=pins,
        extra={k: v for k, v in data.items() if k not in known},
    )


@cache
def _template(key: str) -> Part:
    spec = load(key)
    return Part(
        name=spec.mpn,
        tool=SKIDL,
        dest=TEMPLATE,
        ref_prefix=spec.prefix,
        footprint=spec.footprint,
        pins=[Pin(num=p.num, name=p.name, func=ROLES[p.role]) for p in spec.pins],
    )


def make(key: str, tag: str, dnp: bool = False, hand: bool = False) -> Part:
    """One instance of a table-defined part.

    `tag` is a stable identity, so the PCB keeps its footprints when the
    netlist is regenerated. `dnp` keeps the footprint but leaves the part off
    the assembly BOM. `hand` is a fitted part that JLC leaves off too: it is soldered by hand (spec 21.6).
    """
    spec = load(key)
    part = _template(key)(tag=tag)
    _annotate(part, spec.mpn, spec.lcsc, spec.jlc, spec.datasheet, key, dnp)
    if hand:
        part.fields["beacon_bom"] = "hand"
    return part


def _annotate(part: Part, mpn: str, lcsc: str, jlc: str, datasheet: str, key: str, dnp: bool) -> None:
    part.fields["MPN"] = mpn
    part.fields["LCSC"] = lcsc
    part.fields["JLC"] = jlc
    part.fields["Datasheet"] = datasheet
    part.fields["beacon_key"] = key
    part.fields["beacon_bom"] = "dnp" if dnp else "fit"


@dataclass(frozen=True)
class BoardOnly:
    footprint: str
    pins: tuple[str, ...]
    prefix: str
    symbol: str  # KiCad's own, matched by pad number (spec 21.2)


_WIRE_PADS = "Connector_Wire:SolderWire-0.127sqmm_1x{n:02}_P3.7mm_D0.48mm_OD1mm"

# Copper-only footprints, by symbol name.
BOARD_ONLY = {
    "SolderJumper_Bridged": BoardOnly(
        "Jumper:SolderJumper-2_P1.3mm_Bridged_RoundedPad1.0x1.5mm", ("A", "B"), "JP", "Jumper:SolderJumper_2_Bridged"
    ),
    "TestPoint": BoardOnly("TestPoint:TestPoint_Pad_D1.0mm", ("TP",), "TP", "Connector:TestPoint"),
    "Dock": BoardOnly(_WIRE_PADS.format(n=4), ("VBUS", "D-", "D+", "GND"), "J", "Connector_Generic:Conn_01x04"),
    "Button": BoardOnly(_WIRE_PADS.format(n=2), ("SOS", "GND"), "J", "Connector_Generic:Conn_01x02"),
    "Motor": BoardOnly(_WIRE_PADS.format(n=2), ("POS", "NEG"), "J", "Connector_Generic:Conn_01x02"),
    "TC2030": BoardOnly(
        "Connector:Tag-Connect_TC2030-IDC-NL_2x03_P1.27mm_Vertical",
        ("VCC", "SWDIO", "NRESET", "SWCLK", "GND", "SWO"),
        "J",
        "Connector:Conn_ARM_SWD_TagConnect_TC2030-NL",
    ),
}


@cache
def _board_template(name: str) -> Part:
    b = BOARD_ONLY[name]
    return Part(
        name=name,
        tool=SKIDL,
        dest=TEMPLATE,
        ref_prefix=b.prefix,
        footprint=b.footprint,
        pins=[Pin(num=str(i + 1), name=n, func=Pin.types.PASSIVE) for i, n in enumerate(b.pins)],
    )


def board_only(name: str, tag: str) -> Part:
    """Copper-only footprint: no part is placed, so it has no MPN, LCSC number or BOM line."""
    part = _board_template(name)(tag=tag)
    part.fields["beacon_key"] = f"board:{name}"
    part.fields["beacon_bom"] = "board"
    return part


# --- Passives ------------------------------------------------------------------

_PASSIVE_LIB = {
    "R": ("Device", "R", "Resistor_SMD:R_{pkg}_{metric}Metric"),
    "C": ("Device", "C", "Capacitor_SMD:C_{pkg}_{metric}Metric"),
    "L": ("Device", "L", "Inductor_SMD:L_{pkg}_{metric}Metric"),
}
_METRIC = {"0402": "1005", "0603": "1608", "0805": "2012", "1206": "3216"}


@cache
def _passives() -> dict:
    return tomllib.loads((PARTS_DIR / "passives.toml").read_text())


def passive(kind: str, value: str, pkg: str, tag: str, dnp: bool = False) -> Part:
    """A resistor, capacitor or inductor from the passives table."""
    entry = _passives()[kind].get(f"{value} {pkg}")
    if entry is None:
        raise KeyError(f"passives.toml has no {kind} {value} {pkg}")
    lib, name, fp = _PASSIVE_LIB[kind]
    footprint = entry.get("footprint", fp.format(pkg=pkg, metric=_METRIC[pkg]))
    part = Part(lib, name, value=value, footprint=footprint, tag=tag)
    _annotate(part, entry["mpn"], entry["lcsc"], entry["jlc"], entry.get("datasheet", ""), f"{kind}:{value}", dnp)
    part.fields["beacon_rating"] = str(entry.get("rating", 0))
    return part


def bom_state(part: Part) -> str:
    """ "fit" (placed by JLC), "hand" (soldered by hand), "dnp" (footprint only) or "board" (copper only)."""
    return part.fields.get("beacon_bom", "fit")


def reflow_c(part: Part) -> int:
    """The reflow peak the maker allows, in degrees C; 0: none published."""
    spec = spec_of(part)
    return spec.extra["reflow_c"] if spec else _passives()["reflow_c"]


def spec_of(part: Part) -> PartSpec | None:
    key = part.fields.get("beacon_key", "")
    return load(key) if (PARTS_DIR / f"{key}.toml").exists() else None


def table_dir() -> Path:
    return PARTS_DIR

"""Parts defined from datasheet pin tables (spec 21.2).

Each active part is a TOML file under `hw/parts/`, transcribed from its
datasheet and citing it. The table is the symbol: pin numbers, names, roles and
absolute-maximum voltages all come from it, never from an imported symbol.
Passives come from `hw/parts/passives.toml`, keyed by kind, value and package.
Board-only footprints (test pads, solder jumpers, wire pads, the Tag-Connect
pads) are copper on the PCB with no part to place, so they carry no BOM line.

`jlc` is JLCPCB's library class: "basic" and "preferred" parts load for free,
"extended" ones cost a loading fee per unique part and order (spec 21.6).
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


def make(key: str, tag: str, dnp: bool = False) -> Part:
    """One instance of a table-defined part.

    `tag` is a stable identity, so the PCB keeps its footprints when the
    netlist is regenerated. `dnp` keeps the footprint but leaves the part off
    the assembly BOM.
    """
    spec = load(key)
    part = _template(key)(tag=tag)
    _annotate(part, spec.mpn, spec.lcsc, spec.jlc, spec.datasheet, key, dnp)
    return part


def _annotate(part: Part, mpn: str, lcsc: str, jlc: str, datasheet: str, key: str, dnp: bool) -> None:
    part.fields["MPN"] = mpn
    part.fields["LCSC"] = lcsc
    part.fields["JLC"] = jlc
    part.fields["Datasheet"] = datasheet
    part.fields["beacon_key"] = key
    part.fields["beacon_bom"] = "dnp" if dnp else "fit"


def board_only(name: str, footprint: str, pins: list[str], tag: str, prefix: str = "TP") -> Part:
    """Copper-only footprint: no part is placed, so it has no MPN, LCSC number or BOM line."""
    template = Part(
        name=name,
        tool=SKIDL,
        dest=TEMPLATE,
        ref_prefix=prefix,
        footprint=footprint,
        pins=[Pin(num=str(i + 1), name=n, func=Pin.types.PASSIVE) for i, n in enumerate(pins)],
    )
    part = template(tag=tag)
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
    """ "fit" (assembled), "dnp" (footprint only) or "board" (copper only)."""
    return part.fields.get("beacon_bom", "fit")


def spec_of(part: Part) -> PartSpec | None:
    key = part.fields.get("beacon_key", "")
    return load(key) if (PARTS_DIR / f"{key}.toml").exists() else None


def table_dir() -> Path:
    return PARTS_DIR

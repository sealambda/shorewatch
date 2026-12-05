"""Design rules over a built SKiDL circuit (spec 21.3).

Every check returns a list of findings; an empty list is a pass. The rules
cover what a schematic review catches by eye:

- a pin left unconnected, or a no-connect pin wired;
- a supply pin without a decoupling capacitor;
- an I2C line without a pull-up;
- a pin, capacitor or resistor on a net above its rating;
- a footprint whose pads do not match the pin table, or whose pads overlap;
- a part JLCPCB cannot assemble (no MPN or LCSC number).

A pin connected to SKiDL's `NC` net is a deliberate no-connect: the board
file says why next to it.
"""

import re
from collections.abc import Iterable
from dataclasses import dataclass

from skidl import Pin

from beacon_hw import env, footprints, parts

GND = "GND"


@dataclass(frozen=True)
class Finding:
    rule: str
    where: str
    message: str

    def __str__(self) -> str:
        return f"[{self.rule}] {self.where}: {self.message}"


def _net(pin) -> str | None:
    """The pin's net name, or None when it is unconnected or on NC."""
    return pin.net.name if pin.is_connected() else None


def _on_nc(pin) -> bool:
    return pin.net is not None and type(pin.net).__name__ == "NCNet"


def _two_pin_nets(circuit, prefix: str) -> list[tuple[object, frozenset[str]]]:
    out = []
    for part in circuit.parts:
        if part.ref_prefix == prefix and len(part.pins) == 2:
            nets = [_net(p) for p in part.pins]
            if all(nets):
                out.append((part, frozenset(nets)))
    return out


def connections(circuit) -> list[Finding]:
    """Every pin of every part is wired or deliberately on NC; table no-connects stay open; grounds go to GND."""
    out = []
    for part in circuit.parts:
        spec = parts.spec_of(part)
        for pin in part.pins:
            where = f"{part.ref}.{pin.num} {pin.name}"
            net = _net(pin)
            role = spec.pin(pin.num).role if spec else "passive"
            if role == "nc":
                if net is not None:
                    out.append(Finding("connections", where, f"no-connect pin wired to {net}"))
            elif net is None:
                if not _on_nc(pin):
                    out.append(
                        Finding("connections", where, "unconnected (wire it, or connect it to NC with a reason)")
                    )
            elif role == "gnd" and net != GND:
                out.append(Finding("connections", where, f"ground pin on {net}"))
            elif len([p for p in pin.net.pins if p.part is not None]) < 2:
                out.append(Finding("connections", where, f"alone on net {net}"))
    return out


def decoupling(circuit) -> list[Finding]:
    """Every supply input of a table-defined part has a capacitor from its net to GND. Where a part
    has differently named supply inputs on one net, a capacitor names each one (`cap(..., pin=)`).
    A 0 Ohm link is a wire: a capacitor on one side of it serves the other (ADR 0143)."""
    caps = {nets for _, nets in _two_pin_nets(circuit, "C")}
    for link, nets in _two_pin_nets(circuit, "R"):
        if link.value == "0R" and len(nets) == 2:
            a, b = nets
            caps |= {frozenset((y, GND)) for x, y in ((a, b), (b, a)) if frozenset((x, GND)) in caps}
    served = {(c.serves.part.ref, c.serves.name) for c in circuit.parts if getattr(c, "serves", None) is not None}
    out = []
    for part in circuit.parts:
        spec = parts.spec_of(part)
        if spec is None:
            continue
        supplies = [(pin, _net(pin)) for pin in part.pins if spec.pin(pin.num).role == "pwr_in" and _net(pin)]
        for pin, net in supplies:
            where = f"{part.ref}.{pin.num} {pin.name}"
            if frozenset((net, GND)) not in caps:
                out.append(Finding("decoupling", where, f"no capacitor from {net} to GND"))
            elif len({p.name for p, n in supplies if n == net}) > 1 and (part.ref, pin.name) not in served:
                out.append(
                    Finding("decoupling", where, f"no capacitor names it among {part.ref}'s supply pins on {net}")
                )
    return out


def pullups(circuit, rails: Iterable[str]) -> list[Finding]:
    """Every I2C line (net name ending SDA or SCL) has a resistor to a supply rail."""
    rails = set(rails)
    resistors = [nets for _, nets in _two_pin_nets(circuit, "R")]
    out = []
    for net in circuit.get_nets():
        if re.search(r"(SDA|SCL)$", net.name) and not any(net.name in r and r & rails for r in resistors):
            out.append(Finding("pullups", net.name, "I2C line without a pull-up to a rail"))
    return out


def voltages(circuit, net_vmax: dict[str, float], default_vmax: float) -> list[Finding]:
    """No pin, capacitor or resistor sits on a net above its rating.

    `net_vmax` gives the highest voltage each named net can reach (a full
    battery, a USB supply). Every other net is a logic, supply or analog net
    at most `default_vmax`.
    """
    out = []
    for part in circuit.parts:
        spec = parts.spec_of(part)
        rating = float(part.fields.get("beacon_rating", "0") or 0)
        for pin in part.pins:
            net = _net(pin)
            if net is None or net == GND:
                continue
            v = net_vmax.get(net, default_vmax)
            if spec is not None:
                ps = spec.pin(pin.num)
                if ps.role not in ("gnd", "nc") and 0 < ps.vmax < v:
                    out.append(
                        Finding(
                            "voltages", f"{part.ref}.{pin.num} {pin.name}", f"{net} reaches {v} V, abs max {ps.vmax} V"
                        )
                    )
            elif 0 < rating < v:
                out.append(Finding("voltages", part.ref, f"{net} reaches {v} V, rated {rating} V"))
    return out


def metadata(circuit) -> list[Finding]:
    """Every part has a footprint that exists; every assembled or DNP part has an MPN and an LCSC number."""
    out = []
    for part in circuit.parts:
        if not part.footprint:
            out.append(Finding("metadata", part.ref, "no footprint"))
        elif footprint_path(part.footprint) is None:
            out.append(Finding("metadata", part.ref, f"footprint {part.footprint} not found"))
        if parts.bom_state(part) != "board":
            for f in ("MPN", "LCSC"):
                if not part.fields.get(f):
                    out.append(Finding("metadata", part.ref, f"no {f}"))
    return out


def footprint_path(footprint: str):
    lib, _, name = footprint.partition(":")
    if lib == "beacon":
        path = env.LIB_DIR / "beacon.pretty" / f"{name}.kicad_mod"
    else:
        path = env.kicad_shared_dir() / "footprints" / f"{lib}.pretty" / f"{name}.kicad_mod"
    return path if path.exists() else None


def footprint_pads(circuit) -> list[Finding]:
    """Pad numbers match the pin table exactly, and no two copper pads overlap.

    Unnamed pads (mounting, dummy leads) are ignored for the number match. The
    overlap check runs once per footprint, imported and library ones alike.
    """
    out = []
    seen: set[str] = set()
    for part in circuit.parts:
        path = footprint_path(part.footprint) if part.footprint else None
        if path is None:
            continue
        pads = footprints.copper_pads(path)
        numbers = {p.num for p in pads} - {""}
        pins = {p.num for p in part.pins}
        if pins - numbers:
            out.append(Finding("footprint_pads", part.ref, f"pins without pads: {sorted(pins - numbers)}"))
        if numbers - pins:
            out.append(Finding("footprint_pads", part.ref, f"pads without pins: {sorted(numbers - pins)}"))
        if part.footprint not in seen:
            seen.add(part.footprint)
            for a, b in footprints.overlaps(pads):
                out.append(Finding("footprint_pads", part.footprint, f"pads {a!r} and {b!r} overlap"))
    return out


def power_drivers(circuit) -> list[Finding]:
    """No net is driven by power outputs of more than one part."""
    out = []
    for net in circuit.get_nets():
        drivers = {p.part.ref for p in net.pins if p.func == Pin.types.PWROUT}
        if len(drivers) > 1:
            out.append(Finding("power_drivers", net.name, f"several power outputs drive it: {sorted(drivers)}"))
    return out


def run_all(circuit, net_vmax: dict[str, float], default_vmax: float, rails: Iterable[str]) -> list[Finding]:
    return (
        power_drivers(circuit)
        + connections(circuit)
        + decoupling(circuit)
        + pullups(circuit, rails)
        + voltages(circuit, net_vmax, default_vmax)
        + metadata(circuit)
        + footprint_pads(circuit)
    )

"""Rev B's board file: its checks, and the pinned Freerouting for routing it (spec 21.8, 21.9).

The board file `hw/tag/tag-rev-b.kicad_pcb` is the source of truth for placement
and routing (ADR 0066). `just hw-check` runs KiCad's DRC and a netlist parity
check on it. `just hw-route` runs the pinned, offline Freerouting on a Specctra
DSN exported from KiCad; the session goes back into the board through KiCad.
Rev A's generated layout pipeline is retired (ADR 0104).
"""

import hashlib
import json
import math
import re
import shutil
import subprocess
import tempfile
import urllib.request
from pathlib import Path

from beacon_hw import board3d, env, footprints, parts, tag

PCB = env.HW_DIR / "tag" / "tag-rev-b.kicad_pcb"

# Stack-up JLC04161H-7628 (4 layers, 1.6 mm), entered in rev B's Board Setup: prepreg under the
# outer layers, and outer copper.
PREPREG_MM = 0.2104
PREPREG_ER = 4.4
OUTER_CU_MM = 0.035
# The GNSS RF feed: 50 Ohm microstrip on F.Cu over the In1 ground plane (`microstrip_z0`).
RF_TRACK_MM = 0.36
# Inner planes: In1 is solid ground, In2 the 3V3 plane (ADR 0063).
PLANES = [("In1.Cu", "GND"), ("In2.Cu", "3V3")]

FREEROUTING_VERSION = "2.4.1"
FREEROUTING_SHA256 = "251101c3eeac22d7e7dfcf6796603279e5d1000283eb82d8f093780f7afc6aa9"
FREEROUTING_URL = (
    f"https://github.com/freerouting/freerouting/releases/download/v{FREEROUTING_VERSION}/"
    f"freerouting-{FREEROUTING_VERSION}.jar"
)
FREEROUTING_JAR = env.HW_DIR / ".cache" / f"freerouting-{FREEROUTING_VERSION}.jar"
FREEROUTING_PASSES = 120
# Router settings (`--router.<key>=<value>`). Freerouting's own fanout stage escaped pins with
# 0.095 mm tracks, at JLCPCB's 0.09 mm limit; the build already fans out GND and 3V3, so the
# stage is off, as is neckdown, and every track keeps its net-class width.
FREEROUTING_ROUTER = ["--router.automatic_neckdown=false", "--router.fanout.enabled=false"]
# Java for Freerouting, from the Nix shell (flake.nix pins Temurin 25; ADR 0069). Freerouting
# checks for updates online (its log printed "New version available"); every HTTP(S) request goes
# to a dead local proxy, so nothing about the design leaves the machine. ADR 0002: closed licence.
JAVA = [
    "java",
    "-Djava.net.useSystemProxies=false",
    "-Dhttp.proxyHost=127.0.0.1",
    "-Dhttp.proxyPort=9",
    "-Dhttps.proxyHost=127.0.0.1",
    "-Dhttps.proxyPort=9",
]


def microstrip_z0(w: float, h: float, er: float, t: float) -> float:
    """Characteristic impedance of a microstrip (Hammerstad-Jensen, Wheeler thickness correction)."""
    dw = t / math.pi * (1 + math.log(4 * math.e / math.sqrt((t / h) ** 2 + (1 / math.pi / (w / t + 1.1)) ** 2)))
    u = (w + dw * (1 + 1 / math.sqrt(er)) / 2) / h
    a = 1 + math.log((u**4 + (u / 52) ** 2) / (u**4 + 0.432)) / 49 + math.log(1 + (u / 18.1) ** 3) / 18.7
    b = 0.564 * ((er - 0.9) / (er + 3)) ** 0.053
    e_eff = (er + 1) / 2 + (er - 1) / 2 * (1 + 10 / u) ** (-a * b)
    f = 6 + (2 * math.pi - 6) * math.exp(-((30.666 / u) ** 0.7528))
    return 60 / math.sqrt(e_eff) * math.log(f / u + math.sqrt(1 + (2 / u) ** 2))


# --- Routing --------------------------------------------------------------------------


def fetch_freerouting() -> Path:
    """Download the pinned Freerouting jar once (online) and verify its checksum."""
    if not FREEROUTING_JAR.exists():
        FREEROUTING_JAR.parent.mkdir(parents=True, exist_ok=True)
        # A pinned URL, and the checksum is verified below.
        with urllib.request.urlopen(FREEROUTING_URL) as resp:
            FREEROUTING_JAR.write_bytes(resp.read())
    digest = hashlib.sha256(FREEROUTING_JAR.read_bytes()).hexdigest()
    if digest != FREEROUTING_SHA256:
        FREEROUTING_JAR.unlink()
        raise RuntimeError(f"Freerouting jar checksum {digest} does not match the pinned {FREEROUTING_SHA256}")
    return FREEROUTING_JAR


def _run(cmd: list[str], log: Path) -> None:
    out = subprocess.run(cmd, capture_output=True, text=True, check=False)
    log.write_text(out.stdout + "\n" + out.stderr)
    if out.returncode != 0:
        raise RuntimeError(f"{cmd[0]} failed (log: {log})\n{out.stderr[-2000:]}")


def _planes_as_power(dsn: Path) -> None:
    """Mark the inner plane layers as power layers, so Freerouting connects to them and never routes on them."""
    text = dsn.read_text()
    for layer, _net in PLANES:
        text, n = re.subn(rf"\(layer {re.escape(layer)}\s*\(type signal\)", f"(layer {layer}\n      (type power)", text)
        if n != 1:
            raise RuntimeError(f"could not mark {layer} as a power layer in {dsn}")
    dsn.write_text(text)


def route(dsn: Path, ses: Path) -> Path:
    """Route a Specctra DSN exported from KiCad into a session `ses`, with Freerouting's log beside it."""
    jar = fetch_freerouting()
    routed = ses.with_suffix(".dsn")
    ses.parent.mkdir(parents=True, exist_ok=True)
    if routed.resolve() != dsn.resolve():
        shutil.copyfile(dsn, routed)
    _planes_as_power(routed)
    _run(
        [
            *JAVA,
            "-jar",
            str(jar),
            "-de",
            str(routed),
            "-do",
            str(ses),
            "-mp",
            str(FREEROUTING_PASSES),
            "-mt",
            "1",
            "--gui.enabled=false",
            "--usage_and_diagnostic_data.disable_analytics=true",
            "--api_server.enabled=false",
            *FREEROUTING_ROUTER,
        ],
        ses.with_suffix(".log"),
    )
    return ses


# --- Checks on the committed board ---------------------------------------------------


def _pcb_pad_nets(pcb: Path) -> dict[tuple[str, str], str]:
    """(reference, pad) -> net name, read from a .kicad_pcb file."""
    root = footprints._sexp(pcb.read_text())
    out = {}
    for node in root:
        if not (isinstance(node, list) and node and node[0] == "footprint"):
            continue
        ref = ""
        for item in node:
            if isinstance(item, list) and item[:2] == ["property", "Reference"]:
                ref = item[2]
        for item in node:
            if isinstance(item, list) and item and item[0] == "pad":
                net = next((x for x in item if isinstance(x, list) and x and x[0] == "net"), None)
                if item[1]:
                    out[(ref, item[1])] = net[-1] if net else ""
    return out


def pcb_footprints(pcb: Path = PCB) -> dict[str, tuple[float, float, float]]:
    """Reference -> (x, y, rotation in degrees) of every footprint in a .kicad_pcb file."""
    out = {}
    for node in footprints._sexp(pcb.read_text()):
        if not (isinstance(node, list) and node and node[0] == "footprint"):
            continue
        ref, at = "", None
        for item in node:
            if isinstance(item, list) and item[:2] == ["property", "Reference"]:
                ref = item[2]
            elif isinstance(item, list) and item and item[0] == "at" and at is None:
                at = item
        if ref and at:
            out[ref] = (float(at[1]), float(at[2]), float(at[3]) if len(at) > 3 else 0.0)
    return out


def parity(board: tag.Board, pcb: Path = PCB) -> list[str]:
    """Every pad in the PCB carries exactly the netlist's net; every netlist pin has a pad."""
    want = {}
    for part in board.circuit.parts:
        for pin in part.pins:
            want[(part.ref, pin.num)] = pin.net.name if pin.is_connected() else ""
    have = {k: v for k, v in _pcb_pad_nets(pcb).items() if k[0] in {p.ref for p in board.circuit.parts}}
    problems = []
    for key, net in sorted(want.items()):
        if key not in have:
            problems.append(f"{key[0]}.{key[1]}: missing from the PCB")
        elif have[key] != net:
            problems.append(f"{key[0]}.{key[1]}: PCB net {have[key]!r}, netlist net {net!r}")
    for key in sorted(set(have) - set(want)):
        if have[key]:
            problems.append(f"{key[0]}.{key[1]}: on net {have[key]!r} in the PCB but not in the netlist")
    return problems


def drc(pcb: Path = PCB) -> tuple[list[str], list[str]]:
    """KiCad DRC: (errors, warnings), each as "type: description" lines. Unconnected items are errors.

    `just hw-check` fails on either (ADR 0064): the board has no warnings to accept.

    The design rules live in the .kicad_pro and .kicad_dru next to the board (spec 21.8); without them KiCad
    silently falls back to its default clearances, or drops JLC's custom limits, so their absence is an error.
    """
    for rules in (pcb.with_suffix(".kicad_pro"), pcb.with_suffix(".kicad_dru")):
        if not rules.exists():
            raise FileNotFoundError(f"{rules} missing: DRC would run without the board's rules")
    with tempfile.TemporaryDirectory() as tmp:
        report = Path(tmp) / "drc.json"
        cmd = ["kicad-cli", "pcb", "drc", "--format", "json", "--severity-all", "-o", str(report), str(pcb)]
        subprocess.run(cmd, capture_output=True, text=True, check=False)
        data = json.loads(report.read_text())
    errors, warnings = [], []
    for v in data.get("violations", []):
        line = f"{v['type']}: {v['description']} " + "; ".join(i.get("description", "") for i in v.get("items", []))
        (errors if v.get("severity") == "error" else warnings).append(line)
    for v in data.get("unconnected_items", []):
        errors.append("unconnected: " + "; ".join(i.get("description", "") for i in v.get("items", [])))
    return errors, warnings


DECOUPLING_MM = 1.0  # spec 21.9: decoupling within 1 mm of its pin, pad edge to pad edge
# Decoupling capacitors farther than DECOUPLING_MM from their pin: the farthest accepted, and why (spec 21.3). A part
# that drifts past its bound fails, and so does an entry the part no longer needs, so the list cannot go stale.
DECOUPLING_ACCEPTED = {
    "C1": (
        1.6,
        "the charger is linear: its input capacitor carries no switching current; nearer is nearer the rail (F-064)",
    ),
    "C6": (
        2.1,
        "10 uF bulk on VBAT_SX, beside C7 on the module's other 3V3 pad; the module's own C4 and C17 sit on it (F-046)",
    ),
    "C8": (
        3.2,
        "decouples a module pad with the module's own capacitors behind it; the VSYS feed arrives between (F-046)",
    ),
}
RAIL_EDGE_MM = (
    3.2  # spec 21.6: no ceramic part (capacitor, NTC) this close to the top and bottom edges, where rails break
)
BATTERY_EDGE_MM = 2.5  # spec 21.9: battery-fed capacitors (VSYS, VBAT) this far from every edge
# Parts closer to an edge than these: the closest accepted, and why (spec 21.3). Bounded as DECOUPLING_ACCEPTED is.
EDGE_ACCEPTED = {
    "C1": (2.8, "lies along the top edge, as near U1's IN as the rail allows; a crack is handled at the dock (F-064)"),
    "R1": (
        1.1,
        "the charger's NTC; open or shorted it stops charging (TS cold or hot fault, TD low), never the tag (F-064)",
    ),
}


def _outline(x: float, y: float, w: float, h: float, rot: float) -> list[tuple[float, float]]:
    """Corners of a w x h half-extent rectangle at (x, y), rotated as KiCad does (y down)."""
    a = math.radians(rot)
    c, s = math.cos(a), math.sin(a)
    return [(x + dx * c + dy * s, y - dx * s + dy * c) for dx, dy in ((-w, -h), (w, -h), (w, h), (-w, h))]


def _gap(p: list[tuple[float, float]], q: list[tuple[float, float]]) -> float:
    """Distance between two convex outlines (0 if they touch; overlap not detected)."""

    def to_seg(pt, a, b):
        dx, dy = b[0] - a[0], b[1] - a[1]
        t = max(0.0, min(1.0, ((pt[0] - a[0]) * dx + (pt[1] - a[1]) * dy) / (dx * dx + dy * dy or 1)))
        return math.hypot(pt[0] - a[0] - t * dx, pt[1] - a[1] - t * dy)

    return min(to_seg(pt, r[i], r[(i + 1) % 4]) for u, r in ((p, q), (q, p)) for pt in u for i in range(4))


def _pcb_pad_outlines(pcb: Path) -> dict[tuple[str, str], list[list[tuple[float, float]]]]:
    """(reference, pad) -> the board-frame outline of each copper pad with that number."""
    out: dict[tuple[str, str], list] = {}
    for node in footprints._sexp(pcb.read_text()):
        if not (isinstance(node, list) and node and node[0] == "footprint"):
            continue
        ref = next((i[2] for i in node if isinstance(i, list) and i[:2] == ["property", "Reference"]), "")
        at = next(i for i in node if isinstance(i, list) and i and i[0] == "at")
        fx, fy, fr = float(at[1]), float(at[2]), float(at[3]) if len(at) > 3 else 0.0
        for pad in (i for i in node if isinstance(i, list) and i and i[0] == "pad" and i[1]):
            f = {i[0]: i[1:] for i in pad if isinstance(i, list) and i}
            pat, size = f["at"], f["size"]
            a = math.radians(fr)
            x, y = float(pat[0]), float(pat[1])
            px, py = fx + x * math.cos(a) + y * math.sin(a), fy - x * math.sin(a) + y * math.cos(a)
            rot = float(pat[2]) if len(pat) > 2 else 0.0  # a pad's rotation in the file includes its footprint's
            out.setdefault((ref, pad[1]), []).append(_outline(px, py, float(size[0]) / 2, float(size[1]) / 2, rot))
    return out


def edge_gaps(pcb: Path = PCB) -> dict[str, tuple[float, float, float, float]]:
    """Reference -> its pads' nearest approach to the top, bottom, left and right board edges (pad edge, mm)."""
    b = board3d.read(pcb)
    (ox, oy), w, h = b.origin, b.x1 - b.x0, b.y1 - b.y0
    out: dict[str, tuple[float, float, float, float]] = {}
    for (ref, _), outlines in _pcb_pad_outlines(pcb).items():
        for o in outlines:
            xs, ys = [x - ox for x, _ in o], [y - oy for _, y in o]
            gaps = (min(ys), h - max(ys), min(xs), w - max(xs))
            out[ref] = tuple(map(min, zip(out.get(ref, gaps), gaps, strict=True)))
    return out


def edges(board: tag.Board, pcb: Path = PCB) -> list[str]:
    """No ceramic part (capacitor, NTC) within RAIL_EDGE_MM of the top or bottom edge; no battery-fed capacitor
    within BATTERY_EDGE_MM of any edge; EDGE_ACCEPTED bounded both ways."""
    gaps = edge_gaps(pcb)
    problems = []
    for part in board.circuit.parts:
        ceramic = part.ref_prefix == "C" or str(part.value).startswith("NTC")
        if not ceramic or part.ref not in gaps:
            continue
        top, bottom, left, right = gaps[part.ref]
        nets = {p.net.name for p in part.pins if p.is_connected()}
        found = []
        if min(top, bottom) < RAIL_EDGE_MM:
            found.append(
                (min(top, bottom), f"{part.ref} is {min(top, bottom):.2f} mm from a rail edge (top or bottom)")
            )
        if part.ref_prefix == "C" and nets & {"VSYS", "VBAT"} and min(gaps[part.ref]) < BATTERY_EDGE_MM:
            found.append(
                (min(gaps[part.ref]), f"{part.ref} is battery-fed and {min(gaps[part.ref]):.2f} mm from an edge")
            )
        bound = EDGE_ACCEPTED.get(part.ref, (None,))[0]
        if bound is None:
            problems += [msg for _, msg in found]
        elif not found:
            problems.append(f"{part.ref} now meets the edge rules: drop it from EDGE_ACCEPTED")
        elif min(g for g, _ in found) < bound:
            problems.append(
                f"{part.ref} is {min(g for g, _ in found):.2f} mm from an edge, nearer than accepted ({bound} mm)"
            )
    return problems


def decoupling_gaps(board: tag.Board, pcb: Path = PCB) -> list[tuple]:
    """(capacitor, the pin it is measured to, pad-edge gap in mm) for every capacitor from a supply net to GND:
    to the pin `tag.py` names for it, else to the nearest supply pin on its net."""
    pads = _pcb_pad_outlines(pcb)
    out = []
    for cap in board.circuit.parts:
        nets = {p.net.name: p for p in cap.pins if p.is_connected()}
        if cap.ref_prefix != "C" or len(nets) != 2 or "GND" not in nets:
            continue
        rail = next(n for n in nets if n != "GND")
        serves = getattr(cap, "serves", None)
        targets = (
            [serves]
            if serves is not None
            else [
                q
                for q in nets[rail].net.pins
                if q.part is not cap and (spec := parts.spec_of(q.part)) and spec.pin(q.num).role.startswith("pwr")
            ]
        )
        if not targets or (cap.ref, nets[rail].num) not in pads:
            continue
        mine = pads[(cap.ref, nets[rail].num)]
        pairs = [(_gap(a, b), q) for q in targets for a in mine for b in pads.get((q.part.ref, q.num), [])]
        if not pairs:
            continue  # a pad missing from the board: parity reports it
        gap, pin = min(pairs, key=lambda g: g[0])
        out.append((cap, pin, gap))
    return out


def decoupling(board: tag.Board, pcb: Path = PCB) -> list[str]:
    """Every decoupling capacitor within DECOUPLING_MM of its pin, or within its DECOUPLING_ACCEPTED bound,
    which it must still need."""
    problems = []
    for cap, pin, gap in decoupling_gaps(board, pcb):
        bound = DECOUPLING_ACCEPTED.get(cap.ref, (None,))[0]
        where = f"{cap.ref} ({cap.tag}) is {gap:.2f} mm from {pin.part.ref}.{pin.num} {pin.name}"
        if gap <= DECOUPLING_MM:
            if bound is not None:
                problems.append(f"{where}: drop it from DECOUPLING_ACCEPTED")
        elif bound is None:
            problems.append(where)
        elif gap > bound:
            problems.append(f"{where}, farther than accepted ({bound} mm)")
    return problems


FINISH = "OSP"  # procedure 09 orders OSP, and the Gerber job file carries the stack-up's finish (spec 21, F-014)


def copper_finish(text: str) -> str:
    m = re.search(r'\(copper_finish "([^"]*)"\)', text)
    return m.group(1) if m else ""


def board_checks(board: tag.Board) -> list[str]:
    if not PCB.exists():
        return [f"{PCB} missing"]
    if shutil.which("kicad-cli") is None:
        return ["kicad-cli not found"]
    errors, warnings = drc()
    finish = copper_finish(PCB.read_text())
    return (
        [f"[drc] {e}" for e in errors]
        + [f"[drc warning] {w}" for w in warnings]
        + [f"[parity] {p}" for p in parity(board)]
        + [f"[decoupling] {p}" for p in decoupling(board)]
        + [f"[edges] {p}" for p in edges(board)]
        + (
            []
            if finish == FINISH
            else [f"[stackup] copper finish {finish!r}, not {FINISH}: set it in Board Setup (F-014)"]
        )
    )

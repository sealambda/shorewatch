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

from beacon_hw import env, footprints, tag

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

    The design rules live in the .kicad_pro next to the board; without it KiCad
    silently falls back to its default clearances, so its absence is an error.
    """
    if not pcb.with_suffix(".kicad_pro").exists():
        raise FileNotFoundError(f"{pcb.with_suffix('.kicad_pro')} missing: DRC would run on default rules")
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
        + (
            []
            if finish == FINISH
            else [f"[stackup] copper finish {finish!r}, not {FINISH}: set it in Board Setup (F-014)"]
        )
    )

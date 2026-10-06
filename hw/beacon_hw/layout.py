"""PCB layout pipeline (spec 21.8).

`just hw-layout` (manual, needs Java and the pinned Freerouting jar):
    1. `layout_input()` turns the netlist plus `tag_layout` into JSON.
    2. `hw/kicad/pcb_build.py`, run by KiCad's own Python, builds the board:
       outline, stack-up, rules, footprints with their nets, ground planes,
       keepouts and the locked RF feed; it exports a Specctra DSN.
    3. Freerouting routes the DSN (single thread, fixed passes).
    4. `hw/kicad/pcb_finish.py` imports the routes, adds the outer ground pours,
       fills the zones and writes `hw/tag/tag-rev-a.kicad_pcb`.

`just hw-check` never re-routes: it runs KiCad's DRC and a netlist parity check
on the board file in the repository. Freerouting is not guaranteed to be
deterministic, so the routed board is reviewed and kept, not regenerated in CI.
"""

import hashlib
import json
import math
import os
import re
import shutil
import subprocess
import tempfile
import urllib.request
from pathlib import Path

from beacon_hw import env, footprints, parts, tag, tag_layout

PCB = env.HW_DIR / "tag" / "tag-rev-a.kicad_pcb"
KICAD_SCRIPTS = env.HW_DIR / "kicad"
LAYOUT_OUT = env.OUT_DIR / "layout"

FREEROUTING_VERSION = "2.4.1"
FREEROUTING_SHA256 = "251101c3eeac22d7e7dfcf6796603279e5d1000283eb82d8f093780f7afc6aa9"
FREEROUTING_URL = (
    f"https://github.com/freerouting/freerouting/releases/download/v{FREEROUTING_VERSION}/"
    f"freerouting-{FREEROUTING_VERSION}.jar"
)
FREEROUTING_JAR = env.HW_DIR / ".cache" / f"freerouting-{FREEROUTING_VERSION}.jar"
FREEROUTING_PASSES = 80
# Java for Freerouting, through mise so the version is pinned without a global install. Freerouting
# checks for updates online (its log printed "New version available"); every HTTP(S) request goes
# to a dead local proxy, so nothing about the design leaves the machine. ADR 0002: closed licence.
JAVA = [
    "mise",
    "exec",
    "java@temurin-25.0.3+9",
    "--",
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


def _footprint_dir(footprint: str) -> tuple[str, str]:
    lib, _, name = footprint.partition(":")
    if lib == "beacon":
        return str(env.LIB_DIR / "beacon.pretty"), name
    return str(env.kicad_shared_dir() / "footprints" / f"{lib}.pretty"), name


def _pad_xy(tag_name: str, pad: str, board: tag.Board) -> tuple[float, float]:
    """Absolute position of a footprint pad from the placement (rotation applied)."""
    part = next(p for p in board.circuit.parts if p.tag == tag_name)
    lib_dir, name = _footprint_dir(part.footprint)
    path = Path(lib_dir) / f"{name}.kicad_mod"
    local = next(p for p in footprints.copper_pads(path) if p.num == pad)
    x, y, rot = tag_layout.PLACEMENT[tag_name]
    a = math.radians(rot)
    # KiCad: y points down, positive rotation is counter-clockwise on screen.
    return (
        round(x + local.x * math.cos(a) + local.y * math.sin(a), 4),
        round(y - local.x * math.sin(a) + local.y * math.cos(a), 4),
    )


def layout_input(board: tag.Board) -> dict:
    """Everything pcb_build.py needs, with connectivity taken only from the netlist."""
    placed = []
    for part in board.circuit.parts:
        if part.tag not in tag_layout.PLACEMENT:
            raise KeyError(f"{part.ref} ({part.tag}) has no placement in tag_layout.PLACEMENT")
        x, y, rot = tag_layout.PLACEMENT[part.tag]
        lib_dir, fp_name = _footprint_dir(part.footprint)
        pads = {pin.num: pin.net.name for pin in part.pins if pin.is_connected()}
        placed.append(
            {
                "tag": part.tag,
                "ref": part.ref,
                "value": part.value if part.ref_prefix in ("R", "C", "L") else part.name,
                "lib_dir": lib_dir,
                "fp_name": fp_name,
                "x": x,
                "y": y,
                "rot": rot,
                "pads": pads,
                "fields": {k: part.fields.get(k, "") for k in ("LCSC", "MPN", "JLC")},
                "bom": parts.bom_state(part),
            }
        )
        if part.tag in tag_layout.LABELS:
            text, dx, dy = tag_layout.LABELS[part.tag]
            placed[-1]["label"] = text
            placed[-1]["label_xy"] = (x + dx, y + dy)
    unknown = set(tag_layout.PLACEMENT) - {p["tag"] for p in placed}
    if unknown:
        raise KeyError(f"placement for parts that do not exist: {sorted(unknown)}")
    feed = tag_layout.RF_FEED
    keepouts = []
    for tag_name, w, h in tag_layout.KEEPOUTS:
        x, y, rot = tag_layout.PLACEMENT[tag_name]
        if rot % 180:
            w, h = h, w
        keepouts.append({"x0": x - w / 2, "y0": y - h / 2, "x1": x + w / 2, "y1": y + h / 2, "layer": "F.Cu"})
    return {
        "board": {"w": tag_layout.BOARD_W, "h": tag_layout.BOARD_H},
        "rules": tag_layout.RULES,
        "net_classes": tag_layout.NET_CLASSES,
        "nets": sorted(n.name for n in board.circuit.get_nets()),
        "parts": placed,
        "planes": [{"layer": layer, "net": net} for layer, net in tag_layout.PLANES],
        "keepouts": keepouts,
        "rf_feed": {
            "net": feed["net"],
            "width_mm": tag_layout.RF_TRACK_MM,
            "start": _pad_xy(*feed["from"], board),
            "end": _pad_xy(*feed["to"], board),
            "stubs": [_pad_xy(t, pad, board) for t, pad in tag_layout.RF_STUBS],
        },
        "escapes": [
            {"net": net, "via": (x, y), "pads": [_pad_xy(t, pad, board) for t, pad in pads]}
            for net, x, y, pads in tag_layout.ESCAPES
        ],
        "mounting_holes": tag_layout.MOUNTING_HOLES,
        "footprint_root": str(env.kicad_shared_dir() / "footprints"),
    }


# --- Tools -------------------------------------------------------------------------


def kicad_python() -> str:
    for candidate in (
        os.environ.get("BEACON_KICAD_PYTHON", ""),
        "/Applications/KiCad/KiCad.app/Contents/Frameworks/Python.framework/Versions/Current/bin/python3",
        "/usr/bin/python3",
    ):
        if candidate and Path(candidate).exists():
            return candidate
    raise RuntimeError("KiCad's Python (with pcbnew) not found; set BEACON_KICAD_PYTHON")


def fetch_freerouting() -> Path:
    """Download the pinned Freerouting jar once (online) and verify its checksum."""
    if not FREEROUTING_JAR.exists():
        FREEROUTING_JAR.parent.mkdir(parents=True, exist_ok=True)
        with urllib.request.urlopen(FREEROUTING_URL) as resp:  # noqa: S310 - pinned URL, checksum below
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
    for layer, _net in tag_layout.PLANES:
        text, n = re.subn(rf"\(layer {re.escape(layer)}\s*\(type signal\)", f"(layer {layer}\n      (type power)", text)
        if n != 1:
            raise RuntimeError(f"could not mark {layer} as a power layer in {dsn}")
    dsn.write_text(text)


def run_layout(board: tag.Board) -> Path:
    """Build, autoroute and finish the PCB; returns the board file."""
    jar = fetch_freerouting()
    LAYOUT_OUT.mkdir(parents=True, exist_ok=True)
    inp = LAYOUT_OUT / "input.json"
    inp.write_text(json.dumps(layout_input(board), indent=1))
    unrouted, dsn, ses = LAYOUT_OUT / "unrouted.kicad_pcb", LAYOUT_OUT / "board.dsn", LAYOUT_OUT / "board.ses"
    _run(
        [kicad_python(), str(KICAD_SCRIPTS / "pcb_build.py"), str(inp), str(unrouted), str(dsn)],
        LAYOUT_OUT / "build.log",
    )
    _planes_as_power(dsn)
    # Re-route only when the routing problem changed: silkscreen-only edits keep the previous routes.
    stamp = LAYOUT_OUT / "board.dsn.sha256"
    digest = hashlib.sha256(dsn.read_bytes() + FREEROUTING_SHA256.encode()).hexdigest()
    if not (ses.exists() and stamp.exists() and stamp.read_text() == digest):
        _route(jar, dsn, ses)
        stamp.write_text(digest)
    PCB.parent.mkdir(exist_ok=True)
    _run(
        [kicad_python(), str(KICAD_SCRIPTS / "pcb_finish.py"), str(inp), str(unrouted), str(ses), str(PCB)],
        LAYOUT_OUT / "finish.log",
    )
    return PCB


def _route(jar: Path, dsn: Path, ses: Path) -> None:
    _run(
        [
            *JAVA,
            "-jar",
            str(jar),
            "-de",
            str(dsn),
            "-do",
            str(ses),
            "-mp",
            str(FREEROUTING_PASSES),
            "-mt",
            "1",
            "--gui.enabled=false",
            "--usage_and_diagnostic_data.disable_analytics=true",
            "--api_server.enabled=false",
        ],
        LAYOUT_OUT / "freerouting.log",
    )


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


def board_checks(board: tag.Board) -> list[str]:
    if not PCB.exists():
        return [f"{PCB} missing (run `just hw-layout`)"]
    if shutil.which("kicad-cli") is None:
        return ["kicad-cli not found"]
    errors, _ = drc()
    return [f"[drc] {e}" for e in errors] + [f"[parity] {p}" for p in parity(board)]

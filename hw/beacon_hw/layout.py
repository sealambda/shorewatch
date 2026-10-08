"""PCB layout pipeline (spec 21.8).

`just hw-layout` (manual, needs Java and the pinned Freerouting jar):
    1. `layout_input()` turns the netlist plus `tag_layout` into JSON.
    2. `hw/kicad/pcb_build.py`, run by KiCad's own Python, builds the board:
       outline, stack-up, rules, footprints with their nets, ground planes,
       keepouts and the locked RF feed; it exports a Specctra DSN.
    3. Freerouting routes the DSN (single thread, fixed passes).
    4. `hw/kicad/pcb_finish.py` imports the routes, adds the outer ground pours,
       fills the zones and writes `hw/tag/tag-rev-a.kicad_pcb`.

`just hw-check` never re-routes. On the board file in the repository it runs
KiCad's DRC, a netlist parity check and a position parity check, and compares
the layout-input digest in the board's title block with the current input
(ADR 0064). Freerouting is not guaranteed to be deterministic, so the routed
board is reviewed and kept, not regenerated in CI.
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
# Rev B: the board file owns placement and routing (ADR 0066); checked for DRC and netlist parity only.
PCB_B = env.HW_DIR / "tag" / "tag-rev-b.kicad_pcb"
KICAD_SCRIPTS = env.HW_DIR / "kicad"
LAYOUT_OUT = env.OUT_DIR / "layout"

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
                "footprint": part.footprint,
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
            placed[-1]["label"] = tag_layout.LABELS[part.tag]
        pad_labels = {pad: text for (t, pad), text in tag_layout.PAD_LABELS.items() if t == part.tag}
        if pad_labels:
            placed[-1]["pad_labels"] = pad_labels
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
        "silk": tag_layout.SILK,
        "footprint_root": str(env.kicad_shared_dir() / "footprints"),
    }


def input_digest(inp: dict) -> str:
    """SHA-256 of a layout input, without machine-specific paths (ADR 0064).

    It covers the netlist connectivity, everything in `tag_layout.py`, the
    build scripts and the Freerouting settings. Our own footprints (`hw/lib`)
    are hashed by content, because the board embeds a copy of each; KiCad's
    library footprints are named only, since the KiCad version is pinned
    (spec 4).
    """
    canon = json.loads(json.dumps(inp))
    canon.pop("footprint_root", None)
    canon.pop("title_comment", None)
    for part in canon["parts"]:
        part.pop("lib_dir", None)
        lib, _, name = part["footprint"].partition(":")
        if lib == "beacon":
            part["footprint_sha256"] = hashlib.sha256(
                (env.LIB_DIR / "beacon.pretty" / f"{name}.kicad_mod").read_bytes()
            ).hexdigest()
    canon["pipeline"] = {
        script: hashlib.sha256((KICAD_SCRIPTS / script).read_bytes()).hexdigest()
        for script in ("pcb_build.py", "pcb_finish.py")
    }
    canon["pipeline"]["freerouting"] = [FREEROUTING_SHA256, FREEROUTING_PASSES, FREEROUTING_ROUTER]
    return hashlib.sha256(json.dumps(canon, sort_keys=True).encode()).hexdigest()


DIGEST_PREFIX = "layout input sha256 "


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
    data = layout_input(board)
    # pcb_finish.py writes this into the board's title block; `board_digest` reads it back.
    data["title_comment"] = DIGEST_PREFIX + input_digest(data)
    inp.write_text(json.dumps(data, indent=1))
    unrouted, dsn, ses = LAYOUT_OUT / "unrouted.kicad_pcb", LAYOUT_OUT / "board.dsn", LAYOUT_OUT / "board.ses"
    _run(
        [kicad_python(), str(KICAD_SCRIPTS / "pcb_build.py"), str(inp), str(unrouted), str(dsn)],
        LAYOUT_OUT / "build.log",
    )
    _planes_as_power(dsn)
    # Re-route only when the routing problem changed: silkscreen-only edits keep the previous routes.
    stamp = LAYOUT_OUT / "board.dsn.sha256"
    settings = json.dumps([FREEROUTING_SHA256, FREEROUTING_PASSES, FREEROUTING_ROUTER])
    digest = hashlib.sha256(dsn.read_bytes() + settings.encode()).hexdigest()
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
            *FREEROUTING_ROUTER,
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


def _same_angle(a: float, b: float) -> bool:
    return abs((a - b + 180.0) % 360.0 - 180.0) < 1e-3


def positions(board: tag.Board, pcb: Path = PCB) -> list[str]:
    """Every footprint sits where `tag_layout` places it, and nothing else is on the board (ADR 0064)."""
    want = {part.ref: tag_layout.PLACEMENT[part.tag] for part in board.circuit.parts}
    for i, (x, y) in enumerate(tag_layout.MOUNTING_HOLES, start=1):
        want[f"H{i}"] = (x, y, 0)
    have = pcb_footprints(pcb)
    problems = []
    for ref, (x, y, rot) in sorted(want.items()):
        if ref not in have:
            problems.append(f"{ref}: missing from the PCB")
            continue
        hx, hy, hrot = have[ref]
        if abs(hx - x) > 1e-3 or abs(hy - y) > 1e-3 or not _same_angle(hrot, rot):
            problems.append(f"{ref}: PCB at ({hx}, {hy}, {hrot}°), tag_layout places it at ({x}, {y}, {rot}°)")
    for ref in sorted(set(have) - set(want)):
        problems.append(f"{ref}: in the PCB but not placed by tag_layout")
    return problems


def board_digest(pcb: Path = PCB) -> str:
    """The layout-input digest written into the board's title block by `just hw-layout`, or ""."""
    m = re.search(rf'\(comment 1 "{DIGEST_PREFIX}([0-9a-f]{{64}})"\)', pcb.read_text())
    return m.group(1) if m else ""


def freshness(board: tag.Board, pcb: Path = PCB) -> list[str]:
    """The board was laid out from the current layout input (ADR 0064)."""
    if board_digest(pcb) != input_digest(layout_input(board)):
        return ["the board was laid out from a different layout input (run `just hw-layout`)"]
    return []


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


def board_checks(board: tag.Board) -> list[str]:
    if not PCB.exists():
        return [f"{PCB} missing (run `just hw-layout`)"]
    if shutil.which("kicad-cli") is None:
        return ["kicad-cli not found"]
    errors, warnings = drc()
    errors_b, warnings_b = drc(PCB_B)
    return (
        [f"[drc] {e}" for e in errors]
        + [f"[drc warning] {w}" for w in warnings]
        + [f"[parity] {p}" for p in parity(board)]
        + [f"[position] {p}" for p in positions(board)]
        + [f"[stale] {p}" for p in freshness(board)]
        + [f"[rev B drc] {e}" for e in errors_b]
        + [f"[rev B drc warning] {w}" for w in warnings_b]
        + [f"[rev B parity] {p}" for p in parity(board, PCB_B)]
    )

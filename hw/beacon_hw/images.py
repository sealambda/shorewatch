"""Images for the README and docs (spec 21.2): path-traced renders of rev B and its enclosure, and its copper layers.

The board's footprints reference real 3D models for the parts KiCad has none for (our generated footprints, and
the MAX-M10S, whose `ublox_MAX.step` KiCad 10 does not ship), fetched once into hw/.cache/3d/ (online) and never
committed: RAKwireless's own RAK4630 STEP, and the LCSC (EasyEDA) models of the rest through easyeda2kicad, with
EasyEDA's watermark solids stripped. `just hw-models` fetches them and writes the board's model lines (`with_models`).
KiCad exports the board as GLB; Blender's Cycles renders it with the enclosure (blender_scene.py, ADR 0133). KiCad
still plots the copper SVGs.
"""

import hashlib
import json
import math
import os
import re
import subprocess
import urllib.request
from pathlib import Path

from beacon_hw import board3d, enclosure, env, sexp

DOCS = env.HW_DIR.parent / "docs" / "images"
WORK = env.OUT_DIR / "images"
CACHE = env.HW_DIR / ".cache" / "3d"
# What the renders show. `hw check` (CI) flags the images stale when these drift from the stamp `write_all` leaves.
# shortcut: the render code (this file, blender_scene.py, enclosure.py) is not hashed, so a lint fix needs no
# re-render; re-render by hand after a change that alters the pictures.
STAMP = DOCS / "inputs.sha256"
INPUTS = [board3d.PCB, board3d.PCB.with_suffix(".kicad_pro"), board3d.PARTS]

# RAKwireless's model (forum.rakwireless.com/t/rak4630-footprint-3d-model/13625): y up, a corner at the origin.
RAK4630 = (
    "https://downloads.rakwireless.com/3D_File/WisDuo/3D_RAK4630.stp",
    "645f97b678b275a344a52adf3f37f11e16051e31d7b8346a81ea0dc89c509b68",
)
# Footprint name -> (LCSC part, z rotation onto our footprint, as easyeda2kicad's own footprint has it).
# MAX-M10S: pin 1's dot lands on pad 1 of KiCad's ublox_MAX (top left) at 90.
LCSC = {
    "ublox_MAX": ("C4153167", 90),
    "MLT-8540H": ("C95298", 180),
    "DFN1006-3L_H5VU13U": ("C20615795", 180),
    "JST_PH_S2B-PH-SM4-TB_1x02-1MP_P2.00mm_Horizontal": ("C295747", 0),  # KiCad 10 ships no model for it
}
# Footprint name -> a KiCad model of the same body where KiCad 10 lacks the exact one (the BQ24073's QFN-16 has a
# 1.675 mm exposed pad; the 1.7 mm one is the same 3 x 3 mm package, its pad hidden under the body).
KICAD = {
    "QFN-16-1EP_3x3mm_P0.5mm_EP1.675x1.675mm": "Package_DFN_QFN.3dshapes/QFN-16-1EP_3x3mm_P0.5mm_EP1.7x1.7mm.step",
}
MODELS = ["RAK4630", *LCSC, *KICAD]
# The cache as the board (hw/tag/) sees it, so a checkout anywhere resolves it.
BOARD_CACHE = "${KIPRJMOD}/../.cache/3d"


def strip_flat(text: str) -> str:
    """Drop zero-thickness solids (EasyEDA's logo watermark) from a STEP file's shape representations."""
    ents = dict(re.findall(r"#(\d+)\s*=\s*(.*?);\s*(?=#\d+\s*=|ENDSEC)", text, re.S))
    num = re.compile(r"[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?")  # 2.54E0, 1.E-1, -.5

    def extent(i: str) -> float:
        stack, seen, pts = [i], set(), []
        while stack:
            j = stack.pop()
            if j in seen:
                continue
            seen.add(j)
            body = ents.get(j, "")
            if body.startswith("CARTESIAN_POINT"):
                pts.append([float(v) for v in num.findall(body.split("(", 2)[2])[:3]])
            else:
                stack += re.findall(r"#(\d+)", body)
        return min(max(p[k] for p in pts) - min(p[k] for p in pts) for k in range(3)) if pts else 1.0

    flat = {i for i, body in ents.items() if body.startswith("MANIFOLD_SOLID_BREP") and extent(i) < 0.01}

    def keep(m: re.Match) -> str:
        items = [x.strip() for x in m.group(2).split(",")]
        return m.group(1) + ", ".join(x for x in items if x.lstrip("#") not in flat) + m.group(3)

    return re.sub(r"(ADVANCED_BREP_SHAPE_REPRESENTATION\s*\(\s*'[^']*'\s*,\s*\()([^)]*)(\))", keep, text)


# EasyEDA models whose logo is inlaid in the body's top face rather than a separate solid. They carry no colours,
# so a rewrite through build123d loses nothing.
INLAID_LOGO = {"C295747"}


def strip_inlay(path: Path) -> None:
    """Remove the small faces in each solid's top 0.06 mm (an inlaid logo) and heal the face around them."""
    from build123d import Compound, Solid, export_step, import_step
    from OCP.BRepAlgoAPI import BRepAlgoAPI_Defeaturing

    solids = []
    for solid in import_step(str(path)).solids():
        top = solid.bounding_box().max.Z
        logo = [f for f in solid.faces() if f.area < 0.1 and f.bounding_box().min.Z > top - 0.06]
        if logo:
            d = BRepAlgoAPI_Defeaturing()
            d.SetShape(solid.wrapped)
            for f in logo:
                d.AddFaceToRemove(f.wrapped)
            d.Build()
            if not d.IsDone():
                raise RuntimeError(f"{path}: could not remove the inlaid logo")
            solid = Solid(d.Shape())
        solids.append(solid)
    export_step(Compound(solids), str(path))


def _model(name: str) -> tuple[Path, tuple[float, float, float], tuple[float, float, float]]:
    """The part's STEP (fetched once, online), with KiCad's model offset and rotation for our footprint."""
    if name in KICAD:
        return env.kicad_shared_dir() / "3dmodels" / KICAD[name], (0.0, 0.0, 0.0), (0.0, 0.0, 0.0)
    if name == "RAK4630":
        url, sha = RAK4630
        path = CACHE / "rak4630" / "3D_RAK4630.stp"
        if not path.exists():
            data = urllib.request.urlopen(url, timeout=60).read()
            if hashlib.sha256(data).hexdigest() != sha:
                raise RuntimeError(f"{url}: sha256 mismatch")
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
        return path, (-11.5, -7.5, 0.0), (-90.0, 0.0, 0.0)  # its 23 x 3 x 15 mm box onto the board's top face
    lcsc, rot = LCSC[name]
    clean = CACHE / lcsc / "clean.step"
    if not clean.exists():
        (CACHE / lcsc).mkdir(parents=True, exist_ok=True)
        subprocess.run(["easyeda2kicad", "--3d", f"--lcsc_id={lcsc}", "--output", str(CACHE / lcsc / "lib"),
                        "--overwrite"], check=True, capture_output=True)  # fmt: skip
        found = sorted((CACHE / lcsc).glob("*.3dshapes/*.step"))
        if not found:
            raise RuntimeError(f"easyeda2kicad gave no 3D model for {lcsc}")
        clean.write_text(strip_flat(found[0].read_text(encoding="latin-1")), encoding="latin-1")
        if lcsc in INLAID_LOGO:
            strip_inlay(clean)
    return clean, _align(clean), (0.0, 0.0, float(rot))


def _align(step: Path) -> tuple[float, float, float]:
    """The offset that puts an EasyEDA STEP where easyeda2kicad's WRL sits: the WRL is aligned to the footprint,
    the STEP not always (the JST connector is 1.0, -2.75 mm off, the SPA06-003 hangs 0.97 mm below the board).
    shortcut: the offset is in the model's frame before its rotation; only J2 has an x/y offset, at rotation 0."""
    from build123d import import_step

    (wrl,) = step.parent.glob("*.3dshapes/*.wrl")
    nums = [float(v) for block in re.findall(r"point\s*\[(.*?)\]", wrl.read_text(), re.S)
            for v in re.findall(r"[-+]?\d*\.?\d+(?:[eE][-+]?\d+)?", block)]  # fmt: skip
    pts = [nums[i : i + 3] for i in range(0, len(nums) - 2, 3)]
    w = [(min(p[k] for p in pts) * 2.54, max(p[k] for p in pts) * 2.54) for k in range(3)]  # WRL: 0.1 inch units
    b = import_step(str(step)).bounding_box()
    s = [(b.min.X, b.max.X), (b.min.Y, b.max.Y), (b.min.Z, b.max.Z)]
    return (sum(w[0]) / 2 - sum(s[0]) / 2, sum(w[1]) / 2 - sum(s[1]) / 2, w[2][0] - s[2][0])


def vias() -> list[dict]:
    """Every via in board3d's frame (mm): centre, pad and drill diameter. Rev B tents them all (Board Setup)."""
    ox, oy = board3d.read().origin
    out = []
    for v in sexp.find_all(sexp.parse(board3d.PCB.read_text()), "via"):
        at = sexp.find(v, "at")
        out.append({
            "x": float(at[1]) - ox, "y": oy - float(at[2]),
            "size": float(sexp.find(v, "size")[1]), "drill": float(sexp.find(v, "drill")[1]),
        })  # fmt: skip
    return out


def paste() -> list[dict]:
    """Every pad that gets solder paste, in board3d's frame (mm): the solder KiCad's GLB leaves out. Test points,
    jumpers and the Tag-Connect have no paste, and a DNP part none either, so their copper stays bare."""
    out = []
    ox, oy = board3d.read().origin
    for fp in sexp.find_all(sexp.parse(board3d.PCB.read_text()), "footprint"):
        if "dnp" in (sexp.find(fp, "attr") or []):
            continue
        a = sexp.find(fp, "at")
        x, y, r = float(a[1]) - ox, float(a[2]) - oy, math.radians(float(a[3]) if len(a) > 3 else 0.0)
        for pad in sexp.find_all(fp, "pad"):
            layers = sexp.find(pad, "layers")[1:]
            if "F.Paste" not in layers and "B.Paste" not in layers:
                continue
            pa, size = sexp.find(pad, "at"), sexp.find(pad, "size")
            u, v = float(pa[1]), float(pa[2])
            out.append({
                "x": x + u * math.cos(r) + v * math.sin(r),  # board3d.read's placement: y up, angles as KiCad's
                "y": -(y - u * math.sin(r) + v * math.cos(r)),
                "w": float(size[1]), "h": float(size[2]),
                "angle": float(pa[3]) if len(pa) > 3 else 0.0,  # a pad's angle in the file is absolute
                "top": "F.Paste" in layers,
            })  # fmt: skip
    return out


def model_ref(name: str) -> str:
    """The path the board's footprint `name` references its model by."""
    if name in KICAD:
        return "${KICAD10_3DMODEL_DIR}/" + KICAD[name]
    if name == "RAK4630":
        return f"{BOARD_CACHE}/rak4630/3D_RAK4630.stp"
    return f"{BOARD_CACHE}/{LCSC[name][0]}/clean.step"


def _num(v: float) -> str:
    s = f"{v:.3f}".rstrip("0").rstrip(".")  # KiCad's style: 90, -11.5, 0
    return "0" if s == "-0" else s


def model_line(name: str) -> str:
    """Footprint `name`'s model, in KiCad 10's own layout; fetches the model (online) the first time."""
    _, offset, rotate = _model(name)
    xyz = lambda v: " ".join(map(_num, v))  # noqa: E731
    return (f'\t\t(model "{model_ref(name)}"\n\t\t\t(offset\n\t\t\t\t(xyz {xyz(offset)})\n\t\t\t)\n'
            f"\t\t\t(scale\n\t\t\t\t(xyz 1 1 1)\n\t\t\t)\n\t\t\t(rotate\n\t\t\t\t(xyz {xyz(rotate)})\n\t\t\t)\n\t\t)")  # fmt: skip


def with_models(text: str, lines: dict[str, str]) -> str:
    """A board in KiCad's own layout with each footprint named in `lines` given that model in place of its own.
    Relies on KiCad's indenting: a footprint ends at the first line holding only `\\t)`, a model at `\\t\\t)`."""

    def fix(m: re.Match) -> str:
        name = m[2].split(":")[-1]
        if name not in lines:
            return m[0]
        body = re.sub(r"\n\t\t\(model .*?\n\t\t\)(?=\n|$)", "", m[1], flags=re.S)
        return f"{body}\n{lines[name]}{m[3]}"

    return re.sub(r'(\n\t\(footprint "([^"]+)"\n.*?)(\n\t\)(?=\n))', fix, text, flags=re.S)


def board() -> Path:
    """Rev B, with every model it references fetched (online, once)."""
    for name in MODELS:
        _model(name)
    return board3d.PCB


def _cli(*args) -> None:
    subprocess.run(["kicad-cli", *map(str, args)], check=True, capture_output=True, text=True)


def _publish(png: Path, margin: int = 32) -> Path:
    """Trim the transparent border (the floor shadow's faint tail too) and save a WebP beside it, about 10x smaller."""
    from PIL import Image

    img = Image.open(png)
    x0, y0, x1, y1 = img.getchannel("A").point(lambda a: 255 if a > 48 else 0).getbbox()
    box = (max(x0 - margin, 0), max(y0 - margin, 0), min(x1 + margin, img.width), min(y1 + margin, img.height))
    out = DOCS / png.with_suffix(".webp").name
    img.crop(box).save(out, quality=90, method=6)
    return out


def copper(pcb: Path) -> list[Path]:
    out = []
    # the inner planes too: a review of a four-layer board asks for every layer
    for layer, name in {
        "F.Cu": "copper-top",
        "In1.Cu": "copper-in1",
        "In2.Cu": "copper-in2",
        "B.Cu": "copper-bottom",
    }.items():
        path = DOCS / f"tag-{name}.svg"
        mirror = ["--mirror"] if layer == "B.Cu" else []
        _cli("pcb", "export", "svg", pcb, "-o", path, "--mode-single", "--layers", f"{layer},Edge.Cuts",
             "--theme", "_builtin_default", "--page-size-mode", "2", "--exclude-drawing-sheet",
             "--drill-shape-opt", "2", *mirror)  # fmt: skip
        out.append(path)
    return out


# Enclosure item -> material in blender_scene.MATERIALS; the rest are dark plastic.
# PV0H240SS stainless button, LiPo pouch, GNSS ceramic patch, Gore vent (hw/parts/enclosure.toml).
ITEMS = {"cell": "pouch", "usb_c": "metal", "button": "metal", "socket_nut": "metal", "motor": "metal",
         "gnss": "white", "vent": "white"}  # fmt: skip
# name -> camera: direction from the subject (board3d frame), orthographic or not, floor shadow, size. The flat views
# drop the key light (`key` W/m²), whose reflection would glare in the glossy solder mask.
VIEWS = {
    "board": dict(kind="board", dir=(-0.55, -1.0, 1.15), size=(2400, 1800)),
    "board-top": dict(kind="board", dir=(0, 0, 1), ortho=True, floor=False, key=0, hdri=4.0, size=(1800, 1800)),
    "board-bottom": dict(
        kind="board", dir=(0, 0, 1), ortho=True, floor=False, flip=True, key=0, hdri=4.0, size=(1800, 1800)
    ),
    "enclosure": dict(kind="enclosure", dir=(1, -1.3, 0.9), size=(2400, 1800)),
    "enclosure-open": dict(kind="enclosure", dir=(1, -1.3, 1.1), explode=0.045, size=(2400, 1800)),
}


# Solder mask colour -> (sRGB over bare laminate, translucency). The names are JLC's seven LPI inks, which are also
# KiCad 10's predefined stack-up colours (jlcpcb.com/capabilities/pcb-capabilities; gitlab.com/kicad/code/kicad,
# 10.0, pcbnew/board_stackup_manager/stackup_predefined_prms.cpp). KiCad's swatches are flat and lighter than the
# inks, so the colours here are estimates from photographs of JLC boards, not measurements. Translucency is the
# share of the copper below that shows through: the coloured inks show traces clearly, black and white barely.
MASKS = {
    "Green": ((16, 82, 46), 0.35),
    "Red": ((150, 20, 20), 0.3),
    "Blue": ((15, 45, 120), 0.3),
    "Purple": ((70, 25, 95), 0.3),
    "Black": ((18, 18, 20), 0.03),
    "White": ((235, 235, 230), 0.08),
    "Yellow": ((215, 175, 20), 0.3),
}
FR4 = (109, 116, 75)  # KiCad's "FR4 natural": the board's bare edges
COPPER = (0.955, 0.638, 0.538)  # linear: bare copper, as the OSP finish leaves it (F-014)


def _lin(srgb: tuple[int, ...]) -> tuple[float, ...]:
    return tuple(((c / 255 + 0.055) / 1.055) ** 2.4 if c > 10 else c / 255 / 12.92 for c in srgb)


def palette(mask: str) -> dict[str, tuple[float, ...]]:
    """Linear colours of a board in `mask` ink: over laminate, over copper (the ink with the copper showing through,
    tinted by the ink), the bare edge, the silkscreen and the exposed copper."""
    rgb, t = MASKS[mask]
    ink = _lin(rgb)
    tint = tuple(c / max(ink) for c in ink) if max(ink) > 0.02 else (1.0, 1.0, 1.0)

    def over_copper(t):
        return tuple((1 - t) * i + t * k * c for i, k, c in zip(ink, tint, COPPER, strict=True))

    silk = (25, 25, 25) if mask == "White" else (240, 240, 235)  # black legend on white ink, white elsewhere
    return {
        "over_copper": over_copper(t),
        "over_laminate": ink,
        "edge": _lin(FR4),
        "silk": _lin(silk),
        "pad": COPPER,
        # Tented vias (JLC, help/article/pcb-via-covering): the ink flows down the hole, so it is thinner on the
        # ring, which shows more copper ("slight yellowing ... is normal"), and the ink in the hole reads dark.
        "via_ring": over_copper(min(1.0, t * 1.8 + 0.05)),
        "via_hole": tuple(0.35 * i for i in ink),
    }


def mask_colour(pcb: Path = board3d.PCB) -> str:
    """The top mask's colour in the board's stack-up (Board Setup), Green while it names none."""
    stackup = sexp.find(sexp.find(sexp.parse(pcb.read_text()), "setup"), "stackup") or []
    layer = next((n for n in sexp.find_all(stackup, "layer") if n[1] == "F.Mask"), [])
    colour = sexp.find(layer, "color")
    return colour[1] if colour and colour[1] in MASKS else "Green"


def renders(pcb: Path, views: dict = VIEWS, masks: list[str] | None = None, scale: float = 1.0) -> list[Path]:
    """Render `views` (each once per mask colour in `masks`, the stack-up's by default); returns the PNGs."""
    from build123d import export_stl

    glb = WORK / "tag.glb"
    ox, oy = board3d.read().origin  # board3d's frame, so the GLB meets the enclosure and the paste
    # Zones carry the pours and KiCad 10's teardrops. Vias keep their holes; `vias()` tents them in Blender.
    _cli("pcb", "export", "glb", pcb, "-o", glb, "-f", "--user-origin", f"{ox}x{oy}mm",
         "--include-tracks", "--include-pads", "--include-zones", "--include-silkscreen", "--include-soldermask",
         "--cut-vias-in-body")  # fmt: skip
    parts, board_z = [], 0.0
    if any(v["kind"] == "enclosure" for v in views.values()):
        tag = enclosure.build()
        board_z = next(i for i in tag.items if i.name == "board").solid.bounding_box().min.Z / 1000
        for name, solid, mat, lid in [("base", tag.base, "resin", False), ("lid", tag.lid, "resin", True)] + [
            (it.name, it.solid, ITEMS.get(it.name, "dark"), it.side == "lid")
            for it in tag.items
            if not (it.on_board or it.name == "board")
        ]:
            stl = WORK / f"{name}.stl"
            export_stl(solid, str(stl), tolerance=0.02, angular_tolerance=0.1)
            parts.append({"stl": str(stl), "material": mat, "lid": lid})
    masks = masks or [mask_colour(pcb)]
    many = len(masks) > 1
    jobs = [
        {
            **v,
            "palette": palette(m),
            "out": str(WORK / (f"colours/tag-{name}-{m.lower()}.png" if many else f"tag-{name}.png")),
        }
        for m in masks
        for name, v in views.items()
    ]
    (WORK / "colours").mkdir(parents=True, exist_ok=True)
    job = {
        "glb": str(glb),
        "board_z": board_z,
        "parts": parts,
        "hdri": str(env.blender_datafiles() / "studiolights" / "world" / "studio.exr"),
        "views": jobs,
        "paste": paste(),
        "vias": vias(),
        "scale": scale,
    }
    (WORK / "job.json").write_text(json.dumps(job, indent=2))
    script = Path(__file__).with_name("blender_scene.py")
    subprocess.run([env.blender(), "-b", "--factory-startup", "-P", script, "--", WORK / "job.json"], check=True)
    return [Path(j["out"]) for j in jobs]


def colours() -> Path:
    """The board in each of JLC's mask colours, angled and from the top, on one sheet in hw/out/images/colours/."""
    from PIL import Image, ImageDraw

    os.environ.setdefault("KICAD10_3DMODEL_DIR", str(env.kicad_shared_dir() / "3dmodels"))
    views = {k: VIEWS[k] for k in ("board", "board-top")}
    pngs = renders(board(), views, list(MASKS), scale=0.4)
    tiles = [Image.open(p).convert("RGBA") for p in pngs]
    w, h = max(t.width for t in tiles), max(t.height for t in tiles)
    sheet = Image.new("RGBA", (w * len(views), (h + 40) * len(MASKS)), (255, 255, 255, 255))
    draw = ImageDraw.Draw(sheet)
    for i, t in enumerate(tiles):
        row, col = divmod(i, len(views))
        sheet.alpha_composite(t, (col * w + (w - t.width) // 2, row * (h + 40) + 40))
        if col == 0:
            draw.text((12, row * (h + 40) + 10), list(MASKS)[row], fill=(0, 0, 0, 255), font_size=28)
    out = WORK / "colours" / "sheet.png"
    sheet.save(out)
    return out


def stamp() -> str:
    """The inputs' sha256 in `sha256sum` format, paths from the repo root (`sha256sum -c` there checks it too)."""
    root = env.HW_DIR.parent
    return "".join(f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.relative_to(root)}\n" for p in INPUTS)


def write_all() -> list[Path]:
    DOCS.mkdir(parents=True, exist_ok=True)
    os.environ.setdefault("KICAD10_3DMODEL_DIR", str(env.kicad_shared_dir() / "3dmodels"))
    pcb = board()
    out = copper(pcb) + [_publish(p) for p in renders(pcb)]
    STAMP.write_text(stamp())  # last: a failed render leaves the old stamp, so the check still fails
    return out + [STAMP]

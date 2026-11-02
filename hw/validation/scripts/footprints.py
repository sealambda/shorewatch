"""Pad data of every footprint on the board (PCB_VALIDATION_PLAN 4).

Reads the board file as KiCad saved it (S-expressions, no KiCad Python needed) and
writes out/pads.csv: per pad its number, centre relative to the footprint origin in the
footprint's own frame (rotation undone), size, shape, drill, layers and net. It also
writes out/footprints.md with pitch, pad count and bounding box per footprint, and flags:
- a board footprint whose pads differ from its library copy (hw/lib or KiCad's);
- pads with the same number that are not on the same net.

    python3 -I hw/validation/scripts/footprints.py [board.kicad_pcb]
"""

import csv
import os
import re
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "hw/validation/out"
BOARD = ROOT / "hw/tag/tag-rev-b.kicad_pcb"
LIBS = {"beacon": ROOT / "hw/lib/beacon.pretty"}
KICAD_FP = (
    Path(os.environ.get("BEACON_KICAD_SHARED", "/Applications/KiCad/KiCad.app/Contents/SharedSupport")) / "footprints"
)


def parse(text: str):
    """Minimal S-expression parser: lists of atoms (strings keep their quotes stripped)."""
    tokens = re.findall(r'\(|\)|"(?:[^"\\]|\\.)*"|[^\s()]+', text)
    stack, cur = [], []
    for t in tokens:
        if t == "(":
            stack.append(cur)
            cur = []
        elif t == ")":
            done, cur = cur, stack.pop()
            cur.append(done)
        else:
            cur.append(t[1:-1] if t.startswith('"') else t)
    return cur[0]


def find(node, key):
    return [c for c in node if isinstance(c, list) and c and c[0] == key]


def one(node, key):
    f = find(node, key)
    return f[0] if f else None


def pads_of(fp):
    out = []
    at = one(fp, "at")
    frot = float(at[3]) if at and len(at) > 3 else 0.0
    for p in find(fp, "pad"):
        num, kind, shape = p[1], p[2], p[3]
        pat = one(p, "at")
        x, y = float(pat[1]), float(pat[2])
        prot = float(pat[3]) if len(pat) > 3 else 0.0
        size = one(p, "size")
        drill = one(p, "drill")
        layers = one(p, "layers")
        net = one(p, "net")
        out.append(
            {
                "num": num,
                "kind": kind,
                "shape": shape,
                "x": x,
                "y": y,
                "rot": (prot - frot) % 360,  # pad rotation in the footprint frame
                "w": float(size[1]),
                "h": float(size[2]),
                "drill": " ".join(drill[1:]) if drill else "",
                "layers": " ".join(layers[1:]) if layers else "",
                "net": (net[-1] if net and len(net) > 1 else ""),
            }
        )
    return out


def lib_pads(lib_id: str):
    lib, name = lib_id.split(":", 1)
    path = (LIBS.get(lib) or KICAD_FP / f"{lib}.pretty") / f"{name}.kicad_mod"
    if not path.exists():
        return None
    return pads_of(parse(path.read_text()))


def geom(p):
    return (
        p["num"],
        round(p["x"], 4),
        round(p["y"], 4),
        round(p["w"], 4),
        round(p["h"], 4),
        round(p["rot"] % 180, 1),
        p["shape"],
        p["drill"],
    )


def main() -> int:
    board = Path(sys.argv[1]) if len(sys.argv) > 1 else BOARD
    tree = parse(board.read_text())
    OUT.mkdir(parents=True, exist_ok=True)
    problems, summary = [], []
    with open(OUT / "pads.csv", "w", newline="") as f:
        w = csv.writer(f)
        w.writerow(
            ["ref", "lib_id", "side", "pad", "kind", "shape", "x", "y", "rot", "w", "h", "drill", "layers", "net"]
        )
        for fp in find(tree, "footprint"):
            lib_id = fp[1]
            ref = next((pr[2] for pr in find(fp, "property") if pr[1] == "Reference"), "?")
            side = "B" if one(fp, "layer")[1].startswith("B.") else "F"
            pads = pads_of(fp)
            for p in pads:
                w.writerow(
                    [
                        ref,
                        lib_id,
                        side,
                        p["num"],
                        p["kind"],
                        p["shape"],
                        f"{p['x']:.4f}",
                        f"{p['y']:.4f}",
                        f"{p['rot']:.1f}",
                        p["w"],
                        p["h"],
                        p["drill"],
                        p["layers"],
                        p["net"],
                    ]
                )
            lp = lib_pads(lib_id)
            if lp is None:
                problems.append(f"{ref}: library footprint {lib_id} not found")
            else:
                # A bottom-side footprint may be stored mirrored about either axis.
                variants = [pads]
                if side == "B":
                    variants += [
                        [dict(p, x=-p["x"], rot=(-p["rot"]) % 360) for p in pads],
                        [dict(p, y=-p["y"], rot=(-p["rot"]) % 360) for p in pads],
                    ]
                if all(sorted(map(geom, v)) != sorted(map(geom, lp)) for v in variants):
                    problems.append(f"{ref}: pads differ from library {lib_id}")
            nets = defaultdict(set)
            for p in pads:
                if p["num"]:
                    nets[p["num"]].add(p["net"])
            for num, ns in nets.items():
                if len(ns) > 1:
                    problems.append(f"{ref}: pads numbered {num} on different nets {sorted(ns)}")
            smd = [p for p in pads if p["num"]]
            xs = [p["x"] for p in smd] or [0]
            ys = [p["y"] for p in smd] or [0]
            summary.append((ref, lib_id, side, len(smd), max(xs) - min(xs), max(ys) - min(ys)))
    with open(OUT / "footprints.md", "w") as f:
        f.write("# Footprints on the board (generated by scripts/footprints.py)\n\n")
        f.write(
            "| Ref | Library footprint | Side | Numbered pads | Pad-centre span x × y (mm) |\n| --- | --- | --- | --- | --- |\n"
        )
        for ref, lib_id, side, n, dx, dy in sorted(
            summary, key=lambda s: (s[0].rstrip("0123456789"), int("0" + s[0].lstrip("ABCDEFGHIJKLMNOPQRSTUVWXYZ")))
        ):
            f.write(f"| {ref} | {lib_id} | {side} | {n} | {dx:.3f} × {dy:.3f} |\n")
        f.write("\n## Problems\n\n" + ("\n".join(f"- {p}" for p in problems) if problems else "None.") + "\n")
    print(f"footprints: {len(summary)} footprints, {len(problems)} problems")
    for p in problems:
        print("  " + p)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())

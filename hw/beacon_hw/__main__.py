"""`uv run python -m beacon_hw <command>`, wrapped by the `hw-*` just recipes (spec 21.2).

Commands:
    check    run every design rule, verify generated files are current, write hw/out/
    stitching  only the ground-stitching check, and its map in hw/out/stitching.png
    images-stale  fail when docs/images/ renders are older than their inputs (hw-check's last step)
    pins     regenerate rust/fw-board/src/tag_rev_b.rs
    review   regenerate hw/tag/review.md
    tools    fail unless the pinned KiCad version is installed
    route    DSN SES: route a Specctra DSN exported from rev B's board with the pinned Freerouting (Java)
    jlc      recompute JLCPCB CPL offsets from EasyEDA footprints (online)
    fab      rev B's Gerbers, drill, BOM and corrected CPL in hw/out/fab/
    schematic  regenerate the symbol library and hw/tag/*.kicad_sch, export the PDF
    enclosure  the tag enclosure's STEP and STL, a STEP assembly with rev B for FreeCAD, renders and float report in hw/out/enclosure/
    models   fetch the 3D models rev B's footprints reference into hw/.cache/3d/ (online, once); fix the board's model lines
    images   README renders of rev B and its enclosure in docs/images/
    colours  rev B in each of JLC's solder mask colours, on one sheet in hw/out/images/colours/
"""

import argparse
import shutil
import sys
from pathlib import Path

from beacon_hw import checks, env, export, fab, footprints, images, layout, schematic, symbols, tag


def _write_outputs(board: tag.Board) -> None:
    env.OUT_DIR.mkdir(exist_ok=True)
    (env.OUT_DIR / "tag-rev-b.net").write_text(export.netlist(board))
    (env.OUT_DIR / "tag-rev-b-bom.csv").write_text(export.bom_csv(board))


def _stale(path, text: str) -> bool:
    return not path.exists() or path.read_text() != text


def cmd_check() -> int:
    board = tag.build()
    findings = checks.run_all(board.circuit, tag.NET_VMAX, tag.DEFAULT_VMAX, tag.RAILS)
    for f in findings:
        print(f)
    stale = footprints.write_all(check=True)
    if _stale(export.PINMAP_RS, export.pinmap_rs(board)):
        stale.append(f"{export.PINMAP_RS} (run `just hw-pins`)")
    if _stale(export.REVIEW_MD, export.review(board)):
        stale.append(f"{export.REVIEW_MD} (run `just hw-review`)")
    for s in stale:
        print(f"[stale] {s}")
    pcb = layout.board_checks(board) + [f"[jlc] {p}" for p in fab.problems(board)]
    for p in pcb:
        print(p)
    sch = schematic.checks(board)  # last: the board stays the one built above
    for p in sch:
        print(p)
    _write_outputs(board)
    fitted = [r for r in export.bom_rows(board)]
    print(
        f"tag rev B: {len(board.circuit.parts)} footprints, {sum(r['Qty'] for r in fitted)} placed parts, "
        f"{len(fitted)} BOM lines, {export.extended_count(board)} extended; "
        f"{len(findings)} findings, {len(stale)} stale files, {len(pcb)} PCB problems, "
        f"{len(sch)} schematic problems; outputs in {env.OUT_DIR}"
    )
    return 1 if findings or stale or pcb or sch else 0


def cmd_pins() -> int:
    export.PINMAP_RS.write_text(export.pinmap_rs(tag.build()))
    print(f"wrote {export.PINMAP_RS}")
    return 0


def cmd_review() -> int:
    footprints.write_all()
    export.REVIEW_MD.parent.mkdir(exist_ok=True)
    export.REVIEW_MD.write_text(export.review(tag.build()))
    print(f"wrote {export.REVIEW_MD}")
    return 0


def cmd_route(dsn: str, ses: str) -> int:
    print(f"wrote {layout.route(Path(dsn), Path(ses))}; import it in KiCad (spec 21.9)")
    return 0


def cmd_schematic() -> int:
    board = tag.build()
    symbols.write()
    schematic.write(board)
    print(f"wrote {symbols.SYM_LIB} and {schematic.SCH} with its sheets")
    problems = schematic.parity(board) + schematic.erc()
    for p in problems:
        print(p)
    print(f"wrote {schematic.pdf()}")
    print(f"{len(problems)} parity and ERC problems")
    return 1 if problems else 0


def cmd_jlc() -> int:
    board = tag.build()
    offsets = fab.jlc_offsets(board)
    fab.write_offsets(offsets)
    for lcsc, o in sorted(offsets.items()):
        print(
            f"{lcsc:12} {o['part']:24} rot {o['rot']:3}  dx {o['dx']:7.3f}  dy {o['dy']:7.3f}  residual {o['residual']:.3f}"
        )
    issues = fab.problems(board)
    for i in issues:
        print(i)
    return 1 if issues else 0


def cmd_fab() -> int:
    board = tag.build()
    if shutil.which("kicad-cli") is None:
        print("kicad-cli not found")
        return 1
    issues = fab.release_problems(board)
    for i in issues:
        print(i)
    if issues:
        return 1
    print(f"wrote {fab.write_fab(board)}")
    if unknown := fab.reflow_unknown(board):
        print(f"no published reflow limit (procedure 09 says which to settle before ordering): {', '.join(unknown)}")
    return 0


def cmd_enclosure() -> int:
    import json

    from build123d import export_step, export_stl

    from beacon_hw import drawing, enclosure

    out = env.OUT_DIR / "enclosure"
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True)
    tag = enclosure.build()
    for name, solid in (("base", tag.base), ("lid", tag.lid)):
        export_step(solid, str(out / f"tag-{name}.step"))
        export_stl(solid, str(out / f"tag-{name}.stl"))
    export_step(enclosure.assembly(tag), str(out / "tag-assembly.step"))
    if not images.CACHE.exists():
        print(f"no part models in {images.CACHE}: run `just hw-models` once (online) for the assembly's board")
    enclosure.render(tag, out / "iso.png", explode=25)
    enclosure.render(tag, out / "top.png", view="top")
    enclosure.render(tag, out / "section.png", view="front", section=tag.report["section_y"])
    enclosure.render(tag, out / "under.png", view="under")
    enclosure.render(tag, out / "socket.png", view="front", section=tag.report["socket_y"])
    (out / "drawing.svg").write_text(drawing.build(tag))
    clashes = enclosure.interference(tag)
    report = {
        **tag.report,
        "interference": clashes,
        "float_alone": enclosure.float_check(tag),
        "float_with_mount": enclosure.float_check(tag, extra=enclosure.load()["parts"]["mount_left_on"]["mass"]),
        "float_with_gopro_chain": enclosure.float_check(tag, extra=enclosure.load()["parts"]["gopro_chain"]["mass"]),
    }
    (out / "report.json").write_text(json.dumps(report, indent=2, default=float) + "\n")
    print(json.dumps(report, indent=2, default=float))
    print(f"wrote {out}")
    return 1 if clashes else 0


def _blender_ok() -> bool:
    if (found := env.blender_version()) < env.BLENDER_MIN:
        print(
            f"Blender {'.'.join(map(str, found)) or 'not found'}; ADR 0133 needs "
            f"{'.'.join(map(str, env.BLENDER_MIN))} or newer (brew install --cask blender)"
        )
        return False
    return True


def cmd_images() -> int:
    if not _blender_ok():
        return 1
    for p in images.write_all():
        print(f"wrote {p}")
    return 0


def cmd_models() -> int:
    pcb = images.board3d.PCB
    text = pcb.read_text()
    new = images.with_models(text, {name: images.model_line(name) for name in images.MODELS})
    if new == text:
        print(f"models fetched into {images.CACHE}; {pcb.name} already references them")
        return 0
    if (lock := pcb.with_name(f"~{pcb.name}.lck")).exists():
        print(f"{pcb.name} needs new model lines but KiCad has it open ({lock.name}): quit KiCad and run again")
        return 1
    pcb.write_text(new)
    print(f"wrote the model lines of {', '.join(images.MODELS)} into {pcb}")
    return 0


def cmd_colours() -> int:
    if not _blender_ok():
        return 1
    print(f"wrote {images.colours()}")
    return 0


def cmd_images_stale() -> int:
    if _stale(images.STAMP, images.stamp()):
        print(f"[stale] {images.DOCS} renders (run `just hw-images`)")
        return 1
    return 0


def cmd_stitching() -> int:
    problems = layout.stitching()
    for p in problems:
        print(f"[stitching] {p}")
    print(f"{len(problems)} stitching problems; map in {layout.STITCH_PNG}")
    return 1 if problems else 0


def cmd_tools() -> int:
    found = env.kicad_cli_version()
    if found != env.KICAD_VERSION:
        print(f"kicad-cli {found or 'not found'}; spec 4 pins KiCad {env.KICAD_VERSION}")
        return 1
    print(f"kicad-cli {found}")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(prog="beacon_hw")
    parser.add_argument(
        "command",
        choices=[
            "check",
            "pins",
            "review",
            "tools",
            "route",
            "jlc",
            "fab",
            "schematic",
            "enclosure",
            "models",
            "images",
            "images-stale",
            "colours",
            "stitching",
        ],
    )
    parser.add_argument("paths", nargs="*", help="route: the DSN to read and the SES to write")
    args = parser.parse_args()
    if args.command == "route":
        if len(args.paths) != 2:
            parser.error("route takes a DSN and an SES path")
        return cmd_route(*args.paths)
    commands = {
        "check": cmd_check,
        "pins": cmd_pins,
        "review": cmd_review,
        "tools": cmd_tools,
        "jlc": cmd_jlc,
        "fab": cmd_fab,
        "schematic": cmd_schematic,
        "enclosure": cmd_enclosure,
        "models": cmd_models,
        "images": cmd_images,
        "images-stale": cmd_images_stale,
        "colours": cmd_colours,
        "stitching": cmd_stitching,
    }
    return commands[args.command]()


if __name__ == "__main__":
    sys.exit(main())

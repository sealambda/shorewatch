# 0084 — Enclosure CAD as code: build123d, a board read from the KiCad file, and a float check

Date: 2026-10-08, amended 2026-11-19 · Status: Accepted (Giorgio, 2026-10-08: "add what you need with uv … then start working on the enclosure")

## Context

Spec 23.2 makes the enclosure parametric code, the way the netlist is (ADR 0061). Claude does most of the modelling. Giorgio knows FreeCAD and reviews the result.

The enclosure has to be checked as the board is:
- it must fit the board that is actually ordered;
- it must leave room for the purchased parts;
- it must float antenna side up (spec 23.1, E2).

The enclosure is made at JLCPCB (JLC3DP) or PCBWay, which both take STEP and STL.

## Decision

- **build123d 0.13.0**, pinned in `hw/pyproject.toml`. It is a Python CAD library on OpenCASCADE, the kernel FreeCAD uses, and it exports STEP and STL.
- **pyvista 0.49.0** (VTK), pinned, for two jobs:
  - off-screen renders that Claude reviews as images;
  - turning the outer shell into points for the float check.
- **The board is read from `hw/tag/tag-rev-b.kicad_pcb`**, through the repository's own s-expression reader:
  - the outline and the mounting holes;
  - every footprint's courtyard on its side of the board, raised to the height of its tallest part, as a keep-out.

  Heights come from data sheets, in `hw/parts/enclosure.toml` together with the purchased parts. Any footprint without a height gets a default. The checks do not use KiCad's STEP export: the part models it needs are fetched online and never committed (ADR 0133), and the checks run offline and in CI.
- **The float check** is static, not a fluid simulation.
  - The shell is sampled as points on a fine grid. Each part's mass sits at its centroid.
  - For each orientation, the waterline is set where the points below it weigh what the tag weighs, which gives the centre of buoyancy.
  - The stable orientations are the minima of the potential (G − B)·up over a sphere of orientations.
- **`just hw-enclosure`** writes the STEP and STL files, the renders and a float report to `hw/out/enclosure/`.
- **`just hw-check` runs the tests:**
  - no board keep-out or purchased part intersects the shell;
  - the tag floats with the lid within 45° of up, both alone and with a mount adapter left on its socket (spec 23.8);
  - the bottom is flat, and the 1/4"-20 socket and the strap bars stay at least 1.5 mm from the sealed cavity; the socket is deep enough for a camera-length screw;
  - the float routine reproduces a known case.
- **FreeCAD is for review only.** `just hw-enclosure` also writes `tag-assembly.step`: the base, the lid, rev B as KiCad exports it with its part models, and the purchased parts, all in place. FreeCAD opens it in one step. Changes come back as code.
  - KiCad exports the board with its origin at the outline's top-left corner (`--user-origin`), which is board3d's frame. Only the board's height in the shell is added.

## Consequences

- `hw/` gains a large dependency (VTK, OpenCASCADE wheels); `uv sync` fetches it once.
- The board file stays the single source of the board's geometry. Moving a part on rev B can fail the enclosure check, which is the point.
- The float check models a sealed tag: no water inside, foam and air counted as displacement. M8's real float test calibrates it.

## History

- 2026-11-19: `tag-assembly.step` added for review in FreeCAD (Giorgio). Before, FreeCAD opened the base and the lid alone, and KiCad's STEP export was ruled out because five footprints had no 3D model. ADR 0133 gave them models.

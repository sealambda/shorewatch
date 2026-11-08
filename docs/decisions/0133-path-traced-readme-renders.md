# 0133 — README renders: Blender Cycles on KiCad's GLB, real part models fetched, never committed

Date: 2026-11-02 · Status: Proposed (renderer chosen by Giorgio 2026-11-02) · Spec 4, 21.2

## Context

An open-source README needs pictures of the tag. KiCad's own ray tracer (`kicad-cli pcb render`) gives a clean but plain board: simple materials and no environment lighting. The enclosure had only pyvista's debug views, which are rasterised, not ray traced. Five footprints had no 3D model, so their parts rendered as bare pads: our generated RAK4630, MLT-8540H, SPA06-003 and H5VU13U footprints, and KiCad's `ublox_MAX`, whose model KiCad 10 does not ship.

## Decision

- **`just hw-images` writes `docs/images/`**, committed for the README:
  - path-traced renders: the board at an angle, its top and bottom straight on, and the enclosure closed and open;
  - KiCad's SVG plots of the outer copper layers.
- **Blender 5.2.3 Cycles renders every 3D view** (`hw/beacon_hw/blender_scene.py`):
  - it runs on the GPU with Open Image Denoise;
  - each image is a transparent WebP (lossy, about 200 KB) with a shadow-catcher floor, so it reads in GitHub's light and dark themes;
  - it is lit by Blender's bundled studio HDRI, so it needs no download;
  - the shell is translucent yellow resin, as spec 23 E5 asks.
- **Blender comes from Homebrew, outside Nix, like KiCad** (spec 4). Nix has no cached macOS build. `beacon_hw images` refuses any version but 5.2.3.
- **The board reaches Blender as KiCad's GLB**, exported from a copy of the board in `hw/out/images/`. The board itself is never edited. The copy gains real models for the five parts:
  - the RAK4630 uses RAKwireless's own STEP, checked against a pinned sha256;
  - the other four, and the JST PH battery connector J2, use the LCSC (EasyEDA) models, fetched through `easyeda2kicad`. EasyEDA's logo watermark is removed: as zero-thickness solids by `images.strip_flat`, or, inlaid in J2's housing, by OCC defeaturing (`images.strip_inlay`);
  - the BQ24073's QFN-16, whose exact model KiCad 10 lacks, uses KiCad's same 3 × 3 mm body with a 1.7 mm exposed pad;
  - EasyEDA's STEPs are moved to where easyeda2kicad's WRL sits (`images._align`): the WRL matches the footprint, the STEP not always (J2 was 2.9 mm off);
  - solder, which KiCad's GLB lacks, is a low rounded tin pillow on every pad with paste (`images.paste`), so test points, jumpers and DNP parts stay bare copper;
  - the solder mask is a tinted, glossy film, so traces, pours and tented vias show through it; exposed copper is bare, as the ordered OSP finish leaves it (F-014).
- **The models are fetched once, online, into `hw/.cache/3d/`, and never committed.** This is unlike spec 4's committed library parts. These models feed pictures, not builds, and redistributing third-party models would raise a licence question an open repository should not have to answer.
- **Not in `just ci`.** Renders take minutes and their bytes vary between runs.
- **An input stamp keeps them current.** `just hw-images` writes last the sha256 of the board, its project and `hw/parts/enclosure.toml` into `docs/images/inputs.sha256`, and `just hw-check` (in CI) reports the renders stale when the stamp differs, as its last step, so the design checks and tests pass before anyone renders. The output bytes vary, so the inputs are hashed, not the images. The render code is left out, so a lint fix does not force a re-render; a raw-byte hash also flags a no-op KiCad re-save.

## Alternatives

- **KiCad's ray tracer alone.** Fastest, and needs nothing new. It looked plain, and it cannot render the enclosure.
- **Mitsuba 3 as a pinned uv wheel.** It needs no app install. On this Mac it is CPU-only with no denoiser, it has no shadow catcher (so backgrounds go opaque), and materials would be assigned by heuristic through VTK.
- **Blender from Nix.** Pinned by `flake.lock`, but it compiles from source for hours on macOS.
- **Committing the models under `hw/lib/`.** This would make renders work offline, but it means redistributing RAKwireless's and EasyEDA's files.

## Consequences

- Rendering needs Blender 5.2.3 and, once, the network. `hw-check` and CI need neither, but they fail until the renders are redone after a board or enclosure change.
- KiCad's own 3D viewer still shows bare pads for the five parts until their footprints reference the models (`images.py`, shortcut).
- Each regeneration adds about 1 MB to the repository's history.

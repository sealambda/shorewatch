# 0133 — README renders: Blender Cycles on KiCad's GLB, real part models fetched, never committed

Date: 2026-11-02 · Status: Proposed (renderer chosen by Giorgio 2026-11-02) · Spec 4, 21.2

## Context

An open-source README needs pictures of the tag. KiCad's own ray tracer (`kicad-cli pcb render`) gives a clean but plain board: simple materials and no environment lighting. The enclosure had only pyvista's debug views, which are rasterised, not ray traced. Five footprints had no 3D model, so their parts rendered as bare pads: our generated RAK4630, MLT-8540H, SPA06-003 and H5VU13U footprints, and KiCad's `ublox_MAX`, whose model KiCad 10 does not ship.

## Decision

- **`just hw-images` writes `docs/images/`**, committed for the README:
  - path-traced renders: the board at an angle, its top and bottom straight on, and the enclosure closed and open;
  - KiCad's SVG plots of the outer copper layers.
- **Blender Cycles renders every 3D view** (`hw/beacon_hw/blender_scene.py`):
  - it runs on the GPU with Open Image Denoise;
  - each image is a transparent WebP (lossy, about 200 KB) with a shadow-catcher floor, so it reads in GitHub's light and dark themes;
  - it is lit by Blender's bundled studio HDRI, so it needs no download;
  - the shell is translucent yellow resin, as spec 23 E5 asks.
- **Blender comes from Homebrew, outside Nix, like KiCad** (spec 4). Nix has no cached macOS build. `beacon_hw images` refuses anything older than 5.3.0; newer is fine, as Homebrew does not pin versions and the render bytes vary anyway.
- **The board reaches Blender as KiCad's GLB**, exported from the board itself. `just hw-models` gives its footprints real models for the five parts, as `${KIPRJMOD}/../.cache/3d/…` paths, so KiCad's own 3D viewer shows them too:
  - the RAK4630 uses RAKwireless's own STEP, checked against a pinned sha256;
  - the other four, and the JST PH battery connector J2, use the LCSC (EasyEDA) models, fetched through `easyeda2kicad`. EasyEDA's logo watermark is removed: as zero-thickness solids by `images.strip_flat`, or, inlaid in J2's housing, by OCC defeaturing (`images.strip_inlay`);
  - the BQ24073's QFN-16, whose exact model KiCad 10 lacks, uses KiCad's same 3 × 3 mm body with a 1.7 mm exposed pad;
  - EasyEDA's STEPs are moved to where easyeda2kicad's WRL sits (`images._align`): the WRL matches the footprint, the STEP not always (J2 was 2.9 mm off);
  - solder, which KiCad's GLB lacks, is a low rounded tin pillow on every pad with paste (`images.paste`), so test points, jumpers and DNP parts stay bare copper;
  - the GLB carries the copper zones too, so pours and teardrops render;
  - vias are tented, as rev B's Board Setup and procedure 09 order them. JLC's ink flows down a tented via's hole, so the ring shows more copper, slightly yellower, and the hole reads as a dark plug of ink (jlcpcb.com/help/article/pcb-via-covering). Each via gets that ring and plug on both sides;
  - the solder mask is LPI ink, as JLC uses: two glossy tones of its colour, lighter over copper (tracks, pours, teardrops, vias) and darker over bare laminate, with FR4 on the board's edges. Silkscreen is white, black on a white mask. Exposed pads are bare copper, as the ordered OSP finish leaves them (F-014);
  - the mask colour is the one the board's stack-up names, green while it names none. The colours come from one table (`images.MASKS`): KiCad 10's seven predefined mask colours, which are also JLC's seven, each with an estimated translucency;
  - `just hw-colours` renders the board in all seven into `hw/out/images/colours/`, with a comparison sheet, never committed: renders to choose the order's colour from, not documentation.
- **The models are fetched once, online, into `hw/.cache/3d/`, and never committed.** This is unlike spec 4's committed library parts. These models feed pictures, not builds, and redistributing third-party models would raise a licence question an open repository should not have to answer. The board commits only their paths and placements; `just hw-models` fetches them, and rewrites the board only when a model line differs (KiCad closed), so a footprint update that drops them is undone by running it again. `hw-check` fails when the board lacks one.
- **Not in `just ci`.** Renders take minutes and their bytes vary between runs.
- **An input stamp keeps them current.** `just hw-images` writes last the sha256 of the board, its project and `hw/parts/enclosure.toml` into `docs/images/inputs.sha256`, and `just hw-check` (in CI) reports the renders stale when the stamp differs, as its last step, so the design checks and tests pass before anyone renders. The output bytes vary, so the inputs are hashed, not the images. The render code is left out, so a lint fix does not force a re-render; a raw-byte hash also flags a no-op KiCad re-save.

## Alternatives

- **KiCad's ray tracer alone.** Fastest, and needs nothing new. It looked plain, and it cannot render the enclosure.
- **Mitsuba 3 as a pinned uv wheel.** It needs no app install. On this Mac it is CPU-only with no denoiser, it has no shadow catcher (so backgrounds go opaque), and materials would be assigned by heuristic through VTK.
- **Blender from Nix.** Pinned by `flake.lock`, but it compiles from source for hours on macOS.
- **Committing the models under `hw/lib/`.** This would make renders work offline, but it means redistributing RAKwireless's and EasyEDA's files.

## Consequences

- Rendering needs Blender 5.3.0 or newer and, once, the network. `hw-check` and CI need neither, but they fail until the renders are redone after a board or enclosure change.
- On a fresh checkout KiCad reports the six models missing, and shows bare pads, until `just hw-models` has run once online.
- The library footprints in `hw/lib/beacon.pretty` carry no models; only the board does.
- Each regeneration adds about 1 MB to the repository's history.

## History

- 2026-12-17: 5.3.0 is a minimum (Giorgio; the installed Blender had moved to 5.3.1). Before, an exact pin.
- 2026-11-15: Blender 5.3.0 (Giorgio upgraded). Before, 5.2.3.
- 2026-11-17: the board itself references the fetched models, so KiCad's 3D viewer shows them (Giorgio). Before, only a copy in `hw/out/images/` carried them, and KiCad showed bare pads.
- 2026-11-15: two-tone LPI mask over exported zones, and `just hw-colours` (Giorgio: teardrops missing, traces barely visible, colours to compare). Before, the GLB left out zones, so no pours or teardrops, and the mask was one clear green film over all the copper, which washed the traces out.

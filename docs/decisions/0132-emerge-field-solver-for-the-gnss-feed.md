# 0132 — EMerge field solver for the GNSS feed's impedance; LoRa-to-GNSS coupling stays on the bench

Date: 2026-10-30 · Status: Proposed (scope, impedance only, chosen by Giorgio 2026-10-30) · Spec 21.8 · `hw/validation/REPORT.md` 4, 5.2

## Context

`hw/validation/REPORT.md` listed two RF items as unverified:

- **The GNSS feed's impedance.** It came from closed-form formulas only, and those formulas disagreed in a misleading way:
  - the 52 Ω "grounded CPW" figure ignored the copper's thickness;
  - the 49 Ω "microstrip" figure included it, through Wheeler's width correction applied without its dielectric factor. With that factor (`layout.microstrip_z0`), the microstrip gives 50.0 Ω; with Hammerstad-Jensen's own correction, 51.0 Ω.
- **LoRa coupling into the GNSS trace.** The board has no LoRa trace: the RAK4630 sends LoRa out on an IPEX pigtail (21.4). The GNSS feed is about 5.5 mm long, which is tiny at 869 MHz. The path that matters is antenna to antenna (23.4), and the SAW filter then removes 40–45 dB (ADR 0124). Simulating that path needs the LoRa antenna's geometry and the patch's ceramic εr, and neither is in the repo.

## Decision

- **EMerge 3** (open-source FEM, scripted in Python) solves the feed's cross-section at 1575.42 MHz: `hw/validation/sim/gnss_feed_z0.py`, `just hw-em`, about a minute.
- **It reads the feed from the board:** the narrowest and widest gap to the top pour, and the GND vias within 1 mm that stitch it (`layout_checks.rf_feed`, which `out/layout.md` also uses). It reports grounded coplanar waveguide at both gaps and microstrip, with and without an assumed solder mask, in `sim/gnss_feed_z0.md`; spec 21.8 says what passes.
- **The script checks itself before reporting:**
  - Hammerstad-Jensen's zero-thickness microstrip must lie inside EMerge's [PV, PI] bracket, with εeff within 0.5 %;
  - with 35 µm copper, Hammerstad-Jensen with its own thickness correction (51.0 Ω) must lie inside the bracket widened by 1 %;
  - one mesh-refinement step must move every case by less than 0.5 Ω.
- **JLC's calculator still closes the row.** The solver uses nominal εr and etch, not JLC's process.
- **Isolated from the hw environment.** The script carries its dependencies inline (PEP 723) with its own lock, `gnss_feed_z0.py.lock`. EMerge pins `emsutil`, which caps numpy below 2.3 (still on EMerge 3.0.10 with `emsutil` 1.1.7); in `hw/pyproject.toml` that would downgrade numpy under build123d, pyvista and skidl.
- **Not in `just ci`:** it takes minutes, and it changes only when the feed's geometry does.
- **Coupling is not simulated.** LoRa-to-GNSS coexistence stays a bench item (M6, M8: C/N0 with LoRa on and off).

## Alternatives

- **openEMS (FDTD):** a C++ toolchain to package in `flake.nix`. For a 2D port problem it is heavier than EMerge.
- **JLC's online calculator only:** it closes the item at order time, but it is online and not reproducible in the repo.
- **Formulas only:** they gave a spread of 5 Ω that depended on which corrections were applied.

## Consequences

- **The pour must be stitched to In1 near the feed** for the GCPW figures to hold; the report counts the vias that do it. The microstrip figures are the other bound.
- **Two workarounds from EMerge 2.8.9, commented in the script,** kept on 3 without testing whether 3 still needs them:
  - only the trace and a 0.1 mm strip of each pour along the gap are refined; refining whole pours gives ARPACK spurious modes;
  - each simulation is cleaned explicitly, since a late `__del__` detaches the next one's state.
- **Not yet corrected:** `layout_checks.microstrip_z0` still applies Wheeler's correction unscaled, which is where the 48.9 Ω came from.

## History

- 2026-11-15: the gaps and the stitching vias are read from the board (the 42 × 38 mm re-layout narrowed the gap to 0.20 mm and added nine vias). Before, the script carried the 0.25–0.45 mm gaps as constants and the decision quoted its results: 48.5–50.7 Ω as GCPW, 50.8–51.3 Ω as microstrip.
- 2026-12-20: EMerge 2.8.9 → 3.0.10 (`>=3.0.10`, ADR 0145). EMerge 3 dropped `ModalPort(mixed_materials=...)` and detects a mixed-material port face itself. Every reported case kept its figures; the zero-thickness checks moved by at most 0.2 Ω (GCPW at 0.2 mm: 50.3–52.0 → 50.2–52.2 Ω). The run went from about 3 minutes to 1.

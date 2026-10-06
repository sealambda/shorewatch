# 0061 — Hardware as code: SKiDL netlist, datasheet part tables, checks and ngspice

Date: 2026-10-06 · Status: Accepted

## Context

Giorgio wants the boards designed and tested virtually before anything is ordered. The design should live in the repository like everything else and follow spec first.

The installed tools are:
- KiCad 10.0.6 (`kicad-cli`);
- ngspice 47;
- `easyeda2kicad` 1.0.1;
- SKiDL 2.3.0, pinned with `uv`.

Two findings shaped the approach:
- SKiDL's generated KiCad 10 schematic drew a `VIN` label onto a `GND` symbol, and KiCad's ERC then merged the nets.
- The EasyEDA RAK4630 footprint had overlapping side pads and was 0.13 mm off RAK's drawing.

## Decision

- **Netlist as source of truth.** `hw/beacon_hw/tag.py` (SKiDL) builds the netlist. There is no generated schematic. Review uses `hw/tag/review.md`, which is generated and kept in the repository.
- **Parts are datasheet tables** (`hw/parts/*.toml`): pins, roles, absolute maxima, MPN, LCSC number, JLC class and the source. Imported symbols are not used.
- **Footprints** come from KiCad's library, are generated from datasheet drawings, or are imported and checked. The pad check runs on every footprint used.
- **`just hw-check` is part of `just ci`.** It runs:
  - the design rules (`checks.py`), each with a planted-fault test;
  - the ngspice soft-start sweep (`sim.py`);
  - a staleness check of the generated files (footprints, the `fw-board` pin map, the review sheet);
  - the KiCad version check (10.0.6).

  It writes the netlist and the JLC BOM to `hw/out/`.
- **CI** runs the job in the `kicad/kicad:10.0.6` container, because Homebrew and the PPA do not pin KiCad.

## Consequences

- A footprint, pin or wiring error has to get past both a transcribed table and a rule, rather than past one person's eye on a drawing.
- Layout is still manual work in KiCad 10, from the netlist; the pick-and-place file comes from the PCB.
- RF, antennas, real currents, sealing and the reflow profile stay [HW] (spec 21.3).

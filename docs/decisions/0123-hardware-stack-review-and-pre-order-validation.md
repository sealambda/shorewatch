# 0123 — Hardware stack review: keep the pipeline, validate rev B against datasheets before ordering

Date: 2026-10-14 · Status: Accepted 2026-10-14 by Giorgio · Builds on [0061](0061-hardware-as-code.md), [0066](0066-rev-b-board-owned-layout.md) and [0104](0104-retire-rev-a-layout.md)

## Context

Giorgio asked for a rethink of the PCB, schematic and hardware stack in light of two documents:

- a survey of the AI-assisted hardware toolchain as of October 2026 (`hw/research/2026-10-14-ai-native-hardware-stack.md`);
- `PCB_VALIDATION_PLAN.md`, a phased, datasheet-backed review of an AI-generated board, to be run before any order.

Rev B's layout is finished (DRC 0, netlist parity, order files from `just hw-fab`) but has not been ordered (procedure 09).

Most of the survey's recommended stack is already in place, in some places with stricter checks:

| Survey recommends | Already in this repository |
| --- | --- |
| Netlist as code (SKiDL, or atopile for new projects) | SKiDL `tag.py`, datasheet pin tables, our own schematic writer (ADRs 0061, 0065, 0103) |
| KiCad 10 as the hub; `kicad-cli` ERC/DRC as a gate | KiCad 10.0.6, pinned; ERC and DRC with zero errors and zero warnings in `just hw-check` |
| A check that the board matches the generated netlist | Netlist parity on every pad |
| Konnect for edits, a different tool for grading | Konnect or hand edits; `kicad-cli` and `checks.py` grade |
| Fetched part numbers, never invented | An MPN and LCSC number on every part; `just hw-jlc` fetches each LCSC footprint and fits it to ours by pad. Not checked: that the number resolves to the table's MPN and value (spec 21.10) |
| Firmware pin map generated from the netlist | `just hw-pins`, stale-checked |
| Freerouting only for non-critical nets | Supplies, RF feed and USB by hand; pinned, offline Freerouting 2.4.1 for the rest |
| KiBot or Fabrication Toolkit for fab outputs | `fab.py`, with CPL rotations corrected against JLC's own footprints |
| build123d enclosure | `hw/beacon_hw/enclosure.py` (ADR 0084) |

The validation plan is where the real gap lies. The checks we have compare the design against tables that the same agent transcribed from the same reading of each datasheet. A misread pinout, land pattern or pin function passes both. The plan aims at this failure, and at missing support circuitry, rather than at the toolchain.

## Decision

**Keep the pipeline.** No tool in the survey replaces a working part of ours with something better for this project.

**Rev B is ordered only when three things hold** (Giorgio, 2026-10-14):

- the firmware is tested on the WisBlock reference kit;
- the schematic is thoroughly verified against the datasheets;
- the PCB is verified the same way.

The last two are the validation report: it must say "ready to order", or Giorgio accepts its open findings. The plan runs as written, with the adaptations in spec 21.10. Most importantly, the footprint geometry, the pin functions and the support circuitry are checked against the datasheet PDFs, citing page and table, not against `hw/parts/`.

**Each mechanical finding becomes a rule.** A check the review scripts can make stays in `just hw-check`, with a planted-fault test, as every rule in `checks.py` has. Two are expected from the start:

- **Reserved and special pins:** SWD, reset, the NFC pins, analog-only use, and the pins the nRF52840 PS limits to low-frequency I/O near the radio. They are checked through the RAK4630 pad map. Two peripherals on one pin needs no rule: Embassy's pin singletons make it a compile error.
- **Decoupling distance on the board:** spec 21.9 targets 1 mm, which nothing checks today. The threshold is set on the first run, with an accepted list for capacitors that cannot meet it, so a green `hw-check` stays green.

The rest is decided per finding.

**Deferred to rev C** (after M8, when a new layout starts anyway):

- **KiCad 10 design blocks.** Blocks that pass rev B's bring-up are saved as design blocks for rev C: power, GNSS and its feed.
- **Freerouting 2.5.0** (Java 25) at the next routing job, with KiCad's DRC re-run after import as now.
- **KiCad 10.0.7** for board-variant support in the IPC API, if `hw-fab --variant` (ADR 0119) needs it. KiCad 11's headless API (expected around February 2027) could later run placement checks in CI.

**Not adopted:**

- **atopile** (Giorgio, 2026-10-14). We use SKiDL only for its netlist data structure and writer; the part tables, schematic writer, parity and rules are ours. atopile's gains are covered more cheaply here: fetched part numbers by the LCSC-resolve check (spec 21.10), layout reuse by KiCad design blocks. Its own pages describe only PCB updates, not a KiCad schematic, which spec 21.2 requires. It would also write the board file itself, against rev B's board-owned flow (ADR 0066), and its parts come from LCSC/EasyEDA, whose RAK4630 footprint we found wrong.
- **Cloud routers and AI layout** (Quilter, DeepPCB, Flux). They break the offline rule, and they would upload a closed design.
- **KiBot and Fabrication Toolkit.** They duplicate `fab.py`. KiKit only if JLCPCB's reflow answer forces Standard PCBA, which needs a panel (spec 21.6), and only if JLCPCB will not panelize the board itself.
- **KiRI.** Its KiCad 10 support is still an open issue, and one developer reviews in KiCad itself.
- **A second MCP server as grader** (kicad-mcp-pro). `kicad-cli` and `checks.py` already grade, and the validation report is the independent review.
- **Placement as code** (`placement.yaml`, `place.py`). Rev A had it, and ADR 0104 retired it for a board-owned layout. Constraints come back as checks on the board, not as a generator.

## Alternatives

- **Migrate to atopile now.** That would mean rewriting `tag.py`, the part tables, the schematic writer and the checks for a board whose circuit is finished. Rejected, with no spike for rev C either (see Not adopted).
- **Order rev B now and validate on the bench.** The plan's top failure modes (a wrong land pattern, a misread pin function) cost a respin, and a respin costs more than the review. Rejected.
- **Run the plan with root `review/` and Zephyr, as written.** The firmware is Embassy (ADR 0030), and hardware lives under `hw/`. Adapted instead (spec 21.10).

## Consequences

- Spec 21.10 describes the adapted plan. M6 and procedure 09 wait on the report and on the firmware tested on the reference kit.
- Konnect stays the live editing bridge. Nothing is built on it, so its licence does not touch this project (Giorgio, 2026-10-14).
- The review's output lives in `hw/validation/` on a `review/validation` branch. It never edits the design files. Fixes go through `tag.py` and the board afterwards, as usual.
- `hw/validation/PCB_VALIDATION_PLAN.md` is the plan, beside its report (moved from the repository root on 2026-11-24); spec 21.10 says what differs.

# 0067 — Order files come from rev B

Date: 2026-10-08 · Status: Accepted · Amended by [0104](0104-retire-rev-a-layout.md): rev A's pipeline retired, `just hw-check` checks rev B only

## Context

ADR 0066 left open which revision is ordered first and deferred rev B's order files. Giorgio decided that everything now builds on rev B. `just hw-fab` still exported `tag-rev-a.kicad_pcb`, and gated the export on rev A's checks (DRC, position parity, the layout digest). It also cleaned only `hw/out/fab/gerbers/`, so files from an earlier export could sit next to new ones, and it wrote every CPL row as `Top` without checking.

## Decision

- **`just hw-fab` exports rev B** (`hw/tag/tag-rev-b.kicad_pcb`). The file names come from the board file: `tag-rev-b-gerbers.zip`, `-bom.csv`, `-cpl.csv`.
- **Its gate is rev B's:** KiCad DRC with no errors or warnings, netlist parity, JLC offsets that land (`fab.problems`), and no assembled part on the bottom. Rev A's checks no longer gate the order.
- **`hw/out/fab/` is emptied before each export**, so every file in it comes from the same run.
- Export options and CPL corrections are unchanged (ADR 0064, spec 21.8). The CPL keeps reading positions from the board file.
- **Ordering procedure 09** replaces procedure 08 for the order. Procedure 08 stays as rev A's record.

## Consequences

- `just hw-check` still checks rev A as well as rev B. Whether rev A's pipeline (`just hw-layout`, position parity, the digest) is retired is a separate decision.
- The JLC offsets are per LCSC part, computed against the library footprints, so rev B reuses `hw/parts/jlc_cpl.toml` as it is. Checked on 2026-10-08: the pad numbers and positions of all 57 assembled parts in rev B match the library footprints. A footprint edited in the board later would invalidate its offset, and no check catches that yet.
- An assembled part moved to the bottom stops the export, rather than landing in the CPL as `Top`.

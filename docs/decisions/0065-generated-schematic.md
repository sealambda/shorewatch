# 0065 — A generated, labels-only schematic, checked against the netlist and by ERC

Date: 2026-10-07 · Status: Accepted · Amended 2026-11-28 and 2026-11-29: the title block carries a fixed release date and the author. Amended by [0103](0103-schematic-sheets-rails-and-wires.md): three A4 sheets, power symbols, local labels, and parts wired to their pins. Placement and symbols superseded by [0141](0141-schematic-drawn-from-a-layout.md).

## Context

Giorgio asked for a KiCad schematic as well as the PCB. Review so far has used `hw/tag/review.md`: a list of every part's pins and every net's members. It is complete but hard to take in.

ADR 0061 had ruled a generated schematic out. SKiDL 2.3.0's KiCad 10 generator drew a `VIN` label on top of a `GND` symbol, and KiCad's ERC then merged the two nets. Before deciding again, we tried it once more, with symbols generated from the part tables:
- On the full board with automatic stubbing, it placed capacitors inside the MAX-M10S body and ran wires through it. ERC reported `GNSS_RF` and `GNSS_VCC_RF` as one net.
- With every net turned into a label, label clearance and block placement, parts still overlapped. ERC merged `GNSS_RF` with `GNSS_TXD` and connected an output to a power output.
- Placement and routing use Python's `random` with no seed by default, so every run differs.

## Decision

- **We write the schematic ourselves** (`hw/beacon_hw/schematic.py`), from the same SKiDL circuit as the netlist. SKiDL's generator is not used.
- **Symbols are generated from the part tables** into `hw/lib/beacon.kicad_sym` (`hw/beacon_hw/symbols.py`), never drawn by hand. Board-only parts get symbols from `parts.BOARD_ONLY`. Passives use KiCad's `Device` symbols. The writer reads pin positions from the symbol text it embeds, so the symbol and the placement cannot disagree.
- **Labels only, no wires.**
  - One sheet per `Group` in `tag.py`.
  - Parts sit on a grid in the order `tag.py` creates them, so decoupling stays next to its IC.
  - Every connected pin has a global label at its pin end; GND has a ground symbol. Every pin left open on purpose has a no-connect flag.
  - Each grid cell holds its part's body, its pins and room for its labels, and cells never overlap. Two nets therefore cannot touch.
- **PWR_FLAGs** sit on the top sheet for the nets ERC cannot see as driven, each with its reason. They exist only on the schematic.
- **Repeatable output:** UUIDs derive from stable names (sheet, part tag, pin), the title block's date is a fixed release date (`schematic.DATE`), never the build date, and it names the author (`schematic.AUTHOR`), and libraries are referenced by the `beacon` nickname through `hw/tag/sym-lib-table`. The schematic is committed and stale-checked like `review.md`.
- **`just hw-check` gates:**
  - the symbol library and the schematic are current;
  - KiCad's netlist export of the schematic matches SKiDL's netlist on every pin;
  - KiCad's ERC reports no errors and no warnings (`schematic.ERC_ACCEPTED` is where an accepted warning would go, with its reason; it is empty).

## Consequences

- The schematic is for reading, not for editing. A change goes into `tag.py` or a part table, then `just hw-schematic`.
- The board's footprints carry no links to the schematic's symbols, because the layout pipeline builds the board from the netlist (ADR 0062). KiCad's schematic-parity DRC, which matches by reference designator, agrees on every net; it only reports cosmetic differences (open pins named `unconnected-…`, mounting holes, footprint library nicknames, empty Datasheet fields on the board). "Update PCB from Schematic" must not be used: the layout pipeline owns the board, and parity and position checks would fail on any board it rewrote. Linking the two (footprint paths on the board) is possible later, as a board change reviewed like any other.
- It reads like a netlist on paper: every connection is a named label, not a drawn wire. You follow a net by its name, or by highlighting it in KiCad.
- Symbols are plain boxes, transistors and diodes included. Pin names (G/S/D, K/A) carry the meaning.
- Every part must sit in a `Group` listed in `tag.SHEETS`; a part outside one stops `just hw-schematic` and `just hw-check` until it gets a sheet.

## History

- 2026-11-29: the title block names the author, Giorgio Azzinnaro, as the same tips ask (author initials or name).
- 2026-11-28: the title block carries a fixed release date and the company, as the r/PrintedCircuitBoard schematic tips ask for a review (Giorgio agreed the date belongs there). Before, it had no date to keep the output repeatable; a constant keeps it repeatable.

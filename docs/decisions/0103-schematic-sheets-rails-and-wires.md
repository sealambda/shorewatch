# 0103 — The generated schematic: three A4 sheets, power symbols, and parts wired to their pins

Date: 2026-10-11 · Status: Accepted (Giorgio asked for a more readable schematic, 2026-10-11; amended 2026-11-02 and 2026-11-15). Amends ADR 0065. Placement and symbols superseded by [0141](0141-schematic-drawn-from-a-layout.md).

## Context

ADR 0065's schematic is correct but hard to read. It had eight mostly empty sheets, one per `Group` in `tag.py`. Every connected pin had a global label, so an ISET resistor sat in a grid cell away from the charger, with `CHG_ISET` written at both ends. Rails were global labels too, so a decoupling capacitor read `3V3 ─┤├─ GND` sideways.

The labels-only rule existed because SKiDL's generator shorted nets when it drew wires (ADR 0065). The parity check (KiCad's netlist export of the schematic against SKiDL's, pin by pin) and ERC now gate every output, so a wrong wire fails `just hw-check` instead of reaching review.

## Decision

- **Three sheets, all A4.** `schematic.SHEETS` groups the blocks: power (dock, charger, battery, LDO), MCU (RAK4630, GNSS, flash, debug), and sensors with the rider interface. GNSS sits with the MCU, so its UART, enable and timing nets are local. Each block sits under its title, its parts in rows in creation order. Blocks go in order onto a skyline (`schematic._flow`): each where its heading sits highest, then leftmost, with the row width whose layout is shortest there. Left of KiCad's title block the page runs to the bottom margin. A run of test points shares one cell, three to a column, each with its reference beside it and its value hidden. A block that fits nowhere on A4 is an error naming it, so a growing block moves to another sheet instead of enlarging the paper. The `Group`s in `tag.py` are unchanged (`tag.SHEETS` is renamed `tag.BLOCKS`), so the netlist, `review.md` and the boards do not change.
- **Rails are power symbols:** GND, `tag.RAILS`, VBAT, VBUS_NRF, VDD_NRF and 3V3_LDO. KiCad 10 names the net from the symbol's value, which parity confirms, so one `power:VCC` serves every rail.
  - A 2-pin part between a rail and GND stands vertical, rail on top.
  - Rails on the top of a box have their names turned along the pin, so neighbouring pins' names do not collide.
  - The top sheet's PWR_FLAGs keep global labels: KiCad 10's ERC reports a PWR_FLAG on a power symbol as unconnected.
- **Local labels for nets that stay on one sheet; global labels only for nets that cross sheets.** Every label sits on a 2.54 mm wire stub, clear of the pin number. Labels use a 1 mm font, so a global label's outline clears a local label on the next pin.
- **Wires where a part has one neighbour.** A 2-pin part that is the only other member of a net on a box's side pin is drawn in line with that pin and joined to it by a wire, with no label. Examples: the charger's ISET, ILIM, TS and EN1 resistors, the barometer's SDO pull-up and the GNSS RXD series resistor. A free 2-pin part can anchor another the same way (the LED and its resistor). The part is placed as close as its text and the neighbouring labels allow; one that finds no room within 30 mm keeps its labels.
- **2-pin parts join a wire from their IC's pin** (`schematic._chain`), even when the net has more members. Without this, decoupling sat in a row of rail-to-GND cells away from its IC, a pull-down was a labelled cell far from the pin it pulls, and a series resistor or a chain of RF passives was a scatter of labels.
  - A part from a net to GND or a rail (decoupling, a pull, a strap) hangs upright at a junction on the wire: down to GND, up to a rail. A rail's decoupling takes a supply pin (`pwr_*`) before a strap tied to the same rail.
  - One series part (two signals, or two rails such as the VBUS filter resistor and the 3V3 jumper) ends the wire in line. Its far pin starts the next wire, so the GNSS bias feed and the antenna network are drawn as chains. A wire can also start from the free pin of a part already wired in line.
  - The net's label or rail symbol ends the wire, or stands up from a junction before a series part. A net whose every pin is on the wire has none; rails always do.
  - The box is the one `tag.py` created last before the part with a pin on its net, else the first after. `tag.py` creates decoupling right after its IC, so no table says which part belongs to which pin.
  - Side pins: the wire runs outward. Top pins (rails only): it rises clear of its neighbours, then turns to the nearer side. Top-pin groups nearest that side go first, so their wires nest instead of crossing. Hung parts carry their text on the side away from the box.
  - Of the layouts that overlap nothing in the cell, the shortest wire wins. A hanging part with none sits unwired beside its box, at the free spot nearest its pin, with its own rail and ground symbols. In rev B that is only the charger's output capacitor: the ILIM resistor's text sits on the OUT row. A test pins the set.
  - Not wired: box to box (QSPI, I2C, SWD). These stay labels.
- **FET symbols are drawn as transistors.** A part table's `sides` places a pin by name. The FETs put the gate left, the drain right, and the source on top (P-channel) or at the bottom (N-channel). With gate and drain on one side, the gate pull-down and the parts on the drain crossed each other's wires.
- **Parity accepts an unnamed net** (`Net-(R2-Pad1)`, a wire with no label) only when it joins exactly the pins of one SKiDL net. It then takes that net's name. Local nets are compared by name without their sheet path, so a name that KiCad splits into two nets (a cross-sheet net drawn as a local label on one sheet) is reported as a problem.

## Consequences

- Sheets read like a hand-drawn schematic for the simple cases: decoupling sits on its supply pin, strap and pull resistors hang off their pins, and rails and ground are symbols. Following a bus still means following its label, as in ADR 0065.
- Grid cells still never overlap, and a satellite is placed only where none of its rectangles (body, text, far-end symbol or label, wire) overlaps anything already in its cell. The test that no point belongs to two nets also covers local labels, rail symbols, and points inside a wire; every junction sits on a wire end.
- **The schematic is rev B's** (`hw/tag/tag-rev-b.kicad_sch`, in rev B's project beside its board), where work now happens. The circuit is the same `tag.py` netlist. Retiring rev A is a separate change. "Update PCB from Schematic" stays forbidden (ADR 0066): it would overwrite the hand-owned board.
- Old sheet files are deleted on regeneration. A KiCad window holding the schematic must be closed and reopened.

## History

- 2026-11-15: every sheet on A4 (Giorgio asked for A4 pages, keeping three sheets). Before, blocks sat side by side in rows, half the sheet wide where their parts fit, on the smallest of A4, A3 or A2 that held them; the MCU sheet was A3, and each test point had its own cell.
- 2026-11-02: decoupling, pulls, straps and series parts join wires from their IC's pins, and FET symbols put the drain opposite the gate (Giorgio: parts sat detached from their siblings). Before, only a 2-pin part that was the net's sole other member was wired; the title was "wires where a part has one neighbour".

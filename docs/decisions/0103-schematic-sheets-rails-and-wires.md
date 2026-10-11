# 0103 — The generated schematic: three sheets, power symbols, and wires where a part has one neighbour

Date: 2026-10-11 · Status: Accepted (Giorgio asked for a more readable schematic, 2026-10-11). Amends ADR 0065.

## Context

ADR 0065's schematic is correct but hard to read. It had eight mostly empty sheets, one per `Group` in `tag.py`. Every connected pin had a global label, so an ISET resistor sat in a grid cell away from the charger, with `CHG_ISET` written at both ends. Rails were global labels too, so a decoupling capacitor read `3V3 ─┤├─ GND` sideways.

The labels-only rule existed because SKiDL's generator shorted nets when it drew wires (ADR 0065). The parity check (KiCad's netlist export of the schematic against SKiDL's, pin by pin) and ERC now gate every output, so a wrong wire fails `just hw-check` instead of reaching review.

## Decision

- **Three sheets.** `schematic.SHEETS` groups the blocks: power (dock, charger, battery, LDO), MCU (RAK4630, GNSS, flash, debug), and sensors with the rider interface. GNSS sits with the MCU, so its UART, enable and timing nets are local. Each block sits under its title, its parts in creation order; blocks sit side by side, half the sheet wide where their parts fit, so a sheet stays on A3 or smaller. The `Group`s in `tag.py` are unchanged (`tag.SHEETS` is renamed `tag.BLOCKS`), so the netlist, `review.md` and the boards do not change.
- **Rails are power symbols:** GND, `tag.RAILS`, VBAT, VBUS_NRF, VDD_NRF and 3V3_LDO. KiCad 10 names the net from the symbol's value, which parity confirms, so one `power:VCC` serves every rail.
  - A 2-pin part between a rail and GND stands vertical, rail on top.
  - Rails on the top of a box have their names turned along the pin, so neighbouring pins' names do not collide.
  - The top sheet's PWR_FLAGs keep global labels: KiCad 10's ERC reports a PWR_FLAG on a power symbol as unconnected.
- **Local labels for nets that stay on one sheet; global labels only for nets that cross sheets.** Every label sits on a 2.54 mm wire stub, clear of the pin number. Labels use a 1 mm font, so a global label's outline clears a local label on the next pin.
- **Wires where a part has one neighbour.** A 2-pin part that is the only other member of a net on a box's side pin is drawn in line with that pin and joined to it by a wire, with no label. Examples: the charger's ISET, ILIM, TS and EN1 resistors, the barometer's SDO pull-up and the GNSS RXD series resistor. A free 2-pin part can anchor another the same way (the LED and its resistor). The part is placed as close as its text and the neighbouring labels allow; one that finds no room within 30 mm keeps its labels.
  - Not wired: box to box (QSPI, I2C, SWD), nets with three or more members, and branches. These stay labels.
- **Parity accepts an unnamed net** (`Net-(R2-Pad1)`, a wire with no label) only when it joins exactly the pins of one SKiDL net. It then takes that net's name. Local nets are compared by name without their sheet path, so a name that KiCad splits into two nets (a cross-sheet net drawn as a local label on one sheet) is reported as a problem.

## Consequences

- Sheets read like a hand-drawn schematic for the simple cases: strap and pull resistors hang off their pins, and rails and ground are symbols. Following a bus still means following its label, as in ADR 0065.
- Grid cells still never overlap, and a satellite is placed only where none of its rectangles (body, text, far-end symbol or label, wire) overlaps anything already in its cell. The test that no point belongs to two nets also covers local labels, rail symbols, and points inside a wire.
- **The schematic is rev B's** (`hw/tag/tag-rev-b.kicad_sch`, in rev B's project beside its board), where work now happens. The circuit is the same `tag.py` netlist. Retiring rev A is a separate change. "Update PCB from Schematic" stays forbidden (ADR 0066): it would overwrite the hand-owned board.
- Old sheet files are deleted on regeneration. A KiCad window holding the schematic must be closed and reopened.

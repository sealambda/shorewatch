# 0141 — The schematic drawn from a hand-written layout, with KiCad's own symbols

Date: 2026-11-15 · Status: Accepted (Giorgio, 2026-11-15: "with standard symbols, the way a human would make it"; generated from a layout rather than hand-owned in KiCad; titled Shorewatch). The NRF_RESET role change is proposed (Claude), pending his confirmation. Amended 2026-11-29: every IC pin drawn, 5.08 mm pins · Spec 21.2 · Supersedes the placement and symbol parts of [0065](0065-generated-schematic.md) and [0103](0103-schematic-sheets-rails-and-wires.md)

## Context

The schematic goes to an independent review (r/PrintedCircuitBoard) before the order. The generated one (ADRs 0065, 0103) was correct but read like a netlist. Reviewers would comment on its looks before its circuit:
- an auto-placer put parts on a grid and joined most nets by name;
- transistors, diodes, the LED and the buzzer were plain boxes;
- text overlapped (U8's part number on R14, GNSS_EXTINT on R9);
- ground symbols on side pins lay sideways and read as arrows, so Q1's gate looked floating;
- the top sheet was nearly empty.

## Decision

- **Generated from a layout.** `hw/beacon_hw/schematic_layout.py` places every part on its sheet: absolutely, or with one of its pins on another part's pin. It names the wires, labels and power symbols a person would draw. `schematic.py` renders it; the ~600-line auto-placer is gone. `tag.py` stays the circuit, and netlist parity and ERC stay the gate.
- **KiCad's own symbols** for every part except the six ICs: the exact part where KiCad has it (`Transistor_FET:AO3401A`, `Diode:1N4148W`, `Diode:SMF5V0A`, `Power_Protection:SP0502BAHT` for the H5VU13U), else a generic symbol (`Device:LED`, `Device:Buzzer`, connectors, `Jumper:SolderJumper_2_Bridged`, `Connector:TestPoint`). A test holds each to its table pad for pad, and to the pin meaning where the symbol names one. The two borrowed ones were checked against their datasheets: the H5VU13U is two cathodes on the I/O pins with a common anode, as the SP0502BAHT draws; the B39162B4300 has its input on pin 1, output on 4 and ground on 2, 3 and 5, as the B39162B8813's symbol places them.
- **IC boxes with ordered sides, every pin drawn.** A table's `[sides]` lists each side's pins in drawing order, so pins face what they connect to. A name appears once per pin, so no pin is stacked or hidden: a reader sees every ground and supply pad, as the r/PrintedCircuitBoard tips ask. Pins sharing a name are joined by a wire. The first keeps its electrical type and the rest are passive, so ERC does not call the charger's OUT pair two outputs tied together. Pins are 5.08 mm long: on 2.54 mm pins a no-connect flag covered a two-digit pin number, and on 3.81 mm pins it still touched one.
- **Conventions:** ground down, rails up (off a stub on a side pin), labels on short stubs, junction dots at T joints, a short display value for pads and connectors ("LiPo, JST PH", "bridged"), and notes beside each block.
- **Guards:** the build stops on a part without a place, a wire through a pin end, or an automatic label stub that ends on another pin.
- **The title is "Shorewatch tag, rev B"**, the public name (ADR 0002).
- **NRF_RESET's role is "io".** It is the GPIO pad P0.18, made the reset input by UICR.PSELRESET. With the Tag-Connect's stock symbol, whose reset pin is open-collector, ERC would otherwise call the nRF pin undriven.

## Alternatives

- **Hand-owned in KiCad, like the board.** The most human result, but every netlist change in `tag.py` would also have to be drawn by hand. Parity would catch the drift, not prevent it. Rejected for a design still changing.
- **Stacked pins (KiCad's convention), for pads that share a name.** One visible pin with the others hidden under it. The netlist is the same and the box is smaller, but the RAK4630 showed one ground pad of seven, and a reviewer cannot tell a missing ground from a stacked one. Used until 2026-11-29.
- **Keep the auto-placer and swap in standard symbols.** Smaller change, but the grid layout and name-only nets were what made the sheets read like a netlist.

## Consequences

- The notes' charge current comes from `tag.PARAMS`, and the board size is held by the docs test; a test checks that every part a note names exists.
- A part added to `tag.py` stops `just hw-schematic` until the layout places it.
- The layout is one more file to keep current. Its coordinates follow the IC boxes through `on`, but a large pin-order change can need the sheet redrawn.
- `sexp` now escapes newlines, for multi-line notes.

## History

- 2026-11-29: every IC pin drawn, none stacked, and pins 5.08 mm long (Giorgio asked to fix what the schematic-review tips flag). Before, pads sharing a name stacked under one visible pin, and pins were 2.54 mm.

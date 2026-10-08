# 0080 — Sealed USB-C for charging and data

Date: 2026-10-08 · Status: Accepted (Giorgio, 2026-10-08: sealed USB-C). Amendment below: Claude's choice under Giorgio's delegation of the enclosure BOM, pending his confirmation

## Context

ADR 0054 put a sealed magnetic 4-pin connector (VBUS, D+, D−, GND) through the enclosure. Giorgio wants the tag to be easy to service, debug and modify, and possibly open-sourced later, so its connectors must be standard and easy to source. Magnetic pogo connectors are not standard: pin pitch and pinout differ between vendors, so a rider who loses the cable has to buy ours.

The alternatives considered:
- a pogo-pad cradle: fully sealed, but every charge needs the cradle;
- Qi wireless: no opening at all, but no wired data, and it adds parts.

## Decision

- **A panel-mount USB-C receptacle**, rated IP67/IPX8 unmated, with gold-plated contacts and an O-ring. Its leads go to the board's dock pads. It is the tag's only electrical opening (spec 23.3, 23.6).
- **Sink only, USB 2.0 full speed.** The dock pads become VBUS, D−, D+, CC1, CC2 and GND. A 5.1 kΩ Rd on CC1 and on CC2 to GND sits on the board, so C-to-C chargers supply 5 V. There is no Power Delivery.
- **Panel-mount rather than on the board.**
  - The IPX8 board-mount receptacles found need 0.8–1.0 mm boards (Molex 203615, Attend 217C-CB09), and rev B is 1.6 mm.
  - A panel-mount receptacle is replaced without touching the board.
- ~~**The netlist change goes in before the rev B order** (spec 23.10).~~ Superseded by the amendment: the Rd sit on a port board, and rev B is unchanged.

## Consequences

- Riders charge with any USB-C charger. The school rack is ordinary powered USB hubs with USB-C cables (spec 18).
- ADR 0054's magnetic connector is superseded. ADR 0057's concern about stray magnets switching the tag off goes with it.
- ~~Rev B gains two pads and two basic 0402 resistors, placed and routed by hand. Loading fees are unchanged.~~ Superseded by the amendment.
- **Water in the port.** Undocked, the tag drives no voltage onto any contact (spec 23.6, checked in 23.9). Docking a wet tag puts 5 V across water, so the care instructions ask for a rinse and a dry first. The receptacle is a cheap replaceable part.
- The receptacle must not have its own Rd. Two in parallel make 2.55 kΩ, outside the Rd range.

## Amendment (2026-10-08): a port board, and rev B unchanged

The parts research found no compact panel-mount USB-C part, with a drawing, that brings CC1 and CC2 out on leads (`hw/research/2026-10-08-enclosure-parts.md`, 2). The common 4-wire flange parts presumably carry Rd inside, which is unverified. Their 19 mm flange also does not fit the 14 mm gap between the board and the cell (spec 23.12).

- **The receptacle is a GCT USB4730-GF-A-KIT** on a 13 × 13 × 1.2 mm port board. It is rated "IP67 whether mated or unmated". Its gasket presses against the inside of the wall.
- **The port board** carries the 5.1 kΩ Rd on CC1 and on CC2, and joins A6/B6 and A7/B7. Four wires go to J1.
- **Rev B keeps its four dock pads,** so the netlist change planned in spec 23.10 is dropped and the rev B order is no longer blocked by it.
- **Fallback:** a 4-wire flange part with internal Rd also needs no rev B change. Measure CC to GND on a sample first.
- The port board is a second small board, designed as code like the tag. It is ordered with the enclosure prototypes, not with rev B.


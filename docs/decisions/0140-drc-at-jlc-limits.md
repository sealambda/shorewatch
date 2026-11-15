# 0140 — DRC at JLCPCB's limits, silkscreen to pad at 0.10 mm

Date: 2026-11-15 · Status: Silkscreen to pad at 0.10 mm accepted (Giorgio, 2026-11-15); the rest proposed (Claude), pending his confirmation · Spec 21.2, 21.8 · Closes validation F-045, amends F-044

## Context

Rev B's DRC minimums were looser than JLCPCB's multilayer capabilities: hole to copper 0.25 mm against JLC's 0.28 mm, silkscreen text 0.8 / 0.08 mm against 1.0 / 0.15 mm, and no silkscreen clearance, mask web or NPTH limit at all (validation F-045). A board could pass `just hw-check` and still be one JLC would query or trim.

Three things surfaced while tightening them:

- JLC's 0.15 mm silkscreen-to-pad limit fails 38 parts: KiCad's stock 0402 footprints draw their outline 0.10 mm from the pad. Other outliers were our H5VU13U footprint (its pin-1 dot sat on pad 1), FL1's stock outline (0.065 mm), and J2's "+" (0.10 mm).
- KiCad's stock U.FL footprint opens the mask between its pads on purpose. With any mask web set, DRC calls that a bridge between the signal and ground pads.
- kicad-cli ignores a `.kicad_dru` rule written without units, and even a malformed file, without any message.

## Decision

- **DRC never runs looser than JLC** (spec 21.8 lists every limit and where it is set). Board Setup holds what it can, and `tag-rev-b.kicad_dru` holds the rest: pad hole to hole, NPTH size, inner-layer PTH hole to copper, silkscreen to pad. `layout.drc` refuses a board without the rules file. Every custom rule has a planted-fault test, so a rule that kicad-cli drops fails the tests.
- **Silkscreen to pad at 0.10 mm, not JLC's 0.15 mm.** JLC trims silkscreen that comes closer to a pad, so a narrower gap loses a sliver of outline and does not cause a fab defect. The outliers below 0.10 mm are fixed: the H5VU13U outline is redrawn at 0.15 mm with the pin-1 dot off the pad (F-044), and FL1 gets a project copy of its footprint with the outline pulled back.
- **Copper to edge at 0.4 mm**, JLC's V-cut figure rather than the 0.2 mm for a routed edge. Standard PCBA adds rails (21.6), and JLC chooses how they come off.
- **Mask web 0.13 mm**, the figure for black and white, so the mask colour stays free. J3 gets a project copy of KiCad's U.FL footprint that allows its intended mask bridge; the GND pour is cut away under that opening.
- **R1 moves 0.06 mm left** along the top edge: its outline was 0.05 mm from U1's pin-1 triangle. Its CHG_TS track still ends inside the pad, and its distance to the edge does not change.
- **Stricter than JLC on purpose:** a 0.15 mm copper floor (it also covers JLC's 0.15 mm SMD pad to pad), and vias of at least 0.2 / 0.45 mm (smaller ones cost extra).

## Alternatives

- **Silkscreen to pad at 0.15 mm everywhere.** Every JLC limit would hold exactly. Rejected: it needs project copies of about 45 stock footprints (0402, test pads, JST) and a re-check of their CPL offsets, to save silkscreen JLC trims anyway.
- **Copper to edge at 0.2 mm.** Rejected: the board already passes at 0.4 mm after a zone refill, and the rail cut is JLC's choice.

## Consequences

- Silkscreen line width (0.15 mm) and the 0.25 mm minimum SMD pad are not DRC checks. The pad size has a test; the stock footprints' 0.12 mm lines stay accepted (F-044).
- Two more footprints live in `hw/lib/beacon.pretty` (FL1, J3) and drift from KiCad's library unless updated by hand.

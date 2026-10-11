# 0066 — Tag rev B: a compact layout owned by the board file

Date: 2026-10-08 · Status: Accepted · Amended by [0104](0104-retire-rev-a-layout.md): rev A retired, the netlist is `hw/out/tag-rev-b.net`, Freerouting runs through `just hw-route`, the stack-up maths lives in `layout.py`

## Context

Rev A's layout is generated (ADR 0062, 0064). It works, but it was never optimised:
- the board is 46 × 64 mm, and about a third of it is empty;
- parts are scattered rather than grouped;
- the routing is autorouted, with long diagonal runs;
- the silkscreen is inconsistent.

Giorgio asked for a compact, clean layout, edited live in KiCad (Konnect, over KiCad's IPC API), and for it to be rev B.

The generated pipeline cannot produce that layout. Its checks fail as soon as a part moves by hand: position parity and the layout-input digest (ADR 0064). Its rebuild re-autoroutes, which would lose any hand routing.

## Decision

- **A new board file, `hw/tag/tag-rev-b.kicad_pcb`**, with its own `.kicad_pro`. It starts from rev A's footprints, nets, rules, net classes and planes, with all routing, zones and board graphics removed.
- **From then on the board file is the source of truth** for rev B's placement, routing, zones and silkscreen. `tag_layout.py` and `just hw-layout` stay rev A only, and rev A is unchanged.
- **Edits are made in KiCad:**
  - live through Konnect, or by hand in the editor;
  - with KiCad's own Python on the closed board, only for what the IPC API cannot do: bulk removal, rule areas, the title block, the stack-up and the Specctra session import;
  - never as text edits.
- **Netlist changes** keep coming from SKiDL (`tag.py`).
  - KiCad's *Import Netlist* applies them, with `hw/out/tag-rev-a.net`, matching by reference and without replacing footprints. The netlist is the same circuit for both revisions.
  - Footprints carry their library IDs (`Capacitor_SMD:C_0402_1005Metric`), as the netlist names them. A re-import therefore leaves them alone.
  - "Update PCB from Schematic" stays forbidden: the schematic is generated for reading (ADR 0065).
- **Routing:**
  - by hand: the supplies, the GNSS RF feed and the USB pair;
  - the rest with the pinned Freerouting 2.4.1, offline behind the dead proxy (ADR 0062), then cleaned up by hand.
  - Konnect's own Specctra export handles only two-layer boards without zones, so it is not used.
- **Stack-up:** JLC04161H-7628, entered by hand in KiCad's Board Setup (neither the IPC API nor KiCad's Python can write it) and read back through Konnect against the values below. The order selects JLC04161H-7628 too (procedure 08), and the 0.36 mm RF width is computed from it in `tag_layout.py`. The values:
  - outer copper 35 µm, inner copper 15.2 µm;
  - prepreg 7628, 0.2104 mm, εr 4.4;
  - core εr 4.6, its thickness the remainder to 1.6 mm: 1.0588 mm, counting KiCad's two 0.01 mm solder masks (`tag_layout.py` rounds it to 1.1).
- **Layout targets** (spec 21.9):
  - at most 50 × 50 mm, which likely puts the board in JLCPCB's cheapest 4-layer price tier (`hw/research/2026-10-06-manufacturing.md`, 1.3);
  - single-sided assembly, as Economic PCBA requires;
  - the board-only test pads and solder jumpers go on the bottom, where they cost nothing to assemble.
- **Silkscreen:** the board is too dense for consistent designators, so every designator sits on the fab layer. The silkscreen carries the footprints' outlines and pin-1 marks, the wire-pad and connector labels (the dock's VBUS pad reads `5V`: `VBUS` does not fit between the edge and the TVS), the LED label and, on the bottom, the test-pad and jumper labels and the revision. Text is 1.0 mm high with a 0.15 mm stroke, upright. The bottom carries the Sealambda mark (`sealambda-com/src/assets/logo-mark-sm.svg`), mirrored to read from below, 12 mm high, under the module where no via, pad or other silkscreen lies under it. The rim above the eye is 0.19 mm and the clear ring around the pupil 0.25 mm, against JLCPCB's 0.153 mm silkscreen minimum. The pupil is centred in the eye: at the brand's offset the ring would narrow to 0.16 mm on one side. The board's name is not chosen yet.
- **Checks.** Once rev B's layout is complete, `just hw-check` runs on it too:
  - KiCad DRC with zero errors and zero warnings;
  - netlist parity.
  Position parity and the digest stay rev A only.
- **Commits.** One commit per layout iteration: `layout: <what changed>, area X mm², DRC N`. N counts KiCad DRC errors and warnings, without the schematic-parity check (as in `just hw-check`).

## Consequences

- Rev B cannot be regenerated. A netlist change that adds a part means placing and routing it by hand.
- Whether the first order is rev A or rev B is still Giorgio's call. Rev A's order files and procedure 08 are unchanged.
- Rev B's order files (`just hw-fab`) and its JLC preview come when rev B is ordered. The CPL reads positions from the board file, as for rev A (ADR 0064).
- The firmware pin map is unchanged, because the netlist is the same: `board-rev-a` firmware runs on rev B.

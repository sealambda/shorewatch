# 0062 — PCB layout pipeline: scripted placement, Freerouting, a kept board file, DRC and parity in CI

Date: 2026-10-06 · Status: Superseded by [0104](0104-retire-rev-a-layout.md): rev A's board and pipeline are retired; the Freerouting pin and stack-up maths remain for rev B

## Context

Giorgio asked for the remaining hardware work after ADR 0061, starting with the layout. The netlist is the source of truth (ADR 0061), and a PCB must never drift from it.

Freerouting is the open autorouter KiCad users rely on, but its runs are not guaranteed to be repeatable. It also contacts the internet: its log printed "New version available".

## Decision

- **Placement and rules are code.** `hw/beacon_hw/tag_layout.py` holds:
  - the outline;
  - the stack-up (JLC04161H-7628);
  - JLC-derived rules;
  - the net classes, including the 0.36 mm, 50 Ω RF feed;
  - the placement by part tag;
  - the keepouts;
  - the silkscreen labels.
- **KiCad's own Python builds the board** from a JSON export of the netlist, then:
  - fans out every GND pad to the inner planes with locked vias (amended by ADR 0063: GND to In1, 3V3 to In2);
  - bridges adjacent same-net pins;
  - locks the RF feed;
  - keeps copper off bare holes.
- **Freerouting 2.4.1** (pinned by version and SHA-256) routes:
  - with one thread and fixed passes;
  - with the inner layers marked as power planes;
  - with Java behind a dead local proxy, so no request leaves the machine (ADR 0002: closed licence).
- **The routed board is kept in the repository** (`hw/tag/tag-rev-a.kicad_pcb` and its `.kicad_pro`). `just hw-layout` regenerates it on demand, and a person reviews it before it replaces the old one.
- **`just hw-check` runs on the kept board:**
  - KiCad DRC with zero errors;
  - netlist parity, so every pad carries the netlist's net;
  - the JLC CPL offsets: every assembled part's EasyEDA footprint lands on ours.
- **`just hw-fab` writes the JLCPCB order files.**

## Consequences

- A pin swap for routability goes through `tag.py`, then `just hw-pins`, then `just hw-layout`, never through the PCB editor's net assignments; parity would fail.
- Hand edits in KiCad are possible, but `just hw-layout` overwrites them. Lasting changes belong in `tag_layout.py` or the build scripts.
- Polarity cannot be proven from footprint data where JLC numbers pads differently (the buzzer). JLC's placement preview is a manual step before payment (procedure 08).
- Rev A routing is functional, not optimised. Rev B, after the float test, gets a hand-reviewed placement for the chosen enclosure.

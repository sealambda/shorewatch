# 0064 — Layout freshness: position parity, a layout-input digest, the CPL from the board

Date: 2026-10-06 · Status: Superseded by [0104](0104-retire-rev-a-layout.md): position parity and the digest are retired with rev A; the CPL still comes from the board

## Context

`just hw-check` checked the kept board for DRC and netlist parity (ADR 0062), but nothing tied the board to the rest of `tag_layout.py`:

- **The CPL came from `tag_layout.PLACEMENT`, not from the board.** If the placement was edited and `just hw-layout` was not run:
  - DRC and netlist parity still passed on the old board;
  - the CPL already described the new placement, so JLCPCB would have placed parts where the Gerbers have no pads.
- **Rules, net classes, keepouts and labels could drift the same way.** DRC runs on the rules saved in the board's `.kicad_pro`, not on `tag_layout.RULES`.
- **About 20 silkscreen warnings were accepted.** Among them were overlaps on labels the procedures depend on: the dock pins, the battery's "+" and the jumper names. A misread dock or battery wire is a real fault.
- **JLCPCB's KiCad guide asks for two export options:**
  - silkscreen subtracted from the solder mask;
  - a drill map.
- **The wire pads were connected solidly to two outer pours and the inner plane.** These are the dock, button and motor pads, all soldered by hand.
- **Freerouting thinned some tracks to 0.095 mm.** Its fanout stage escaped crowded pins (the charger's ILIM, the MAX-M10S's RXD, module pad 17) at just above JLCPCB's 0.09 mm minimum, below the 0.127 mm net class.

## Decision

- **Position parity.** Every footprint in the board must sit at its `PLACEMENT` position and rotation; the mounting holes are checked too.
- **A layout-input digest.** `just hw-layout` writes the SHA-256 of the layout input into the board's title block. That input is the netlist connectivity plus everything in `tag_layout.py`, without machine-specific paths. `just hw-check` recomputes it, and a mismatch reads "run `just hw-layout`".
- **The CPL reads positions from the board file**, the same file the Gerbers come from.
- **Zero DRC warnings.**
  - The build places each reference designator itself: it tries positions around the footprint and keeps the first one that is clear of pads, labels, other silkscreen and the board edge.
  - A designator with no room is hidden on the silkscreen. It stays on the fab layer and in the CPL.
- **Gerbers with `--subtract-soldermask` and a Gerber X2 drill map.**
- **Outer pours** use solid connections for SMD pads and thermal relief for through-hole pads.
- **Freerouting runs without its fanout stage and without neckdown** (`--router.fanout.enabled=false`, `--router.automatic_neckdown=false`). The build's own locked fan-out already escapes GND and 3V3, so every track keeps its net-class width. It may run up to 120 passes (was 80). The route cache key includes these settings.

Each new check has a planted-fault test: a footprint moved in a copy of the board fails position parity, and a changed placement fails the digest.

## Consequences

- An edit to `tag_layout.py` cannot reach the order files without a re-layout, which a person then reviews (ADR 0062).
- Pure netlist value changes, such as a resistor value, change the digest too, because the board carries footprint values. A re-layout reuses the cached routes when the DSN is unchanged.
- `just hw-check` fails on any DRC warning, not only errors.

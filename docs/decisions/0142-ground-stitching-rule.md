# 0142 — Ground stitching: 8 mm from a GND via, along the copper

Date: 2026-11-17 · Status: Accepted (Giorgio, 2026-11-17: raise the bound to the stub-resonance one, 8 mm). Amended 2026-12-01: the module keepouts allow vias and pours · Spec 21.8

## Context

Rev B pours ground on both outer layers, but nothing checked how well the pours are tied to ground. A first survey (75 GND vias, straight-line distance) found 136 mm² of F.Cu pour and 320 mm² of B.Cu pour more than 4 mm from any GND via. With 99 vias and the distance measured along the copper, the worst points were still 16 mm away on F.Cu and 25 mm on B.Cu. The diagonal track bundles on B.Cu cut the pour into pockets: about 118 mm² under the RAK4630 hangs on a single via, because the F.Cu keepout under the module forbids vias there. B.Cu's neighbour is the 3V3 plane (In2), so vias are its only tie to ground.

A piece of pour tied to ground at one end is a quarter-wave stub: it resonates at about 75 GHz·mm ÷ (d·√Er), with d the distance from the tie. At Er 4.4, 25 mm resonates near 1.4 GHz, close to GNSS L1 (1575 MHz); there it radiates and couples noise instead of shielding.

## Decision

- **Every point of an outer GND pour lies within `STITCH_MM` = 8 mm of a GND via, measured along the copper.** 8 mm resonates near 4.5 GHz, about 1.8 times BLE's 2.48 GHz, the highest band on the board. Using Er rather than the lower effective permittivity of an outer layer gives the lowest frequency, so the bound errs safe. It is an *initial guess*.
- **The check refills the zones on a copy first** (`kicad-cli pcb drc --refill-zones --save-board`), so it measures what the fab will make, not a stale fill.
- **Only vias count.** A through-hole GND pad also reaches In1, but through thermal spokes, and the board has two of them.
- **No accepted-exceptions list.** Where vias are forbidden (around the bare holes), the pour is stitched around the rim or left out.
- **The module keepouts allow vias and pours.** They forbid tracks and pads only, so the pours under the RAK4630 and the MAX-M10S are stitched from underneath.

## Alternatives

- **4 mm, λ/20 at GNSS L1.** Rev B cannot meet it without rerouting: after 11 more vias, about 40 mm² of copper hemmed in by tracks on both layers is still 5.5–7.6 mm from a via, with no room for one. That copper resonates above 4.7 GHz, clear of every band, so the stricter bound would buy nothing. Rejected.
- **4 mm with an accepted-exceptions list keyed by location.** Keeps the strict number but needs a list maintained against every layout change. Rejected.
- **Straight-line distance to the nearest via.** Simpler, but a sliver between two tracks passes on a via just across the track that it does not touch. Rejected.
- **Vias per area of each pour piece** (say one per 15 mm²). Rejected: it passes a long finger with all its vias at one end.

## Consequences

- Rev B pours ground under both modules on both outer layers, with GND vias under them; TP6 sits in the B.Cu pour. `just hw-check` holds the 8 mm bound.
- `just hw-check` runs the refill, which takes a few seconds more.
- The distance comes from an 8-neighbour walk over a 0.1 mm grid. It overstates a straight run by up to 8%, which errs toward more vias.
- A future band above about 3 GHz (say Wi-Fi at 5 GHz) tightens the bound: it is one constant.

## History

- 2026-11-20: the module keepouts opened to vias and pours (board commit `31b0952`); the two B.Cu no-pour rule areas and TP6's track went. Before, 11 added vias, those two rule areas (under U3, and a 5 mm² sliver) and a track from TP6 brought the worst point from 25.5 mm to 7.6 mm.
- 2026-11-17: proposed at 4 mm (λ/20 at GNSS L1). Raised to 8 mm, the stub-resonance bound, once the board was stitched as far as the routing allows.

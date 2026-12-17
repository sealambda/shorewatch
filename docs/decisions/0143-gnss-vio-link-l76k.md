# 0143 — A 0 Ω link on the GNSS V_IO pin, so the footprint also takes a Quectel L76K

Date: 2026-12-05 · Status: Accepted (Giorgio, 2026-12-05: the link between pins 7 and 8, open for an L76K; "fix everything you can") · Spec 21.4, 21.5

## Context

Rev B's GNSS footprint is u-blox's MAX, fitted with a MAX-M10S. The reference kit runs a Quectel L76K (RAK12501, ADR 0038), an 18-pad module with the same land pattern, and it is the receiver the firmware has been tested with: the M10 path has not run on hardware, and F-073 (the wrong baud rate) was found by reading, not by testing.

The two pinouts differ where it matters in one place. The MAX's pin 7 is V_IO, which rev B tied to GNSS_3V3 beside VCC (pin 8). The L76K's pin 7 is reserved: "These pins must be left floating and cannot be connected to power or GND" (L76K Hardware Design V1.0, Table 4). So an L76K could not be fitted without cutting a track under solder mask, 0.6 mm from the module.

## Decision

- **R20, a 0 Ω 0402, joins pin 7 to GNSS_3V3.** Fitted for a MAX; left out for an L76K, whose pin 7 then floats. It sits where C13 was, 0.6 mm from the pad.
- **C13, the 100 nF on V_IO, is removed** and its reference retired. u-blox draws no capacitor on V_IO (integration manual Fig. 35), C12's 4.7 µF at VCC is 1.5 mm away through the link, and a capacitor left on the L76K's reserved pin would not be floating.
- **The design rule follows:** a supply pin behind a 0 Ω link counts as decoupled by a capacitor on the link's other net (`checks.decoupling`).
- **The supply reaches pin 8 first.** The feed via lands on R20's rail pad, and a short track joins that pad to C12 and pin 8, so VCC is fed whether or not R20 is fitted.
- Everything else already suits both modules (spec 21.5 lists it pin by pin). One rev B image runs both: the firmware finds the receiver at boot (ADR 0038, amended 2026-12-16; before, a `board-rev-b,gnss-l76k` build).

## Alternatives

- **Nothing; cut the track if an L76K is ever wanted.** The track is 0.6 mm long between two pads, under solder mask, and the supply to pin 8 ran through the same copper. Rejected while the board is still unordered.
- **A bridged solder jumper on the bottom,** like JP1–JP3: no BOM line, but every L76K board needs a knife, and C13 would have stayed on the reserved pin.
- **Keep C13 and add R20 elsewhere.** There is no room for a fourth 0402 between the module and the flash without moving the flash.
- **A second footprint for the L76K.** No room on a 42 × 38 mm board.

## Consequences

- BOM: one more basic line (0 Ω, C17168), one placement swapped for another. An L76K build marks R20 and U4 in the BOM, nothing else.
- FL1 passes 1572–1578 MHz: an L76K on rev B receives GPS and QZSS only, and should be configured for GPS alone.
- The L76K asks for 10 µF, 100 nF and 33 pF at VCC; rev B has 4.7 µF. Unverified on hardware.
- An L76K on rev B is untested: the pin-by-pin comparison is from the two data sheets.

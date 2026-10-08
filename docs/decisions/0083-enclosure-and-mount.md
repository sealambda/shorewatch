# 0083 — Enclosure: a screwed shell with an O-ring, three standard openings, the GoPro-style mount, CAD as code

Date: 2026-10-08 · Status: Accepted in part (Giorgio, 2026-10-08): the GoPro-style mount, with no weak link. The rest is Proposed

## Context

Giorgio wants the tag mounted on a helmet or a vest, fully waterproof, and easy to service, debug and modify, from parts sold by many vendors. The end user replaces the battery (ADR 0081), so the enclosure opens and must seal again afterwards. The mount location is still decided at M8.

## Decision

- **Construction.**
  - A lid and a base, held by four M3 ISO 7380 A4 screws into captive A4 M3 nuts in bosses that hang from the base's corners. No inserts, because heat-set inserts do not work in SLA resin, and never brass, which dezincifies in sea water.
  - One EPDM face-seal O-ring, with the screws outside it.
  - No potting and no conformal coating by default (spec 23.2).
- **Three openings, each sealed by a standard part** (spec 23.3):
  - the IPX8 USB-C (ADR 0080);
  - a 12 mm stainless SOS button (E-Switch PV0H240SS), in a recessed well that guards against a strap holding it down;
  - an ePTFE membrane over the buzzer that also equalises pressure.

  The LED shows through a translucent, high-visibility shell.
- **Mount.**
  - The GoPro-style two-prong mount with an M5 thumbscrew, the de-facto standard for board-sports wearables. Every location M8 tests already has an off-the-shelf mount.
  - A tether eyelet.
  - A tag that comes off its mount floats, antenna side up.
- **CAD as code.**
  - Parametric, in `hw/enclosure/` (build123d, pinned), exported to STEP and STL by `just`.
  - Board geometry is read from rev B's board file (ADR 0061).
  - Prototypes are SLA or MJF prints.
- **Targets** (*initial guesses*): IP68 at 2 m for 1 h plus a 1 bar pressure-pot test; at most 85 × 55 × 25 mm and 100 g. The first model is 95.8 × 57.5 × 26 mm and about 108 g, and floats lid up (spec 23.12). The button's 18 mm depth sets the height.

## Consequences

- Each [HW] check in spec 23.9 becomes a procedure once the first prints exist.
- The form factor waits for M8: a flat or an upright tag, and the orientation of the mount's fingers relative to the LoRa antenna.
- No weak link in the mount (Giorgio, 2026-10-08). The tag is as flat as it can be, and a GoPro has none either.
- The rev B solder pads for the USB-C leads, the button and the motor are the remaining soldered joints. Rev C may replace them with JST-SH connectors.

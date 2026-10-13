# 0083 — Enclosure: a screwed shell with an O-ring, three standard openings, a 1/4"-20 camera socket, CAD as code

Date: 2026-10-08, amended 2026-10-13 · Status: Accepted in part: no weak link (Giorgio, 2026-10-08); a captive A4 1/4"-20 nut outside the O-ring, a rope loop, an arm strap if possible, the loops on the sides and a flat shell with no bumps, a little thicker if need be (Giorgio, 2026-10-13). The rest, the plinth, the nut pocket and the strap bars' geometry included, is Proposed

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
- **Mount** (spec 23.8).
  - A flat tag with nothing hanging below it. A 7 mm plinth lifts everything but the cell, and the band it frees over the floor holds the attachment points.
  - A camera-style 1/4"-20 socket, flush in the bottom: a captive A4 hex nut, outside the seal. It drops in through a hex opening beside the socket and slides over a detent onto a 2 mm shelf, so a screw pulls it against resin, never out of its pocket. The pilot and production cast a 316 insert in instead. Housings keep it 2 mm from the sealed cavity.
  - A strap bar at the bottom edge of each long side, for a 25 mm arm strap round the forearm or a lark's-headed rope loop.
  - A tag that comes off its mount floats lid up, also with a GoPro adapter chain left on the socket. A flat tag also has a stable lid-down attitude, which the float test checks (spec 23.8).
- **CAD as code.**
  - Parametric, in `hw/enclosure/` (build123d, pinned), exported to STEP and STL by `just`.
  - Board geometry is read from rev B's board file (ADR 0061).
  - Prototypes are SLA or MJF prints.
- **Targets** (*initial guesses*): IP68 at 2 m for 1 h plus a 1 bar pressure-pot test; at most 85 × 55 × 25 mm and 100 g. The first model is 95.8 × 57.5 × 26 mm and about 108 g, and floats lid up (spec 23.12). The button's 18 mm depth sets the height.

## Consequences

- Each [HW] check in spec 23.9 becomes a procedure once the first prints exist.
- The form factor waits for M8: a flat or an upright tag. The socket lets the tag sit at any angle on its mount, so the LoRa antenna's orientation is chosen per mount.
- One screw does not stop rotation. Friction holds the tag, as on a camera, and the rope loop is the backup. A mount that must hold the attitude (a dinghy hull) needs a keyed plate or a second fixing.
- No weak link in the mount (Giorgio, 2026-10-08). The tag is as flat as it can be, and a camera has none either.
- The rev B solder pads for the USB-C leads, the button and the motor are the remaining soldered joints. Rev C may replace them with JST-SH connectors.

## History

- 2026-10-08: accepted with the GoPro-style two-prong mount (2 × 3.0 mm fingers, a 3.3 mm gap, an M5 thumbscrew, the axis 9.5 mm below the base) and a 6 mm tether lug.
- 2026-10-13: Giorgio replaced it with a 1/4"-20 socket on a captive A4 nut, so the tag fits camera mounts as well as GoPro ones (through a 1/4"-to-GoPro adapter), and asked for a rope loop and an arm strap. A first draft hung the socket in a 10.8 mm block under the base, with a strap tunnel through it and a deeper tether lug. Giorgio rejected the bumps: the tag stays flat and grows 7 mm instead, which also raises the reserve buoyancy from 20 % to 32 %. The cost is a stable lid-down attitude, which the fingers and the block had prevented. The nut first went in through a 41 mm channel from the −x end face. It became a 13.8 mm drop-and-slide pocket in the bottom face: a shorter crevice that drains, a clean end face, and a detent that keeps the nut captive.

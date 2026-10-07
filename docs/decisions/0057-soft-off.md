# 0057 — Soft off instead of a hard power switch

Date: 2026-10-06 · Status: Accepted (Giorgio, 2026-10-06)

## Context

Spec 10.1 said "a hard power switch handles off". A sealed IP67 tag has no switch. The alternatives:
- a magnetic reed or Hall switch with a storage magnet. Other magnets, such as kite-harness quick releases and the dock's own magnetic connector, could switch it off on the water;
- the charger's ship mode, entered with a long button press. That conflicts with the 3 s SOS hold.

## Decision

- **Off is soft:**
  - the nRF52840 in System OFF;
  - the rev A 3V3 rail switched off, so the SX1262, GNSS and sensors are unpowered with their pins disconnected;
  - wake on a 3 s button hold or on docking.
- **Turning off is only possible while docked**, by a console command or the dock software. A tag on the water cannot be switched off by accident.
- **No extra parts.**

## Consequences

- The off-state current is estimated at 10–20 µA: nRF System OFF, LDO and charger leakage. It is measured in M6. A year off costs roughly 90–180 mAh, well within a LiPo's own self-discharge. (ADR 0059 removed a 15 µA drain into the charger's EN1; the estimate is now about 5–10 µA.)
- The firmware must disconnect every pin that drives an unpowered part before System OFF.
- Shipping rules for lithium batteries in equipment ask for protection against accidental activation. Off-unless-docked plus a button hold provides that; confirm when shipping.

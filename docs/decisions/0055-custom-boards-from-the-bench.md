# 0055 — Custom boards from the bench: rev A replaces the WisBlock tags

Date: 2026-10-06 · Status: Accepted (Giorgio, 2026-10-06); ADR 0139 leaves the barometer and the LIS2DH12 off rev B, with one LSM6DSVETR IMU

## Context

Giorgio, 2026-10-06:
- "custom PCB is a goal";
- the WisBlock route "doesn't make much sense", since custom PCBs are needed anyway;
- keep costs as low as possible.

Spec 2 listed a custom PCB as a v0 non-goal, and ADR 0054 planned a WisBlock bench with one evaluation tag to inform a later board.

JLCPCB's Economic PCBA assembles one BOM per order. Its fixed costs per order are about $65–80: setup, stencil, PCB, shipping and Swiss clearance. On top come $3.07 per unique extended part. See `hw/research/2026-10-06-manufacturing.md`.

## Decision

- **Custom boards are a v0 goal** (spec 2, goal 6). Spec section 21 describes them.
- **Rev A is the bench board.** It replaces the WisBlock standard and evaluation tags.
- **Every rev A board carries the evaluation parts** (IMU, barometer, vibration driver). Fitting them costs about $4.40 per board plus about $6 per order. A second BOM variant costs a second order, so one fully fitted BOM is cheaper below about 15 boards.
- **Five rev A boards** for the bench and the M8 field days. The outline is provisional; rev B follows the float test.
- **One WisBlock reference kit** (RAK4631 + RAK19007). Firmware bring-up starts on known-good hardware while rev A is made, and the kit then becomes the station modem.

## Consequences

- ADR 0054's builds are superseded: the growth parts are on the board.
- ADR 0032's slot plan applies only to the reference kit, which needs no sensors as a modem.
- Spec 17 M6 now includes layout, the order and the rev A firmware port. Spec 18 lists the new bench.
- The WisBlock firmware stays buildable for the reference kit (`rak4631.rs`); rev A pins are in `tag_rev_a.rs`.

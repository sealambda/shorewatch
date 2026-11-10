# 0139 — One IMU, the LSM6DSVETR, and no barometer on rev B

Date: 2026-11-10 · Status: Accepted (Giorgio, 2026-11-10) · Spec 21.1, 21.4, 21.6, 24.2 · Amends [0119](0119-one-board-variants-and-capabilities.md), builds on [0055](0055-custom-boards-from-the-bench.md)

## Context

Rev B carried three motion and pressure parts: a LIS2DH12 accelerometer for the impact interrupt (register compatible with the WisBlock's LIS3DH), an LSM6DSV32X IMU (±32 g plus gyroscope) and an SPA06-003 barometer, the last two as evaluation parts (ADR 0055).

- JLCPCB lists the LSM6DSV32XTR (C22461202) as "Standard Only". It was the only part on the BOM that Economic PCBA refuses.
- An accelerometer with a gyroscope is wanted on every tag: for the session log (jumps, jibes, ADR 0050) and for capsize. A second, accelerometer-only part duplicates it.
- The barometer's only safety use was the `submersion` detector (ADR 0119). A tag that stays under water sends nothing, and the station already alarms on silence (lost contact). A tag that surfaces between waves leaks frames that keep resetting that clock, but the stop timer still catches it, only later. A vent-coupled barometer might not see 10 cm of water at all, and a sealed sensor would need a fourth enclosure opening, which is not worth it. Jump height comes from IMU airtime (h = g·t²/8), not pressure.

## Decision

- **One IMU: ST LSM6DSVETR** (C41785564, "Economic and Standard" at JLCPCB, LGA-14 2.5 × 3 mm). It has the LSM6DSV32X's package, pinout, I²C address (0x6A with SA0 low) and `WHO_AM_I` (0x70), so the footprint and its routing stay. Its range is ±16 g instead of ±32 g. The impact threshold is 6–8 g; only a logged crash peak above 16 g clips.
- **The impact interrupt moves to the IMU** on rev B: the wake-up function on INT1 (P0.21, the WisBlock's pin too), latched, at ≥ `G_impact` on any axis with gravity included (`USR_OFF_ON_WU`), as the LIS3DH plan does (`fw_board::lsm6dsv`). The WisBlock build keeps the LIS3DH.
- **The LIS2DH12 and the SPA06-003 are not fitted on rev B,** nor their capacitors and the barometer's SDO pull-up. Their footprints stay, so the layout, the net names and the references do not change before the order; their pads carry no paste. Rev C removes the footprints.
- **No submersion sensing.** The `submersion` detector, the barometer dip test (23.9 check 10) and the sealed-sensor option for rev C are dropped. The on-air alert reason 4 (`submersion`) stays reserved, so no frame changes.

## Alternatives

- **Keep the LIS2DH12 for the impact interrupt.** Its firmware already works, and it draws less in normal mode at 100 Hz. Rejected: two parts doing one job, one more extended part and footprint, and the LSM6DSV's current is small next to the GNSS's 11.8 mA. Procedure 06 measures it.
- **Keep the LSM6DSV32X for its ±32 g range.** Rejected: it forces Standard PCBA, and the impact rule needs 6–8 g.
- **Delete the unfitted parts from the netlist now.** SKiDL would renumber every later part and Import Netlist would scramble the placed board (spec 21.9). Not fitting them gets the same BOM.

## Consequences

- The BOM drops two extended parts (14 to 12). Economic PCBA no longer refuses any part; the MAX-M10S's reflow limit still decides Economic against Standard (21.6), separately.
- **Open: the LSM6DSVETR's own datasheet.** ST's LSM6DSV datasheet (DS13476 Rev 5) lists only the order code LSM6DSVTR, and LCSC attaches no datasheet to C41785564. Pins, registers and limits are taken from DS13476; procedure 07's `WHO_AM_I` line is the hardware check, and the 21.10 validation records it as an open finding.
- The capability set loses `pressure`.
- Spec 10.1, 17 (M8, M9), 18, 20.5, 21, 23, 24, 25 (I16) and procedures 00, 06, 07 and 09.

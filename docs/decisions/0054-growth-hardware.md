# 0054 — Growth hardware: log flash, BLE antenna, sealed connector and an evaluation tag

Date: 2026-10-05 · Status: Accepted (Giorgio, 2026-10-05). The WisBlock builds are superseded by ADR 0055: the growth parts are on the rev A board. The magnetic connector is superseded by ADR 0080: a sealed USB-C. The barometer is dropped by ADR 0139.

## Context

Giorgio, 2026-10-05: add the cheap hardware that lets the platform grow (spec 20), without implementing anything now.

The tag's RAK19007 has four sensor slots (ADR 0032):

- A holds the RAK1904, C the RAK12500 and D the RAK18001.
- B is empty, because its IO is WB_IO2, the 3V3_S switch.

v0 firmware is written for this board and for the LIS3DH.

## Decision

**Standard tag build.** This covers the bench tags, and the pilot unless M6–M8 shows otherwise. It adds three parts, all idle in v0 firmware:

- **RAK15001** 2 MB SPI NOR flash in slot B, for session logs (ADR 0050).
  - Per its datasheet it connects only VDD (the always-on 3V3), GND and the SPI pins, which are the same on every slot. WB_IO2 is not involved.
  - Standby current is below 5 µA.
- **A 2.4 GHz BLE antenna** on the RAK4631's BLE connector (ADR 0052).
- **A sealed magnetic 4-pin connector** (VBUS, D+, D−, GND) through the enclosure, wired to the base board's USB.
  - It handles charging, provisioning, updates and session upload without opening the box.
  - Tags dock in a rack, which is a powered USB hub on the station.

**Evaluation tag.** One bench tag holds the parts that do not fit the RAK19007, to inform a later custom board:

- a RAK19001 base board (six sensor slots, 60 × 67 mm);
- a RAK12033 6-axis IMU (IIM-42652, ±16 g plus gyroscope), for jumps, rotations and crash classification;
- a RAK1902 barometer (LPS22HB) behind an ePTFE vent membrane, for jump height and to test whether a submerged tag is detectable (each 10 cm of water adds about 10 hPa);
- a coin vibration motor with a transistor driver, to compare with the buzzer in wind (spec 7.5);
- a RAK15001, GNSS, buzzer, button, the connector and both antennas.

The evaluation tag needs its own slot plan and drivers once its firmware is written. Nothing is implemented now.

**Station additions** (M8, optional): the dock hub, plus a pressure sensor and a lightning sensor on the Pi's I2C (spec 20.6).

## Consequences

- **Slot B is now used** (ADR 0032 amended).
  - The WisBlock SPI pins are P0.03, P0.26, P0.29 and P0.30 (RAK BSP `variant.h`), and v0 firmware uses none of them.
  - Hardware fact H9 (`docs/procedures/00-hardware-facts.md`) checks that idle current does not change while CS floats.
- **The RAK12033 is not a drop-in replacement for the RAK1904.** The LIS3DH register plan in `fw-board` and the impact thresholds would have to be redone, so the IMU waits on the evaluation tag.
- **The RAK19001 is the fallback.** Moving the standard build to it, so every tag carries every part, means a new slot plan, new pin facts and firmware rework. It is the fallback if the evaluation tag shows that the IMU or barometer is needed on every tag before a custom board exists.
- **Cost.** Bench hardware rises from about €230–260 to about €400–440 (spec 18).

# 0035 — The firmware sets the nRF52840 REG0 output to 3.3 V

Date: 2026-10-06 · Status: Accepted. Unverified on hardware until procedure 01 runs.

## Context

The RAK4631 runs the nRF52840 in high-voltage mode:

- the battery feeds VDDH (module pad VBAT_NRF);
- VDD_NRF is left open, so the REG0 regulator makes VDD (RAK4630 datasheet, quick start "High Voltage Mode ... the default setting on the RAK4631").

REG0's output voltage is UICR.REGOUT0, and an erased UICR selects 1.8 V (nRF52840 Product Specification, UICR). The factory bootloader programs 3.3 V. Procedure 01 erases the whole chip, UICR included, and neither firmware wrote REGOUT0. The first boot after the erase would therefore run VDD, and every GPIO, at 1.8 V, while these sit at 3.3 V:

- the SX1262 I/O supply (VBAT_IO_SX, on the base board's 3.3 V rail);
- the WisBlock sensors;
- the I2C pull-ups.

GPIO inputs tolerate VDD + 0.3 V.

The custom board (section 21) uses the same supply arrangement, so the fix applies there too.

## Decision

- Both firmwares set `config.dcdc.reg0_voltage = Some(Reg0Voltage::_3V3)`. embassy-nrf writes UICR.REGOUT0 on the first boot after an erase, then resets once.
- The fact is recorded in `fw_board::rak4631::REG0_VDD_MV`, with its sources.
- Procedure 01 says the first log line appears twice after the erase.

## Consequences

- The window at 1.8 V is the few microseconds between reset and the UICR write. Every pin is an input then, and the pull-ups' current into the clamp diodes is below 1 mA.
- If UICR already holds a different REGOUT0 value, embassy-nrf logs a warning and leaves it. Erasing UICR (procedure 01, step 3) clears it.
- While reviewing the module, a wrong comment was found: `rak4631.rs` called the battery divider "on-core". It is on the RAK19007 (1 MΩ over 1.5 MΩ, nominal ×1.667). The comment is corrected; the empirical 1.73 factor is unchanged and stays H3.
- Hardware fact H6 is updated: RAK's module schematic shows the REG1 inductor, so procedure 06 measures before and after enabling REG1.

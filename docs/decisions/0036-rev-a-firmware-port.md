# 0036 — Rev A firmware port: board features, the M10 over UART, soft off

Date: 2026-10-06 · Status: Accepted. Unverified on hardware until procedure 07 runs. Amended by [0105](0105-firmware-names-rev-b.md): the board is named rev B (`board-rev-b`, `fw_board::tag_rev_b`). Amended 2026-12-01: the MAX-M10S UART runs at 9600 baud.

## Context

Rev A (spec 21) changes what the tag firmware talks to: GNSS, battery, buzzer, an enabled 3V3 rail and soft off (ADR 0056, 0057). The WisBlock build must keep working: it is the reference kit and the station modem's sibling.

## Decision

- **Board features in `fw-tag`.** `board-wisblock` is the default; `board-rev-a` is selected with `--no-default-features`. Choosing both or neither is a `compile_error!`. `just fw-build` builds the modem and both tags.
- **GNSS on rev A.** MAX-M10S on UARTE0 through embassy-nrf's `BufferedUarte`, at the module's power-up rate of 9600 baud (MAX-M10S data sheet, Table 20), so a cold receiver always answers.
  - Configuration uses two CFG-VALSET messages to the RAM and BBR layers, each waiting for its ACK:
    - port and rate: UBX only, NAV-PVT every solution, 1 Hz;
    - signals: GPS, Galileo, QZSS and SBAS; no BeiDou or GLONASS, because the patch is L1 only.
  - `beacon_core::ubx` gains the encoder. Every key ID comes from UBX-21035062 R03. Every value's width is checked against the key's size bits, so a wrong key or type fails before sending.
- **Rev A start-up order.**
  1. `embassy_nrf::init` writes REGOUT0 (ADR 0035).
  2. The firmware reads and clears RESETREAS.
  3. A wake by the button must be held 3 s or the tag returns to soft off.
  4. The 3V3 rail is enabled, held by a task for the program's life.
  5. Everything else starts.
- **Soft off** (`off` on the USB console, rev A only):
  - every GPIO is disconnected through the PAC (embassy-nrf `unstable-pac`), so nothing back-powers the unpowered rail;
  - the SOS pin gets a pull-up and SENSE low;
  - then System OFF.

  RESETREAS `OFF` (GPIO DETECT) and `VBUS` (VBUS rising) report the wake (nRF52840 register definitions).
- **The wake press never reaches the classifier.** `fw_board::button::WakeGate` holds back samples until the first release; it is host-tested.
- **Other changes.** Battery from the SAADC VDDH/5 input (gain 1/2). Buzzer on P0.04 at 2.7 kHz. Accelerometer at 0x19. Charger CHG and PGOOD logged.
- **Boot self-test.** WHO_AM_I and ID registers from the data sheets, plus the flash RDID. The flash is then parked in deep power-down (B9h, 0.3 µA), with its inputs held at the rails: the 0.3 µA assumes no input floats (spec 21.7).

## Consequences

- `unstable-pac` ties `fw-tag` to embassy-nrf's PAC version; upgrading embassy-nrf may need small changes in `power.rs`.
- The self-test checks the flash's RDID answer, 85 60 16 (P25Q32SH Datasheet, p. 80).
- Firmware for the IMU, the barometer and the session log stays out of v0 (spec 20).

## History

- 2026-12-01: the MAX-M10S UART at 9600 baud, and the flash ID checked (datasheet review before the rev B order). Before, the UART ran at 38400, the M10 firmware's default from the interface description, which the MAX-M10S module does not use; and the self-test only checked that the flash answered, because the document on file for it was a migration note without the ID.

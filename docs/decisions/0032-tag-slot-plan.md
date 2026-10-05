# 0032 — Tag slot plan and SOS button pin

Date: 2026-10-03 · Status: Proposed. Giorgio to confirm on the assembled tag (`docs/procedures/00-hardware-facts.md`).

## Context

The RAK19007 has four sensor slots, A to D. Each module's interrupt or drive pin depends on the slot it sits in. Of the modules the tag needs:

- RAK12500 works in slot A (UART + I2C) or slot C (I2C only), per its datasheet.
- RAK1904 routes INT1 to WB_IO1/2/3/5 for slots A/B/C/D.
- RAK18001 drives the buzzer from IO1/2/3/5 for slots A/B/C/D.
- WB_IO2 also switches the 3V3_S rail, so slot B's IO is unusable when 3V3_S is in use.

## Decision

| Slot | Module | Signal |
| --- | --- | --- |
| A | RAK1904 | INT1 → WB_IO1 = P0.17 |
| C | RAK12500 (I2C) | Powered from 3V3_S (WB_IO2 = P1.02) |
| D | RAK18001 | WB_IO5 = P0.09 |
| J11 `AIN1` | External IP67 button to GND | P0.31, pull-up, active low |

- Slot B stays empty because its IO is WB_IO2, the 3V3_S switch. (Amended 2026-10-05: ADR 0054 puts a RAK15001 flash in slot B. It uses only the SPI pins and the always-on 3V3, not WB_IO2.)
- P0.09 is an NFC pin. The tag firmware enables embassy-nrf `nfc-pins-as-gpio`, which writes UICR.NFCPINS at boot.
- The button sits on the J11 analog header because WB_IO1/3/5 are taken by the modules above. Its exact position on the header is to be confirmed.

## Consequences

Moving a module to another slot means changing one pin in `fw-tag/src/main.rs` and the matching constant in `fw_board::rak4631`.

# 0125 — Docked tags stay awake: the firmware watches the charge, runs a dock self-test, and turns off when lifted from the dock

Date: 2026-10-15 · Status: Proposed (Giorgio asked, 2026-10-15: "why can't we decide that the device stays on while charging? It could be a chance to also let it run self tests") · Builds on [0057](0057-soft-off.md) and [0124](0124-rev-b-validation-fixes.md)

## Context

- The BQ24073's TS window lets charging run to about 51 °C nominal (47–56 °C), and the cell is rated to 45 °C (validation F-005).
- ADR 0124 gives the firmware CE on P0.09, so it can stop the charge. A tag in System OFF cannot, though. Today the dock software turns tags off at the end of the day while they are still docked, so most charging happens in System OFF.
- Spec 10 already wakes a soft-off tag when it is docked (VBUS). Only the end-of-day `off` sends it back to System OFF on the dock.

## Decision (proposed)

- **On the dock, the tag stays in System ON.** It is powered from USB through the charger's power path, so this costs the cell nothing.
  - The radios and GNSS are off, and the console and USB DFU are available.
  - It runs no session behaviour, as today on a VBUS wake.
- **`off` while docked arms soft off; it does not enter it.** The tag enters System OFF when VBUS goes away: when it is lifted from the dock, or the dock loses power.
  - A tag that stays docked overnight stays awake and supervises its charge.
  - Undocked, nothing changes: `off` is still reachable only over USB (spec 10).
- **The firmware supervises the charge.**
  - Every `charge_check_s` (10 s, initial guess) it reads a temperature: the SPA06's or the LSM6DSV32X's, both on the board near the cell. Either part's absence (ADR 0119) falls back to the other, then to the nRF's die temperature.
  - It drives CE high above `charge_t_max` (45 °C) and below `charge_t_min` (0 °C), and releases CE with 3 °C of hysteresis. All three are parameters (CLAUDE.md).
  - It logs CHG and PGOOD transitions.
  - A firmware fault or reset leaves CE to its pull-down (charging enabled), so the charger's own TS window remains the hardware backstop.
- **Dock self-test.** Once per docking, after the boot self-test (spec 21.7), the tag:
  - identifies every part, reads the flash's ID, and does a write-read-erase of one reserved flash sector;
  - checks that CHG and PGOOD are plausible for USB present;
  - checks REGOUT0 and VDD;
  - reads the battery through VDDH/5. On USB that reads VSYS, so it reads the cell only with CE high.

  It does not sound the buzzer or run the motor on the dock, and it does not need GNSS sky view. The result is a `selftest` line on the console and a field in the dock software's status, so a failing tag is set aside before the next session.

## Alternatives

- **Turn off on the dock, as today, and rely on the TS window.** That accepts charging up to about 51 °C in a sealed shell. Rejected if this is accepted.
- **Turn off on the dock once the charge completes** (CHG goes high). The tag then sleeps on the dock, but a cell that cools and the charger restarting its cycle are then unsupervised. Rejected for simplicity: one rule, "awake while docked".
- **A charger with I2C-programmable thermal limits** (rev C). It moves the limit into hardware and is worth weighing for rev C. It does not replace the dock self-test.

## Consequences

- Spec 10 (soft off, `off`, the power targets: none on the cell while docked), spec 7 (a dock wake), spec 21.7 (CE, UICR.NFCPINS set to GPIO for P0.09) and spec 14 (the dock status shows the self-test), once accepted.
- Firmware: a `dock` task (charge supervision, self-test) in `fw-tag`, behind `board-rev-b`.
- The modem role (ADR 0121) is unaffected: it has no cell.

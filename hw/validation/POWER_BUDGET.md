# Power budget (PCB_VALIDATION_PLAN 2)

Typical datasheet values unless marked. PDF page numbers are the file's own pages in `datasheets/`. The 3V3 rail comes from a linear regulator (RT9080) and REG0 inside the nRF52840 is linear too (spec 21.4), so battery current ≈ the sum of the load currents.

## Per part and state

| Part | State | Current | Source |
| --- | --- | --- | --- |
| SX1262 (in U3) | TX +22 dBm, 868 MHz | 118 mA | `sx1262.pdf` Table 3-6, p. 17 |
| | RX LoRa 125 kHz, boosted, DC-DC | 5.3 mA | Table 3-5, p. 16 |
| | RX LoRa 125 kHz, boosted, LDO | 10.1 mA | Table 3-5, p. 16 |
| | Sleep, config retained | 0.6 µA | Table 3-5, p. 16 |
| | TCXO (inside the module) | not published by RAK; spec 10 budgets RX + TCXO at 5–7 mA | UNVERIFIED |
| MAX-M10S (U4) | Acquisition, GPS+GAL, VCC + V_IO at 3.0 V | 10 + 2.2 = 12.2 mA | `max-m10s.pdf` Table 15, p. 12 |
| | Tracking, continuous, GPS+GAL | 8 + 2.2 = 10.2 mA | Table 15, p. 12 |
| | Inrush at start-up | up to 100 mA | p. 12, note under Table 16 |
| | Hardware backup on V_BCKP (switch off, 3V3 on) | 28 µA | Table 17, p. 12 |
| nRF52840 (in U3) | CPU from flash, LDO | 6.3 mA | `nrf52840-ps.pdf` I_CPU1, PDF p. 78 |
| | BLE TX +8 dBm (LDO-equivalent ~16 mA) | 16.4 mA | I_RADIO_TX0, PDF p. 78 |
| | System ON idle, RAM on, RTC | 3.2 µA | I_ON_RAMON_RTC, PDF p. 76 |
| | System OFF, VDDH 5 V, REG0 | 0.95 µA | I_OFF_RAMOFF_RESET_5V, PDF p. 76 |
| | USB active (from VDDH, high-voltage mode) | 7.5 mA | I_USB,ACTIVE,VDDH, PDF p. 79 |
| RT9080 (U2) | Ground current, no load / shutdown | 2 µA / 0.1 µA (0.5 max) | `rt9080.pdf` p. 1, p. 4 (review/power.md 3.7) |
| BQ24073 (U1) | Sleep current into BAT, no input | 4.3 µA (6.5 max) | `bq24073.pdf` I_BAT(PDWN), PDF p. 12 |
| Buzzer BZ1 | Sounding, 2.7 kHz half duty | ≤ 100 mA rated at 3.6 V | `mlt-8540h.pdf` p. 2 (review/io-connectors.md 2.2) |
| Motor (LCM1027A, ADR 0083 candidate) | Running / start | 80 mA / 120 mA max | `lcm1027a2445f.pdf` p. 1 (review/io-connectors.md 3.1) |
| Status LED D5 | On | 0.5–1.7 mA | review/io-connectors.md 4.1 |
| Sensors U5–U7, flash U8 | Session (accel at ODR, others idle) / flash deep power-down | < 0.1 mA / 0.3 µA (5 µA max) | review/sensors-flash.md |

## Peak simultaneous current

| Rail | Worst case at the same instant | Total | Supply limit | Status |
| --- | --- | --- | --- | --- |
| 3V3 (RT9080) | SX1262 TX 118 + GNSS inrush 100 + motor start 120 + flash active ~5 + sensors and LED ~3 | ≈ 346 mA | RT9080 600 mA rated, current limit ≥ 610 mA | PASS. Dropout: at 346 mA the LDO needs VSYS ≥ about 3.5 V (0.31 V typ at 600 mA, scaled; review/power.md F13) |
| VSYS (BQ24073 OUT) | 3V3 346 + nRF CPU and BLE ~25 + buzzer 100 (rated) | ≈ 470 mA | USB500 input plus the battery through the power path; cell PCM typically ≥ 2 A | PASS |
| VSYS, buzzer stuck on (fault) | coil at DC | + 158–346 mA | | See review/io-connectors.md F5 |

## Session average (spec 10 target ≤ 46 mA)

| Contributor | Average |
| --- | --- |
| GNSS tracking, continuous | 10.2 mA |
| SX1262 continuous RX, boosted, DC-DC | 5.3 mA |
| TCXO | ≈ 1.5 mA (assumed; inside spec 10's 5–7 mA RX budget) |
| SX1262 TX: +22 dBm, ~56 ms airtime (SF7, BW125, ~20 B) every 15 s | 118 mA × 0.37 % ≈ 0.44 mA |
| nRF52840: mostly sleeping, UARTE RX keeps HFCLK up, periodic processing | ≈ 1.5 mA (assumed) |
| Sensors, flash parked, LDO and charger quiescent | ≈ 0.1 mA |
| **Total** | **≈ 19 mA** |

That gives about 52 h on 1000 mAh (about 42 h at 80 % usable), within the spec 10 target with margin. If the firmware runs the SX1262 in LDO mode, RX rises to 10.1 mA and the total to about 24 mA. Whether the RAK4630's DC-DC inductor for the SX1262 is fitted is in review/u3-rak4630.md.

## Soft off (spec 10, ADR 0057: estimate 5–10 µA)

| Contributor | Current |
| --- | --- |
| nRF52840 System OFF, high-voltage mode | 0.95 µA |
| BQ24073 sleep current into BAT | 4.3 µA (6.5 max at 85 °C) |
| RT9080 shut down | 0.1 µA (0.5 max) |
| Everything on 3V3 | 0 (rail off) |
| **Total** | **≈ 5.4 µA typ, ≤ 8 µA** |

PASS against the estimate. A year off costs about 47–70 mAh.

## Leakage paths checked

- No battery divider: VDDH/5 inside the nRF (spec 21.4).
- R5 1 MΩ on the LDO enable, R7 1 MΩ GNSS gate pull-up, R13 100 kΩ SDO strap, R15/R16 100 kΩ gate pull-downs: each carries current only while its rail or pin is driven high. Rails are off in soft off.
- I2C pull-ups go to 3V3, which is off in soft off.
- LED: off unless driven.

## For the web calculators (human task)

- **Nordic Online Power Profiler (nRF52840):** VDDH 3.7 V, REG0 3.3 V, REG1 LDO (DC-DC off unless firmware enables it), HFXO; BLE off in session; UARTE0 RX continuous at 9600/38400 baud; RTC running; SAADC one sample every 60 s; System OFF in soft off.
- **Semtech LoRa calculator (SX1262):** 869.525 MHz, SF7, BW 125 kHz, CR 4/5, explicit header, CRC on, preamble 8, payload as spec 6 frames (20–24 B), +22 dBm, VBAT 3.3 V, DC-DC regulator, RX boosted; one TX every 15 s (5 s in ALERT/SOS).

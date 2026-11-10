# Rev B block diagram (PCB_VALIDATION_PLAN 2)

From `out/pinmap.csv` (KiCad's export of the generated schematic) and spec 21.4.

## Power

```mermaid
flowchart LR
  DOCK["Dock pads J1<br/>VBUS, D−, D+, GND"] --> TVS["D1 SMF5.0A TVS"]
  TVS --> CHG["U1 BQ24073<br/>IN → OUT (VSYS), BAT"]
  TVS -->|"10 Ω + 100 nF"| NRFVBUS["U3 RAK4630 VBUS<br/>(USB detect)"]
  TVS -->|"100 kΩ"| EN1["U1 EN1 (USB500)"]
  CELL["LiPo + PCM<br/>J2 JST-PH"] --> JP1["JP1"] --> Q1["Q1 AO3401A<br/>reverse polarity"] --> VBAT["VBAT"] --> CHG
  CHG --> VSYS["VSYS 3.0–4.4 V"]
  VSYS --> VDDH["U3 VBAT_NRF (VDDH)<br/>REG0 → VDD_NRF 3.3 V"]
  VSYS --> BUZ["BZ1 buzzer via Q3"]
  VSYS --> LDO["U2 RT9080 3.3 V<br/>EN = P0.20"] --> JP2["JP2"] --> V33["3V3"]
  V33 --> SX["U3 SX1262 supply (3V3 pads)"]
  V33 --> SENS["U6 LSM6DSVETR, U8 P25Q32SH<br/>(U5, U7 not fitted, ADR 0139)"]
  V33 --> BCKP["U4 V_BCKP"]
  V33 --> MOT["Motor J5 via Q4"]
  V33 --> SS["Q2 AO3401A soft start<br/>gate = P1.02"] --> JP3["JP3"] --> G33["GNSS_3V3 → U4 VCC, V_IO"]
```

## Signals

```mermaid
flowchart LR
  NRF["U3 RAK4630<br/>nRF52840 + SX1262 (internal SPI)"]
  NRF <-->|"UART P0.15 RX / P0.16 TX (1 kΩ)"| GNSS["U4 MAX-M10S"]
  NRF -->|"EXTINT P0.05, power P1.02"| GNSS
  GNSS -->|"RF_IN"| UFL["J3 U.FL → patch antenna"]
  NRF <-->|"I2C P0.13/P0.14, 4.7 kΩ"| I2C["U5 0x19, U6 0x6A, U7 0x77"]
  I2C -->|"INT P0.17, P1.01, P0.21, P0.19"| NRF
  NRF <-->|"QSPI P0.26 CS, P0.03 SCK, IO0–3"| FLASH["U8 P25Q32SH"]
  SOS["SOS button J4 → D6 ESD → 1 kΩ"] --> NRF
  NRF -->|"PWM P0.04"| Q3["Q3 → BZ1"]
  NRF -->|"P1.04"| Q4["Q4 → motor J5"]
  NRF -->|"P1.03, active low"| LED["D5 status LED"]
  CHGS["U1 CHG, PGOOD"] -->|"P0.24, P0.25"| NRF
  DOCKD["J1 D+/D− → D2 ESD"] <-->|"USB FS"| NRF
  SWD["J6 Tag-Connect TC2030<br/>SWDIO, SWCLK, RESET P0.18, VDD_NRF"] <--> NRF
  NRF -.->|"IPEX pigtails"| ANT["LoRa dipole, BLE antenna"]
```

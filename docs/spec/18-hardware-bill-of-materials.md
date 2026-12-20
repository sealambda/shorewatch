## 18. Hardware bill of materials

The M6 bench is about €650–750: five assembled tags with their off-board parts, a WisBlock reference kit and tools. The enclosure prototypes and a NanoVNA add about €150 (section 23). Field additions for M8 are about €270–320 (without the mast-only arrester). Nothing needs buying before January 2027. Prices are approximate and unverified; check them at order time. The rev B board figure is an estimate from JLCPCB's published fees, not a quote (21.6).

**Tag build (section 21, ADR 0055).** One custom board carries the module, GNSS, charger, IMU, log flash, buzzer and the motor driver (ADR 0139). The parts below attach by connector or wire.

**Bench (M6): five rev B tags, one reference kit**

| Item | Qty | Purpose | ≈ Unit price |
| --- | --- | --- | --- |
| Rev B board, assembled by JLCPCB (Economic PCBA, `hw/out/fab/tag-rev-b-bom.csv`) | 5 | Tags; the reference kit is the modem | $55–65 landed in CH |
| Parts for rev B soldered by hand (21.6, procedure 18), all at LCSC: U4 MAX-M10S-00B (C4153167), J3 Hirose U.FL-R-SMT-1(80) (C88374), BZ1 MLT-8540H (C95298), J2 XUNPU WAFER-PH2.0-2PWB (C3029440) | 5 each + spares | GNSS receiver, its antenna connector, buzzer, battery connector | about $11 a set, nearly all of it the MAX-M10S |
| RAK4631 WisBlock Core + RAK19007 base board | 1 + 1 | Reference kit: firmware bring-up on known-good hardware, then the station modem (21.1) | €25 + €10 |
| 868 MHz flexible dipole: Molex 206764-0100 (alternative Taoglas FXP280 for the M8 comparison) | 5 + 2–3 | Tags, inside the lid (spec 23.4, ADR 0082). Check gain against the ERP limit (spec 5, H8) | CHF 4.40 (FXP280 CHF 7.50) |
| 868 MHz antenna with IPEX-to-SMA pigtail | 1 | The modem (reference kit) | €8 |
| 2.4 GHz BLE flexible antenna: Molex 206994-0100 | 5 | Tags (ADR 0052, spec 23.4) | CHF 2.15 |
| GNSS passive patch: Quectel YFGA018E3BM, 18 mm, 1.13 mm cable, U.FL | 5 | The board's GNSS connector (J3); GPS/Galileo band (21.5, 23.4) | CHF 5.25 |
| LiPo pouch: Jauch LP523450JU + PCM, 1000 mAh, 52.5 × 34.8 × 5.8 mm, UN 38.3 and IEC 62133-2 in the data sheet; crimp a JST PHR-2 | 5 + spares | Tag battery (ADR 0081, spec 23.5). Pin 1 is plus: check with a meter; the board blocks a reversed cell only undocked (21.4) | USD 11.50 |
| SOS button: E-Switch PV0H240SS, 12 mm stainless, M12 × 0.75 | 5 | SOS (spec 23.3) | €8 |
| Coin vibration motor: LEADER LCM1027A2445F, Ø10 × 2.7 mm (LCSC C2759984) | 5 | Evaluation: haptic feedback against the buzzer in wind | USD 0.60 |
| IP67 enclosure, about 100 × 70 × 40 mm | 5 | Bench housing until the printed shell exists | €15 |
| Printed shell, JLC3DP SLA (8001 translucent, dyed, for M8), moulded EPDM 70 O-ring 2.0 mm × about 81 mm ID, 4 × M3 × 8 ISO 7380 A4 screws, 4 × M3 A4 nuts and a 1/4"-20 316 hex nut | 5 sets | Tag enclosure prototypes (spec 23.2, 23.12, ADR 0083) | €20–35 |
| 1/4"-20 mounts: 1/4"-to-GoPro adapters with GoPro-style helmet adhesive, chest/shoulder harness and board mounts, a 25 mm hook-and-loop arm strap, camera tethers | 1 set | M8 float test (spec 23.8) | €35 |
| Adhesive ePTFE vent: Gore VE70308 (prototypes; Gore GAW331 by sample later) | 5 | Pressure equalisation for the seal, and the buzzer's sound (spec 23.3) | about €4 |
| USB-C: GCT USB4730-GF-A-KIT (receptacle and gasket) on a 1.2 mm port board carrying the CC1/CC2 5.1 kΩ (design pending) | 5 | Charge, provision, update and upload without opening the tag (ADR 0080, spec 23.6) | about €2 + board |
| NanoVNA | 1 | LoRa antenna tuning inside the enclosure and worn (spec 23.9) | €60 |
| Raspberry Pi Debug Probe (CMSIS-DAP) | 1 | SWD flashing with probe-rs | €15 |
| Tag-Connect TC2030-IDC-NL cable, or pogo pins / soldered wires | 1 | SWD to rev B's TC2030 pads | €40 |

**Field additions (M8): station hardware**

| Item | Qty | Purpose | ≈ Unit price |
| --- | --- | --- | --- |
| Raspberry Pi 4 (4 GB) or Pi 5, PSU and SD card | 1 | Station host on Nerves | €80–100 |
| Outdoor 868 MHz fibreglass antenna (N-type), 3–5 m low-loss coax, SMA adapter | 1 | Station antenna | €60–90 |
| Lightning arrester and grounding kit | 1 | Only for a mast installation | €25 |
| IP67 enclosure with cable glands | 1 | Station housing | €30 |
| Relay module and 12 V buzzer/strobe | 1 | Physical alarm | €25 |
| USB power meter, or Nordic PPK2 for precise profiling | 1 | Power measurement | €15 or €100 |
| Powered USB hubs with data, ≥ 500 mA per port, and USB-C cables | 1 per ~10 tags | Dock rack: charging, check-in, updates, session upload (ADR 0080, spec 23.6) | €30 |
| Barometric pressure sensor breakout (I2C, e.g. BME280) | 1 | Optional: pressure trend at the station (spec 20.6) | €8 |
| Lightning sensor breakout (I2C, e.g. AS3935) | 1 | Optional: lightning warning for the recall (spec 20.6) | €25 |

An anemometer is not listed: integrate the school's own weather station first (spec 20.6).

**Sourcing:** RAKwireless store (EU shipping), Mouser or DigiKey (duty-paid into Switzerland and Italy); Pi-Shop.ch or Berrybase for Raspberry Pi parts; Distrelec, Amazon.it or Amazon.de for antennas, enclosures, buttons, connectors and breakouts.

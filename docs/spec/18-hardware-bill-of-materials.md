## 18. Hardware bill of materials

The M6 bench is about €650–750: five assembled rev A tags with their off-board parts, a WisBlock reference kit and tools. Field additions for M8 are about €270–320 (without the mast-only arrester). Nothing needs buying before January 2027. Prices are approximate and unverified; check them at order time. The rev A board figure is an estimate from JLCPCB's published fees, not a quote (21.6).

**Tag build (section 21, ADR 0055).** One custom board carries the module, GNSS, charger, accelerometer, IMU, barometer, log flash, buzzer and the motor driver. The parts below attach by connector or wire.

**Bench (M6): five rev A tags, one reference kit**

| Item | Qty | Purpose | ≈ Unit price |
| --- | --- | --- | --- |
| Rev A board, assembled by JLCPCB (Economic PCBA, `hw/out/tag-rev-a-bom.csv`) | 5 | Tags; the reference kit is the modem | $55–65 landed in CH |
| RAK4631 WisBlock Core + RAK19007 base board | 1 + 1 | Reference kit: firmware bring-up on known-good hardware, then the station modem (21.1) | €25 + €10 |
| 868 MHz antenna with IPEX-to-SMA pigtail | 6 | Five tags and the modem; check its gain against the ERP limit (spec 5, H8) | €8 |
| 2.4 GHz BLE antenna, IPEX | 5 | Tags (ADR 0052) | €5 |
| GNSS passive patch antenna, ~25 × 25 mm, L1, U.FL cable | 5 | Rev A's GNSS connector; GPS/Galileo band (21.5) | €4 |
| LiPo 3.7 V, about 1000 mAh, with protection circuit, JST-PH 2.0 | 5 | Tag battery. Pin 1 is plus; rev A blocks a reversed cell (21.4) | €8 |
| IP67 panel-mount momentary push button | 5 | SOS | €5 |
| Coin vibration motor, 3 V | 5 | Evaluation: haptic feedback against the buzzer in wind | €1 |
| IP67 enclosure, about 100 × 70 × 40 mm | 5 | Tag housing until the mount is chosen (M8) | €15 |
| ePTFE pressure-equalisation vent, IP67/IP68 | 5 | The barometer must see outside pressure | €3 |
| Sealed magnetic 4-pin connector pair (VBUS, D+, D−, GND) with a USB pigtail | 5 | Charge, provision, update and upload without opening the tag (ADR 0054) | €8 |
| Raspberry Pi Debug Probe (CMSIS-DAP) | 1 | SWD flashing with probe-rs | €15 |
| Tag-Connect TC2030-IDC-NL cable, or pogo pins / soldered wires | 1 | SWD to rev A's TC2030 pads | €40 |

**Field additions (M8): station hardware**

| Item | Qty | Purpose | ≈ Unit price |
| --- | --- | --- | --- |
| Raspberry Pi 4 (4 GB) or Pi 5, PSU and SD card | 1 | Station host on Nerves | €80–100 |
| Outdoor 868 MHz fibreglass antenna (N-type), 3–5 m low-loss coax, SMA adapter | 1 | Station antenna | €60–90 |
| Lightning arrester and grounding kit | 1 | Only for a mast installation | €25 |
| IP67 enclosure with cable glands | 1 | Station housing | €30 |
| Relay module and 12 V buzzer/strobe | 1 | Physical alarm | €25 |
| USB power meter, or Nordic PPK2 for precise profiling | 1 | Power measurement | €15 or €100 |
| Powered USB hub, 7–10 ports, and magnetic connector cables | 1 | Dock rack: charging, check-in, updates, session upload (ADR 0054) | €30 |
| Barometric pressure sensor breakout (I2C, e.g. BME280) | 1 | Optional: pressure trend at the station (spec 20.6) | €8 |
| Lightning sensor breakout (I2C, e.g. AS3935) | 1 | Optional: lightning warning for the recall (spec 20.6) | €25 |

An anemometer is not listed: integrate the school's own weather station first (spec 20.6).

**Sourcing:** RAKwireless store (EU shipping), Mouser or DigiKey (duty-paid into Switzerland and Italy); Pi-Shop.ch or Berrybase for Raspberry Pi parts; Distrelec, Amazon.it or Amazon.de for antennas, enclosures, buttons, connectors and breakouts.

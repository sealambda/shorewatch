## 18. Hardware bill of materials

Bench hardware for M6 costs about €400–440 and field additions for M8 about €270–320 (without the mast-only arrester). Nothing needs buying before January 2027. Prices are approximate and unverified (RAK store prices are USD list prices); check them at order time.

**Tag builds (ADR 0054)**

- **Standard tag:** the v0 parts plus three growth parts that v0 firmware leaves idle:
  - a RAK15001 log flash in slot B;
  - a 2.4 GHz BLE antenna;
  - a sealed magnetic charge-and-data connector.

  The bench tags use this build, and so does the pilot unless M6–M8 shows otherwise.
- **Evaluation tag:** one unit on a RAK19001 that adds a 6-axis IMU, a barometer and a vibration motor, to inform a later custom board (spec 20.5). It can be ordered with the bench, but it has no firmware yet.

**Bench (M6): two standard tags, one evaluation tag, one modem**

| Item | Qty | Purpose | ≈ Unit price |
| --- | --- | --- | --- |
| RAK4631 WisBlock Core (nRF52840 + SX1262) | 4 | 2 tags, 1 evaluation tag, 1 modem | €25 |
| RAK19007 WisBlock Base Board | 3 | Carrier, USB, battery connector (2 tags + modem) | €10 |
| RAK19001 WisBlock Dual IO Base Board | 1 | Evaluation tag carrier: six sensor slots, 60 × 67 mm | €13 |
| RAK12500 GNSS module (u-blox ZOE-M8Q) | 3 | Tag positioning | €20 |
| RAK1904 accelerometer (LIS3DH) | 2 | Impact detection (standard tags) | €5 |
| RAK18001 buzzer module | 3 | Rider feedback | €5 |
| RAK15001 flash module (2 MB SPI NOR) | 3 | Session log in slot B; idle in v0 (ADR 0050, 0054) | €5 |
| RAK12033 6-axis IMU (TDK IIM-42652) | 1 | Evaluation tag: jumps, rotations, crash classification | €10 |
| RAK1902 barometer (ST LPS22HB) | 1 | Evaluation tag: jump height, submersion test | €5 |
| Coin vibration motor with MOSFET driver | 1 | Evaluation tag: haptic feedback against the buzzer in wind | €3 |
| IP67 panel-mount momentary push button | 3 | SOS and cancel | €5 |
| LiPo 3.7 V, about 1000 mAh, JST-PH 2.0 | 3 | Tag battery; check connector polarity before plugging in, many are reversed | €8 |
| IP67 enclosure (RAK Unify or a generic box of about 100 × 70 × 40 mm) | 3 | Tag housing; the evaluation tag's must fit the 60 × 67 mm board | €15 |
| ePTFE pressure-equalisation vent, IP67/IP68 | 1 | Evaluation tag: the barometer must see outside pressure | €3 |
| Sealed magnetic 4-pin connector pair (VBUS, D+, D−, GND) with a USB pigtail | 3 | Charge, provision, update and upload without opening the tag (ADR 0054) | €8 |
| 868 MHz antenna with iPEX-to-SMA pigtail | 4 | Tags and modem | €8 |
| 2.4 GHz BLE antenna, iPEX | 3 | Tags (ADR 0052); the modem's can wait for the RIB | €5 |
| Raspberry Pi Debug Probe (CMSIS-DAP) or RAKDAP1 | 1 | SWD flashing with probe-rs | €15 |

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

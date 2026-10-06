## 21. Custom boards

The tag is a custom board from the first bench run (goal 6). It is designed as code, checked in `just ci`, and ordered assembled from JLCPCB. This section covers the approach, the rev A design, what can be checked before ordering, and manufacturing. Section 18 lists what to buy.

### 21.1 Approach (ADR 0055)

- **Rev A is the bench board.** It replaces the WisBlock standard and evaluation tags (ADR 0054).
- **Every rev A board carries the evaluation parts**: the IMU, the barometer and the vibration-motor driver.
  - JLCPCB assembles one BOM per order. Two variants would mean two orders and twice the fixed fees (21.6).
  - Below about 15 boards, fitting everything costs less.
- **The outline is provisional.** The float test (M8) picks the mount, and rev B follows it. Rev A is sized for the bench and the field days, not for the final enclosure.
- **Reference kit.** One RAK4631 on a RAK19007 base board serves two purposes:
  - Firmware bring-up starts on known-good hardware while rev A is in fabrication. When rev A misbehaves, the kit separates board faults from firmware faults.
  - It then becomes the station modem (`fw-modem`, USB).
- **Rev A can also run as a modem.** The charger's power path runs the board from the dock pads with no battery fitted.

### 21.2 Design as code (ADR 0061)

**The netlist is the source of truth.**
- `hw/beacon_hw/tag.py` builds the circuit with SKiDL, block by block.
- `just hw-check` writes the KiCad netlist and the JLCPCB BOM to `hw/out/`.
- There is no generated schematic. SKiDL 2.3.0's KiCad 10 schematic drew a `VIN` label on top of a `GND` symbol, and KiCad's ERC then merged the two nets.
- Review uses `hw/tag/review.md` (`just hw-review`, committed): every part's pins with their nets, and every net's members.

**Parts come from datasheets.**
- Each active part is a TOML pin table in `hw/parts/`, transcribed from the datasheet PDF and citing it. A table gives pin numbers, names, electrical roles, absolute-maximum voltages, the MPN, the LCSC number and the JLCPCB library class.
- Passives come from `hw/parts/passives.toml`, with their voltage ratings.

**Footprints** come from one of three places:
- KiCad 10's library.
- Generated from the datasheet drawing (`hw/beacon_hw/footprints.py`): the RAK4630 and the MLT-8540H.
- Imported with `easyeda2kicad`, checked against the datasheet drawing and committed under `hw/lib/`: the SPA06-003 and the H5VU13U.

  The EasyEDA RAK4630 footprint was wrong: its side pads overlapped and every pad sat 0.13 mm off RAK's land pattern.

**Firmware pin map.**
- `just hw-pins` generates `rust/fw-board/src/tag_rev_a.rs` from the netlist: GPIOs, I2C addresses, polarities and the buzzer frequency.
- `just hw-check` fails if the file is stale, as `just vectors-check` does for the test vectors.

**Layout** happens in KiCad 10 from the netlist (21.8). The pick-and-place file comes from the PCB.

### 21.3 Checked before ordering, and what stays [HW]

`just hw-check` runs the rules in `hw/beacon_hw/checks.py`. Each rule has a test that plants the fault and expects it to be caught (`hw/tests/test_tag.py`). It fails when:

- a pin is unconnected and not deliberately on `NC`, a datasheet no-connect is wired, or a ground pin is off GND;
- a supply input has no capacitor to GND;
- an I2C line has no pull-up to a rail;
- a pin is on a net above its absolute maximum, or a capacitor or resistor above its rating. Nets reach: VBUS 5.5 V, VSYS 4.4 V, VBAT 4.2 V, everything else 3.4 V;
- two parts' power outputs drive one net;
- footprint pads differ from the pin table, or two copper pads overlap (every footprint used, rotation included);
- a part lacks an MPN or LCSC number, or its footprint is missing;
- a generated file (footprints, pin map, review sheet) is stale.

**Simulation** (`hw/beacon_hw/sim.py`, ngspice). The GNSS soft start is simulated across the AO3401A threshold spread (−0.5, −0.9, −1.3 V), a GNSS load of 100 mA inrush or 11.8 mA tracking, and the SX1262 transmitting (118 mA) or idle.
- **Limit:** u-blox allows a V_IO ramp of 25–35000 µs/V. A faster ramp "may permanently damage the device" (MAX-M10S data sheet, Table 12).
- **Result:** 380–630 µs/V in every corner. The 3V3 rail dips 32 mV at most, and the switch drops under 9 mV.
- **Negative test:** a switch without the soft start is caught.

**Not checkable before hardware** ([HW], procedures to follow with M6):
- the antenna feeds and the GNSS sensitivity with the real ground plane;
- real sleep, soft-off and session currents. The rails have solder jumpers for measurement;
- the reflow profile (21.6);
- the button, sealing and the float test.

### 21.4 Tag rev A

**Power (ADR 0056)**

```
dock VBUS ─ TVS ─┬─ RAK4630 VBUS (USB, VBUS detect)
                 └─ BQ24073 IN ─ OUT = VSYS (4.4 V on USB, else the battery)
LiPo ─ JP1 ─ reverse-polarity P-FET ─ VBAT ─ BQ24073 BAT
VSYS ─┬─ RAK4630 VBAT_NRF (nRF52840 VDDH: high-voltage mode, REG0 makes VDD = 3.3 V, ADR 0035)
      ├─ buzzer
      └─ RT9080 3.3 V LDO (EN from the nRF, default off) ─ JP2 ─ 3V3
3V3 ─┬─ SX1262 supply and I/O, sensors, flash, I2C pull-ups, GNSS backup supply
     └─ soft-start P-FET (default off) ─ JP3 ─ GNSS_3V3 (MAX VCC and V_IO)
```

- **Supply arrangement.** This follows the RAK4631. The SX1262 pads are rated 3.9 V absolute maximum, so they need the 3.3 V regulator; VDDH takes the battery directly (RAK4630 datasheet).
- **Charger: BQ24073.** Power path, input overvoltage protection at 6.6 V, IN rated 28 V. The magnetic connector is hot-plugged daily.
  - USB500 input limit.
  - Fast charge 405 mA (R_ISET 2.2 kΩ, an initial guess for a ~1000 mAh cell).
  - Default safety timers, termination enabled.
  - A 10 kΩ NTC on the board stops charging outside 0–50 °C.
  - CHG and PGOOD go to the nRF.
- **The 3V3 rail is off until the firmware enables it.** That keeps the sensors and the SX1262 unpowered until UICR.REGOUT0 is 3.3 V (ADR 0035), and soft off (ADR 0057) switches it off again.
- **Battery voltage** is read on the nRF's internal VDDH/5 channel, so there is no divider and no leakage. On USB, VDDH reads VSYS.
- **Measurement.** Bridged solder jumpers JP1 (battery), JP2 (3V3) and JP3 (GNSS) are cut to insert a meter, then re-bridged. Test pads: VSYS, VBAT, 3V3, GNSS_3V3, VDD_NRF, GND.
- **Reverse-polarity limit.** The P-FET's gate is tied to GND, so it blocks a reversed cell only while the tag is undocked. Docked with a reversed cell, the charger raises VBAT until the FET conducts. Its 40 mA pre-charge current then flows into the cell, with about 0.2 W in the FET: limited, but not safe for the cell. The bench procedure checks polarity before docking.
- **REG0 stays a linear regulator.** The firmware does not enable REG0's DC-DC, so it does not matter whether RAK fits the module's L10 inductor (RAK4630 datasheet schematic note, unresolved).

**MCU: RAK4630-8-SM-I** (EU868, IPEX connectors for LoRa and BLE; its RF pads are disconnected). The LoRa and BLE antennas use pigtails, so the board has no LoRa or BLE RF trace. The pin plan keeps the WisBlock pins the firmware already uses:

| Function | nRF52840 | Pad | Note |
| --- | --- | --- | --- |
| I2C SDA / SCL | P0.13 / P0.14 | 4 / 5 | Accelerometer 0x19, IMU 0x6A, barometer 0x77; 4.7 kΩ pull-ups |
| GNSS UART: nRF RX / TX | P0.15 / P0.16 | 6 / 7 | 1 kΩ in series with nRF TX |
| GNSS EXTINT | P0.05 | 40 | |
| GNSS power, active low | P1.02 | 26 | Same pin as WisBlock's GNSS power enable |
| 3V3 enable | P0.20 | 10 | 1 MΩ pull-down |
| Accelerometer INT1 / INT2 | P0.17 / P1.01 | 8 / 25 | INT1 as on the RAK1904 |
| IMU INT1 / INT2 | P0.21 / P0.19 | 11 / 9 | |
| QSPI flash CS, SCK, IO0–IO3 | P0.26, P0.03, P0.30, P0.29, P0.28, P0.02 | 34, 29, 33, 32, 31, 30 | The WisBlock slot SPI pins (ADR 0054) |
| SOS button | P0.31 | 39 | As on the bench (spec 10) |
| Buzzer PWM | P0.04 | 41 | No NFC pins, so UICR.NFCPINS stays at its default |
| Vibration motor | P1.04 | 28 | |
| Status LED, active low | P1.03 | 27 | |
| Charger CHG / PGOOD, active low | P0.24 / P0.25 | 23 / 24 | Open drain; nRF pull-ups |
| SWD and reset | SWDIO, SWDCLK, P0.18 | 19, 18, 17 | Tag-Connect TC2030 footprint; its VCC pin is VDD_NRF |

**GNSS (21.5).** MAX-M10S on UART:
- VCC and V_IO together on GNSS_3V3; V_BCKP on 3V3, for hot starts while GNSS_3V3 is off.
- RF_IN feeds a U.FL connector for an off-board patch antenna on rev A.
- The active-antenna bias-T (10 Ω, 27 nH, 10 nF from VCC_RF) has footprints but is not fitted.

**Sensors and storage**
- **LIS2DH12 accelerometer.** Every register the LIS3DH plan in `fw-board` writes is identical (`hw/research/2026-10-06-parts.md`, section 1.0). SA0 is tied high: address 0x19, and no current through its internal pull-up.
- **LSM6DSV32X IMU**, ±32 g plus gyroscope. Evaluation part.
- **SPA06-003 barometer.** Evaluation part. For the submersion test it sits behind the enclosure's pressure vent.
- **P25Q32SH 4 MB QSPI NOR flash** for session logs (ADR 0050). Deep power-down 0.3 µA.

**Rider interface**
- **SOS button:** wire pads, nRF pull-up.
- **Buzzer: MLT-8540H magnetic,** 2.7 kHz, 85 dB at 10 cm. It runs from VSYS (3.0–4.4 V, inside its 2.5–4.5 V range) through an AO3400A, with a flyback diode. The firmware drives it at 2.7 kHz (`tag_rev_a::BUZZER_FREQ_HZ`).
- **Vibration motor:** wire pads, from 3V3 through an AO3400A, with a flyback diode.
- **One status LED.**

**Dock:** four wire pads (VBUS, D−, D+, GND) for the sealed magnetic connector's pigtail (ADR 0054). There is a TVS on VBUS and an ESD array on D+/D−.

### 21.5 GNSS swap path

The u-blox MAX footprint is shared by the MAX-M10S, the MAX-M10N (with a lower-power mode) and the MAX-M11N, u-blox's F11 platform. The M11N is at engineering samples in October 2026 and can't be bought yet. To make a later swap a part change rather than a redesign:

- **UART only.** The M10N and M11N have no I2C; on the M11N, pins 16 and 17 are not connected. SDA and SCL stay open.
- **One 3.3 V design.** VCC and V_IO share one rail and VIO_SEL is left open, which suits all three (M11N V_IO 2.85–3.6 V).
- **Firmware.** The firmware configures the receiver with UBX-CFG-VALSET, which the M10 and newer accept, and parses NAV-PVT. The legacy CFG messages used for the ZOE-M8Q go away. The SPG 7.0x (M11) interface description is not public yet.
- **Antenna options.** The bias-T footprints allow an active antenna later.
- **Antenna band.** The cheap patch antennas are 1575.42 ± 5 MHz, so the receiver is configured for GPS, Galileo and QZSS (SBAS optional), without BeiDou B1I or GLONASS, unless the antenna covers them.

### 21.6 Manufacturing

**JLCPCB Economic PCBA** (`hw/research/2026-10-06-manufacturing.md`). It takes 4-layer boards, single-sided placement and 2–50 pieces.

**Fixed fees per order:**
- setup $8.18;
- stencil $1.53;
- $3.07 per unique extended part. Basic and preferred parts load for free.

**Rev A's BOM** (`just hw-check` prints the counts): 29 lines, 12 of them extended, so about $37 in loading fees per order.

**Estimated cost per board.** Variant "full", landed in Switzerland, from JLC's published fees with a ~$45 BOM, not a quote: about $76 at 5, $66 at 10, $58 at 20, $54 at 50. Rev A's BOM is nearer $35, so subtract about $10.

**Quantity:** 5 boards for rev A. That covers the float test (helmet, vest and board at once), a spare and the bench. Rev B follows the float test, so extra rev A boards would likely be wasted.

**Open item: reflow temperature.** Giorgio is checking with JLCPCB (19).
- Economic reflows at 255 ± 5 °C.
- The MAX-M10S integration manual recommends a 245 °C peak and warns against exceeding the recommended profile. Its data sheet only defers to J-STD-020.
- RAK publishes no reflow limit for the RAK4630.
- The fallback is Standard PCBA at 240 ± 5 °C: about $55 more per order, and a board of at least 70 × 70 mm or a panel.

**Other notes:**
- The MAX-M10S is MSL 4.
- ENIG became a paid finish at JLCPCB in July 2026; OSP is free and flat enough for the module pads.
- Lead time is about 5–8 working days plus shipping.

### 21.7 Firmware changes for rev A (ADR 0036)

Implemented behind the `board-rev-a` feature of `fw-tag` (`just fw-flash-tag-rev-a`). The WisBlock build stays the default for the reference kit, and `just fw-build` builds both. The generated `tag_rev_a.rs` holds the pins; `fw_board::rev_a` holds the other facts. Unverified on hardware until procedure 07 runs.

- Enable 3V3 (P0.20) after REGOUT0 is set, before touching the SX1262 or the sensors. Keep the SX1262 and sensor pins low or disconnected while 3V3 is off, so nothing back-powers them.
- GNSS:
  - UART instead of I2C (DDC).
  - UBX-CFG-VALSET configuration; NAV-PVT unchanged.
  - Power through the active-low P1.02.
  - The UART exists only while GNSS_3V3 is on ("PIOs must not be driven" in backup mode). The task switches GNSS on, waits `GNSS_BOOT_MS` for the ROM boot, and only then builds the UART. Soft off disconnects every pin, the UART's included, and the switch's gate pull-up turns GNSS off.
- Accelerometer at 0x19 (was 0x18); register plan unchanged.
- Battery via SAADC VDDHDIV5 instead of AIN3 and the divider factor.
- Buzzer at 2.7 kHz on P0.04, so UICR.NFCPINS can stay at its default.
- Charger status from CHG and PGOOD.
- Soft off (ADR 0057). Every EasyDMA peripheral (UARTE0, TWIM0, SPIM2, QSPI, SAADC, PWM0, USBD) is stopped and disabled first: the nRF52840 PS asks that EasyDMA transfers have ended before System OFF.
- New drivers, all on the existing I2C and QSPI buses: LSM6DSV32X, SPA06-003 and the QSPI flash. v0 only identifies them in a boot self-test and parks the flash in deep power-down; the drivers proper come with the features that use them (spec 20).

### 21.8 Layout (ADR 0062)

The board file `hw/tag/tag-rev-a.kicad_pcb` is generated, reviewed and kept in the repository. CI checks it but never re-routes it.

**Inputs.** `hw/beacon_hw/tag_layout.py` holds everything except connectivity, which comes only from the netlist:
- the outline (46 × 64 mm, provisional);
- the stack-up: JLC04161H-7628, 4 layers, 1.6 mm;
- the rules;
- the net classes;
- the placement, keyed by each part's stable tag;
- the keepouts;
- the silkscreen labels used in bring-up.

**Rules** (JLCPCB multilayer capability: 0.09/0.09 mm, via 0.15/0.25 mm, ≥ 0.2 mm to edge):

| Rule | Value | Note |
| --- | --- | --- |
| Signal tracks | 0.127 mm, 0.15 mm clearance | |
| Supply tracks | 0.25 mm | About 0.8 A at a 10 °C rise |
| Vias | 0.3 mm drill, 0.6 mm diameter | |
| Copper to edge | 0.3 mm | |
| GNSS RF feed | 0.36 mm | 50.0 Ω microstrip over the In1 ground plane (prepreg 0.2104 mm, Er 4.4; `layout.microstrip_z0`). About 3 mm long, which is electrically short at 1575 MHz |

**Layers.**
- In1 is a solid ground plane: the reference under the RF feed and the F.Cu routes.
- In2 is the 3V3 plane (ADR 0063), so the most widespread supply needs no routing. B.Cu routes reference it, and the decoupling capacitors tie it to ground at high frequency. That is enough for the slow buses and full-speed USB.
- The outer layers carry the routes and a ground pour: solid pad connections, islands removed.
- No copper under the RAK4630 or the MAX-M10S bodies on F.Cu (keepouts).
- No copper near bare holes: the Tag-Connect legs and the mounting holes.

**Pipeline** (`just hw-layout`; Java and the pinned Freerouting 2.4.1, fetched once with its SHA-256 checked):
1. KiCad's Python builds the board from JSON. Everything it lays is locked:
   - every GND pad gets a fan-out track and via to In1, every 3V3 pad one to In2; vias of the two nets keep clear of each other;
   - the charger's exposed pad gets a 2 × 2 array of thermal vias, and its GND pins tie straight into it. The vias are open, inside the pad's paste aperture; whether JLCPCB wants them plugged is an open question (19);
   - adjacent same-net pins are bridged;
   - escape vias where a pad has no room to fan out (`ESCAPES`: VBAT between the charger's TS and CE pins);
   - the RF feed, plus a short stub from the bias-T inductor's pad down to it (`RF_STUBS`).
2. The DSN marks In1/In2 as power planes. Freerouting routes with one thread and up to 80 passes. Its Java runs behind a dead local proxy: it otherwise calls home ("New version available").
3. KiCad's Python imports the routes, adds the outer pours and fills the zones.
4. Routing is cached by a hash of the DSN, so silkscreen-only edits do not re-route.

**Checks in `just hw-check`:**
- KiCad DRC: zero errors, including courtyard overlaps and unconnected items;
- netlist parity: every PCB pad carries exactly the netlist's net;
- the JLC CPL offsets.

Both board checks have planted-fault tests: a copy of the board with one pad moved to the wrong net must fail parity and DRC. `layout.drc` refuses a board without its `.kicad_pro`, because KiCad would otherwise run on its default rules.

Rev A: **0 DRC errors, 0 parity problems.** About 20 silkscreen warnings remain (overlaps, silk on copper) and are acceptable.

**Order files** (`just hw-fab`, `hw/out/fab/`): zipped Gerbers and drill, the BOM, and a CPL corrected for JLC's footprints.
- `just hw-jlc` (online) imports every assembled part's EasyEDA footprint, fits it to ours by pad number, and stores the rotation and centroid offset in `hw/parts/jlc_cpl.toml`.
- All 29 parts land. Notable corrections: U.FL 180° plus 1.5 mm, LIS2DH12, LDO and flash 270°, the MOSFETs and the LED 180°, the buzzer 90°.
- **Matching by pad number cannot prove polarity** where JLC's footprint numbers its pads differently. The buzzer's EasyEDA footprint numbers all four corner pads. So polarized parts are checked in JLC's placement preview before paying (procedure 08).

**Not done virtually.** Giorgio's review in KiCad before ordering, especially:
- the USB pair (short and unmatched, which is acceptable at full speed);
- the GNSS area;
- the supply routing.

Remaining steps:
- rev A bring-up (procedure 07);
- the rev A firmware port (21.7);
- the CE/RED plan (section 22).

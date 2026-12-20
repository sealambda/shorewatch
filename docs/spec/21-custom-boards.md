## 21. Custom boards

The tag is a custom board from the first bench run (goal 6). It is designed as code, checked in `just ci`, and ordered assembled from JLCPCB. This section covers the approach, the circuit (designed as rev A, built as rev B), what can be checked before ordering, and manufacturing. Section 18 lists what to buy.

### 21.1 Approach (ADR 0055)

- **The custom board is the bench board** (rev A's circuit, built as rev B). It replaces the WisBlock standard and evaluation tags (ADR 0054).
- **Every board carries the evaluation parts**: the IMU and the vibration-motor driver. No barometer (ADR 0139).
  - JLCPCB assembles one BOM per order. Two variants would mean two orders and twice the fixed fees (21.6).
  - Below about 15 boards, fitting everything costs less.
  - **Rev C** keeps one netlist and one layout, assembled as variants: each variant is a BOM and CPL column of do-not-place parts (`hw-fab --variant`), once volume makes a second order cheaper than unused parts. Which variants exist follows M8 and the M9 pilot (ADR 0119).
- **The outline is provisional.** Rev A is sized for the bench and the field days. Rev B (42 × 38 mm, 21.9) is ordered before the float test, and section 23 fits the enclosure around it. The float test (M8) picks the mount and the form factor, and rev C follows them.
- **Reference kit.** One RAK4631 on a RAK19007 base board serves two purposes:
  - Firmware bring-up starts on known-good hardware while the board is in fabrication. When the board misbehaves, the kit separates board faults from firmware faults.
  - It then becomes the station modem (`fw-modem`, USB).
- **The board can also run as a modem.** The charger's power path runs the board from the dock pads with no battery fitted.

### 21.2 Design as code (ADR 0061)

**The netlist is the source of truth.**
- `hw/beacon_hw/tag.py` builds the circuit with SKiDL, block by block.
- `just hw-check` writes the KiCad netlist and the JLCPCB BOM to `hw/out/`.
- Review uses `hw/tag/review.md` (`just hw-review`, committed): every part's pins with their nets, every net's members, and the board's measurements read from its file: outline, positions of the holes, connectors and main parts, every part within 3.2 mm of an edge, and every decoupling capacitor's distance to its pin. The specs cite it rather than restate a number that moves with the layout; `just hw-check` reports it stale when the board or the netlist changes.
- `just hw-images` writes the README's images into `docs/images/` (ADR 0133): Blender Cycles path-traces the board and the enclosure from KiCad's GLB, and KiCad plots the four copper layers. The board shows its pours and teardrops under a two-tone LPI mask in the stack-up's colour (green while none is set); `just hw-colours` renders JLC's seven mask colours side by side into `hw/out/images/colours/` for choosing one. The parts KiCad has no 3D model for get real ones, fetched once into `hw/.cache/3d/` and never committed; `just hw-models` fetches them and points the board's footprints at them, so KiCad's 3D viewer and the GLB both show them. Rendering is not in CI (render bytes vary), but it stamps the sha256 of what it drew (the board, its project and `hw/parts/enclosure.toml`) in `docs/images/inputs.sha256`, and `just hw-check` reports the renders stale when those inputs drift. It does so last, after the design checks and tests pass, so a board is known good before the slow render.

**Schematic (ADRs 0065 and 0141).** A generated, read-only KiCad schematic for reviewing the design, drawn the way a person would draw it. `tag.py` stays the source of truth for the circuit; `hw/beacon_hw/schematic_layout.py` says how it is drawn.
- `just hw-schematic` writes `hw/tag/tag-rev-b.kicad_sch` and three A4 sheets in rev B's project, beside its board, committed (ADR 0103): power; the RAK4630 with GNSS, flash and debug; sensors with the rider interface. The top sheet carries the sheets, the power tree and the notes a reviewer needs first. It also exports `hw/out/tag-rev-b-schematic.pdf`, on white (no theme background), for review. A hand edit is overwritten on the next run.
- **Symbols.** The six ICs are boxes generated from their part tables into `hw/lib/beacon.kicad_sym` (`hw/beacon_hw/symbols.py`): a table's `[sides]` lists each side's pins in drawing order, with "" for a one-pin gap, so pins face what they connect to (the RAK4630's SWD pins line up with the Tag-Connect, its UART with the GNSS, its QSPI with the flash). A name appears once per pin: every pin is drawn, none stacked or hidden, so all seven of the RAK4630's ground pads show. Pins sharing a name are joined by a wire; the first keeps its electrical type and the rest are passive, so ERC never sees two outputs tied (the charger's OUT and BAT pairs). Pins are 5.08 mm long, so a no-connect flag at the end clears a two-digit pin number drawn mid-pin. Every other part uses KiCad's own symbol, named by its table (`symbol`) or by `parts.BOARD_ONLY`: the exact part where KiCad has it (`Transistor_FET:AO3401A`, `Diode:1N4148W`), else a generic one (`Device:LED`, `Connector_Generic:Conn_01x04`). A test holds each to its table pad for pad, and to the pin meaning where the symbol names one (K and A, G, S and D, + and −).
- **Layout.** Every part has a place on a sheet, absolute or with one of its pins on another part's pin (`on`), so it follows its IC. Wires are drawn where a person would draw them: signal chains, a decoupling or pull resistor on its pin, a bus between two ICs. A T joint gets a junction dot. Ground hangs down and rails stand up, as power symbols, also off a side pin's stub. Other nets are labels: local for a net that stays on one sheet, global otherwise, with the shape (input, output, bidirectional) seen from that sheet. A pin no wire, label or power symbol reaches gets one automatically, and a pin left open by design gets a no-connect flag. Notes beside the blocks say why a part is there.
- The build stops when a part has no place, a wire runs through a pin end (KiCad would connect it), or an automatic label stub would end on another pin (the two want a wire). A test holds every decoupling capacitor wired to the supply pin it serves, never joined to it only through a rail symbol.
- **Title block.** Board name, revision, release date, author (Giorgio Azzinnaro), company (Sealambda GmbH) and page. The date is `schematic.DATE`, set by hand when a revision is released, never the build date.
- The output is byte-for-byte repeatable: UUIDs derive from stable names, the date is that constant, and library references use the `beacon` nickname for the IC boxes.
- PWR_FLAGs mark the nets KiCad's ERC cannot see as driven: off-board supplies and rails fed through a jumper, a resistor or a FET. The layout puts each where its net starts; they exist only on the schematic.
- `just hw-check` fails when the symbol library or the schematic is stale, when KiCad's netlist export of the schematic differs from SKiDL's netlist on any pin (an unlabelled wire's net counts only if it joins exactly one SKiDL net's pins, and one name must be one KiCad net, never split across sheets), or when KiCad's ERC reports any error or warning. `hw/tag/sym-lib-table` and `fp-lib-table` point KiCad at `hw/lib/`, so the project opens with its libraries. The board's footprints carry no links to the schematic's symbols (the board is built from the netlist, 21.8), so KiCad matches the two by reference designator only. Never run "Update PCB from Schematic" (F8): the schematic now sits in rev B's project, and the update would overwrite the hand-owned board. Rev B takes netlist changes through *Import Netlist* (21.9).

**Parts come from datasheets.**
- Each active part is a TOML pin table in `hw/parts/`, transcribed from the datasheet PDF and citing it. A table gives pin numbers, names, electrical roles, absolute-maximum voltages, the MPN, the LCSC number, the JLCPCB library class and the reflow peak the maker allows (21.6).
- Passives come from `hw/parts/passives.toml`, with their voltage ratings.

**Footprints** come from one of four places:
- KiCad 10's library.
- Generated from the datasheet drawing (`hw/beacon_hw/footprints.py`): the RAK4630 and the MLT-8540H.
- Imported with `easyeda2kicad`, checked against the datasheet drawing and committed under `hw/lib/`: the H5VU13U, its silkscreen redrawn to JLC's limits (ADR 0140).
- Copied from KiCad 10's library into `hw/lib/` with one change, which a library update does not carry over (ADR 0140): FL1's `Filter_1411-5` (outline clear of the pads) and J3's U.FL (its mask bridge allowed).

  The EasyEDA RAK4630 footprint was wrong: its side pads overlapped and every pad sat 0.13 mm off RAK's land pattern.

**Firmware pin map.**
- `just hw-pins` generates `rust/fw-board/src/tag_rev_b.rs` from the netlist: GPIOs, I2C addresses, polarities and the buzzer frequency.
- `just hw-check` fails if the file is stale, as `just vectors-check` does for the test vectors.

**Layout** happens in KiCad 10 from the netlist (21.8). The pick-and-place file comes from the PCB.

### 21.3 Checked before ordering, and what stays [HW]

`just hw-check` runs the rules in `hw/beacon_hw/checks.py`. Each rule has a test that plants the fault and expects it to be caught (`hw/tests/test_tag.py`). It fails when:

- a pin is unconnected and not deliberately on `NC`, a datasheet no-connect is wired, or a ground pin is off GND;
- a supply input has no capacitor to GND, or shares its net with another supply pin of a different name on the same part and no capacitor names it (`cap(..., pin=)` in `tag.py`): two such capacitors would otherwise be drawn, and placed, on one pin;
- an I2C line has no pull-up to a rail;
- a pin is on a net above its absolute maximum, or a capacitor or resistor above its rating. Nets reach: VBUS 5.5 V, VSYS 4.4 V, VBAT 4.2 V, everything else 3.4 V;
- two parts' power outputs drive one net;
- footprint pads differ from the pin table, or two copper pads overlap (every footprint used, rotation included);
- a part lacks an MPN or LCSC number, or its footprint is missing;
- a generated file (footprints, pin map, review sheet) is stale.

**Simulation** (`hw/beacon_hw/sim.py`, ngspice). The GNSS soft start is simulated across the AO3401A threshold spread (−0.5, −0.9, −1.3 V), a GNSS load of 100 mA inrush or 11.8 mA tracking, and the SX1262 transmitting (118 mA) or idle.
- **Limit:** u-blox allows a V_IO ramp of 25–35000 µs/V. A faster ramp "may permanently damage the device" (MAX-M10S data sheet, Table 12).
- **Result:** 420–860 µs/V in every corner, 1.1–2.3 ms from 10 to 90 %, starting 2–6 ms after the switch-on command. The 3V3 rail dips 31 mV at most, and the switch drops under 13 mV.
- **Negative test:** a switch without the soft start is caught.
- **Power-up:** the 3V3 rail is ramped over 50 µs, 200 µs and 1 ms, with GNSS_EN_N either driven high or floating. GNSS_3V3 must stay under 0.1 V; it stays under 10 mV thanks to the 100 nF gate-source capacitor (ADR 0059). The negative test is a switch without that capacitor, which reaches 1.8–2.8 V. The model is a level-1 MOSFET, which conducts nothing below its threshold: with the pin floating the capacitors leave VGS at about −0.3 V for a moment, 0.2 V short of the lowest threshold (defined at 250 µA), so the leakage there is measured, not simulated (procedure 07). The firmware drives the pin high before it enables 3V3, which keeps the gate above the source through the ramp.

**Not checkable before hardware** ([HW], procedures to follow with M6):
- the antenna feeds and the GNSS sensitivity with the real ground plane;
- real sleep, soft-off and session currents. The rails have solder jumpers for measurement;
- the reflow profile (21.6);
- the button, sealing and the float test.

### 21.4 Tag circuit (designed as rev A; rev B shares it)

**Power (ADR 0056)**

```
dock VBUS ─ TVS ─┬─ 2.2 Ω ─ RAK4630 VBUS (USB, VBUS detect; 100 nF at the pad)
                 ├─ 200 kΩ ─ BQ24073 EN1 (USB500 while docked)
                 └─ BQ24073 IN ─ OUT = VSYS (4.4 V on USB, else the battery)
LiPo ─ JP1 ─ reverse-polarity P-FET ─ VBAT ─ BQ24073 BAT
VSYS ─┬─ RAK4630 VBAT_NRF (nRF52840 VDDH: high-voltage mode, REG0 makes VDD = 3.3 V, ADR 0035)
      ├─ buzzer
      └─ RT9080 3.3 V LDO (EN from the nRF, default off) ─ JP2 ─ 3V3
3V3 ─┬─ SX1262 supply and I/O, sensors, flash, I2C pull-ups, GNSS backup supply
     └─ soft-start P-FET (default off, held off while 3V3 ramps) ─ JP3 ─ GNSS_3V3 (MAX VCC; V_IO through R20, 0 Ω)
```

- **Supply arrangement.** This follows the RAK4631. The SX1262 pads are rated 3.9 V absolute maximum, so they need the 3.3 V regulator; VDDH takes the battery directly (RAK4630 datasheet).
- **Charger: BQ24073.** Power path, input overvoltage protection at 6.6 V, IN rated 28 V. The magnetic connector is hot-plugged daily.
  - USB500 input limit. EN1 comes from VBUS through 200 kΩ, against EN1's internal pull-down of about 285 kΩ, so it is high only while docked: about 0.59 × VBUS (0.41 at worst, 1.8 V from a 4.4 V VBUS), above the 1.4 V logic threshold. The 200 kΩ also limits the current into the pin during hot-plug overshoot, and keeps EN1 near 5.4 V at the TVS's 9.2 V clamp, under its 7 V rating (F-023; 100 kΩ left it at 6.8 V). Tied to OUT, EN1 would draw about 15 µA from the cell all the time, soft off included (ADR 0059).
  - Fast charge 405 mA (R_ISET 2.2 kΩ, an initial guess for a ~1000 mAh cell).
  - Default safety timers, termination enabled.
  - 10 µF on OUT and on BAT, a 0603 rated 25 V. TI asks for 4.7–47 µF; this part keeps about 5.3 µF at 4.4 V and 5.5 µF at 4.2 V (Samsung CL10A106MA8NRNC, DC-bias curve), and 4.2–4.4 µF at its −20 % tolerance (F-019). The 10 V part before it kept 3.3 µF, a 4.7 µF 0402 less than 2 µF.
  - A 10 kΩ NTC on the board stops charging outside about 0–51 °C nominal (47–56 °C at the tolerances; SLUS810N p. 13 with the NCP15XH103's curve). It sits in the top-left corner beside the Tag-Connect footprint (J6; position in `hw/tag/review.md`), across the board from the charger's own heat and from the cell: it follows the board's temperature, not the cell's (F-068). Resistors can only widen the TS window (SLUS810N p. 30).
  - CE goes to the nRF's P0.09 with a 100 kΩ pull-down: charging is enabled whenever the nRF is in reset, erased or off, and the firmware drives CE high to stop it above the cell's 45 °C (ADR 0124; when it does so is ADR 0125, proposed).
  - CHG and PGOOD go to the nRF.
- **Module VBUS.** The RAK4630's VBUS pad (the nRF52840's VBUS) is rated 5.8 V, below the TVS's 6.4 V breakdown. A 2.2 Ω series resistor, with 100 nF at the pad and the module's own 4.7 µF, filters the ringing of the hot-plugged cable (ADR 0059). It is Nordic's reference value: the nRF allows at most 6 Ω on VBUS, cable included (PS v1.11 R_SOURCE,VBUS), and the 10 Ω first drawn was too much (ADR 0124). Only the filter protects the pad between its 5.8 V rating and the TVS's clamp.
- **The 3V3 rail is off until the firmware enables it.** That keeps the sensors and the SX1262 unpowered until UICR.REGOUT0 is 3.3 V (ADR 0035), and soft off (ADR 0057) switches it off again.
- **Battery voltage** is read on the nRF's internal VDDH/5 channel, so there is no divider and no leakage. On USB, VDDH reads VSYS.
- **Measurement.** Bridged solder jumpers JP1 (battery), JP2 (3V3) and JP3 (GNSS) are cut to insert a meter, then re-bridged. Test pads: VSYS, VBAT, 3V3, GNSS_3V3, VDD_NRF, GND, and the GNSS receiver's RESET_N and SAFEBOOT_N (TP7, TP8; F-011). Both pins have pull-ups inside the module: nothing drives them, and pulling one to GND by hand resets the receiver or holds it in safe boot for a firmware recovery.
- **Reverse-polarity limit.** The P-FET's gate is tied to GND, so it blocks a reversed cell only while the tag is undocked. Docked with a reversed cell, the charger's battery short check sources 4–11 mA into BAT while VBAT is under 1.6–2.0 V (SLUS810N 9.3.5); the FET conducts and the reversed cell is force-discharged, not charged, with about 40 mW in the FET (up to about 0.25 W with a high-threshold FET; `hw/validation/sim/reverse_polarity.md`). The cell's own protection eventually opens. The bench procedure checks polarity before docking.
- **Two 3.3 V domains (ADR 0124).** The nRF's I/O runs from REG0 (3.3 V −10/+5 %), everything on 3V3 from the RT9080 (±2 %). Typical parts sit well inside VDD + 0.3 V, but REG0's −10 % corner would put 3.37 V on nRF pins rated 3.27 V. No other fixed rail does better (a 3.0 V rail lets the nRF's outputs overdrive the SX1262 and GNSS inputs), so bring-up measures TP VDD_NRF against TP 3V3 (procedure 07). One domain (RAK's single 3.3 V configuration) is a rev C candidate.
- **REG0 stays a linear regulator.** The firmware does not enable REG0's DC-DC, so it does not matter whether RAK fits the module's L10 inductor (RAK4630 datasheet schematic note, unresolved).

**MCU: RAK4630-8-SM-I** (EU868, IPEX connectors for LoRa and BLE; its RF pads are disconnected). The LoRa and BLE antennas use pigtails, so the board has no LoRa or BLE RF trace. The pin plan keeps the WisBlock pins the firmware already uses:

| Function | nRF52840 | Pad | Note |
| --- | --- | --- | --- |
| I2C SDA / SCL | P0.13 / P0.14 | 4 / 5 | IMU 0x6A, the only device on the bus; 4.7 kΩ pull-ups |
| GNSS UART: nRF RX / TX | P0.15 / P0.16 | 6 / 7 | 1 kΩ in series with nRF TX |
| GNSS EXTINT | P0.05 | 40 | |
| GNSS power, active low | P1.02 | 26 | Same pin as WisBlock's GNSS power enable |
| 3V3 enable | P0.20 | 10 | 1 MΩ pull-down |
| IMU INT1 / INT2 | P0.21 / P0.19 | 11 / 9 | INT1 carries the impact interrupt, on the WisBlock's accelerometer pin (ADR 0139) |
| QSPI flash CS, SCK, IO0–IO3 | P0.26, P0.03, P0.30, P0.29, P0.28, P0.02 | 34, 29, 33, 32, 31, 30 | The WisBlock slot SPI pins (ADR 0054). Nordic limits P0.02, P0.03 and P0.28–P0.30 to standard drive and 10 kHz near its radio (PS Table 61); accepted with the firmware mitigations of 21.7 (ADR 0124) |
| SOS button | P0.31 | 39 | As on the bench (spec 10); through 1 kΩ, with an ESD array at the pad |
| Buzzer PWM | P0.04 | 41 | |
| Charger CE, active high stops charging | P0.09 (NFC1) | 13 | 100 kΩ pull-down; UICR.NFCPINS set to GPIO once the firmware drives it (ADR 0124). P0.10 (pad 12) stays unused: NFC pads driven apart leak 1–10 µA |
| Vibration motor | P1.04 | 28 | |
| Status LED, active low | P1.03 | 27 | |
| Charger CHG / PGOOD, active low | P0.24 / P0.25 | 23 / 24 | Open drain; nRF pull-ups |
| SWD and reset | SWDIO, SWDCLK, P0.18 | 19, 18, 17 | Tag-Connect TC2030 footprint; its VCC pin is VDD_NRF |
| Free | P0.17 / P1.01 | 8 / 25 | Unconnected since the LIS2DH12 was removed (ADR 0139) |

**GNSS (21.5).** MAX-M10S on UART:
- VCC on GNSS_3V3, and V_IO on the same rail through R20, a 0 Ω link beside the pin (21.5); V_BCKP on 3V3, for hot starts while GNSS_3V3 is off. The 4.7 µF at VCC decouples both pins; u-blox asks for no capacitor of its own on V_IO.
- RF chain (ADR 0124): U.FL for an off-board patch antenna → bias-T tap → 47 pF C0G DC block → EPCOS B39162B4300F210 SAW filter → RF_IN. The SAW–LNA–SAW front end of the integration manual's Fig. 37 rejects the tag's own 869 MHz, +22 dBm transmitter (40–45 dB at 810–1453 MHz; rated +20 dBm there). The SAW takes no DC (data sheet: VDC 0 V), hence the block; RF_IN is DC-blocked inside.
- The active-antenna bias-T (VCC_RF → 10 Ω → node → 27 nH → antenna side, 10 nF from the node to GND; integration manual Fig. 28) has footprints but is not fitted. It must not be fitted as it is: into a shorted antenna 10 Ω passes 0.33 A, about 1 W in an 0402, and VCC_RF sources 250 mA at most (data sheet Table 12). u-blox's own 10 Ω circuit has a supervisor that cuts the supply (Fig. 37); this board has none. An active antenna needs a resistor sized for the short, or that supervisor.

**Sensors and storage**
- **LSM6DSVETR IMU** (ADR 0139), ±16 g plus gyroscope, the one motion sensor. Its wake-up function raises the impact interrupt on INT1. SA0 is tied low: address 0x6A. JLCPCB places it on Economic PCBA, unlike the LSM6DSV32X it replaced, which has the same package and pinout.
- **Removed before the order** (ADR 0139): the LIS2DH12 accelerometer and the SPA06-003 barometer, with their capacitors and the barometer's pull-up. Their references (U5, U7, C16, C19, R13) are retired, so no other part was renumbered (21.9).
- **P25Q32SH 4 MB QSPI NOR flash** for session logs (ADR 0050). Deep power-down 0.3 µA typical, 5 µA maximum.

**Rider interface**
- **SOS button:** wire pads, nRF pull-up. It is the one input wired off the board, so an H5VU13U ESD array sits at the pad and 1 kΩ in series protects the nRF pin. Pressed, the pin reads 0.24 V against the 13 kΩ pull-up: a solid low, and a valid SENSE wake from System OFF (ADR 0059).
- **Buzzer: MLT-8540H magnetic,** 2.7 kHz, 85 dB at 10 cm. It runs from VSYS (3.0–4.4 V, inside its 2.5–4.5 V range) through an AO3400A, with a flyback diode. The firmware drives it at 2.7 kHz (`tag_rev_b::BUZZER_FREQ_HZ`).
- **Vibration motor:** wire pads, from 3V3 through an AO3400A, with a flyback diode. C22, 100 nF from 3V3 to GND at the pads, keeps the motor's brush noise off the rail the SX1262 and the GNSS share (F-059). It sits above the pads, far enough in to clear the rail rule of 21.6 (distances in `hw/tag/review.md`).
- **One status LED.**

**Dock:** four wire pads (VBUS, D−, D+, GND) for the wires from the USB-C port board (ADR 0080, spec 23.6). The port board carries the sealed receptacle and the CC pull-downs. There is a TVS on VBUS and an ESD array on D+/D−.

### 21.5 GNSS swap path

The u-blox MAX footprint is shared by the MAX-M10S, the MAX-M10N (with a lower-power mode) and the MAX-M11N, u-blox's F11 platform. The M11N is at engineering samples in October 2026 and can't be bought yet. To make a later swap a part change rather than a redesign:

- **UART only.** The M10N and M11N have no I2C; on the M11N, pins 16 and 17 are not connected. SDA and SCL stay open.
- **One 3.3 V design.** VCC and V_IO share one rail and VIO_SEL is left open, which suits all three (M11N V_IO 2.85–3.6 V).
- **Firmware.** The firmware configures the receiver with UBX-CFG-VALSET, which the M10 and newer accept, and parses NAV-PVT. The legacy CFG messages used for the ZOE-M8Q went away with the RAK12500 (ADR 0038). The SPG 7.0x (M11) interface description is not public yet.
- **Antenna options.** The bias-T footprints allow an active antenna later.
- **Quectel L76K (ADR 0143).** The reference kit's receiver has the same 18-pad land pattern, and its firmware path is the one tested (spec 10.1). The rev B image finds the receiver at boot, so a board with an L76K takes the same image and the same updates as one with a MAX (ADR 0038). To fit one, leave R20 unfitted: the L76K's pin 7 is reserved and "must be left floating" (L76K Hardware Design V1.0, Table 4), where the MAX has V_IO. Nothing else changes:
  - pin 5 (WAKEUP, active low, pulled up inside) is on P0.05, which the firmware never drives;
  - pins 13 and 15–18 (ANTON, reserved, SET) are open on the board; SET open selects GPS and BeiDou;
  - VCC 2.7–3.4 V, rising in under 40 ms with V_BCKP up first (sections 3.4, 6.2): the soft start takes 1–2 ms and V_BCKP is on 3V3;
  - reflow peak 246 °C at most (section 8.3), so soldered by hand as the MAX is (21.6);
  - FL1 passes 1572–1578 MHz, so an L76K on this board receives GPS and QZSS only: BeiDou B1I (1561 MHz) and GLONASS fall outside the filter. Configure it for GPS alone.
- **Antenna band.** The cheap patch antennas are 1575.42 ± 5 MHz, so the receiver is configured for GPS, Galileo and QZSS (SBAS optional), without BeiDou B1I or GLONASS, unless the antenna covers them.

### 21.6 Manufacturing

**JLCPCB Economic PCBA with four parts soldered by hand: proposed** (ADR 0124; `hw/research/2026-10-06-manufacturing.md`, procedures 09 and 18). Economic takes 4-layer boards, single-sided placement and 2–50 pieces, and the 42 × 38 mm board as it is: no panel and no rails, which Standard needs and this outline fits badly (validation F-080). Its reflow is a fixed 255 ± 5 °C, so JLC leaves these four parts off and they are soldered with an iron:

| Part | Reflow peak allowed | Why by hand |
| --- | --- | --- |
| U4, MAX-M10S | 245 °C (integration manual Table 46, p. 86) | Too hot: exceeding it "may permanently damage the device" (p. 85). Its 18 pads are on the module's edge, with none underneath |
| J3, U.FL | 250 °C (Hirose data sheet, p. 7) | Too hot |
| BZ1, MLT-8540H buzzer | 250 °C, at most 10 s above 245 °C (specification 5.1, p. 4) | Too hot |
| J2, JST-PH battery connector | Not published | Four large pads, and it saves a loading fee |

`tag.py` marks them `hand=True`: fitted on the board, but out of JLC's BOM and CPL, and without solder paste.

**Not settled: FL1, U3 and the tooling holes.** JLC places FL1 and U3, and neither suits an iron: FL1's pads are under its body, and U3 has 44.
- **FL1, the GNSS SAW filter.** Its data sheet names a soldering profile, "S_6001", without giving it. The same maker's B4327 allows a 250 °C peak and nothing at 255 °C (its data sheet, p. 16), so Economic is probably too hot for FL1 as well.
- **U3, the RAK4630.** RAK publishes no limit.
- **Tooling holes.** Economic requires two or three, 1.152 mm and unplated, in opposite corners, and JLC adds them where they are missing (its help page, updated 2026-09-09). Our corners hold three M2 holes, and the charger with C1, so JLC is asked first where they would go (procedure 09).
- **The board is not ordered on Economic until FL1, U3 and the holes have an answer** (section 19). If FL1's is below 260 °C, either the filter changes to one rated for it (ADR 0124, Open questions) or the order goes to Standard (below).

**Reflow limits are recorded.** Every part table has `reflow_c`, the peak its maker allows, with the source; 0 means none is published. `just hw-check` fails when a part JLC places has a limit below Economic's 260 °C, and `just hw-fab` lists the placed parts without one. Besides FL1 and U3 those are small semiconductors, which J-STD-020 classes at 260 °C by their size. JLC's order page does not warn: it lists U4, J3 and U3 as "Economic and Standard".

**Fixed fees per order** (JLC's price page, updated 2026-10-22; not a quote):

| | Economic, four parts by hand | Standard, every part |
| --- | --- | --- |
| Setup | $8.18 | $25.56 |
| Stencil | $1.53 | $8.21 |
| Parts | $3.07 per extended part; basic and preferred load for free | $1.53 per BOM line, basic ones too |
| Fixture and packing | none | $16.92 |
| **Rev B** | **about $37** | **about $101** |

**The BOM** (`just hw-check` prints the counts): 29 lines for JLC, 9 of them extended. The four hand-fitted parts are bought separately (section 18).

**Stock** is JLC's own, not LCSC's: the two are counted separately, and JLC assembles from its own. C12's C23733 (basic) was at 0 at LCSC and 2.6 million at JLC on 2026-12-17.

**Estimated cost per board.** Variant "full", landed in Switzerland, from JLC's published fees with a ~$45 BOM, not a quote: about $76 at 5, $66 at 10, $58 at 20, $54 at 50. The BOM is nearer $35, so subtract about $10. The estimate dates from October, with JLC placing every part on Economic; the live quote replaces it.

**Quantity:** 5 boards. That covers the float test (helmet, vest and board at once), a spare and the bench. Rev C follows the float test (21.1), so extra boards would likely be wasted.

**If the order goes to Standard PCBA** (`hw/research/2026-10-15-jlc-reflow.md`).
- It reflows at 240 ± 5 °C, within every limit above, so JLC can place all the parts: `hand=True` comes off in `tag.py` and `fab.REFLOW_PEAK_C` becomes 245.
- It needs a board or panel of at least 70 × 70 mm with rails, and rails on two edges alone do not reach that (F-080): draw a panel frame first. The PCBA remark asks for ≤ 245 °C at the module and 40–60 s above 217 °C.
- **Rails go on the top and bottom edges** (the 42 mm ones). Breaking a rail off flexes the board beside it, and a flexed ceramic part (capacitor, NTC) cracks. None sits within 3.2 mm of those two edges (`layout.edges`, 21.9) except one in the top-right corner, accepted (F-064; distances in `hw/tag/review.md`):
  - **C1, the charger's 2.2 µF input.** An 0402 rated 25 V keeps about 0.9 µF at 5 V (Samsung CL05A225KA5NUNC data sheet, DC-bias curve), against TI's 1–10 µF and the 0.39 µF the 1 µF part kept (F-020). An 0603 would keep more, but a larger chip cracks sooner and sits nearer the edge. It lies along the edge, the orientation a break line strains least, and moving it away from the edge moves it away from U1's IN pin. A crack has three outcomes:
    - *open:* U1 loses its input bypass, and D1 still clamps the hot-plug ringing; charging works;
    - *hard short:* the dock's supply current-limits and the tag does not charge, which shows at the dock;
    - *resistive short,* the usual flex-crack failure: while docked, the supply drives watts into the 0402 inside the sealed shell, next to the cell, during unattended charging. Nothing on the board limits it. It is the one hazardous outcome.
    - Off the dock nothing happens: below VBAT + VIN(DT), U1 turns its IN-to-OUT FET off, and "pulling the input to ground will not discharge the battery" (BQ24073 datasheet SLUS810N, 9.4.1 Sleep Mode, p. 31). The cell never feeds the crack, so the tag on the water is unaffected.
  - **Mitigations,** cheapest first:
    - the orientation C1 already has;
    - rails routed off, or their break tabs kept away from the top-right corner (procedure 09);
    - a soft-termination 2.2 µF 0402 for C1 (Yageo CS, Walsin SH), whose polymer layer fails open. No such part was found in JLC's library; ask before ordering;
    - a dock that limits its current, a requirement for the port board (23.6).
- Parts nearest the left and right edges (J2, J3, BZ1, C21) are in `hw/tag/review.md`; those edges carry no rail.

**Other notes:**
- The MAX-M10S is MSL 4.
- **Finish.** OSP is free and flat enough for the module pads; ENIG became a paid finish at JLCPCB in July 2026. JLC's table for Economic lists only HASL and ENIG (F-081), though its newsroom offers OSP there too: procedure 09 checks the order form. The board's stack-up must name the finish ordered, because the Gerber job file carries it (validation F-014).
- **Hand soldering on OSP:** solder the four parts soon after opening the bag. The coating has been through one reflow by then and protects less (procedure 18).
- Lead time is about 5–8 working days plus shipping.

### 21.7 Firmware changes for the custom board (ADRs 0036, 0105)

Implemented in `fw-tag`'s board module `board/rev_b.rs` (10.9), behind the `board-rev-b` feature (`just fw-flash-tag-rev-b`). The WisBlock build stays the default for the reference kit, and `just fw-build` builds both. The generated `tag_rev_b.rs` holds the pins, which the module names by net; `fw_board::rev_b` holds the other facts. Unverified on hardware until procedure 07 runs.

- Enable 3V3 (P0.20) after REGOUT0 is set, before touching the SX1262 or the sensors. Keep the SX1262 and sensor pins low or disconnected while 3V3 is off, so nothing back-powers them.
  - **Check REGOUT0 first.** `embassy_nrf::init` only warns when UICR already holds another REGOUT0 value, because UICR bits only clear without an erase. In high-voltage mode, if REGOUT0 is not 3.3 V, the firmware logs it and goes to soft off with 3V3 unpowered. The fix is an erase (procedure 07 step 3).
  - **Drive GNSS_EN_N (P1.02) high 5 ms before enabling 3V3** (`GNSS_GATE_SETTLE_MS`). While the rail ramps, the soft-start switch's gate-drain capacitor pulls its gate towards the discharged GNSS_SW node. The 1 MΩ pull-up alone needs about 10 ms to lift it. Without the board's gate-source capacitor (ADR 0059), a floating pin would let the switch half turn on: GNSS_3V3 would reach 1.8–2.8 V. The capacitor holds it off in hardware; driving the pin first is a second guard. `hw/beacon_hw/sim.py` checks both cases.
- GNSS:
  - UBX-CFG-VALSET configuration; NAV-PVT unchanged.
  - Power through the active-low P1.02.
  - The UART exists only while GNSS_3V3 is on ("PIOs must not be driven" in backup mode). The task switches GNSS on, waits `GNSS_BOOT_MS` for the ROM boot, and only then builds the UART. Soft off disconnects every pin, the UART's included, and the switch's gate pull-up turns GNSS off. P0.05 (EXTINT) has no series resistor and is unused: it stays disconnected, never an output.
  - A GNSS power cycle is not a full reset: V_BCKP keeps the backup RAM, so a stored configuration survives it (integration manual p. 73). The full reset is UBX-CFG-RST, or switching 3V3 off.
- Impact interrupt from the LSM6DSVETR at 0x6A on INT1 (P0.21), `fw_board::lsm6dsv` (ADR 0139): wake-up at ≥ `G_impact` on any axis, gravity included, latched until `ALL_INT_SRC` is read; accelerometer only, 120 Hz normal mode, ±16 g; gyroscope off. The WisBlock build keeps the LIS3DH plan.
- Battery via SAADC VDDHDIV5 instead of AIN3 and the divider factor.
- Buzzer at 2.7 kHz on P0.04. Each sound ends with one PWM period at duty 0 with inverted polarity, then the PWM is disabled, so the MOSFET gate idles low. With normal polarity, duty 0 is high for the whole period. No NFC pin is used, so the rev A build leaves UICR.NFCPINS at its default; only the WisBlock build, whose buzzer is on P0.09, enables embassy-nrf's `nfc-pins-as-gpio`.
- Charger status from CHG and PGOOD; CHG also holds the status LED on (10.8).
- Status LED on P1.03, active low (`LED_ACTIVE_LOW`), driven as in 10.8.
- Soft off (ADR 0057). Every EasyDMA peripheral (UARTE0, TWIM0, SPIM2, QSPI, SAADC, PWM0, USBD) is stopped and disabled first: the nRF52840 PS asks that EasyDMA transfers have ended before System OFF.
- New drivers, on the existing I2C and QSPI buses: the IMU and the QSPI flash. v0 identifies both in a boot self-test, uses the IMU only for the impact interrupt, and parks the flash in deep power-down; the logging drivers come with the features that use them (spec 20).
- The parked flash's inputs are held at the rails: CS high, SCK and IO0–IO1 low, IO2 (WP#) and IO3 (HOLD#) high, by the nRF's pulls. Its 0.3 µA deep power-down figure assumes no input floats, and dropping embassy-nrf's QSPI driver leaves them floating.
- **The flash driver proper (with the feature that logs, ADR 0124):**
  - the QSPI pins are set to standard drive after embassy-nrf's init, which selects high drive: Nordic limits P0.02, P0.03 and P0.28–P0.30 to standard drive and 10 kHz near its radio (PS Table 61);
  - the QSPI clock runs at 4 MHz or less;
  - no flash write during a BLE connection, and BLE is tested while the flash is busy;
  - the P25Q32SH ships with QE = 0, so quad mode needs QE written with the 2-byte status write (01h) or 31h; a 1-byte write clears QE, CMP and SRP1 (P25Q32SH data sheet p. 36). Its JEDEC ID is 85 60 16, which the boot self-test checks.
- **Charger CE (P0.09):** left to its pull-down (charging enabled), so UICR.NFCPINS stays at its default, until ADR 0125 (proposed) adds charge supervision; then the rev B build enables embassy-nrf's `nfc-pins-as-gpio`.

### 21.8 Layout (ADRs 0062, 0066 and 0104)

The board is rev B, `hw/tag/tag-rev-b.kicad_pcb`. The board file is the source of truth for placement, routing, zones and silkscreen (21.9). Connectivity comes only from the netlist. Rev A's generated layout (`tag_layout.py`, `just hw-layout`, position parity and the layout-input digest) is retired (ADR 0104); ADRs 0062 and 0064 record it.

**Stack-up:** JLC04161H-7628, 4 layers, 1.6 mm, entered in KiCad's Board Setup.

**Fab limits** (ADR 0140). DRC enforces JLCPCB's multilayer capabilities (jlcpcb.com/capabilities/pcb-capabilities, read 2026-11-15) and is never looser than them. The minimums sit in three places: Board Setup in rev B's `.kicad_pro`, the mask web in the board's own setup, and whatever Board Setup cannot express in `tag-rev-b.kicad_dru`. `layout.drc` refuses a board that lacks either file. kicad-cli ignores a rule written without units, and even a malformed file, without a word. So every custom rule has a planted-fault test, and a test holds the `.kicad_pro` minimums to JLC's.

| Limit | JLC | Enforced | Where |
| --- | --- | --- | --- |
| Copper clearance | 0.09 track/space, 0.10 pad–track, 0.15 SMD pad–pad | 0.15 | Board Setup: one floor covers all three |
| Track width | 0.09 | 0.127 | Board Setup |
| Via drill / diameter | 0.15 / 0.25; below 0.2 / 0.45 costs extra | 0.2 / 0.45 | Board Setup: a cost rule, not a fab limit |
| Annular ring | PTH 0.15 minimum (0.20 recommended); vias 0.05 | 0.15 | Board Setup: applies to vias and PTH pads |
| Hole to copper | via 0.2, PTH 0.28 | 0.28 | Board Setup |
| Inner-layer PTH hole to copper | 0.3 | 0.3 | `.kicad_dru` |
| Hole to hole | via 0.2, pad 0.45 | 0.2, pads 0.45 | Board Setup, `.kicad_dru` |
| NPTH | 0.5 | 0.5 | `.kicad_dru` |
| Copper to edge | 0.2 routed, 0.4 V-cut | 0.4 | Board Setup: JLC may V-cut the rails (21.6) |
| Mask web | 0.10 green, 0.13 black and white | 0.13 | Board setup: every colour stays possible. J3's footprint opens the mask between its pads on purpose (the pour is cut away there) and allows the bridge |
| Silkscreen text | 1.0 high, 0.15 stroke | 1.0 / 0.15 | Board Setup |
| Silkscreen to pad | 0.15 | 0.10 | `.kicad_dru`. KiCad's stock 0402 footprints sit at 0.10, and JLC trims silkscreen inside its 0.15 at the pad (ADR 0140) |
| Silkscreen to silkscreen | none | 0.10 | Board Setup, cosmetic |
| Silkscreen line width | 0.15 | not checked by DRC | Stock footprints draw 0.12 (validation F-044) |
| SMD pad | 0.25 × 0.25 | 0.25 | `test_layout.py`; D2, D6 and FL1 are at the limit |

**Net classes** are saved in rev B's `.kicad_pro`:

| Rule | Value | Note |
| --- | --- | --- |
| Signal tracks | 0.127 mm, 0.15 mm clearance | |
| Supply tracks | 0.25 mm | About 0.8 A at a 10 °C rise |
| Vias | 0.3 mm drill, 0.6 mm diameter | |
| Copper to edge | 0.3 mm | |
| GNSS RF chain (net class `rf`: GNSS_ANT, GNSS_SAW, GNSS_RF; 0.2 mm clearance) | 0.36 mm | 50 Ω over the In1 ground plane (prepreg 0.2104 mm, Er 4.4). EMerge field solver (`just hw-em`, ADR 0132): it reads the narrowest and widest gap to the top pour and the stitching vias from the board, and writes the impedance as grounded coplanar waveguide and as microstrip, with and without an assumed solder mask, to `hw/validation/sim/gnss_feed_z0.md`. The feed passes while every case stays within 44–56 Ω, a return loss above 24 dB. JLC's calculator is the authority. J3 → C21 → FL1 → RF_IN, about 5.5 mm in all, electrically short at 1575 MHz. The unfitted bias-T taps the antenna node at C21's pad, with no stub (ADR 0124) |

**Layers.**
- In1 is a solid ground plane: the reference under the RF feed and the F.Cu routes.
- In2 is the 3V3 plane (ADR 0063), so the most widespread supply needs no routing. B.Cu routes reference it, and the decoupling capacitors tie it to ground at high frequency. That is enough for the slow buses and full-speed USB.
- The outer layers carry the routes and a ground pour, islands removed. SMD pads connect solidly; through-hole pads get thermal relief, because the dock, button and motor wires are soldered by hand.
- Ground stitching (ADR 0142): every point of an outer ground pour lies within 8 mm of a GND via, measured along the copper, so a sliver between tracks cannot pass on a via just across a track. The 8 mm is an *initial guess* (`layout.STITCH_MM`): copper tied to ground at one end resonates as a quarter-wave stub, and 8 mm in FR4 resonates near 4.5 GHz, above BLE's 2.48 GHz, the highest band on the board, with margin. B.Cu needs it most: its neighbour is the 3V3 plane, so vias are its only tie to ground.
- No tracks or pads under the RAK4630 or the MAX-M10S bodies on F.Cu (keepouts). Ground is poured under both modules on both outer layers and stitched by GND vias under them, tented on both sides: u-blox asks for ground below the MAX-M10S on the top and second layer, and the RAK4630 has no pads on its underside. TP6, a GND test pad on B.Cu under the RAK4630, sits in that pour.
- No via inside a solder pad, except the four under U1's exposed pad (ADR 0059): an open hole in a pad wicks solder away from the joint (F-067).
- No copper and no vias near bare holes: the Tag-Connect legs and the mounting holes.

**Autorouting** (`just hw-route DSN SES`; Java and the pinned Freerouting 2.4.1, fetched once with its SHA-256 checked):
1. Export a Specctra DSN from the board in KiCad, after the hand routing (21.9).
2. The command marks In1/In2 as power planes. Freerouting routes with one thread and up to 120 passes, with its own fanout stage and neckdown off, so every track keeps its net-class width. Its Java runs behind a dead local proxy: it otherwise calls home ("New version available").
3. Import the session in KiCad, then clean up by hand.

**Checks in `just hw-check`:**
- KiCad DRC: zero errors, including courtyard overlaps and unconnected items, and zero warnings, silkscreen included;
- netlist parity: every PCB pad carries exactly the netlist's net;
- ground stitching: the zones refilled on a copy, then each outer GND pour piece's farthest point from a GND via along the copper (`layout.stitching`). It also draws the distance map of both outer layers to `hw/out/stitching.png`, which CI keeps as a run artifact; `just hw-stitching` runs this check alone;
- the JLC CPL offsets.

The board checks have planted-fault tests on copies of the board: a pad moved to the wrong net must fail netlist parity and DRC, a track thinner than the signal class must fail DRC, and an assembled part flipped to the bottom must fail the order check. `layout.drc` refuses a board without its `.kicad_pro`, because KiCad would otherwise run on its default rules.

**Order files** (`just hw-fab`, `hw/out/fab/`): zipped Gerbers and drill, the BOM, and a CPL corrected for JLC's footprints. They come from rev B (ADR 0067, 21.9).
- The Gerbers clip silkscreen at the solder mask, and the drill file comes with a drill map, as JLCPCB's KiCad guide asks.
- Footprints JLC leaves empty (the bias-T, not fitted, and the four parts soldered by hand, 21.6) get no paste: the Gerbers are plotted from a copy of the board without their paste apertures (ADR 0139), since KiCad plots paste for every footprint. The board keeps its library footprints.
- The CPL reads each position from the board file, so it always matches the Gerbers (ADR 0064).
- `just hw-jlc` (online) imports the EasyEDA footprint of every part JLC places, fits it to ours by pad number, and stores the rotation and centroid offset in `hw/parts/jlc_cpl.toml`.
- A pad of JLC's whose number ours does not have (a connector's mounting tabs) must still land on one of our pads. Without that, a battery connector with its two pins swapped fitted at 180° and passed, its tabs on bare board.
- Pads that share a number (a connector's ground pads) are fitted as a set: their centroid sets the shift, and each JLC pad is scored against the nearest of ours with its number.
- Every part JLC places lands. Notable corrections: LDO and flash 270°, the MOSFETs 180°.
- **Matching by pad number cannot prove polarity** where JLC's footprint numbers its pads differently. A part table maps JLC's pad numbers onto ours where they differ (`jlc_pads`), and the fit applies it: the LED's (C2286: JLC pin 1 = anode, ours = cathode) was placed reversed until ADR 0124. The buzzer's EasyEDA footprint numbers all four corner pads. So polarized parts are still checked in JLC's placement preview before paying (procedure 09).

**Not done virtually.** Giorgio's review in KiCad before ordering, especially:
- the USB pair (short and unmatched, which is acceptable at full speed);
- the GNSS area;
- the supply routing.

Remaining steps:
- the order (procedure 09, rev B; ADR 0067);
- bring-up of the first rev B boards (procedure 07), which also verifies the firmware port (21.7);
- the CE/RED plan (section 22).

### 21.9 Rev B layout (ADR 0066)

Rev B is the same circuit as rev A on a compact board, laid out by hand. Its board file `hw/tag/tag-rev-b.kicad_pcb` is the source of truth for placement, routing, zones and silkscreen. Rev A is retired (ADR 0104).

**How it is edited.**
- In KiCad, live through Konnect or by hand. KiCad's own Python on the closed board only does what the IPC API cannot: bulk removal, rule areas, the title block, the stack-up and the Specctra session import. Never text edits.
- Netlist changes: SKiDL, then KiCad's *Import Netlist* with `hw/out/tag-rev-b.net` (written by `just hw-check`), matching by reference, footprints not replaced. Footprints carry the netlist's library IDs. The import clears each footprint's fabrication attributes (not in BOM, not in position files, do not populate): set them again on the board-only and unfitted parts (test pads, jumpers, wire pads, the bias-T), or the paste layer covers the unfitted ones.
- SKiDL numbers parts in creation order, so a part added after the layout is created at the end of `tag.build()` (re-entering its block's `Group`); anywhere else it would renumber every later part and the import would scramble the board (ADR 0124).
- A part removed after the layout retires its reference where it was created (`retire` in `tag.build()`), so the later parts keep theirs. KiCad's Python then removes its footprint, the tracks of the nets that die with it and the stubs it leaves, on the closed board (ADR 0139).
- Routing: the supplies, the GNSS RF feed and the USB pair by hand; the rest with the pinned, offline Freerouting (`just hw-route`, 21.8), then cleaned up by hand.

**Targets.**
- Outline at most 50 × 50 mm (JLCPCB's cheapest 4-layer tier, likely), as small as the rules allow. Corners rounded.
- JLCPCB Economic PCBA: every part JLC places on the top. The board-only test pads and solder jumpers go on the bottom.
- The rules, net classes and planes of 21.8. Stack-up JLC04161H-7628, entered in KiCad's Board Setup (the APIs cannot write it).
- Parts grouped by the netlist's blocks (`tag.BLOCKS`), in rows and columns on a 0.25 mm grid, rotations in steps of 90°. Wire pads and connectors on the edges. Decoupling capacitors within 1 mm of their pins, on the same side.
- Battery-fed capacitors (VSYS, VBAT) at least 2.5 mm from every edge (21.8, the LDO input; `layout.edges`).
- Silkscreen: 1.0 mm text, 0.15 mm stroke, one font, upright, never over pads or other silkscreen. The board is too dense for consistent designators, so they all sit on the fab layer; the silkscreen keeps outlines, pin-1 marks, wire-pad and connector labels (the dock's VBUS pad reads `5V`), the LED label, and on the bottom the test-pad and jumper labels, the revision and the Sealambda mark (12 mm high, its pupil centred in the eye so the clear ring around it is 0.25 mm, above JLCPCB's 0.153 mm silkscreen minimum). The board's name is not chosen yet.

**Checks.** `just hw-check` runs KiCad DRC (zero errors, zero warnings) and netlist parity on rev B (21.8). It also measures every decoupling capacitor, pad edge to pad edge, to the pin `tag.py` names for it, else to the nearest supply pin on its net, and fails above 1 mm unless `layout.DECOUPLING_ACCEPTED` gives the reason. It fails when a ceramic part's pad (a capacitor or an NTC) is within 3.2 mm of the top or bottom edge (21.6, the rails), or a battery-fed capacitor's within 2.5 mm of any edge, unless `layout.EDGE_ACCEPTED` gives the reason. Each accepted entry carries the worst value accepted: a part that drifts past it fails, and so does an entry the part no longer needs. It fails when a via's drilled hole lands on a solder pad, unless `layout.VIA_IN_PAD_ACCEPTED` names the pad (U1's exposed pad, 21.8). Board measurements are read from the outline's top-left corner, wherever the board sits on KiCad's page. Each layout iteration is committed as `layout: <what changed>, area X mm², DRC N`.

**Order files (ADR 0067).** Rev B is the board that gets ordered. `just hw-fab` exports `hw/tag/tag-rev-b.kicad_pcb` into a fresh `hw/out/fab/`: `tag-rev-b-gerbers.zip`, `tag-rev-b-bom.csv` and `tag-rev-b-cpl.csv`, with 21.8's export options and CPL corrections.
- It refuses to write anything unless rev B has no DRC errors or warnings, no netlist-parity problems, every assembled part has a JLC offset that lands, and every assembled part sits on the top (the CPL is top-only, as Economic PCBA is).
- Ordering procedure: 09.

### 21.10 Pre-order validation (ADR 0123)

Rev B is ordered only when the firmware is tested on the WisBlock reference kit and a datasheet-backed validation of the schematic and the PCB says it is ready, or Giorgio accepts its open findings. The plan is `hw/validation/PCB_VALIDATION_PLAN.md`; this section says where this repository differs. The rest of the toolchain stays as 21.2–21.9 describe it. The survey behind that choice is `hw/research/2026-10-14-ai-native-hardware-stack.md`.

**Independent of `hw/parts/`.** Pinouts, pin functions, land patterns, electrical limits and support circuitry are checked against the datasheet PDFs, each finding citing page and table. The part tables are what is under review, not the evidence. The PDFs are fetched into `hw/validation/datasheets/` (not committed) and listed with their URLs and SHA-256 in `hw/validation/parts.md`.

**Part numbers resolve.** `metadata` only checks that an LCSC number is present, and `just hw-jlc` fits footprints by pad number. A real C-number for the wrong part in the same package (another 0402 value, another SOT-23-5 LDO) passes both. Every LCSC number is looked up online and must resolve to the table's MPN, value and package.

**Where the plan differs:**

| Plan | Here |
| --- | --- |
| Output in `review/` | `hw/validation/`, on a `review/validation` branch. The design files are never edited; fixes go through `tag.py` and the board afterwards |
| nRF reference schematic, crystals, DC/DC | Inside the RAK4630: checked against RAK's module datasheet and schematic. Only the module's pads and REG0 mode (ADR 0035) are on our board |
| LoRa and BLE RF layout, matching | N/A: both leave the module on IPEX pigtails. The only RF trace is the GNSS feed (21.8) |
| USB-C CC, D+/D− orientation (3.6) | N/A on rev B; it applies to the USB-C port board (ADR 0080). Rev B checks the dock pads' TVS and ESD |
| Battery divider into AIN (3.7, 6.1) | N/A: VDDH/5 inside the nRF |
| Zephyr board and devicetree pin checker (6.2) | The generated `tag_rev_b.rs` and `just fw-build`. Two peripherals on one pin is a compile error in Embassy, whose pins are singletons; nothing in `fw-tag` calls `steal()` to get around that. Special and reserved pins, analog use, and pads missing from the RAK4630 map become netlist rules in `checks.py` |
| `BRINGUP.md` (7) | Procedure 07, amended with the findings |
| Fab readiness (8) | `just hw-fab` and procedure 09 |
| "Ask before installing large toolchains" | The nRF Connect SDK is not needed. KiCad, ngspice and Java are pinned as spec 4 says |

**Findings that a script can check** move into `just hw-check` as rules, each with a planted-fault test (21.3). So far:
- reserved and special pins, through the RAK4630 pad map;
- decoupling capacitors near their pin on the board: pad edge to pad edge to the named pin, 1 mm (21.9). A capacitor that cannot meet it goes on `layout.DECOUPLING_ACCEPTED` with its reason, as `schematic.ERC_ACCEPTED` does;
- ceramic parts off the rail edges and battery-fed capacitors off every edge (21.6, 21.9), with `layout.EDGE_ACCEPTED`;
- the board size stated in the README and here matches the board file (`test_docs_state_the_board_size`).

**[HW] items stay UNVERIFIED** until Giorgio runs them: battery polarity against the real cell, the 1:1 print with real parts, the fab's impedance calculator and DFM upload, and enclosure fit.

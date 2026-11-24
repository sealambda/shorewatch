# PCB Validation Plan

**Board:** nRF-based digital board with GNSS module, LoRa module, buzzer, button, USB, battery connector, debug header
**Design tool:** KiCad
**Purpose:** a phased, datasheet-backed review of the KiCad project, run before any boards are ordered. It is written as instructions to the reviewer, a coding agent working phase by phase, with a person deciding on every finding. The output is a written report.

For this repository, spec 21.10 says where the plan is adapted, and the report is [`REPORT.md`](REPORT.md).

---

## How to work (read first)

### Method

The review is adversarial. Every part of the design counts as unchecked until it has been compared with a datasheet, a reference design or a tool's output.

- Your job is to **find problems**, not to confirm that the design is fine.
- Do not assume any design decision was deliberate.

Boards designed quickly fail in predictable ways. Weight your effort toward these four:

1. Footprints whose pad numbering or land pattern doesn't match the real part.
2. Pin assignments that look plausible but are wrong:
   - swapped TX/RX
   - wrong power pins
   - pins used for functions they don't support
3. Support circuitry the datasheets require but the design is missing:
   - decoupling, crystals, DC/DC inductors
   - matching networks, pull-ups, protection
4. RF layout that passes DRC but performs badly.

Two limits to keep in mind:

- A clean ERC/DRC proves very little.
- Simulation only proves the schematic behaves *as drawn*. It cannot catch a schematic that doesn't match the real parts.

Datasheet-backed review is therefore the core of this plan. Simulation supports it.

### Rules

**Do not modify the design files.**
- This covers `*.kicad_sch`, `*.kicad_pcb`, `*.kicad_pro` and the libraries.
- Put all review output in `review/`.
- Propose changes in the report; the human decides.
- Scratch copies (e.g. for simulation) go in `review/sim/`.

**Use git.** Work on a branch `review/validation` and commit after each phase.

**Evidence or it didn't happen.**
- Every check marked PASS must cite its source, which is one of:
  - a datasheet filename with page, section or table
  - a reference design
  - a tool output file
- Never rely on memory for pinouts, pin functions, electrical limits or land patterns.

**If you can't verify something, mark it UNVERIFIED.**
- Examples: a missing datasheet, a check that needs physical parts, or a check that needs a fab-specific tool.
- Say exactly what is needed to verify it. Don't guess.

**Script the mechanical checks.**
- Write scripts (Python preferred) for anything that can be checked mechanically.
- Save them in `review/scripts/`.
- Make them re-runnable so the checks can be repeated after design changes.

**Only stop when blocked** (see Phase 0.5). Otherwise continue through all phases and collect questions in the report.

**Ask before installing large toolchains** (KiCad, nRF Connect SDK).

### Finding format

Record every finding in `review/REPORT.md` using this table:

| ID | Severity | Phase | Location | Finding | Evidence | Recommendation | Status |
|----|----------|-------|----------|---------|----------|----------------|--------|
| F-001 | BLOCKER | 3 | U1 pin 12 / net GNSS_TX | … | `docs/datasheets/xxx.pdf` p.14, Table 3 | … | OPEN |

Severity levels:

- **BLOCKER**: the board will not work or may be damaged.
- **MAJOR**: likely malfunction, poor RF performance, or significantly reduced battery life.
- **MINOR**: the board works but should be improved (DFM, robustness, testability).
- **QUESTION**: needs a decision or information from the human.

Every check gets one of four statuses:

- **PASS**, with evidence.
- **FAIL**, which creates a finding.
- **UNVERIFIED**, stating what is needed.
- **N/A**.

---

## Phase 0: Inputs and tooling

### 0.1 Tooling

Check that each tool is available and record versions in the report. If a tool is missing, list what the human needs to install.

- [ ] `kicad-cli version`.
  - Command flags differ between KiCad versions, so check `kicad-cli <command> --help` before use.
- [ ] KiCad Python API (`import pcbnew`). This is the preferred way to inspect the board.
  - Fallback: `kiutils` or plain S-expression parsing.
- [ ] `ngspice`.
- [ ] nRF Connect SDK / Zephyr (`west`).

### 0.2 Project files

- [ ] Locate the project files:
  - `.kicad_pro`
  - all `.kicad_sch` files, including hierarchical sheets
  - `.kicad_pcb`
  - project-local symbol and footprint libraries
  - `.kicad_dru` (custom design rules), if present
- [ ] **If there is no schematic** (the PCB was written directly):
  - Stop and report a BLOCKER.
  - The board cannot be reviewed without a schematic that represents the design intent.
  - Ask the human how to proceed.

### 0.3 Parts list

Create `review/parts.md` covering:

- every non-passive part
- the key passives: crystal(s), inductors, antenna-path parts, current-setting resistors

| Ref | Role | Exact MPN | Package | Datasheet file | MPN source (symbol field / BOM / inferred) |
|-----|------|-----------|---------|----------------|---------------------------------------------|

- [ ] Use the MPN from the symbol fields if present.
- [ ] Flag any part with no MPN.
- [ ] Flag any MPN whose package doesn't match its footprint.
- [ ] Get the datasheets into `docs/datasheets/`.
  - If you have web access, download them from the manufacturer's site.
  - Otherwise list exactly which ones the human must provide.
- [ ] Required at minimum:
  - **nRF**: the Product Specification for the exact variant, plus Nordic's reference schematic and layout for that package.
  - **GNSS**: the module datasheet and its hardware integration manual.
  - **LoRa**: the module/chip datasheet and its reference design or hardware integration guide.
  - **Supporting parts**: regulator(s), charger, protection parts, USB-C connector, battery connector, buzzer, button, ESD parts, antennas.

### 0.4 Requirements

Write `review/REQUIREMENTS.md`. Ask the human for anything unknown.

- **Battery**
  - chemistry and capacity
  - whether the cell has a built-in protection circuit
  - connector type
  - polarity of the *actual* battery that will be used
- **Charging**: is the battery charged from USB? What is the max charge current?
- **USB role**: power only, or data (CDC serial, DFU, mass storage)?
- **Battery life**: target life and duty cycle (GNSS fix interval, LoRa TX interval and power, BLE use).
- **LoRa**: region/band (e.g. EU868, US915) and max TX power.
- **GNSS**: constellations and fix requirements.
- **Mechanical**: enclosure dimensions and the required button, USB and antenna positions.
- **Manufacturing**: fab and assembly house, layer count, stackup and fab capabilities.

### 0.5 Blocking conditions

Stop and ask the human if any of these is true:

- There is no schematic.
- The exact MPNs for the nRF, GNSS or LoRa parts are unknown.
- The key datasheets for those parts are unavailable.

---

## Phase 1: Project integrity (automated)

```bash
mkdir -p review/out
kicad-cli sch erc --format json --severity-all --output review/out/erc.json <project>.kicad_sch
kicad-cli pcb drc --format json --severity-all --schematic-parity --output review/out/drc.json <project>.kicad_pcb
kicad-cli sch export netlist --format kicadxml --output review/out/netlist.xml <project>.kicad_sch
kicad-cli sch export bom --output review/out/bom.csv <project>.kicad_sch
kicad-cli sch export pdf --output review/out/schematic.pdf <project>.kicad_sch
kicad-cli pcb export pos --format csv --units mm --output review/out/positions.csv <project>.kicad_pcb
```

- [ ] **ERC**: summarize every error and warning.
  - Don't dismiss warnings as noise.
  - Either explain each one or record it as a finding.
- [ ] **DRC**: same treatment. Pay special attention to:
  - schematic-parity errors (PCB and schematic out of sync)
  - unconnected items
- [ ] **Design rules**: confirm DRC runs with the fab's real rules:
  - min track and space
  - min drill
  - annular ring
  - hole-to-copper
  - silkscreen clearances
  - If the project uses KiCad defaults, raise a QUESTION asking for the fab's capabilities.
- [ ] **Footprint provenance**: list every footprint and its library.
  - Flag any footprint not from KiCad's official libraries or a manufacturer source. These get full verification in Phase 4.
  - Footprints that exist only inside the board file, with no library, are the highest risk.
- [ ] **Symbol provenance**: same check for symbols. Custom symbols are the most common source of pin-number errors.
- [ ] **Completeness**: every symbol has a footprint, and every footprint has a symbol.

---

## Phase 2: Requirements, architecture, power budget

- [ ] **Block diagram**: draw it as Mermaid in `review/ARCHITECTURE.md`, showing:
  - power flow: USB → charger → battery → regulators → loads
  - signal flow: nRF ↔ GNSS, LoRa, buzzer, button, USB, debug
- [ ] **Part choices**: verify them against the requirements.
  - **USB data**: if needed, the nRF variant must have a USB peripheral. For example, the nRF52840, nRF52833 and nRF5340 do; the nRF52832 and nRF54L15 do not. Verify in the Product Specification.
  - **Peripherals**: enough GPIOs and peripheral instances for everything used at the same time:
    - UART for GNSS
    - SPI for LoRa
    - PWM for the buzzer
    - SAADC for battery measurement
    - USB
    - debug UART, if any
  - **Regulators**: input range, output voltage and current capability vs. the loads.
- [ ] **Power budget**: build a table in `review/POWER_BUDGET.md`.
  - List the current of every part in each state, each with a datasheet citation. The states are:
    - deep sleep and idle
    - GNSS acquisition and GNSS tracking
    - LoRa TX at the configured power, and LoRa RX
    - BLE active
    - buzzer on
    - USB connected
  - From the table, compute:
    - **Peak simultaneous current** (e.g. LoRa TX + GNSS acquisition + nRF active + buzzer). Check that the regulator, battery, connector and traces can supply it. Note that LoRa TX at high power, e.g. an SX1262 at +22 dBm, can exceed 100 mA on its own.
    - **Average current** for the stated duty cycle, and from it the estimated battery life.
    - **Sleep-current contributors**: regulator quiescent current, and leakage paths such as dividers, pull-ups and LEDs.
  - Nordic's Online Power Profiler and Semtech's LoRa calculator are web tools that give better numbers. List the parameters the human should enter into each.
- [ ] **Reference designs**: find these and record them to compare against:
  - Nordic reference schematic and layout for the exact nRF package
  - LoRa chip/module vendor reference design
  - the reference circuit in the GNSS module's hardware integration manual
  - open-source boards with the same combination of parts.
    - nRF52840 + LoRa + GNSS is common in the Meshtastic ecosystem, e.g. the LilyGo T-Echo and RAK4631-based designs.
    - Use their published schematics only as a sanity comparison, never as an authority over the datasheets.

---

## Phase 3: Schematic review

### 3.1 Build the pin map (scripted)

Write `review/scripts/pinmap.py`.

- **Input**: the netlist.
- **Output**: `review/out/pinmap.csv`, plus one Markdown table per IC/module.
- **Columns**: refdes, pin number, symbol pin name, net, other pins on the same net.

Then add these columns for every IC and module:

- datasheet pin name
- datasheet pin function/requirement
- status
- evidence

Check **every** pin, including NC, power, ground and the exposed pad. Common failures:

- symbol pin numbers that don't match the datasheet
- power pins left unconnected
- exposed pad not grounded
- "NC" pins that the datasheet actually says to connect, e.g. to GND

### 3.2 Power

**Battery input**

- [ ] **Polarity**: compare the battery connector's pin 1 across footprint, symbol and the actual battery.
  - JST-PH battery polarity is **not standardized** between vendors.
  - Mark UNVERIFIED until the human confirms against their real battery.
- [ ] **Reverse-polarity protection**: present and rated.
  - For a P-MOSFET, check Vgs and Vds ratings.
  - For a diode, check the drop at peak current.
- [ ] **LiPo protection** (over-discharge, over-current, short circuit): present either on the board or in the battery pack.

**Charging and power path**

- [ ] **Charger**:
  - charge-current set resistor value vs. battery capacity and USB supply
  - termination settings
  - status pin usage
  - thermistor input handled per the datasheet
- [ ] **Power path**:
  - behavior when USB and battery are both present
  - no back-feeding into VBUS
  - load sharing between USB and battery

**Regulators and supplies**

- [ ] **Regulator(s)**:
  - Input range covers the full battery range (e.g. LiPo 3.0–4.2 V) and USB 5 V.
  - Dropout is acceptable at low battery.
  - Output current covers the peak budget from Phase 2.
  - Input and output capacitor types and values follow the datasheet.
  - The enable pin is not floating.
- [ ] **nRF power configuration**:
  - Check that normal-voltage mode (VDD) or high-voltage mode (VDDH) is wired consistently with the Product Specification.
  - If the nRF's internal regulator supplies other parts, check its current limit.
- [ ] **nRF DC/DC**:
  - If DC/DC mode is intended, the required inductor(s) and capacitors are present per the reference design.
  - If they are absent, firmware must never enable DC/DC. Record this as a note.
- [ ] **GNSS backup supply** (V_BCKP or equivalent): connected per the datasheet for fast hot start, or tied off as specified if unused.
- [ ] **LoRa PA supply**: decoupled per the reference design, and able to deliver the TX peak.
- [ ] **Decoupling**: every power pin of every IC has the values and count of capacitors the datasheet or reference design requires.

### 3.3 nRF microcontroller

- [ ] **Support circuit**: compare it against Nordic's reference schematic for this package:
  - decoupling and DEC pins
  - the 32 MHz crystal and its load caps. Compute the load caps from the crystal's CL and the stray capacitance.
  - the optional 32.768 kHz crystal. If it is absent, note that the internal RC oscillator will be used, at a higher power cost.
- [ ] **nRF antenna**: if BLE is used, the antenna and matching network follow the reference.
- [ ] **Special pins**: none of these are misused:
  - crystal pins
  - reset pin
  - SWD pins
  - NFC pins. On the nRF52840, P0.09/P0.10 are NFC pins by default and must be configured as GPIO if used as GPIO.
  - pins the Product Specification recommends for low-frequency I/O only (those near the radio)
  - analog pins. Battery measurement must use an analog-capable (AIN) pin.
- [ ] **Reset**: pull-up and capacitor per the datasheet, and reset is available on the debug header.
- [ ] **USB**:
  - The VBUS pin is connected; it is needed for USB detection.
  - D+/D− go to the correct pins.
  - USB-related decoupling (e.g. DECUSB on the nRF52840) follows the reference.

### 3.4 GNSS

- [ ] **UART**: nRF TX → GNSS RX, and GNSS TX → nRF RX.
  - Check the direction from the datasheet pin descriptions, not from the net names.
  - Check that logic levels are compatible.
- [ ] **Control pins** (RESET, PPS/timepulse, EXTINT/standby): each connected to an nRF GPIO or tied off as the datasheet specifies.
- [ ] **Antenna** (patch, chip or external):
  - The feed follows the integration manual.
  - Active antenna bias is supplied, with current limiting, if needed.
  - An external LNA/SAW is present if the module requires one.
- [ ] **Startup**: the supply ramp and backup-supply requirements are met.

### 3.5 LoRa

- [ ] **SPI**:
  - SCK, MOSI, MISO and NSS have the correct direction.
  - NSS has a defined state at boot (pull-up).
- [ ] **Control lines**:
  - For an SX126x, BUSY, DIO1 (IRQ) and NRESET are connected to nRF GPIOs.
  - For an SX127x, the equivalent lines (DIO0, etc.) are connected.
  - Interrupt lines are on GPIOs that support the required interrupt/wake behavior.
- [ ] **Bare chip**:
  - TCXO present, and its DIO3 control if used.
  - RF switch control via DIO2 or a GPIO.
  - Matching network for the chosen band per Semtech's reference.
- [ ] **Module**: antenna pin, any required external matching, and module-specific pins all connected per the module datasheet.
- [ ] **Antenna or connector**: rated for the band.

### 3.6 USB-C

- [ ] **CC pulldowns**: CC1 and CC2 **each** have their own 5.1 kΩ pulldown to GND (sink role).
  - A single resistor shared by both lines is a classic error.
  - It breaks charging from C-to-C cables and chargers.
- [ ] **D+/D− pins**: both A6/B6 (D+) and A7/B7 (D−) are connected, so the connector works in either orientation.
- [ ] **ESD protection**: on D+ and D− (and on VBUS/CC as appropriate), placed near the connector.
- [ ] **VBUS**:
  - decoupled, with input protection
  - within the ratings of everything downstream
  - connected to the nRF VBUS pin if USB is used
- [ ] **Shield**: the connection follows a chosen strategy, and that strategy is documented.

### 3.7 Buzzer, button, battery measurement, debug

**Buzzer**

- [ ] Identify the type: magnetic transducer, piezo transducer, or active (self-oscillating).
- [ ] For a magnetic buzzer:
  - a transistor driver with a flyback diode
  - a correctly sized base/gate resistor
  - current within the GPIO and supply limits
- [ ] For PWM drive, the drive frequency matches the buzzer's resonant frequency.

**Button**

- [ ] pull-up (internal or external)
- [ ] ESD protection if the button is exposed
- [ ] a debounce strategy
- [ ] if the button must wake the chip from System OFF, it is on a GPIO that can do so. Check this for the chosen variant in the Product Specification.

**Battery measurement**

- [ ] a divider into an AIN pin
- [ ] at maximum battery voltage, the ADC input stays within range for the planned reference and gain
- [ ] divider current in sleep is acceptable (or the divider is switched)
- [ ] the divider's source resistance is compatible with the SAADC acquisition time per the Product Specification

**Debug header**

- [ ] at minimum: SWDIO, SWDCLK, nRESET, VTref (VDD) and GND
- [ ] the pinout matches a standard connector (e.g. 10-pin 1.27 mm Cortex Debug, or Tag-Connect) and the debugger to be used
- [ ] optionally, a UART for logs

### 3.8 General

- [ ] No IC input is left floating. Check each datasheet's requirements for unused pins.
- [ ] Every net with only one connection is explained.
- [ ] Capacitor voltage ratings are adequate, including MLCC DC-bias derating on 5 V and battery rails.
- [ ] Net names are meaningful. This makes the layout review easier.

---

## Phase 4: Footprint verification

This is the highest-risk area. Do the following for **every** non-passive part and every connector.

**Extract the pad data**

- [ ] Write `review/scripts/footprints.py`, using `pcbnew` or `kiutils`.
- [ ] For each pad, extract: pad number, position, size, shape, drill and layers.

**Compare against the datasheet's recommended land pattern / mechanical drawing**

- [ ] pad count
- [ ] numbering order and pin-1 location
- [ ] pitch
- [ ] pad sizes
- [ ] body outline
- [ ] exposed pad size, and paste coverage (paste windowing for large exposed pads)

**Cross-check numbering and markings**

- [ ] For every pin: **symbol pin number = footprint pad number = datasheet pin number**. Join `pinmap.csv` with the pad data to check this.
- [ ] Courtyard and silkscreen pin-1 markers are present, on the correct corner.

**Connectors and modules**

- [ ] USB-C: the footprint matches the exact MPN (mounting style, shell tabs, pad layout).
- [ ] Battery connector: orientation and pin 1 vs. the real battery lead.
- [ ] Debug header: pinout matches the debugger.
- [ ] Modules: the antenna region and keep-out from the module datasheet are drawn on the footprint or the board.

**BOM and 3D models**

- [ ] Each BOM MPN's package matches its footprint (e.g. 0402 vs 0603, SOT-23-5 vs SOT-23-6, QFN body size).
- [ ] 3D models are assigned. They help the visual check, but the models themselves may be wrong.

**Paper test**

- [ ] Export a 1:1 PDF:

  ```bash
  kicad-cli pcb export pdf --layers F.Cu,F.Paste,F.Silkscreen,F.Courtyard,Edge.Cuts --output review/out/top_1to1.pdf <project>.kicad_pcb
  ```

  Layer names differ between versions (e.g. `F.SilkS` vs `F.Silkscreen`).
- [ ] Add a **human task**: print at 100% scale and place the real parts on the printout.

---

## Phase 5: Layout review

Use the `pcbnew` Python API for measurements where possible. Render the layers for visual inspection:

```bash
kicad-cli pcb export svg --layers F.Cu,In1.Cu,In2.Cu,B.Cu,Edge.Cuts --output review/out/layers/ <project>.kicad_pcb
```

KiCad 9+ also has `kicad-cli pcb render` for 3D images.

### 5.1 Stackup and ground

- [ ] **Layer count**: 4 layers (signal / GND / power / signal) is strongly preferred for a board with GNSS, LoRa and BLE. If the board is 2-layer, report a MAJOR finding with reasoning.
- [ ] **Ground plane**: solid and unbroken under all RF sections, along the full length of every RF trace.
- [ ] **Return paths**: no signal crosses a split or gap in its reference plane.
- [ ] **Ground vias**: one near every IC ground pad and every decoupling capacitor.

### 5.2 RF

**Trace geometry**

- [ ] Identify every RF net: the antenna feeds for nRF BLE, GNSS and LoRa.
- [ ] Compute the 50 Ω trace geometry (microstrip or grounded coplanar waveguide) for the actual fab stackup.
  - Script the calculation.
  - Mark the final values UNVERIFIED until they are confirmed with the fab's impedance calculator.
- [ ] Measure the actual RF trace width and gap, and compare them with the computed values.

**Routing**

- [ ] RF traces are short, with no unnecessary vias and no sharp 90° corners.
- [ ] Matching components are placed per the reference design.
- [ ] Ground stitching vias run along both sides of the RF traces, and around the board edge near the antennas.
- [ ] No fast or switching signals run near or under the RF paths.

**Antennas**

- [ ] **Keep-out**: check every copper layer (tracks, zones and pads) for copper inside each module's or antenna's keep-out region, as given in its datasheet. Script this check.
- [ ] Antennas are at the board edge, oriented per their datasheets.
- [ ] The GNSS and LoRa antennas are as far apart as practical.
- [ ] The GNSS antenna is away from DC/DC switch nodes, crystals and fast digital signals.

### 5.3 Power and decoupling

- [ ] **Decoupling placement**: script a check of each decoupling capacitor's distance to the IC power pin it serves, and its via path to ground.
  - Flag anything over ~3 mm for review.
  - This is a heuristic; compare with the datasheet or reference placement.
- [ ] **DC/DC layouts** (external regulator and the nRF's internal DC/DC):
  - The input cap → switch → inductor → output cap loop is compact, per the datasheet's layout guidance.
  - The switch node is small and away from RF.
- [ ] **Track widths**: sufficient for peak current on the battery, VBUS, regulator-output and LoRa-supply nets.
  - Use an IPC-2152 estimate, scripted.
  - Check that power paths have enough vias.
- [ ] **Crystals**:
  - close to the nRF, with short traces
  - no other signals routed underneath
  - grounded per the reference design

### 5.4 Signals

- [ ] **USB D+/D−**:
  - routed as a differential pair (≈90 Ω differential)
  - length-matched and short, with no stubs
  - ESD parts near the connector
- [ ] **SPI and UART**: reasonable lengths, and not routed through RF areas.
- [ ] **Net classes**: defined and applied for power, RF and USB.

### 5.5 Mechanical and DFM

**Board and enclosure fit**

- [ ] The board outline is closed, and its dimensions match the enclosure.
- [ ] Mounting holes are present, correctly sized, with clearance.
- [ ] The USB connector sits at the board edge with the correct overhang.
- [ ] The button is reachable.
- [ ] Antenna placement is compatible with the enclosure (no metal nearby).

**Markings and assembly**

- [ ] Silkscreen:
  - reference designators are readable and not on pads
  - polarity marks for the battery, diodes and buzzer
  - board name, version and date
- [ ] Fiducials and tooling holes, if a fab will assemble the board.
- [ ] Parts on one side where possible, to reduce assembly cost.

---

## Phase 6: Simulation and virtual validation

Simulation only checks behavior *as drawn*, so run it after Phases 3 and 4.

### 6.1 SPICE (ngspice) on analog sub-circuits

**Approach**

- Don't simulate the whole board. There is no SPICE model of the nRF.
- Build small standalone test circuits in `review/sim/`, either as ngspice netlists or KiCad sub-schematics.
- Use the values from the real schematic, and vendor SPICE models where available.
- If you simulate from KiCad sub-sheets, `kicad-cli sch export netlist --format spice` produces the netlist.
- For each circuit, record:
  - what was simulated
  - where the models came from
  - the results (plots or numbers)
  - the pass criteria

**Circuits to simulate**

- [ ] **Battery divider → ADC**:
  - ADC input voltage across the full battery range (e.g. 3.0–4.2 V for LiPo) vs. the SAADC input range at the planned gain/reference
  - sleep current through the divider
  - settling time with the planned acquisition time and any filter capacitor
- [ ] **Reverse polarity / power path**:
  - behavior in four cases: battery reversed, USB only, battery only, and both
  - voltage drop at peak load
  - MOSFET Vgs within its ratings at maximum input
- [ ] **Buzzer driver**:
  - transistor saturation at the drive voltage
  - base/gate drive current within GPIO limits
  - the flyback diode clamping the inductive spike
  - peak supply current
- [ ] **Button**: the debounce RC time constant (if there is one), and behavior with the internal pull-up value from the Product Specification.
- [ ] **Regulator during a LoRa TX load step**: check output droop if a vendor model exists. Otherwise estimate from the datasheet's load-transient specs and mark UNVERIFIED.
- [ ] **USB-C CC** (optional): check that 5.1 kΩ per CC line gives the correct voltage against a source's Rp.

### 6.2 Firmware build validation (Zephyr / nRF Connect SDK)

This is the most valuable virtual test for a digital board. It forces every pin to be assigned and catches impossible configurations.

**Board definition**

- [ ] Create a custom board definition in `review/firmware/boards/` for the exact nRF variant.
  - Derive it from `pinmap.csv` (devicetree + pinctrl).
  - Follow the board-porting guide for the installed SDK version.
- [ ] Include every peripheral:
  - UART for GNSS
  - SPI plus control GPIOs for LoRa. Use the matching Zephyr binding (e.g. `semtech,sx1262`) with its reset, busy, DIO1 and RF-switch properties.
  - PWM for the buzzer
  - `gpio-keys` for the button
  - an ADC channel for battery measurement
  - the USB device (if used)
  - the debug UART (if any)
- [ ] Configure the NFC pins as GPIO if they are used as GPIO.
- [ ] Enable DC/DC only if the required inductors exist on the board.

**Build**

- [ ] Write a minimal test app in `review/firmware/app/` that initializes every peripheral.
- [ ] `west build` it. The build must succeed with no devicetree warnings.

**Pin checker**

Zephyr does **not** detect two peripherals assigned to the same pin, and it does not check anything against the schematic. Write `review/scripts/check_dt_pins.py` to do both. It must:

- [ ] extract every pin from the devicetree/pinctrl
- [ ] flag any pin that is used twice
- [ ] flag pins that don't exist on the chosen package
- [ ] cross-check every devicetree pin against `pinmap.csv` (the correct net on the correct pin)
- [ ] flag use of reserved or special pins: crystal, reset, SWD, NFC, low-frequency-only, and non-AIN pins used for ADC

**Bring-up firmware**

- [ ] Extend the test app into bring-up firmware for Phase 7. It should cover:
  - an LED blink
  - logging over RTT or UART
  - GNSS UART echo (expect NMEA output)
  - a LoRa SPI read of a known register/status
  - a buzzer beep
  - a button event
  - a battery ADC reading
  - USB CDC enumeration

**Optional: Renode**

- [ ] Renode can emulate the nRF52840 to smoke-test the firmware logic. This validates the firmware, not the PCB.

### 6.3 Deliberately not planned (and why)

- **Signal integrity (IBIS models)**: SPI at a few MHz, UART and full-speed USB on short traces on a small board don't need it.
- **Full-wave RF/EM simulation (openEMS, HFSS)**:
  - Not needed when you use modules and follow their layout guidelines.
  - Matching networks are tuned on the bench with a VNA.
  - Revisit only for a custom antenna.
- **Thermal and PDN simulation**: the power levels are too low to warrant it.

---

## Phase 7: Design for bring-up

**Check the board for these features**

Propose additions where they are missing.

- [ ] **Test points**: on every power rail (VBUS, VBAT, each regulator output) and on GND.
- [ ] **Isolation points**: 0 Ω resistors or solder jumpers between the regulator output and each major load (nRF, GNSS, LoRa). These allow:
  - staged power-up
  - current measurement, e.g. with a Nordic PPK2
- [ ] **Status LED**: with a way to disable it for low-power measurements.
- [ ] **SWD access**: reachable with the board in its enclosure, or note that it isn't.

**Write `review/BRINGUP.md`**

Write a staged bring-up procedure, with the expected values at each step:

1. **Before power**: visual inspection, then a shorts check between each rail and GND (with the expected resistance).
2. **Power rails**: current-limited supply on VBAT. Measure the rails with the load sections isolated.
3. **nRF**:
   - connect it and flash over SWD
   - check the LED blinks
   - measure sleep current
4. **GNSS**:
   - connect it and check NMEA output
   - get a fix outdoors
   - measure current
5. **LoRa**:
   - connect it and do a register read
   - run a low-power TX test into the antenna or a dummy load
   - test RX
6. **Remaining peripherals**:
   - buzzer
   - button
   - battery ADC calibration
   - USB enumeration
   - charging
7. **RF**: check the matching with a VNA (e.g. NanoVNA) wherever there are matching networks.

---

## Phase 8: Fab readiness

```bash
mkdir -p review/fab
kicad-cli pcb export gerbers --output review/fab/ <project>.kicad_pcb
kicad-cli pcb export drill --output review/fab/ <project>.kicad_pcb
kicad-cli pcb export pos --format csv --units mm --output review/fab/positions.csv <project>.kicad_pcb
kicad-cli pcb export step --output review/fab/board.step <project>.kicad_pcb
```

- [ ] **DRC**: re-run with the fab's rules. Zero errors, and every remaining warning justified.
- [ ] **Gerbers**:
  - all needed layers are present: copper, mask, paste, silkscreen, edge
  - the drill file is present
  - inspect the rendered Gerbers. Use gerbv or KiCad's GerbView; if no viewer is available, make it a human task.
- [ ] **BOM**:
  - every line has an MPN, quantity and footprint/package
  - flag parts that need an availability check at the assembly house
- [ ] **Position file**: sanity-check the rotations. They are a common source of assembly errors for ICs and polarized parts.
- [ ] **Human task**: upload to the fab's online DFM check.

---

## Deliverables

```
review/
├── REPORT.md            # executive summary, all findings, check status per phase
├── REQUIREMENTS.md
├── ARCHITECTURE.md      # block diagram (Mermaid)
├── POWER_BUDGET.md
├── BRINGUP.md
├── parts.md
├── scripts/             # re-runnable checks
├── out/                 # ERC/DRC JSON, netlist, BOM, pinmap, renders, 1:1 PDF
├── sim/                 # SPICE circuits and results
├── firmware/            # board definition + test/bring-up app
└── fab/                 # Gerbers, drill, positions, STEP
```

`REPORT.md` must start with:

1. the overall verdict: **ready to order** or **not ready**
2. a count of findings by severity
3. the top 5 issues
4. every UNVERIFIED item, with what is needed to verify it
5. the questions for the human

---

## Human-only checks (list these in REPORT.md)

**Before ordering**

- [ ] Battery polarity checked against the actual battery.
- [ ] 1:1 printout checked with the real parts placed on it.
- [ ] RF trace geometry confirmed with the fab's impedance calculator.
- [ ] Fab DFM upload done, and part availability checked.
- [ ] Enclosure fit checked.
- [ ] Nordic Online Power Profiler and Semtech LoRa calculator run with the listed parameters.
- [ ] Independent review, e.g. post the schematic and layer images on r/PrintedCircuitBoard.

**At bring-up**

- [ ] VNA tuning and RF tests.

# Review: GNSS block (U4 MAX-M10S-00B, Q2 soft start, J3 U.FL, bias-T)

Adversarial review of rev B, 2026-10-14, branch `review/validation`. Read-only: no design file was changed.

## Sources

| Short name | File | Revision |
| --- | --- | --- |
| DS | `hw/validation/datasheets/max-m10s.pdf`, MAX-M10S data sheet UBX-20035208 | **R08, 30-Jan-2026** (lists MAX-M10S-00B-01, ROM SPG 5.10, mass production) |
| DS-LCSC | `hw/validation/datasheets/max-m10s-lcsc.pdf`, same document number | **R03, 28-Jun-2022**. Same pin table (its Table 9). Differences: ICC_RF abs max 100 mA (R08: 250 mA); the 25–35000 µs/V ramp applies to VCC *and* V_IO (R08: V_IO only). Hardware backup current 32 µA (R08: 28 µA) |
| IM | `hw/validation/datasheets/max-m10s-integration-manual.pdf`, UBX-20053088 | R05, 28-Apr-2026 |
| AO | `hw/validation/datasheets/ao3401a.pdf` | Rev 3.1, Dec 2023 |
| HRS | `hw/validation/datasheets/u.fl-r-smt-1.pdf`, Hirose U.FL series | Nov 1 2016 |
| PS | `hw/validation/datasheets/nrf52840-ps.pdf` | (PDF page numbers given) |
| RT | `hw/validation/datasheets/rt9080.pdf` | |
| Board | `hw/tag/tag-rev-b.kicad_pcb` as saved on disk (the working copy is modified and open in KiCad; fills read from the saved file) | |
| Tool outputs | `hw/validation/out/pinmap.csv`, `pads.csv`, `positions.csv`, `drc.json`, `bom.csv` | |
| Footprint | `/Applications/KiCad/KiCad.app/Contents/SharedSupport/footprints/RF_GPS.pretty/ublox_MAX.kicad_mod` (KiCad 10 library; its description cites the **MAX-M8** integration manual, not M10) | |

Reference designators (from `pinmap.csv` / `bom.csv`): Q2 AO3401A soft-start switch; R7 1 MΩ gate pull-up (`gnss_rpu`); R8 100 kΩ gate resistor (`gnss_rg`); C10 10 nF gate-drain (`gnss_cgd`); C11 100 nF gate-source (`gnss_cgs`); JP3 solder jumper GNSS_SW–GNSS_3V3; C12 4.7 µF and C13 100 nF on GNSS_3V3; C14 100 nF on 3V3 at V_BCKP; R9 1 kΩ in nRF TX → GNSS RXD; J3 U.FL; R10 10 Ω, L1 27 nH, C15 10 nF bias-T (all DNP); TP4 GNSS_3V3.

Board geometry used below (from the board file): U4 at (11.00, 33.55), rotation 180°. Module body (KiCad F.Fab, ±4.85 × ±5.05 mm) spans x 6.15–15.85, y 28.50–38.60. J3 at (2.25, 30.25), rotation 180°.

## Per-pad table (U4)

Datasheet names from DS Table 10 (p9) and IM Table 1 (pp7–8). Board nets from `pads.csv` (U4 rows) and `pinmap.csv`. Pad 3's net is `GNSS_RXD` on the board and `Net-(U4-RXD)` in the KiCad schematic export (naming only; same members R9.2, U4.3).

| Pad | Datasheet name | Requirement (source) | Our net | Status | Evidence |
| --- | --- | --- | --- | --- | --- |
| 1 | GND | Connect to GND (DS T10) | GND (track to via at 16.81, 38.94) | PASS | DS p9 T10; pads.csv U4.1; board |
| 2 | TXD (PIO1, O) | UART TX; leave open if unused (DS T10) | GNSS_TXD → U3.6 (nRF P0.15, RX) direct | PASS (see F8 for tolerance corner) | DS p9; pinmap.csv U3.6/U4.2; tag.py `mcu_pins[6]` |
| 3 | RXD (PIO0, I) | UART RX; internal pull-up 8–40 kΩ at 3.3 V (DS T14) | GNSS_RXD → R9 1 kΩ → GNSS_RXD_MCU → U3.7 (nRF P0.16, TX) | PASS | DS p9, p12 T14; pinmap.csv R9 |
| 4 | TIMEPULSE (PIO4, O) | Shared with SAFEBOOT_N via internal 1 kΩ; "make sure this pin has no load that could pull it low at startup" (IM 3.2.3.3 p29) | not connected | PASS | DS p9 note 15; IM p29 |
| 5 | EXTINT (PIO5, I) | Leave open if unused (DS T10); internal pull-up | GNSS_EXTINT → U3.40 (nRF P0.05) direct | PASS. Firmware leaves P0.05 unconfigured on rev B (`rust/fw-tag/src/main.rs:242-256`, AIN3 use is `board-wisblock` only) | DS p9; pinmap.csv |
| 6 | V_BCKP | 1.65–3.6 V (DS T13); "avoid high resistance on the V_BCKP line" (IM 4.1.3 p73) | 3V3 (direct track), C14 100 nF ≈1 mm away | PASS | DS p12 T13; IM p73 |
| 7 | V_IO | 2.7 V–VCC (max 3.6) with VIO_SEL open (DS T13); ≤ VCC + 0.3 V (IM 4.1.2) | GNSS_3V3 (tied to VCC) | PASS | DS p12 T13; IM p73 Table 42 option 1 |
| 8 | VCC | 1.76–3.6 V (DS T13); ≤ 0.2 Ω series resistance (IM 4.1.1 p73) | GNSS_3V3 | PASS (see check 3.6) | DS p11–12; IM p73 |
| 9 | RESET_N | Leave open if unused; no capacitor to GND (IM 3.2.3.1 p28); internal pull-up 7–13 kΩ (DS T14) | not connected | PASS (see F9: no test pad) | IM p28; DS p12 |
| 10 | GND | Connect to GND | GND (track to via at 5.19, 28.16) | PASS | DS p9 |
| 11 | RF_IN | 50 Ω, DC blocked internally (IM T1 p7; DS T13 note 19); DC ±5.5 V abs max; RF ≤ 0 dBm abs max (DS T12) | GNSS_RF → J3.1 (and L1.2, DNP) | PASS (see F2, F4) | IM p7; DS p11 |
| 12 | GND | Connect to GND | GND (track to via at 4.81, 31.48) | PASS | DS p9 |
| 13 | LNA_EN | Output; "cannot be used for another purpose" (IM T1); left open in the typical design (IM Fig 35 p94) | not connected | PASS | IM p7, p94 |
| 14 | VCC_RF | Output, VCC − 0.1 V, 50 mA operating (DS T13), 250 mA abs max (DS T12; R03: 100 mA) | GNSS_VCC_RF → C15, R10 (both DNP): a ≈5.5 mm trace to empty pads | PASS as built (open in effect); bias-T issues F3 | DS p11–12; board |
| 15 | VIO_SEL | Open = 3.3 V V_IO; GND = 1.8 V (DS T10; IM 4.1.2) | not connected | PASS | DS p9; IM p73 |
| 16 | SDA (PIO2) | Leave open if unused (DS T10) | not connected | PASS | DS p9 |
| 17 | SCL (PIO3) | Leave open if unused (DS T10) | not connected | PASS | DS p9 |
| 18 | SAFEBOOT_N | Leave open if unused (DS T10); "for future service, updates and reconfiguration" (IM 3.2.3.2) | not connected | PASS (see F9) | DS p9; IM p28 |

All three GND pads are on GND, each with its own via; In1 is a solid GND fill under the module (board fill checked at 11.00, 33.55; 8.0, 30.0; 14.0, 36.0). The MAX package has no exposed centre pad (DS Figure 4, p17).

## Checks

| # | Check | Status | Evidence | Notes |
| --- | --- | --- | --- | --- |
| 1.1 | 18 pads, names and numbering match the data sheet | PASS | DS Fig 2 / T10 p9 vs `pinmap.csv` U4 rows | Pin table in `hw/parts/max_m10s.toml` matches R08 and R03, but cites "Table 4" (R08 is Table 10, R03 Table 9): F13 |
| 1.2 | Unused pins: open vs connect | PASS | IM Appendix B.1 p94: "For an absolute minimum design using UART, other PIOs (RESET_N, EXTINT, TIMEPULSE, SDA, SCL, SAFEBOOT_N) can be left open"; DS T10 | LNA_EN and VCC_RF open as in IM Fig 35 |
| 1.3 | GND pads grounded | PASS | `pads.csv` U4.1/10/12 = GND | |
| 2.1 | UART direction by pin number | PASS | DS T10: pin 2 TXD output, pin 3 RXD input. U4.2 → U3.6 = nRF P0.15 (RX in `rust/fw-tag/src/sensors.rs:40`, `rxd: P0_15`); U3.7 = P0.16 (TX) → R9 → U4.3 | |
| 2.2 | Logic levels | PASS (worst-case margins small) | GNSS Vil ≤ 0.63 V, Vih ≥ 0.68 × V_IO, Voh ≥ V_IO − 0.4 V (DS T14 p12). nRF VIH ≥ 0.7 VDD, VOL ≤ 0.4 V at 0.5 mA, IOL ≥ 1 mA at 0.4 V (PS 6.9.3.1, PDF p370) | nRF low through R9 against the GNSS pull-up (min 8 kΩ, V_IO max 3.366 V): I ≤ 0.36 mA, pin ≤ 0.36 mA × (1 kΩ + 0.4 kΩ) ≈ 0.50 V vs Vil 0.63 V: 0.13 V margin. GNSS high 2.83 V min vs nRF VIH 2.43 V max. nRF high ≥ 2.57 V vs GNSS Vih 2.29 V max. Abs-max corner on P0.15: F8 |
| 3.1 | VCC/V_IO tied, 3.3 V, VIO_SEL open | PASS | IM Table 42 option 1 p74; DS T13 | RT9080 ±2 % (RT p1/elec. table): 3.23–3.37 V, inside 2.7–3.6 V |
| 3.2 | V_BCKP on 3V3: range and current | PASS | DS T13 1.65–3.6 V; DS T17 p13: 28 µA in hardware backup (R03: 32 µA), ~3 µA in normal operation (note 29) | BBR is lost whenever 3V3 is off (soft off), by design |
| 3.3 | Behaviour with VCC off, V_BCKP on: no PIO driven | PASS by firmware, not hardware | DS p10: "In hardware backup mode (VCC = 0 V and V_IO = 0 V), PIOs must not be driven." IM 3.6.3.1 p46: "If driving of the PIOs cannot be avoided, buffers are required". Firmware builds the UART only after power-on (`sensors.rs:56-80`); EXTINT unconfigured | No hardware isolation: TXD and EXTINT direct, RXD via 1 kΩ. Off-state level of GNSS_3V3 unverified: F12 |
| 3.4 | V_IO ramp 25–35000 µs/V | PASS (simulation) | DS T12 p11 and note 16. Re-ran `hw/beacon_hw/sim.py` (ngspice via `nix develop`, nothing written): steepest slope 406–804 µs/V, 10–90 % average 417–855 µs/V, 3V3 dip ≤ 30.9 mV, switch drop ≤ 12.9 mV. Power-up with GNSS_EN_N high or floating: GNSS_3V3 peak ≤ 6.3 mV | Margin ×16 on the fast side. Model limits (level-1 FET, resistive load, no module internal capacitance or DC/DC start step) → [HW] scope capture. Bench handling can bypass the soft start: F11 |
| 3.5 | Decoupling on VCC, V_IO, V_BCKP | PASS (N/A in the manual) | IM Fig 22 p74 and Fig 35 p94 show no capacitors; IM gives no value. Board: C12 4.7 µF + C13 100 nF ≈0.85 mm from pad 7; C14 100 nF ≈1 mm from pad 6 | Extra capacitance is ours, sized into the simulation |
| 3.6 | Series resistance ≤ 0.2 Ω on VCC | PASS (estimate) | IM 4.1.1 p73. Q2 RDS(on) ≤ 85 mΩ at VGS −2.5 V (AO p2); actual VGS ≈ −3.0 V (gate = 3.3 V × 100 k / 1.1 M ≈ 0.30 V). GNSS_3V3 route ≈ 13 mm of 0.25 mm track (B.Cu JP3 → via 18.75, 32.4 → F.Cu to pads 7/8): ≈ 25 mΩ at 35 µm copper | Outer copper weight not verified (UNVERIFIED). Sum ≈ 0.11 Ω. Fails with JP3 cut and a meter inserted: F11 |
| 3.7 | Inrush and peak current | PASS | DS p13: "inrush current can go up to 100 mA". Sim corner 33 Ω (100 mA) included; Q2 4 A continuous (AO p1) | |
| 3.8 | Q2 pinout and orientation | PASS (inferred) | AO p1 package drawing: pin-1 dot next to G, S beside it, D alone. AO gives no pin numbers; standard SOT-23 numbering gives 1 G, 2 S, 3 D. Board: Q2.1 GNSS_GATE, Q2.2 3V3 (source), Q2.3 GNSS_SW (drain). Body diode GNSS_SW → 3V3, so 3V3 cannot back-feed GNSS_SW when off | |
| 3.9 | Gate stays off at 3V3 power-up | PASS (simulation) | sim.py power-up corners above; spec 21.7 firmware drives GNSS_EN_N high first | |
| 4.1 | Passive antenna without external LNA | PASS | IM B.1 p93: "the internal LNA provides enough gain for passive antennas"; p94: "no additional RF front-end component is needed" | |
| 4.2 | DC block on RF_IN | PASS | IM T1 p7: "The RF signal line is DC blocked internally"; DS T13 note 19 | No external DC block needed for the bias-T either |
| 4.3 | External SAW for co-located radios | FAIL (no provision) | IM 4.3 p77, 4.3.2 p78 Table 43; DS T12 Prfin ≤ 0 dBm | F2 |
| 4.4 | Bias-T vs IM reference | FAIL (DNP; only matters if fitted) | IM Fig 28 p80, Fig 37 p96, Tables 52–54 p98; DS T12/T13 | F3 |
| 4.5 | RF line: 50 Ω, short, ground | PASS with notes | Spec 21.8: 0.36 mm microstrip over In1. Trace J3.1 (3.775, 30.25) → U4.11 (6.25, 30.25): 2.5 mm, ≈2.4 % of the guided wavelength. F.Cu GND pour runs alongside (fill at 5.0, 29.6 and 4.8, 30.8) at 0.25 mm zone clearance, so it is closer to coplanar than microstrip | Impedance with the coplanar ground not computed (electrically short, effect negligible). Stub to L1: F4. Two GND vias near the trace (5.19, 28.16; 4.81, 31.48); IM p81 asks for the ground "filled with GND vias" |
| 4.6 | ESD on RF_IN | QUESTION | IM 5.1.1 p84 | F15 |
| 5.1 | U4 land pattern vs IM Fig 30 / Table 44 | PASS | IM p82: pitch 1.1 (DS T21 E), pad width K 0.8, corner L 0.7, length M + N = 1.0 + 0.8 = 1.8 mm, pads 1.0 inside the 9.7 mm body edge. KiCad: pads ±4.75 × (−4.4 … 4.4), 1.8 × 0.8 / 1.8 × 0.7; inner edge 3.85 = 4.85 − 1.0; outer 5.65 = 4.85 + 0.8. Corner pad centre 4.4 = 5.05 − 0.65 (DS T21 D) | 18 pads, `pads.csv` U4 rows equal the library |
| 5.2 | Pin 1 location | PASS | DS Fig 2 p9 (top view): pin 1 bottom right, 1–9 up the right side, 10–18 down the left, counter-clockwise. KiCad: pad 1 at (−4.75, −4.4), 1–9 down the left, 10–18 up the right: the same order rotated 180°. Silk pin-1 triangle at pad 1 | |
| 5.3 | Paste vs IM Fig 31 / Table 45 | FAIL (recommendation, not spec) | IM p83: T-shaped paste, 1.4 mm outside the body edge at full width, 0.9 mm inside narrowed to 0.6 (corner 0.5) mm; 12.5 mm overall; 150 µm stencil (p82). KiCad paste = copper (1.8 × 0.8) | F7 |
| 5.4 | Keep-out / courtyard | PASS with note | IM Fig 30 p82: "Keepout Area 11.10x10.10mm" (11.1 along the pad rows). DS p17: de-paneling residual tab P 0–0.6 mm, "Take the size of the de-paneling residual tabs into account when designing the component keepout area". KiCad courtyard ±5.3 mm along the rows, smaller than ±5.55. On the board: RAK4630 courtyard ends at y 27.77 and the u-blox keep-out starts at y 28.0, so no part sits in it | Signal vias and an F.Cu track do: F5 |
| 5.5 | J3 land pattern vs Hirose | PASS | HRS p3 "Recommended PCB Mounting Pattern": GND pads 1.05 × 2.2 mm, 1.9 mm apart (4.0 overall); SIG 1.0 × 1.05 mm, 1.0 mm from the centre line. KiCad: GND 2.2 × 1.05 at ±1.475 (inner gap 1.9, overall 4.0); SIG 1.05 × 1.0 centred 1.525 from the connector centre (1.0–2.05) | |
| 5.6 | J3 "No conductive traces in this area" | PASS (saved fill) | HRS p3. No F.Cu track, via or fill at (2.25, 30.25), (1.6, 30.25), (1.4, 29.6), (2.9, 30.9), (2.25, 29.5). The RF trace leaves the SIG pad away from the centre; GND tracks leave outward | In1 GND and In2 3V3 fills lie underneath (inner layers; the note concerns the mounting surface, "may be covered by insulating material"). Re-check after a re-fill |
| 6.1 | MSL | PASS (info) | DS Table 22 p18: "Moisture sensitivity level (MSL) 4", J-STD-020 and J-STD-033. DS-LCSC same | JLC handling of MSL 4 parts UNVERIFIED |
| 6.2 | Peak reflow vs JLC 255 ± 5 °C | FAIL | IM 5.2 p85: "CAUTION. Risk of device damage. Exceeding the peak temperature of the recommended soldering profile may permanently damage the device." IM Table 46 p86: "Peak reflow temperature 245 °C", 40–60 s above 217 °C. DS 8.2 p19 only: "Reflow soldering is described in the IPC/JEDEC J-STD-020 standard". HRS p7: "250 ç max. for 10 seconds", "Reflow soldering should be performed at a printed circuit surface temperature of 250°C max.", 2 reflow cycles | F1 |
| 7.1 | Ground below module | FAIL (vs IM text) | IM 4.4 p81: "It is recommended to ground the area below the module, on the top and second layer. Avoid signal lines crossing below the module at these two layers." Board: F.Cu rule area (no copper) 7.25–14.75 × 29.45–37.65 under U4; In1 solid GND | F5 |
| 7.2 | Distance from RF/noise sources | FAIL (vs IM guidance) | IM 4.4 p80: "Keep at least a 5 mm distance to any RF component" | F10 |
| 7.3 | Backup battery | N/A | V_BCKP from 3V3 is a deliberate choice; IM 4.1.3 allows any independent supply | |
| 7.4 | RESET_N handling | PASS | IM 3.2.3.1 p28: leave open, no capacitor | Recovery access: F9 |
| 7.5 | Thermal (no heat sources nearby) | PASS | IM p81. Nearest power parts: Q2 (≈7 mm), the LDO U2 and charger U1 are on the other side of the board | |

## Findings

**F1 — BLOCKER (for the order) — reflow peak.** Location: manufacturing, U4 and J3.
- What's wrong: JLCPCB Economic reflows at 255 ± 5 °C (spec 21.6). That exceeds the MAX-M10S recommended 245 °C peak, which u-blox pairs with a damage caution, and also the U.FL-R-SMT-1's 250 °C limit. Spec 21.6 lists only the MAX-M10S.
- Evidence: IM 5.2 p85 caution and Table 46 p86; HRS p7 "Recommended reflow temperature profile", 250 °C max for 10 s at the PCB surface; DS 8.2 p19 defers to J-STD-020.
- Recommendation: add the U.FL limit to spec 21.6 and to procedure 09's question for JLC. Order only with a profile that peaks ≤ 245 °C at the module (Standard PCBA at 240 ± 5 °C, or a JLC confirmation). Otherwise hand-fit J3 after reflow (manual soldering 350 °C for 5 s, HRS p7).

**F2 — MAJOR — no out-of-band filtering provision against the on-board 868 MHz transmitter.** Location: RF_IN path, J3 → U4.11.
- What's wrong: the tag transmits at +22 dBm (`rust/core/src/params.rs:301`) at 868 MHz from an antenna in the same enclosure. The MAX-M10S out-of-band immunity is −35 dBm at 785 MHz and −17 dBm at 915 MHz, and 868 MHz falls between those points. The RF_IN absolute maximum is 0 dBm. The board has no footprint for an external SAW filter. The only filtering is the patch antenna's own selectivity, which is UNVERIFIED.
- Evidence: IM 4.3 p77: "For designs with other radio systems, an external SAW filter may be required to improve the immunity against RF interference"; IM 4.3.2 Table 43 p78; DS Table 12 p11 (Prfin 0 dBm).
- Recommendation: add a 0402 series footprint pair on GNSS_RF for a GNSS SAW, bridged by a 0 Ω resistor until the SAW is needed. Alternatively, make it a [HW] gate in procedure 07: watch C/N0, UBX-MON-SPAN and jamming indication during LoRa TX at +22 dBm with the real antenna placement. A SAW–LNA–SAW part (MAX-M10N-10B, per `hw/research/2026-10-06-gnss.md` §1.2) is another path; its pinout is UNVERIFIED. Severity is MAJOR because the GNSS fix is taken around distress transmissions.

**F3 — MINOR — bias-T topology and ratings (DNP).** Location: R10, L1, C15.
- What's wrong:
  - u-blox puts the 10 nF capacitor at the R–L junction, decoupling the inductor's cold end. We put C15 on the VCC_RF pin side of R10, so the cold end sees 10 Ω to AC ground.
  - VCC_RF feeds the 10 Ω directly, with no switch or supervisor, so a shorted active antenna draws ≈ 3.2 V / 10 Ω ≈ 320 mA. That is above ICC_RF abs max 250 mA (R08) or 100 mA (R03), and above the 50 mA operating limit.
  - R10 would dissipate ≈ 1 W in an 0402. u-blox specifies 0.25 W for R8 (Table 53), and only behind a supervisor.
  - L1 needs > 300 mA rating and > 500 Ω at L1 (Table 54); no MPN is chosen.
- Evidence: IM Fig 28 p80, Fig 37 p96, Tables 52–54 p98; DS Table 12 p11, Table 13 p12; DS-LCSC Table 11.
- Recommendation: if the active-antenna option stays, move C15 to the GNSS_BIAS node and pick an R10 that holds a short inside the VCC_RF limits (e.g. ≥ 68 Ω for ≤ 50 mA, checked against the antenna's supply current). Alternatively, draw the IM Fig 37 supervisor. Record L1's MPN. As built (DNP) there is no effect.

**F4 — MINOR — open RF stub to the DNP inductor.** Location: GNSS_RF track from (4.0, 30.25) to L1.2 at (4.0, 33.515).
- What's wrong: a 3.27 mm × 0.2 mm branch hangs off the RF line and is open while L1 is not fitted. It adds a small shunt capacitance and detunes L1's resonance once fitted. The branch is also narrower than the `rf` class 0.36 mm.
- Evidence: board segments; IM 4.4 p81: "The RF signal line should be as short as possible".
- Recommendation: put L1's pad on the RF trace, so the stub is ≈ 0, and route the bias network away from the line.

**F5 — MINOR — signal copper under the module on F.Cu; top layer not grounded under U4.** Location: U4 body, y 28.5–29.5.
- What's wrong: IM asks for ground under the module on the top and second layers and no signal lines there. Rev B has a no-copper rule area on F.Cu under U4 (spec 21.8). It also has these signals under the body edge (body starts at y 28.5), all tented:
  - an ACC_INT2 F.Cu track at y 28.88 (x 7.48–11.44);
  - signal vias GNSS_EN_N (12.90, 28.80), VDD_NRF (11.25, 28.35), LED_K (13.48, 28.19), VIB_DRV (15.17, 28.23) and ACC_INT2 (6.88, 28.29).
- Evidence: IM 4.4 p81; IM Fig 30 p82 keep-out 11.1 × 10.1 mm; board tracks, vias and zones.
- Recommendation: decide what the u-blox "Keepout Area" means, then do one of:
  - pour GND on F.Cu under the module, inside the pad ring, stitched to In1;
  - keep the rule area but pull it and the signal tracks and vias out to the full 11.1 mm keep-out.

  Record the choice in spec 21.8.

(F6 was dropped: the courtyard note is in check 5.4 and needs no action.)

**F7 — MINOR — paste and stencil.** Location: U4 paste, J3 paste, stencil.
- What's wrong:
  - KiCad's U4 paste equals the copper. u-blox recommends a T-shaped aperture that extends 0.6 mm beyond the copper outside the body and narrows under it, for half-via wetting.
  - u-blox recommends a 150 µm stencil, while Hirose recommends 0.10–0.12 mm for the U.FL.
  - JLC's stencil thickness is UNVERIFIED.
- Evidence: IM p82 ("Recommended stencil thickness is 150 µm"), Fig 31 / Table 45 p83 ("only recommendations"); HRS p7 "(3) Recommended metal mask thickness 0.1 to 0.12 mm".
- Recommendation: a pad-level paste override on U4 per Table 45, or accept KiCad's 1:1 paste explicitly. Ask JLC for the stencil thickness (procedure 09).

**F8 — MINOR — GNSS TXD drives the nRF pin directly.** Location: U4.2 → U3.6 (P0.15).
- What's wrong: the two sides run from different regulators. nRF VDD comes from REG0, −10/+5 % (PS 5.3.8.2, PDF p155): 2.97 V minimum. GNSS V_IO comes from RT9080 ±2 %: 3.37 V maximum. GNSS Voh can therefore reach 3.37 V, above the nRF's VI/O abs max VDD + 0.3 = 3.27 V (PS §9, PDF p972). With UICR erased or under RUI3 (REGOUT0 = 1.8 V, procedure 07 step 2), the overdrive is 1.2 V. The RX direction has R9; the TX direction has nothing.
- Evidence: as cited.
- Recommendation: add 1 kΩ in series with GNSS TXD, mirroring R9. It also limits current into an unpowered GNSS if firmware ever drives P0.15. At 9600–921600 bit/s with a few pF of load, the RC is negligible. Otherwise, accept with a note that the tolerance corner is unlikely.

**F9 — MINOR — no access to RESET_N and SAFEBOOT_N.** Location: U4.9, U4.18.
- What's wrong: V_BCKP comes from 3V3, so a bad BBR configuration survives GNSS power cycles while 3V3 is up. Recovery needs UART commands or a 3V3 cycle. u-blox reserves SAFEBOOT_N for "future service, updates and reconfiguration".
- Evidence: IM 3.2.3.1–3.2.3.2 p28.
- Recommendation: add two bottom test pads, with no capacitors (IM p28: "No capacitor should be placed at RESET_N to GND").

**F10 — MINOR — RF feed close to the RAK4630 and digital routing.** Location: U4.11, J3 and the RF trace vs U3.
- What's wrong: the RAK4630 body edge (y 27.0) is ≈ 3.3 mm from the RF trace (y 30.25) and ≈ 2.5 mm from J3's corner. The module holds the SX1262 PA and RF switch and the nRF radio. The digital routes ACC_INT2, GNSS_EN_N, CHG_N, PGOOD_N, LED_K and VIB_DRV run in the gap.
- Evidence: IM 4.4 p80: "Keep at least a 5 mm distance to any RF component"; positions.csv; board tracks.
- Recommendation: accept for a 42 × 43 mm board, but make it a [HW] check: UBX-MON-SPAN noise floor with the radio idle vs TX, and C/N0 with the board in the enclosure.

**F11 — MINOR — measurement jumper JP3 vs the soft start and the 0.2 Ω limit.** Location: JP3, TP4, procedures 06/07.
- What's wrong: spec 21.4 says JP3 is cut to insert a meter. A meter's burden resistance (ohms on mA ranges) breaks IM 4.1.1's 0.2 Ω limit. Connecting probes, re-bridging JP3 or applying a supply at TP4 while Q2 is on steps V_IO with no ramp control. DS note 16 says a fast ramp "may permanently damage the device".
- Evidence: IM 4.1.1 p73; DS Table 12 note 16 p11.
- Recommendation: procedures 06 and 07 must say to switch GNSS off (GNSS_EN_N high) before cutting, connecting or re-bridging JP3, and never to power GNSS_3V3 from TP4. Measure GNSS current with a low-burden meter, or as a shunt voltage, and accept degraded RF performance during the measurement.

**F12 — QUESTION — GNSS_3V3 level when switched off.** Location: GNSS_3V3 in hardware backup.
- What's wrong: there is no bleed resistor. With V_BCKP at 3.3 V, the off-state V_IO depends on Q2 leakage against the module's V_IO load. The data sheet defines an internal supply switch at V_IO 1.45 V. Whether V_IO settles near 0 V, as the "hardware backup mode (VCC = 0 V and V_IO = 0 V)" definition assumes, is UNVERIFIED.
- Evidence: DS p10 note under Table 11; DS T13 V_IOSWITCH p12; AO IDSS p2.
- Recommendation: add a step to procedure 07: measure TP4 with GNSS switched off for > 10 s. Expect < 0.1 V.

**F13 — MINOR (documentation) — part table citations.** Location: `hw/parts/max_m10s.toml` header.
- What's wrong: it cites "section 3.1 … (Table 4)" for the pins; R08 has Table 10 (R03 has Table 9). The LCSC copy is R03 and differs in ICC_RF abs max (100 vs 250 mA) and in applying the ramp limit to VCC too. Both are satisfied, because VCC and V_IO are tied and the bias-T is DNP.
- Evidence: DS p9; DS-LCSC lines for Tables 9/11.
- Recommendation: fix the table number and record which revision governs.

**F14 — QUESTION — copper finish.** Location: board stack-up setting.
- What's wrong: the board file says `copper_finish "HAL lead-free"`, while spec 21.6 says OSP (free, and flat enough for the module pads). The u-blox documents set no finish requirement.
- Recommendation: align the board setting or procedure 09 with the intended finish.

**F15 — QUESTION — ESD on RF_IN.** Location: J3.
- What's wrong: there is no ESD protection on RF_IN, and the U.FL is exposed when the enclosure is open.
- Evidence: IM 5.1.1 p84: "If there is any risk of touching an exposed antenna area in a non-ESD protected work area, implement proper ESD protection measures in the design."
- Recommendation: accept (sealed enclosure, ESD-controlled assembly) and note it in the procedures, or add a low-capacitance GNSS-rated ESD part.

## UNVERIFIED

- Soft start on real hardware: the simulation uses a level-1 FET and a resistive load, with no module input capacitance or DC/DC start step. Needed: a scope capture of GNSS_3V3 (TP4) at switch-on in procedure 07, with the steepest slope ≥ 25 µs/V.
- LoRa-to-GNSS coexistence and the patch antenna's rejection at 868 MHz (F2). Needed: [HW] C/N0 and MON-SPAN with TX at +22 dBm.
- Antenna feed and sensitivity with the real ground plane ([HW], spec 21.3).
- Outer copper weight of JLC04161H-7628 (used for the supply-resistance estimate).
- RF trace impedance with the 0.25 mm coplanar ground gap: 48.5–48.9 Ω from the EMerge field solver, without solder mask (`sim/gnss_feed_z0.md`, ADR 0132); JLC's calculator not yet checked.
- What u-blox means by "Keepout Area 11.10x10.10mm" (copper, components or both), and which module end carries the de-paneling tab.
- JLC's stencil thickness, reflow profile and MSL-4 handling.
- GNSS_3V3 off-state voltage with V_BCKP present (F12).
- embassy-nrf UARTE pin state (pull) after the UART is dropped. This matters for back-powering in backup mode; it belongs to the firmware review.
- AO3401A pin numbers: the data sheet draws pins without numbers; G = 1 is inferred from the pin-1 dot.
- LCSC C4153167 → MAX-M10S-00B, and C88374 → U.FL-R-SMT-1(80): not looked up here (part-number check, spec 21.10).
- Copper fills read from the saved board file; KiCad has the board open with unsaved or newer changes. Re-check J3's centre and the area under U4 after a re-fill.

# Power block review: tag rev B

Reviewer: Claude, as an adversarial hardware reviewer. 2026-10-14, branch `review/validation`.

**Scope.**
- Dock pads J1 (VBUS) and TVS D1.
- The 10 Ω + 100 nF filter to the RAK4630 VBUS.
- Charger U1 (BQ24073RGTR) and every one of its straps.
- NTC R1.
- Battery connector J2, JP1, and reverse-polarity FET Q1.
- LDO U2 (RT9080-33GJ5) with its EN pull-down, and JP2.
- Every capacitor on VBUS, VBUS_NRF, VSYS, VBAT and 3V3.

**Method.**
- The part tables in `hw/parts/` and the comments in `tag.py` are what is under review. They are not used as evidence.
- Every PASS cites a datasheet page, table or figure, a tool output, or a reference schematic.
- Nets come from `hw/validation/out/pinmap.csv`, pads from `out/pads.csv`, and placement from `out/positions.csv`.
- Vias and stack-up settings were read from `hw/tag/tag-rev-b.kicad_pcb`, read-only.

## Evidence used

| Short name | File | Notes |
| --- | --- | --- |
| BQ | `datasheets/bq24073.pdf`, TI SLUS810N (rev. Oct 2021, addendum 2026) | Page numbers are the PDF's printed page numbers |
| RT | `datasheets/rt9080.pdf`, Richtek DS9080-05 | |
| AO | `datasheets/ao3401a.pdf`, AOS rev 3.1 | |
| SMF | `datasheets/smf5v0a.pdf`, Hongjiacheng SMF series rev 2.2 | |
| JST | `datasheets/jst_s2b-ph-sm4-tb.pdf`, JST PH catalogue p1 | |
| NTC | `datasheets/ncp15xh103.pdf`, **replaced version**: Murata "NTC Thermistors" catalogue, 49 pages, SHA-256 `1098213e…5328bf` | PDF p10: NCP15XH103F03RC is 10 kΩ ±1 %, B25/50 = 3380 K ±1 %, B25/85 = 3434 K. PDF p17 has the R–T table, column NCPppXH103. The first draft of this review used the earlier, wrong file (CJiang FNTC catalogue). Every NTC figure below was redone on the Murata file (F10) |
| PS | `datasheets/nrf52840-ps.pdf`, nRF52840 PS v1.11 | |
| RAK | `datasheets/rak4630/schematic-2.png` | Module VBUS C42 4.7 µF; VBAT_NRF C39 4.7 µF |
| M10 | `datasheets/max-m10s.pdf`, UBX-20035208 R08 | |
| SEM | `datasheets/samsung/<MPN>.html`, fetched 2026-10-14 for this review | See below |

**Samsung DC-bias data (SEM).**
- Source pages:
  - `https://product.samsungsem.com/mlcc/CL10A106KP8NNN.do`
  - `https://product.samsungsem.com/mlcc/CL05A105KA5NQN.do`
  - `https://product.samsungsem.com/mlcc/CL05A475MP5NRN.do`
  - `https://product.samsungsem.com/mlcc/CL05B104KO5NNN.do`
- The pages say they hold typical design-reference data.
- Each page embeds a chart object `"graphType" : "DCBias"`, measured at 25 °C and 1 kHz (`degC 25.0`, `dsDcFre 1000`). Values were read from that object by linear interpolation.
- The pages are not in `datasheets.sha256`, which this review does not edit. Their SHA-256:

| MPN | SHA-256 |
| --- | --- |
| CL10A106KP8NNN | `8f1d9a578baf8c956c8c76956c54a8075aa1022233df0ffd75c89ee56b17ac69` |
| CL05A105KA5NQN | `f665c798d2a2f1bb40ce0fea053e00629c79c8eeddd362c657cbf6567408fd18` |
| CL05A475MP5NRN | `c7a4cb870e8f40c979d63316c78638da79089a7a315d99d4afdb4cb3cff43700` |
| CL05B104KO5NNN | `0afd8d71c56b15492b1f2517463f71fe644c9a4e98ebf81c44657f2f9eb5f6eb` |

| Part (Samsung) | Fitted as | ΔC at 3.3 V | at 4.2 V | at 4.4 V | at 5.0 V | at 5.5 V |
| --- | --- | --- | --- | --- | --- | --- |
| CL10A106KP8NNN, 10 µF 0603 X5R 10 V | C2, C3, C5, C6 | −55.7 % | −65.4 % | −67.2 % | −71.7 % | −74.8 % |
| CL05A105KA5NQN, 1 µF 0402 X5R 25 V | C1, C4 | −42.4 % | −53.4 % | −55.4 % | −60.9 % | −64.7 % |
| CL05A475MP5NRN, 4.7 µF 0402 X5R 10 V | C12 | −48.3 % | −58.7 % | −60.7 % | −65.6 % | −69.0 % |
| CL05B104KO5NNN, 100 nF 0402 X7R 16 V | C7–C9 etc. | −3.9 % | −6.8 % | −7.5 % | −9.5 % | −11.3 % |

The CL10A106 page's temperature curve shows about −15 % more at 85 °C.

## Per-part pin tables

### U1 BQ24073RGTR (QFN-16 + EP)

Datasheet pinout: BQ p7, Fig 7-1 ('72/'73, RGT0016B), and p8–9, Table 7-1.

| Pin | DS name | Symbol name | Net (pinmap) | Required by datasheet | Status |
| --- | --- | --- | --- | --- | --- |
| 1 | TS | TS | Net-(U1-TS) → R1 NTC → GND | 10 kΩ NTC to VSS (Table 7-1) | PASS. The window is a finding (F1) |
| 2, 3 | BAT | BAT | VBAT (C3, Q1.S, TP2) | Battery +, 4.7–47 µF ceramic | PASS on connection. Capacitance: F2 |
| 4 | CE | CE | GND | Low enables charging; do not float | PASS. No firmware control: F1 |
| 5 | EN2 | EN2 | GND | Table 7-2 | PASS |
| 6 | EN1 | EN1 | Net-(U1-EN1) → R4 100 kΩ → VBUS | Table 7-2 | PASS, margin note F7 |
| 7 | PGOOD | PGOOD | PGOOD_N → RAK pad 24 (P0.25) | Open drain, 1–100 kΩ pull-up | PASS, using the nRF's internal 11–16 kΩ pull-up (PS p371). Depends on firmware |
| 8 | VSS | VSS | GND | Ground at all times | PASS. A 0.2 mm F.Cu stub from pad 8 to the EP land, which has 4 GND vias. Board copper, not the package, carries it |
| 9 | CHG | CHG | CHG_N → RAK pad 23 (P0.24) | Open drain, 1–100 kΩ pull-up | PASS, nRF internal pull-up as above |
| 10, 11 | OUT | OUT | VSYS | 4.7–47 µF ceramic | PASS on connection. Capacitance: F2 |
| 12 | ILIM | ILIM | Net-(U1-ILIM) → R3 3.3 kΩ → GND | 1.1–8 kΩ; "leaving ILIM unconnected disables all charging" | PASS |
| 13 | IN | IN | VBUS | 1–10 µF bypass | PASS on connection. Capacitance: F3 |
| 14 | TMR | TMR | NC | Open gives the default timers | PASS |
| 15 | TD | TD | GND | Low enables termination | PASS |
| 16 | ISET | ISET | Net-(U1-ISET) → R2 2.2 kΩ → GND | 590 Ω – 8.9 kΩ, 1 % | PASS. 1 % tolerance UNVERIFIED (U4) |
| 17 | EP | EP | GND, 4 vias of 0.3 mm | Same potential as VSS; soldered (p52, note 3) | PASS on connection. Paste and vias: F11 |

Footprint: KiCad `QFN-16-1EP_3x3mm_P0.5mm_EP1.675x1.675mm`.
- Signal pads are 0.84 × 0.25 mm, centred ±1.456 mm.
- The EP land is 1.675 mm square, with one 1.35 mm square paste aperture.
- It matches TI's **RGT0016C** land pattern (p53): pads 0.6 × 0.24, row centres 2.8 mm apart, EP 1.68. KiCad's pads are longer toe-ward, which is acceptable.
- But BQ Fig 7-1 assigns the '73 to **RGT0016B**, and SLUS810N contains only the RGT0016C drawing (p52–54).
- The addendum lists BQ24073RGTR as "VQFN (RGT)" with two packing variants (p44, p47, p49) and does not say which drawing applies.
- Status: UNVERIFIED (F9).

### U2 RT9080-33GJ5 (TSOT-23-5)

| Pin | DS name (RT p2, "Functional Pin Description") | Net | Status |
| --- | --- | --- | --- |
| 1 | VIN | VSYS | PASS |
| 2 | GND | GND | PASS |
| 3 | EN | EN_3V3 (RAK pad 10, P0.20; R5 1 MΩ to GND) | PASS |
| 4 | NC ("RT9080: without SNS pin"; SNS only on RT9080N) | NC | PASS. "-33GJ5" with no "N" is the part without SNS (RT p1, ordering information) |
| 5 | VOUT | 3V3_LDO (C5) → JP2 → 3V3 | PASS |

Footprint: KiCad TSOT-23-5 puts pad 5 opposite pad 1, which agrees with the RT p2 top view (5, 4 over 1, 2, 3) and the RT p13 outline (e = 0.95). PASS.

### Q1 AO3401A (SOT-23), reverse-polarity switch

| Pin | DS | Net | Status |
| --- | --- | --- | --- |
| 1 | G | GND | PASS |
| 2 | S | VBAT (charger BAT) | PASS |
| 3 | D | BATT_MEAS (JP1 → J2.1 cell +) | PASS |

AO p1 shows D alone on one side and G and S on the other, with the pin-1 dot next to G, but no pin numbers. The numbering 1 = G, 2 = S, 3 = D is taken from the standard SOT-23 convention and that dot. It matches LCSC/AOS usage, but the PDF does not print numbers.

### D1 SMF5.0A (SOD-123F), unidirectional TVS

| Pad | DS | Net | Status |
| --- | --- | --- | --- |
| 1 | K (cathode band, SMF p2) | VBUS | PASS. The KiCad `D_SOD-123F` silkscreen bar is at x = −2.21 mm, beside pad 1 at −1.4 mm |
| 2 | A | GND | PASS |

### J2 JST S2B-PH-SM4-TB, battery

| Pad | Our name | Net | Status |
| --- | --- | --- | --- |
| 1 | BAT+ | BATT_CONN → JP1 → Q1.D | Footprint: PASS. The real cell: UNVERIFIED (U1) |
| 2 | BAT− | GND | As above |
| MP ×2 | MP | not connected | PASS. Solder tabs, 1.5 × 3.4 mm |

Footprint against JST p1, "SMT type, SM4, side entry":
- MP 1.5 × 3.4 mm, 1.6 mm from the MP edge to the first circuit centre, 2.0 mm pitch.
- In KiCad, the MP centres are at ±3.35 and the circuit centres at ±1.0, so the MP-to-circuit spacing is 2.35 = 0.75 + 1.6.
- The overall depth is about 9.2 mm, against JST's "9 min".
- Circuit No. 1 lands on KiCad pad 1 once the drawing is rotated 180° to KiCad's orientation (MP towards the mating side).
- PASS, read from a 400 dpi render of p1.

### J1 dock wire pads

| Pad | Net | Status |
| --- | --- | --- |
| 1 | VBUS | PASS against ADR 0080's port-board amendment: VBUS, D−, D+, GND, with Rd on the port board |
| 2 | USB_DN | — |
| 3 | USB_DP | — |
| 4 | GND | — |

## Checks

| # | Check | Status | Evidence | Notes |
| --- | --- | --- | --- | --- |
| 1.1 | U1 pins vs datasheet | PASS | BQ p7 Fig 7-1; p8–9 Table 7-1; pinmap.csv | See the table above |
| 1.2 | U1 exposed pad and VSS | PASS (connection) | BQ p9 Table 7-1 thermal-pad row; board: pad 8 stub to EP; 4 GND vias at ±0.45 mm | Paste and vias: F11 |
| 1.3 | U1 land pattern | UNVERIFIED | BQ p7 (RGT0016B) vs p52–54 (RGT0016C only) | F9 |
| 1.4 | U2 pins | PASS | RT p2 | |
| 1.5 | Q1 pins | PASS (by convention) | AO p1 | No pin numbers in the PDF |
| 1.6 | D1 polarity | PASS | SMF p2 cathode band; KiCad silkscreen bar at pad 1 | Placement polarity is checked in JLC's preview (procedure 09) |
| 1.7 | J2 pins and land | PASS (footprint) | JST p1 SM4 side-entry | Cell polarity: U1 |
| 2.1 | EN1/EN2 truth table | PASS | BQ p9 Table 7-2: EN2 = 0, EN1 = 1 gives USB500 (450–500 mA, p12 IINmax); EN2 = 0, EN1 = 0 gives USB100 (90–100 mA) | Docked: USB500. Undocked: IN absent, and EN is ignored below UVLO and VIN(DT) (p19, 9.3.1–9.3.2). EN2 is tied to GND (pinmap U1.5) |
| 2.2 | EN1 divider, "about 285 kΩ" | PASS | BQ p8 Table 7-1: "EN1 and EN2 are internally pulled down with ≈285 kΩ" (the PDF glyph extracts as "≉"). p14: VIH ≥ 1.4 V, VIH max 6 V, IIH ≤ 10 µA at 1.4 V (≥ 140 kΩ equivalent) | At VBUS = 4.35 V (IN minimum, p10), EN1 = 3.22 V (285 k) or 2.54 V (140 k). At 5.5 V: 4.07 / 3.21 V. At the TVS clamp of 9.2 V: 6.81 / 5.37 V against 7 V absolute maximum and VIH max 6 V (F7) |
| 2.3 | CE polarity | PASS | BQ p8: CE low enables | Hard-wired, so firmware cannot stop charging (F1) |
| 2.4 | ISET → charge current | PASS | BQ p13: KISET 797/890/975 AΩ; p25 eq. 2; p10 ROC 590–8900 Ω | ICHG = 362 / 405 / 443 mA. Pre-charge KPRECHG 70/88/106 gives 32 / 40 / 48 mA. Termination 0.09–0.11 × ICHG gives 33–49 mA (p13). In USB500 the charge current is min(ICHG, IINmax − load) (p25) |
| 2.5 | ILIM | PASS | BQ p8: must be connected; p12: KILIM 1330–1720 AΩ (200–500 mA band) | 3.3 kΩ gives 403 / 462 / 521 mA, but it only acts with EN2 = 1, EN1 = 0, never here. It is fitted only because an open ILIM disables charging. The short check at start-up needs R > 520 mV / 1.3 mA = 400 Ω (p12 VSC, ISC): met |
| 2.6 | TMR open | PASS | BQ p13: TMR floating gives pre-charge 1440–2160 s and fast charge 14400–21600 s | 24–36 min and **4–6 h**. ADR 0081 says "4–5 h" (F15) |
| 2.7 | TS with a 10 kΩ NTC | **FAIL against the cell** (MAJOR, F1) | BQ p13: INTC 72–78 µA, VHOT 270–330 mV, VCOLD 2.0–2.2 V; p14 note 1; p30: "window cannot be tightened" | R_hot 3.46–4.58 kΩ (4.00 nominal), R_cold 25.6–30.6 kΩ (28.0 nominal). On the Murata NCPppXH103 R–T table (NTC p17): **hot trip 47.1–55.7 °C (51.2 nominal), cold trip −2.6 to +1.4 °C (−0.6 nominal)**. The NTC's own ±1 % R25 and ±1 % B add roughly ±0.5 °C more. The cell maximum is 45 °C (ADR 0081) |
| 2.8 | NTC type vs TI's 103AT | PASS | BQ p30 (103AT-2/-4), p34; NTC p10: B25/85 = 3434 K. Cross-check: BQ p30 Table 9-3 puts 28 kΩ at −0.6 °C for 103AT-4, and the Murata table puts it at −0.6 °C too | |
| 2.9 | TS docked without a battery | PASS | The NTC is on the board, so TS is valid with no cell | |
| 2.10 | CHG/PGOOD to the nRF | PASS | BQ p8 (1–100 kΩ), p14 (VOL 0.4 V at 5 mA), p10 (7 V absolute maximum, 15 mA sink); PS p371 (RPU 11–16 kΩ) | Sink current ≤ 0.3 mA. PGOOD low while docked: a wake source |
| 2.11 | IN capacitor | MINOR (F3) | BQ p8: "1 µF to 10 µF"; SEM | C1 1 µF 0402 25 V, about 0.39 µF at 5 V |
| 2.12 | OUT capacitor | MINOR (F2) | BQ p8: 4.7–47 µF; SEM | C2 10 µF about 3.3 µF at 4.4 V, plus C4 0.45 µF and C8 0.09 µF. RAK C39 4.7 µF is inside the module, part unknown |
| 2.13 | BAT capacitor | MINOR (F2) | BQ p8: 4.7–47 µF; SEM | C3 10 µF about 3.46 µF at 4.2 V, about 3.1 µF at −10 %, less again when hot |
| 2.14 | VSYS docked without a battery (modem, ADR 0121) | PASS | BQ p21 9.3.4 ("active whenever a source is connected to IN **or** BAT"); p12 VO(REG) 4.3/4.4/4.5 V; p27 9.3.5.4 (detection cycles); p36 Fig 10-4 (battery removed: detection mode, CHG goes high; it does not show VOUT); p28 Table 9-2 (battery absent: CHG high-Z) | No supplement without a cell, so load above IINmax (450 mA minimum) collapses VSYS. Modem load is far below that. 3V3 enable inrush: U3 |
| 2.15 | Input OVP and IN absolute maximum | PASS | BQ p12: VOVP 6.4/6.6/6.8 V, 50 µs deglitch; p10: IN 28 V | The TVS clamp of 9.2 V is far below 28 V. IN operating maximum is 6.4 V (p10) |
| 2.16 | Thermal pad vias | PASS with MINOR (F11) | BQ p53 note 5, p42 ("pad should have multiple vias"); board: 4 × 0.3/0.6 mm GND vias, plugging and filling "no", tenting front and back "yes" | Front tenting does not apply inside pad 17's mask opening |
| 2.17 | Charger dissipation | PASS | BQ p42 eq. 11; p11 RθJA 44.5 °C/W | VIN 5.25 V, IIN 0.45 A, ICHG 0.405 A, VBAT 3.4 V: P ≈ 0.38 + 0.41 = 0.79 W, ΔTj ≈ 35 °C (JEDEC board). The thermal loop backs it off at TJ(REG) 125 °C |
| 3.1 | RT9080 pins | PASS | RT p2 | |
| 3.2 | EN threshold and the 1 MΩ pull-down | PASS | RT p5: VIH ≥ 0.9 V, VIL ≤ 0.4 V; IEN ≤ 0.1 µA; RT p11: "cannot be left floating" | The pull-down holds EN at ≤ 0.1 V. P0.20 drives VDD (about 3.0–3.3 V) |
| 3.3 | Input range vs VSYS 3.0–4.5 V | PASS | RT p4: ROC 1.2–5.5 V, absolute maximum 6.5 V; BQ p12: VO(REG) ≤ 4.5 V | |
| 3.4 | Dropout at 3.0 V and at peak load | PASS for the LDO; QUESTION for the system (F13) | RT p4: VDROP 0.31 typ / 0.53 max at 600 mA, VOUT ≥ 3 V (Note 5: at 98 % VOUT) | Assumes linear scaling, about 0.52 Ω typ / 0.88 Ω max. At a 230 mA 3V3 peak, regulation is lost below VSYS ≈ 3.43 V typ / 3.53 V max. At VSYS = 3.0 V, 3V3 ≈ 2.8 V |
| 3.5 | Current rating | PASS | RT p1: 600 mA (VIN ≥ 2.3 V); p5: ILIM 610 min / 1100 typ | Peak load is an assumption (below) of about 230 mA |
| 3.6 | Capacitors and ESR | Output PASS; input MINOR (F4) | RT p3: ≥ 1 µF **effective** on COUT; p11: "1 µF or larger input capacitor ... close", any COUT with ESR ≥ 1 mΩ; SEM | C5 about 4.4 µF effective at 3.3 V. C4 about 0.45 µF effective, and the nearest bulk, C2, is about 14.5 mm away (positions.csv) |
| 3.7 | Shutdown current | PASS | RT p4: 0.1 / 0.5 µA at VEN = 0; p5: 80 Ω output discharge with EN low | |
| 3.8 | LDO thermal | PASS | RT p4: θJA 230.6 °C/W, PD 0.43 W at 25 °C | Docked, 4.5 V in, 230 mA burst: 0.28 W, +64 °C, transient only. 118 mA TX alone: +33 °C |
| 3.9 | VOUT above VIN | QUESTION (F17) | RT p4: "VOUT to VIN −6.5V to 0.3V" | VOUT may not exceed VIN by more than 0.3 V |
| 4.1 | Q1 orientation and body diode | PASS | AO p1 symbol (body diode anode at D, cathode at S) | With the cell at D, the body diode conducts first, VS ≈ VBAT − 0.7, so VGS < 0 and the FET turns on. Charging current flows S → D at VGS = −VBAT. With a reversed cell, D = −3.7 V and S = 0: diode reverse-biased, VGS = 0, off |
| 4.2 | Vgs maximum | PASS | AO p1: ±12 V | VGS = −VBAT ≥ −4.23 V (BQ p13 VBAT(REG) maximum) |
| 4.3 | Rds(on) at −3.0 V and drop | PASS | AO p2: ≤ 85 mΩ at VGS = −2.5 V; Fig 4 about ×1.5 at 125 °C; VGS(th) −0.5 to −1.3 V | At an assumed 0.33 A cell peak: ≤ 28 mV (≤ 42 mV hot). Add the BATFET: BQ p12 VDO(BAT-OUT) ≤ 100 mV at 1 A, about 33 mV at 0.33 A assuming linear scaling |
| 4.4 | Documented docked-with-reversed-cell limitation | Text inaccurate (F8) | BQ p24 9.3.5 (BAT short check), p13 IBAT(SC) 4–11 mA, VBAT(SC) 1.6–2.0 V; AO p2 VGS(th) | See F8 |
| 5.1 | TVS standoff | MINOR (F6) | SMF p2: VRWM 5.0 V, IR ≤ 400 µA at VRWM | USB VBUS goes up to 5.25 V (USB 2.0) or 5.5 V (USB-C vSafe5V), above VRWM |
| 5.2 | TVS breakdown and clamp vs downstream | BQ IN PASS; **nRF VBUS MINOR (F5)**; EN1 margin (F7) | SMF p2: VBR 6.4–7.0 V at 10 mA, VC 9.2 V at 21.7 A; PS p972: VBUS absolute maximum 5.8 V; PS p971: ROC 4.35–5.5 V | |
| 5.3 | TVS polarity | PASS | See 1.6 | |
| 6.1 | J2 pin 1/2 vs BAT+/GND | PASS (board) | pinmap: J2.1 → JP1 → Q1.D; J2.2 → GND | ADR 0081: "JST-PH 2.0 plug, pin 1 plus" |
| 6.2 | J2 footprint vs JST drawing | PASS | JST p1 | |
| 6.3 | Real cell polarity | UNVERIFIED (U1) | — | [HW] Giorgio, procedure 07 |
| 7.1 | Capacitor voltage ratings | PASS | passives.toml MPN codes, confirmed on the SEM pages (10 µF 10 V, 4.7 µF 10 V, 1 µF 25 V, 100 nF 16 V); SMF p2 VC 9.2 V | VBUS: C1 25 V, plus the RAK C42 inside the module. VBUS_NRF: C9 16 V. VSYS and VBAT (≤ 4.5 V): 10 V and 16 V parts. 3V3: 10 V and 16 V parts |
| 7.2 | DC-bias derating | See F2, F3, F4 | SEM | Effective values: C3 3.46 µF at 4.2 V; C2 3.28 µF at 4.4 V; C1 0.39 µF at 5.0 V; C4 0.45 µF at 4.4 V; C5 and C6 4.43 µF at 3.3 V; C9 0.09 µF at 5.0 V |
| 7.3 | 4.7 µF 0402 10 V | N/A to this block | bom.csv / pinmap | Only C12, on GNSS_3V3: about 2.4 µF at 3.3 V. None on VSYS or VBAT |
| 8.1 | Requirements the board lacks | See F1, F11, F12 | | |

**Peak-load assumptions (3.4, 3.5, 4.3).**

| Load | Current | Source |
| --- | --- | --- |
| SX1262 TX at +22 dBm | about 118 mA | Semtech figure, not in the downloaded set. ASSUMPTION |
| MAX-M10S acquisition | ≤ 18.5 mA | M10 p13, Table 15 and the continuous-mode table after it |
| Vibration motor on 3V3 | about 80 mA | Part unspecified. ASSUMPTION |
| Sensors, flash, LED | ≤ 15 mA | ASSUMPTION |
| **3V3 total** | **about 230 mA** | |
| Buzzer on VSYS | about 90 mA | ASSUMPTION |
| nRF | about 10 mA | ASSUMPTION |
| **Cell total** | **about 330 mA** | |

## Findings

**F1. MAJOR. The charge-temperature window reaches 47–56 °C, and nothing can tighten it.**
- *Where:* U1 TS with R1, and CE tied to GND (`tag.py`, `chg[4] += gnd`).
- *What's wrong:*
  - With the 10 kΩ, B3380 NTC directly on TS, charging is allowed up to a hot trip of 51 °C nominal, 47.1–55.7 °C over U1's tolerances.
  - The ADR 0081 cells allow charging only to 45 °C.
  - ADR 0081 defers this to "rev C retunes the TS divider". TI says resistors can only *widen* the window: "The temperature window cannot be tightened more than using only the thermistor connected to TS, it can only be extended" (BQ p30).
  - With a parallel resistor sized for a 45 °C hot trip (Rp ≈ 21.7 kΩ, since R_NTC(45 °C) = 4.917 kΩ on NTC p17), the cold trip (28 kΩ) becomes unreachable: cold protection is lost.
  - CE is hard-wired low, so the firmware cannot stop charging either.
  - The cold trip goes down to −2.6 °C worst case, slightly below 0 °C.
- *Evidence:* BQ p13 (INTC, VHOT, VCOLD), p14 note 1, p30 Table 9-3 (28 kΩ ↔ −0.6 °C, 4 kΩ ↔ 51 °C with 103AT-4). NTC p17, column NCPppXH103 (0 °C 27.219 kΩ; 45 °C 4.917; 50 °C 4.161; 55 °C 3.535).
- *Recommendation:*
  - Route CE to an nRF GPIO, so the firmware can stop charging on its own temperature reading. A board change.
  - Decide the CE default with Giorgio. The internal 285 kΩ pull-down means charging continues in System OFF, which is today's behaviour.
  - A BOM-only partial step: Murata's higher-B 10 kΩ 0402, NCP15XV103 (B 3900 K ±3 %, NTC p10). On the NTC p17 table it moves the window to about +2.9 / 47.5 °C nominal. That still does not reach 45 °C, which would need B ≈ 4250 K at 10 kΩ, and the catalogue lists no such 0402.
  - Correct ADR 0081's "retunes the TS divider" either way.

**F2. MINOR. The OUT and BAT capacitors fall below TI's 4.7 µF once DC bias is counted. ADR 0059's justification is factually wrong.**
- *Where:* C2 (VSYS) and C3 (VBAT), both 10 µF 0603 X5R 10 V (CL10A106KP8NNN).
- *What's wrong:*
  - Samsung's curve gives −65.4 % at 4.2 V and −67.2 % at 4.4 V, so C3 ≈ 3.46 µF (about 3.1 µF at −10 % tolerance) and C2 ≈ 3.28 µF.
  - Both are below the 4.7 µF minimum. A further −15 % applies at 85 °C.
  - ADR 0059 and spec 21.4 replaced 4.7 µF 0402 (about 1.94 µF effective) on the claim that 10 µF 0603 restores the minimum. It does not.
  - TI's own Figure 10-1 uses 4.7 µF nominal and the datasheet does not say "effective", so this is a margin and justification problem, not a proven failure.
  - The BAT capacitor matters most in the modem role with no cell (ADR 0121), where C3 is the only thing on BAT.
- *Evidence:* BQ p8 Table 7-1 (BAT, OUT); p33 Fig 10-1; SEM CL10A106KP8NNN.
- *Recommendation:* 22 µF 0603 (CL10A226MQ8NRNC is already in passives.toml, but rated 6.3 V; check its curve) or 2 × 10 µF on BAT and OUT, or a 10 µF 0805 16 V. Correct ADR 0059's sentence to the measured fraction.

**F3. MINOR. The IN capacitor is about 0.39 µF effective at 5 V.**
- *Where:* C1, 1 µF 0402 X5R 25 V, on VBUS at U1 IN.
- *What's wrong:* −60.9 % at 5.0 V, below TI's "1 µF to 10 µF". Less capacitance at IN also means a higher-frequency ring on hot-plug, which the TVS still clamps.
- *Evidence:* BQ p8 (IN row); SEM CL05A105KA5NQN.
- *Recommendation:* 2.2 µF 0603 25 V, or 1 µF 0603 25 V. Stay under 10 µF total for USB inrush (BQ p21).

**F4. MINOR. The LDO input capacitor is small and the bulk capacitor is far away.**
- *Where:* C4, 1 µF 0402, at U2 VIN. C2 is about 14.5 mm away.
- *What's wrong:*
  - Effective capacitance is about 0.45 µF at 4.4 V.
  - Richtek asks for "a 1µF or larger input capacitor ... close to the IC's VIN and GND pins". The COUT minimum is stated as *effective*; the CIN minimum is not.
  - The TX burst of about 118 mA is drawn through VSYS traces from C2 and the cell.
- *Evidence:* RT p11, p6 Figs 1–2; SEM; positions.csv (U2 at 38.0/−24.25, C2 at 38.25/−9.75).
- *Recommendation:* Make C4 a 10 µF 0603, the same BOM line as C2, C3, C5 and C6.

**F5. MINOR (risk acceptance). The nRF VBUS pad (5.8 V absolute maximum) has no protection against sustained overvoltage.**
- *Where:* VBUS → R6 10 Ω → U3 pad 1 (VBUS_NRF), with C9 100 nF.
- *What's wrong:*
  - The TVS starts conducting at VBR ≥ 6.4 V, and the BQ OVP trips at 6.4–6.8 V.
  - So a source between 5.8 and 6.4 V, from a faulty or non-compliant charger, reaches the nRF VBUS at DC. The RC filter only helps for transients much shorter than τ.
  - τ is also smaller than the 48 µs claimed in ADR 0059: the module's C42 is a 4.7 µF part of unknown size and voltage (RAK schematic), likely only 1.5–2.5 µF at 5 V. That puts τ at roughly 20–30 µs. Enough for µs-scale ringing, not for a 10/1000 µs surge.
  - NET_VMAX["VBUS"] = 5.5 V in `tag.py` assumes compliance and hides this.
- *Evidence:* PS p972 (VBUS absolute maximum 5.8 V), p971 (ROC ≤ 5.5 V); SMF p2; BQ p12 VOVP; RAK schematic-2 C42.
- *Recommendation:* Accept and document, since USB-C sinks with Rd see compliant 5 V supplies, or evaluate a clamp at VBUS_NRF behind a larger series R. The nRF needs ≥ 4.35 V on VBUS, which leaves little headroom. Either way, change ADR 0059's 48 µs figure.

**F6. MINOR. The TVS standoff of 5.0 V is below the USB VBUS maximum.**
- *Where:* D1, SMF5.0A.
- *What's wrong:* VRWM is 5.0 V, with leakage specified (≤ 400 µA) only at 5.0 V. Docked at 5.25–5.5 V, leakage is unspecified and higher. It is not harmful, because it is drawn from USB only, but it is outside the data sheet.
- *Evidence:* SMF p2.
- *Recommendation:* Keep it, since SMF6.0A's VBR ≥ 6.67 V moves further from the nRF's 5.8 V (F5). Record the trade-off. Measure the docked leakage at 5.5 V in bring-up.

**F7. MINOR. EN1 runs close to its absolute maximum during clamp events.**
- *Where:* R4 100 kΩ, VBUS → EN1.
- *What's wrong:*
  - At the TVS clamp of 9.2 V, EN1 reaches about 6.8 V with the nominal 285 kΩ pull-down. That is above VIH maximum (6 V) and 0.2 V under the 7 V absolute maximum.
  - The pull-down value has no tolerance in the datasheet, so a higher real value makes it worse.
  - Current is limited to about 20 µA, so the risk is low.
- *Evidence:* BQ p10 (7 V), p14 (VIH 1.4–6 V, IIH ≤ 10 µA), SMF p2.
- *Recommendation:* R4 = 200 kΩ, a BOM-only change.
  - Divider 0.59 nominal, 0.41 at worst IIH.
  - At VBUS 4.35 V, EN1 is 1.79 V or more, above the 1.4 V VIH.
  - At a 9.2 V clamp, EN1 is 5.4 V or less.

**F8. MINOR (documentation). The docked-with-reversed-cell description in spec 21.4 is wrong.**
- *Where:* spec 21.4 "Reverse-polarity limit"; Q1.
- *What's wrong:* The spec claims "40 mA pre-charge into the cell, about 0.2 W in the FET". The datasheet sequence differs:
  - Charging begins with the BAT short check, which sources IBAT(SC) 4–11 mA until BAT exceeds VBAT(SC) 1.6–2.0 V.
  - Q1 starts conducting once VBAT exceeds |VGS(th)| 0.5–1.3 V, which clamps BAT near there.
  - Typically BAT never reaches VBAT(SC): about 7.5 mA flows for as long as the tag is docked (no timeout is specified for the short check), dissipating about 40 mW in Q1.
  - Only a high-threshold Q1 lets BAT pass 1.6 V, giving 32–48 mA pre-charge and about 0.25 W until the 24–36 min pre-charge timer fault.
  - The current runs from the cell's − terminal to its + terminal inside the cell. That is the discharge direction: the cell is force-discharged, aided by its own EMF, until its PCM over-discharge cutoff opens. It is not "charged".
- *Evidence:* BQ p24 §9.3.5, p13 (IBAT(SC), VBAT(SC), KPRECHG, tPRECHG); AO p2 VGS(th).
- *Recommendation:* Rewrite the spec bullet with these numbers. Keep the polarity check before docking (procedure 07).

**F9. QUESTION. The BQ24073 package variant is unconfirmed.**
- *Where:* U1 footprint.
- *What's wrong:* SLUS810N labels the '73 as RGT0016B (p7) but includes only the RGT0016C drawing and land pattern (p52–54), which the footprint matches.
- *Evidence:* BQ p7, p44, p52–54.
- *Recommendation:* Fetch TI's RGT0016B package drawing and confirm the EP size and pad geometry. Alternatively, confirm with JLC/LCSC which variant C15220 ships.

**F10. MINOR, resolved during the review (evidence chain). The NTC datasheet on file was the wrong part.**
- *Where:* `datasheets/ncp15xh103.pdf` and `scripts/fetch_datasheets.sh` (`LCSC:C77131`).
- *What happened:*
  - The first fetch saved CJiang's FNTC catalogue, the datasheet of LCSC's *substitute* C41417281 (FNTC0402X103F3380FB).
  - The coordinator has replaced it with the Murata "NTC Thermistors" catalogue that LCSC lists for C77131 (SHA-256 `1098213ede1d288c5bca012a980b916c1728ce072d1836365d475429885328bf`).
  - The LCSC page for C77131 is titled "NCP15XH103F03RC | NTC Thermistors | muRata" (fetched 2026-10-14), so the C-number resolves to the table's MPN.
  - F1, 2.7 and 2.8 now use the Murata file. Its NCPppXH103 R–T column differs from the CJiang proxy by under 1 %, so the hot trip is unchanged and the cold trip moves by 0.2 °C.
- *Recommendation:* Update `datasheets.sha256` and the fetch script's notes so that a re-run cannot pick a "similar product" again.

- *Recommendation:* Fetch Murata's NCP15XH103F03RC spec into `datasheets/` and recompute F1 on its R–T table.

**F11. MINOR. Open vias sit under the EP paste, and paste coverage is low.**
- *Where:* U1 pad 17.
- *What's wrong:*
  - The board sets plugging and filling to no and tenting front and back to yes. Front tenting cannot apply inside the EP's mask opening, so the four 0.3 mm vias are open on F.Cu under the single 1.35 mm paste aperture. Solder wicks down them and leaves voids.
  - TI's note 5 recommends filled, plugged or tented vias under paste. ADR 0059 relies on the bottom tent only.
  - Paste coverage is 1.82 / 2.81 mm², about 65 %, against TI's 85 % example (p54).
- *Evidence:* BQ p53 note 5, p54; board settings at `tag-rev-b.kicad_pcb` lines 107–120; pads.csv.
- *Recommendation:* Either order plugged vias, or use a four-window paste pattern that keeps the via rings clear. Check in JLC's DFM. The vias at ±0.45 mm leave room between them.

**F12. MINOR. The checks.py voltage limits understate the datasheet maxima.**
- *Where:* `tag.py` NET_VMAX.
- *What's wrong:*
  - VSYS = 4.4 V, but OUT regulates to as much as 4.5 V (BQ p12 VO(REG)). The buzzer's 4.5 V operating limit is then met exactly, not with margin.
  - VBAT and BATT_* = 4.2 V, but VBAT(REG) maximum is 4.23 V (BQ p13).
  - VBUS = 5.5 V; see F5.
  - `smf5v0a.toml` gives VBR minimum (6.4 V) as the pin "vmax".
- *Recommendation:* Use the datasheet maxima: 4.5, 4.23, and VBUS at least 6.8 V (the OVP maximum) for parts on VBUS other than the nRF pad. Let the check flag the nRF's 5.8 V as a known, accepted item.

**F13. QUESTION. Low-battery behaviour of the 3V3 rail.**
- *Where:* U2, and through it GNSS and the SX1262.
- *What's wrong:*
  - At an assumed 230 mA 3V3 peak, U2 leaves regulation below VSYS ≈ 3.43 V typ / 3.53 V max.
  - At VSYS = 3.0 V, 3V3 ≈ 2.8 V. The MAX-M10S V_IO with VIO_SEL open needs ≥ 2.7 V (M10 p12), before the soft-start FET's drop.
  - REG0 needs VDDH ≥ VDD + 0.3 V (PS p155), so the nRF's VDD sags as well. Since 3V3 ≤ VSYS ≤ VDD + 0.3 V, I/O stays within the VDD + 0.3 V absolute maximum (PS p972) but exactly at its edge.
  - RAK's schematic note says to tie VDD_NRF and VBAT_IO_SX together for a 4.2 V battery. Rev B puts VBAT_IO_SX on 3V3 instead. This is cross-referenced to the MCU and interface review.
- *Evidence:* RT p4 Note 5; M10 p12 (V_IO 2.7 V to VCC, VIO_SEL open); PS p155, p972; RAK schematic-2 note.
- *Recommendation:*
  - Set the firmware's low-battery cutoff, under load, at or above about 3.4 V while GNSS is on.
  - Confirm the motor and buzzer currents, which are assumptions here.

**F14. QUESTION. USB500 is hard-wired.**
- *Where:* EN1/EN2.
- *What's wrong:* The tag draws up to 450–500 mA (BQ p12) before USB enumeration. USB 2.0 allows 100 mA unconfigured. This is harmless on chargers and powered hubs (spec 18), but for a tag or a cell-fitted modem on a PC host port (ADR 0121) it is out of spec.
- *Recommendation:* Accept for chargers and hubs, and state it in the modem documentation. Alternatively, EN1 from a GPIO is a rev C option.

**F15. MINOR. Timer margin, and the timer figure in ADR 0081.**
- *Where:* TMR left open.
- *What's wrong:*
  - The default fast-charge timer is 4–6 h (BQ p13), not ADR 0081's "4–5 h".
  - At ICHG = 362 mA (KISET minimum), a flat 1100 mAh cell needs about 2.4 h of constant current plus about 1–1.5 h of constant voltage, so roughly 3.5–4 h. That approaches the 4 h timer minimum.
  - The timer is slowed in DPPM and thermal regulation (p28), which helps.
  - A timeout is safe: CHG flashes at 2 Hz and charging stops short of full.
- *Recommendation:* Measure the full-charge time on the chosen cell in M6. If it is close to 4 h, add R_TMR. 46.4 kΩ gives 6.25 h typ (p34), with KTMR tolerance 36–60 s/kΩ.

**F16. QUESTION. NTC placement.**
- *Where:* R1 at 33.5 / −26.75, 2.5 mm from Q1 and about 4.5 mm from U2 (positions.csv).
- *What's wrong:* The sensor reads board temperature near the LDO and the FET, not the cell. That is benign for over-temperature, since it trips early, but it does not measure the cell (BQ p29 expects the NTC in the pack).
- *Recommendation:* Note it with F1. A firmware-controlled CE using a better-coupled sensor solves both.

**F17. QUESTION. VOUT can exceed VIN on the RT9080 when VSYS collapses.**
- *Where:* U2. The 3V3 side holds about 10 µF effective (C5, C6, the 100 nF parts, the module's VBAT_SX capacitors). The VSYS side holds about 4–6 µF effective (C2, C4, C8, the module's C39).
- *What's wrong:* The RT9080 is rated "VOUT to VIN −6.5 V to 0.3 V" (RT p4).
  - In the modem role with no cell, unplugging USB collapses VSYS. VSYS carries the nRF's load and the LDO's input on less capacitance than 3V3 holds against its lighter load.
  - So 3V3 can sit more than 0.3 V above VSYS for a moment, back-driving the pass FET's body diode.
  - The same can happen in the tag role if the cell's protection circuit opens while 3V3 is on.
  - The energy is small and the body diode clamps it at about 0.6–0.7 V. That is outside the rating, but not a demonstrated failure.
- *Evidence:* RT p4 (absolute maximum); SEM derating; RAK schematic-2 (C39).
- *Recommendation:* Scope VSYS and 3V3 on USB unplug with no cell (procedure 07). If 3V3 − VSYS exceeds 0.3 V, the usual remedy is a small Schottky diode from VOUT to VIN. It is an option, not a requirement.

**Layout note, not scored here.** C2 is about 1.8 mm from U1 OUT, C3 about 2.3 mm from BAT, and C1 about 1.6 mm from IN, against the 1 mm target in spec 21.9. These belong to the layout reviewer.

## UNVERIFIED

**U1. Real battery polarity.** JST-PH polarity is not standardised. Needs a meter on the actual Jauch LP523450JU harness or the fallback cell. [HW] Giorgio, procedure 07.

**U2. U1 package variant.** RGT0016B vs RGT0016C, and the EP and land pattern for RGT0016B (F9). Needs TI's RGT0016B mechanical drawing, or JLC/LCSC confirmation of the variant C15220 ships.

**U3. 3V3 enable inrush in the modem role without a cell.**
- The RT9080 has no specified soft-start.
- RT p9 "Power On from EN" shows a VOUT rise of about 200–300 µs into a 600 mA resistive load, with unknown COUT.
- About 10 µF effective on 3V3 then implies about 110–165 mA of inrush, well inside USB500. Without a cell there is no battery supplement (BQ p22), so a faster start would sag VSYS.
- Needs a scope on VSYS and 3V3 at EN_3V3 rising, docked with no cell. Add it to procedure 07.

**U4. R_ISET tolerance.** BQ p10 note 1 asks for a 1 % R_ISET. 0402WGF2201TCE ("F") is 1 % by UniOhm's naming, but the UniOhm datasheet is not downloaded.

**U5. NTC curve.** Resolved: Murata catalogue, PDF p10 and p17 (F10).

**U6. RAK4630 internal capacitors.** C42 (VBUS) and C39 (VBAT_NRF), 4.7 µF of unknown size and voltage. They are needed to restate τ in F5 and the OUT capacitance in F2. Needs RAK's module BOM.

**U7. Peak load currents.** The SX1262 TX current (Semtech datasheet, not downloaded), the motor current (part unspecified) and the buzzer current are assumptions in 3.4, 3.5 and 4.3.

**U8. AO3401A pin numbering.** The PDF has no pin numbers (AO p1). 1 = G, 2 = S, 3 = D is inferred from the SOT-23 convention and the pin-1 dot.

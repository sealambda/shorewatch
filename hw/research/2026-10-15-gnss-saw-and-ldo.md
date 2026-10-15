# Part selection: GNSS SAW filter (task A) and RT9080 3.0 V LDO (task B)

Snapshot: 2026-10-15. Stock comes from the LCSC detail API (`wmsc.lcsc.com/ftps/wm/product/detail?productCode=…`, field `stockNumber`) and the JLCPCB parts API (`selectSmtComponentList`, fields `stockCount` and `componentLibraryType`). JLC assembly draws on JLC's own count, so both are shown as LCSC / JLC. Every part below is JLC **extended** (`componentLibraryType = "expand"`); none is basic.

Each datasheet was fetched from the product's own `result.pdfUrl`, and its page 1 was checked to name the part. They are saved in `hw/validation/datasheets/` (gitignored):

| File | Part, as named on page 1 |
|---|---|
| `saffb1g56ac0f0a-lcsc-C910729.pdf` | Murata SAFFB1G56AC0F0A, rev. L |
| `saffb1g56kb0f0a-lcsc-C91647.pdf` | Murata SAFFB1G56KB0F0A, Sep. 26 2012 |
| `b39162b4300f210-lcsc-C2650962.pdf` | EPCOS B4300 / B39162B4300F210, v2.1, Aug 25 2011 |
| `b39162b4327p810-lcsc-C2650956.pdf` | RF360 B4327 / B39162B4327P810, v2.2, Oct 25 2019 |
| `b39162b9621p810-lcsc-C5556163.pdf` | RF360 B9621 / B39162B9621P810, v2.3, Jun 17 2019 (image-only PDF) |
| `ta0757a-lcsc-C498204.pdf` | TST (Tai-Saw) TA0757A, rev. 13 |
| `afs14a04-1575.42-lcsc-C6119261.pdf` | Abracon AFS14A04-1575.42-T3 |
| `rt9080-30gj5-lcsc-C965900.pdf` | Richtek RT9080, DS9080-07, May 2018 |

---

## Task A: GNSS SAW filter in front of MAX-M10S RF_IN

### Why the SAW is needed, in numbers

- **Absolute maximum at RF_IN is 0 dBm** (CW, 50 Ω).
  - MAX-M10S data sheet UBX-20035208 R08, Table 12, p. 11, footnote 18.
  - Integration manual UBX-20053088 R05, p. 90 (migration table): "A HW change: add external SAW filter in front of MAX-M10S for cellular applications".
- **Out-of-band immunity limit**, from integration manual Fig. 27, p. 78 (low-gain LNA mode, 10 MHz 64QAM test signal). These values are read off the plot, so they are approximate.
  - **About −16 dBm at 869 MHz.** The curve drops to −35 dBm at about 780–820 MHz, recovers to −15 dBm at about 830 MHz, then falls to −30 dBm at 1460 MHz.
  - **About −18 dBm across 2.4 GHz**, with a notch to **−25 dBm at about 2460–2540 MHz**, which overlaps the top of the BLE band.
  - On the same page, the manual says the 800 MHz-range weakness comes from harmonics generated at the integrated LNA input, and that an external SAW in front "protects the LNA suppressing the harmonic generation".
- **Link budget.** Power at the SAW input is 22 dBm − I, where I is the isolation from the LoRa antenna to the GNSS patch output at 869.525 MHz. I includes the patch's own off-band response.
  - *I is unmeasured. Initial guess 10–20 dB at a few cm; measure it in M8.*
  - Power at RF_IN is 22 − I − R, where R is the SAW's rejection at 869 MHz.

| Case | RF_IN at I = 10 dB | RF_IN at I = 20 dB | I needed to stay under −16 dBm immunity | I needed to stay under the SAW's own power rating |
|---|---|---|---|---|
| No SAW | **+12 dBm** (above 0 dBm abs max) | **+2 dBm** (above abs max) | ≥ 38 dB | n/a |
| SAFFB1G56AC0F0A (R ≥ 45) | −33 dBm | −43 dBm | ≥ −7 dB (always met) | ≥ 7 dB (+15 dBm, 617–915 MHz, 5000 h at 50 °C) |
| SAFFB1G56KB0F0A (R ≥ 34) | −22 dBm | −32 dBm | ≥ 4 dB | ≥ 9 dB (+13 dBm, 2000 h; no band given) |
| B39162B4300F210 (R ≥ 40) | −28 dBm | −38 dBm | ≥ −2 dB | ≥ 2 dB (+20 dBm, 824–915 MHz) |
| TA0757A (R ≥ 35) | −23 dBm | −33 dBm | ≥ 3 dB | ≥ 7 dB (+15 dBm) |

- **Conclusion:** without a SAW the GNSS front end is exposed to roughly its absolute maximum. With any of these SAWs the margin is comfortable.
  - The SAW's own input-power rating becomes the binding limit, so I ≥ 10 dB must be confirmed in M8.
  - LoRa at 869.525 MHz runs at ≤ 10 % duty under the band rules, so the CW/5000 h ratings are conservative.
- **LoRa 2nd harmonic at 1739 MHz** (spec 23.4 notes it lies outside L1). Rejection by part:
  - AC0F0A: 51 min / 55 typ (1710–1785 MHz)
  - B4300: 43 / 50 (1710–1749 MHz)
  - TA0757A: 38 / 40 (1640–1805 MHz)
  - KB0F0A: 35 / 38 (1710–1785 MHz)
- **Not fixed by a SAW:** spurious emissions from the SX1262 PA that land inside L1 itself. The C/N0 check with LoRa on and off in M8 (spec 23.4) still applies.

### Candidates evaluated

| MPN (LCSC) | Pkg | Stock LCSC / JLC | IL in band (typ / max over temp) | Rejection 869 MHz (min / typ) | Rejection 2400–2483 MHz (min / typ) | Max input | Op. temp | Verdict |
|---|---|---|---|---|---|---|---|---|
| **Murata SAFFB1G56AC0F0A**, orderable SAFFB1G56AC0F0AR1X (**C910729**) | 1.1 × 0.9 × 0.5 mm, 5-pad | 9 850 / 10 021 | 1.1 / 1.4 dB (1574.39–1576.45 MHz); 1.3 max at 23–27 °C | **45 / 47** (814–915 MHz) | **41 / 45** (2401–2483) | +15 dBm 5000 h at 50 °C (617–915 MHz, W-CDMA/SC-FDMA); +25 dBm GSM 1:8 (880–915) | −30…+85 °C | **Top choice** |
| **Murata SAFFB1G56KB0F0A**, orderable SAFFB1G56KB0F0AR1X (**C91647**) | 1.1 × 0.9 × 0.5 mm, 5-pad | 11 560 / 11 625 | 0.9 / 1.2 dB (1573.42–1577.42 MHz) | 34 / 37 (824–915) | 35 / 42 (2400–2570) | +13 dBm (20 mW), 2000 h | −30…+85 °C | **Alternate** (same land) |
| EPCOS/RF360 B39162B4300F210 (C2650962) | 1.4 × 1.1 × 0.4 mm, 5-pad | 4 430 / 4 430 | GPS 1.0 / 1.3 dB (1573.92–1576.92); Galileo 1.2 / 1.8 dB (1572.42–1578.42) | 40 / 45 (810–1453) | 35 / 40 (2200–2450), 40 / 50 (2450–2700) | +10 dBm general; **+20 dBm at 824–915 MHz** | −40…+85 °C, AEC-Q200 family | Non-Murata fallback |
| TST TA0757A (C498204) | 1.4 × 1.1 × 0.7 mm, 5-pad | 3 000 / 3 002 | 0.9 / 1.5 dB (1574.42–1576.42) | 35 / 38 (DC–1450) | 30 / 45 (2000–4000) | +15 dBm | −40…+85 °C | Second source for B4300 (same pinout, different land) |
| Abracon AFS14A04-1575.42-T3 (C6119261) | 1411 | 70 / 70 | Same table as TA0757A (re-badge) | 35 / 38 | 30 / 45 | +15 dBm | −40…+85 °C | Stock too low |
| RF360 B39162B4327P810 (C2650956) | 1411 | 181 / 209 | 1.0 / 1.4 (GPS ±1 MHz); 1.0 / 2.0 (1573.37–1577.47) | 39 / 43 (824–925) | 43 / 46 (2400–2500) | 23 dBm at 915 MHz, 1/8 duty | −40…+85 °C | **Rejected**: reflow peak 250 °C (+0/−5) and "–" for T ≥ 255 °C (p. 16, Table 3) fails Economic PCBA at 255 ± 5 °C; low stock |
| RF360 B39162B9621P810 (C5556163) | 1411 | 250 / 250 | LCSC params: 1.0–1.4 dB, fc 1582.47 MHz | n/a | n/a | n/a | **−10…+85 °C** (LCSC param) | Rejected: wideband GLONASS/BeiDou part, low stock, narrow temperature range |
| Murata SAFEB1G57KE0F00 (C91645, R15 reel) | — | 65 / 65 | — | — | — | — | — | Rejected: stock |
| Murata SAFEA1G57KE0F00 | — | Not listed at JLC | | | | | | — |
| RF360 B39162B9415K610 (C2650991) | 1411 | 0 / 0 | | | | | | Out of stock |
| Taiyo Yuden F6QA1G575H2JF-J (C2650960; the brief's "…H2JM" is not listed) | 1109 | 0 / 0 | | | | | | Out of stock |
| HD Shoulder HDF1575A-B2 (C468488), HDF1575-B2 (C54907591) | 1411 / — | 0 / 0 | | | | | | Out of stock |
| "SF1575": only Amphenol SF1575-6007 (C5747310) | — | 0 | | | | | | Not a GNSS SAW at JLC; out of stock |

Larger stocked 1575 MHz SAWs in 3 × 3 mm (TST TA1575IG C498206, TST TA0440A C5155057, HCI SF33M6 C19186002, Abracon AFS1575.42S4) fail the package requirement and have 2–4 dB IL.

Sources for the rows above:
- **AC0F0A** (PDF pages: p1 is the cover, so sheet "n/7" is PDF page n + 1):
  - General Information (input power, op. temp, 3 V DC between terminals): sheet 1/7.
  - Dimensions, terminal numbers, land pattern, measurement circuit: sheet 2/7.
  - Electrical characteristics: sheet 3/7.
  - Application restrictions: sheets 6–7/7.
- **KB0F0A:**
  - Dimensions and spec table: p. 1/7.
  - Land pattern and test circuit: p. 4/7.
  - RoHS and application whitelist: p. 5/7.
  - Restrictions: p. 6/7.
- **B4300:**
  - Package and pinout: p. 2.
  - GPS characteristics: p. 3.
  - Galileo characteristics and maximum ratings: p. 4.
  - Soldering profile reference "S_6001": p. 6, not included in the PDF.
  - Life-safety note: p. 7.
- **TA0757A:**
  - Ratings and electrical: p. 2.
  - Outline and pins: p. 3.
  - Measurement circuit and PCB footprint: p. 4.
  - Reflow: p. 8.
- **AFS14A04:** spec on p. 1; outline on p. 2; COTS/life-safety note on p. 4.
- **B4327:**
  - Characteristics: p. 7.
  - Maximum ratings: p. 8.
  - Soldering: p. 16.

### Recommendation

**Top choice: Murata SAFFB1G56AC0F0A, LCSC C910729** (orderable code SAFFB1G56AC0F0AR1X, 10 k/reel).
- **Stock:** 9 850 at LCSC, 10 021 at JLC. JLC extended.
- **Package:** 1.1 × 0.9 × 0.5 mm max, 5 pads. "1109" in Murata's naming.
- **Pinout** (top view, sheet 2/7):
  - pad (1) at the left middle, beside the dot marking, is an unbalanced port;
  - pads (5) and (4) form the top row, left to right; (4) is the other unbalanced port;
  - pads (2) and (3) form the bottom row;
  - 2, 3 and 5 are GND.
- **Input and output:** Murata does not name an input or output; the filter is specified port-symmetric. Its measurement circuit drives pin 1 from R1 = 50 Ω and loads pin 4 with R2 = 50 Ω, so use **1 = in (antenna side), 4 = out (RF_IN)** by that convention.
- **Matching:** none. 50 Ω in and out; the measurement circuit has no matching components.
- **IL:** 1.1 dB typ, 1.4 dB max over −30…+85 °C, at 1574.39–1576.45 MHz (sheet 3/7).
- **Rejection:**
  - 814–915 MHz: **45 dB min / 47 typ**.
  - 2401–2483 MHz: **41 dB min / 45 typ**.
  - 1710–1785 MHz (LoRa 2nd harmonic): 51 min.
- **Max input:**
  - +15 dBm for 5000 h at 50 °C (617–915 MHz, W-CDMA/SC-FDMA/DFT-s-OFDM);
  - +13.5 dBm for CP-OFDM;
  - +25 dBm GSM at 1:8 duty (880–915 MHz).
  - DC between terminals: 3 V max (sheet 1/7).
- **Reflow limit: not stated** in the datasheet. The catalogue linked from the KiCad footprint (murata.com …/p73e.ashx) now returns 404. Ask Murata or JLC; this ties into the open reflow item in spec 21.
- **RoHS:** yes (sheet 1/7).
- **Recommended land** (sheet 2/7, "Land Pattern"):
  - pads 0.20 mm wide in x and 0.25 mm in y;
  - x-centres 0.40 mm apart (0.2 mm pad, 0.2 mm gap), so the pad-1 to pad-3 outer span is 1.00 mm;
  - rows 0.75 mm outer span, giving y-centres at ±0.25 mm.
- **KiCad:** stock library `Filter.pretty/Filter_1109-5_1.1x0.9mm` exists and its numbering matches Murata's top view.
  - Pin positions: 1 at (−0.385, 0); 2 at (0, +0.25); 3 at (+0.385, +0.25); 4 at (+0.385, −0.25); 5 at (0, −0.25), with +y pointing down.
  - Pads are 0.18 × 0.25 mm at a ±0.385 mm x pitch, against the datasheet's 0.20 × 0.25 at ±0.40. The footprint cites the older Murata p73e catalogue.
  - The difference is 15–20 µm. Either accept the library footprint, or copy it locally and widen the pads to 0.20 at ±0.40 to match the current sheet. easyeda2kicad is not needed.

**Alternate: Murata SAFFB1G56KB0F0A, LCSC C91647** (orderable code SAFFB1G56KB0F0AR1X).
- **Stock:** 11 560 at LCSC, 11 625 at JLC. JLC extended.
- **Same 1109 outline and pin numbering**, so a stock-out is a BOM swap with no layout change.
  - (1) and (4) are the unbalanced ports, the others GND.
  - The test circuit uses R1 on pin 1 and R2 on pin 4 (p. 1/7 and p. 4/7).
- **IL:** 0.9 dB typ, 1.2 dB max over temperature, and this is specified over the full **1573.42–1577.42 MHz (±2 MHz)**.
- **Rejection:**
  - 824–915 MHz: 34 min / 37 typ.
  - 2400–2570 MHz: 35 min / 42 typ.
- **Max input:** +13 dBm (20 mW) for 2000 h.
- **Reflow:** not stated.
- **Recommended land:** p. 4/7. It is dimensioned differently from AC0F0A's ("4-0.325", "2-0.25", "2-0.20"); the library 1109 footprint also fits it.
- **Weaker than AC0F0A** by about 11 dB at 869 MHz and 6 dB at 2.4 GHz, and has a lower power rating.
- **Datasheet date:** 2012. Lifecycle not verified.

**Non-Murata fallback** (the 1411 land), if the application restriction below rules Murata out:
- **EPCOS/RF360 B39162B4300F210 (C2650962, 4 430 / 4 430).**
  - Pins: 1 = input, 4 = output, 2, 3 and 5 = GND (p. 2).
  - KiCad `Filter_1411-5_1.4x1.1mm` matches this numbering in top view: 1 at (−0.5, 0); 2 and 3 in the +y row; 5 and 4 in the −y row; pitch 0.5 mm; rows ±0.2875 mm, which equals the 0.575 mm on p. 2.
  - The datasheet gives no land pattern.
  - It is the only candidate that explicitly specifies a Galileo ±3 MHz passband, and it is rated **+20 dBm at 824–915 MHz** and −40 °C.
  - Caveats:
    - the 2011 datasheet;
    - it was not found at DigiKey or Mouser in a web search, so **lifecycle is not verified**;
    - reflow profile "S_6001" is referenced but not included;
    - **0 V DC allowed** (p. 4).
  - Second source for it: **TST TA0757A (C498204, 3 000 / 3 002).**
    - Pin mapping, derived from the outline on p. 3 (bottom view rotated 180°):
      - C (input) = 1
      - A (output) = 4
      - D = 2, E = 3, B = 5 (GND)
    - So the TA0757A is pin-compatible with the B4300.
    - Its recommended land (p. 4) is a 1.6 × 1.3 mm pattern with mixed pad sizes (0.425 × 0.325 and 0.25 × 0.525). It does **not** match the KiCad 1411 footprint, so check a shared land before treating the two as interchangeable.
    - Reflow 245–260 °C peak, twice (p. 8): the only candidate with an explicit limit covering 255 °C.

### Passband against the ±2 MHz requirement (GPS L1 C/A ±1.023 MHz, Galileo E1 / QZSS L1C about ±2.046 MHz)

| Part | Band specified |
|---|---|
| AC0F0A | IL spec covers only **±1.03 MHz** (1574.39–1576.45) |
| KB0F0A | ±2 MHz |
| B4300 | ±1.5 MHz (GPS) and **±3 MHz** (Galileo table) |
| B4327 | ±2.05 MHz |
| TA0757A | ±1 MHz |

- The AC0F0A is a wideband GPS/GLONASS/BeiDou filter. It also has IL specs at 1559.05–1563.15 MHz (1.6 typ / 2.0 max) and 1597.55–1605.89 MHz, and 0.1 dB typ ripple in the L1 window.
- *Inference, not a datasheet value:* its passband is continuous through 1573–1578 MHz, so E1's outer lobes should see about the same IL. If that matters, confirm from Murata's S-parameters.
- **Band strategy:**
  - The wideband Murata parts keep BeiDou B1I and GLONASS L1 available as a receiver configuration option later.
  - A GPS-only SAW (TA0757A, B4300) does not specify BeiDou B1I (1561 MHz) or GLONASS (1602 MHz) at all, so those bands are not guaranteed. The stopband tables stop at 1520/1525 MHz and resume at 1625 MHz, and the "40 MHz bandwidth at −2 dB" quoted for the TA0757A suggests significant loss at both.

### DC on the SAW input

- The board has an unfitted bias-T for the active-antenna fallback (spec 23.4).
- **Fig. 37 (integration manual p. 96)** shows the order: antenna → bias-T tap (L3 to VCC_RF, C14 to GND) → **C18, 47 pF DC block** (Table 52, p. 98) → **F1 SAW** → RF_IN.
- So the SAW sits after the DC block and never sees the antenna DC:
  - Murata allows 3 V between terminals and TST allows 3 V;
  - RF360 parts allow **0 V** ("blocking capacitors are mandatory", B4327 p. 8).
- **Layout order:** U.FL → bias-T tap → 47 pF series cap → SAW → RF_IN.
  - The MAX-M10S RF_IN has its own built-in DC block (manual §4.3, p. 77) and tolerates ±5.5 V DC (data sheet Table 12). C18 is there to protect the SAW, not the module.
  - If the bias-T stays unfitted, C18 still costs nothing and keeps the option open.

### Application restrictions (ask Giorgio; spec section 19 "ask, don't guess")

- **Murata, both parts** (AC0F0A sheets 6–7/7; KB0F0A pp. 5–6/7):
  - Applicable "for Cellular/Cordless phone (Terminal) relevant market only".
  - Products "shall not be used" in high-reliability applications, a list that names **"Disaster prevention / crime prevention equipment"**.
  - KB0F0A also lists permitted applications (mobile phone, PC, game…) and says not to use it where defects could harm a third party's life.
  - A rescue beacon arguably falls in the excluded class. This does not change the RF choice, but Giorgio should decide whether to accept it.
- **Abracon** (p. 4): COTS; life-safety use requires written consent.
- **EPCOS/RF360** (B4300 p. 7): makes no prohibition. It asks the customer to ensure safety by design, for example redundancy, when a failure could endanger life.
- **TST:** no restriction text in the datasheet.

### Reflow against Economic PCBA at 255 ± 5 °C (spec 21 open item)

| Part | Reflow limit |
|---|---|
| TA0757A | 245–260 °C peak (p. 8): **OK** |
| B4327 | 250 °C (+0/−5) peak, nothing ≥ 255 °C (p. 16): **fails** |
| Murata AC0F0A / KB0F0A | Not stated |
| B4300 | Profile S_6001 referenced, not included |

The MAX-M10S's 245 °C recommendation is already the tighter limit on this board.

---

## Task B: RT9080 at 3.0 V

**Part: Richtek RT9080-30GJ5, LCSC C965900.**
- **LCSC record:** brand RICHTEK, package TSOT-23-5, "Output Voltage=3V", 600 mA, Iq 2 µA.
- **Stock:** 3 265 at LCSC, 3 294 at JLC. JLC extended.
- **Datasheet:** DS9080-07, May 2018, from its pdfUrl, saved as `rt9080-30gj5-lcsc-C965900.pdf`.
- **Specify by LCSC number, not by MPN string.** C23380885 is also listed as "RT9080-30GJ5", but its brand is **TECH PUBLIC**, a clone, in SOT-23-5, rated −40…+85 °C Ta (stock 1 700 / 1 703). Similarly C2959864/C23380925 are TECH PUBLIC "TPRT9080-xx", and C7528829 is "RT9080-30GJ5-MS".
- **MPN decode** (ordering information, p. 1 of both DS9080-05 and -07):
  - RT9080 = without SNS pin;
  - "30" = output-voltage code;
  - G = green (halogen-free, Pb-free);
  - J5 = TSOT-23-5.
- **About the "30" code:** the table elides the intermediate codes:
  - DS9080-05 shows "08 : 0.8V … 33 : 3.3V";
  - DS9080-07 adds "2H : 2.85V".
  - "30" = 3.0 V follows that two-digit scheme, and LCSC's "Output Voltage=3V" parameter confirms it.
- **Same footprint as RT9080-33GJ5 (C841192):**
  - Same package code J5 = TSOT-23-5; LCSC lists both as TSOT-23-5.
  - Pinout is common to the whole family (p. 2): 1 VIN, 2 GND, 3 EN, 4 NC (SNS on RT9080N only), 5 VOUT.
  - DS9080-07 changes only the ordering-code list against -05, so it is a drop-in replacement for the -33GJ5.
- **Output tolerance at 3.0 V:**
  - **±2 %** "DC Output Accuracy" (p. 4, Electrical Characteristics), i.e. 2.94–3.06 V;
  - specified at **I_LOAD = 1 mA, T_A = 25 °C, V_OUT + 1 V < V_IN < 5.5 V**, i.e. V_IN > 4.0 V. No over-temperature accuracy is given.
- **Other figures on p. 4–5:**
  - Load regulation 1 % max (1–600 mA).
  - Line regulation 0.35 % max (1.8–5.5 V).
  - Dropout at 600 mA for the "3 V ≤ V_OUT" row: **0.31 V typ / 0.53 V max**, the same row as 3.3 V.
- **Recommended operating conditions** (p. 4): V_IN 1.2–5.5 V; T_A −40…+85 °C; lead temperature for soldering 260 °C for 10 s.
- **Fallback, if C965900 runs out:**
  - Avoid the TECH PUBLIC SOT-23-5 C23380885. It is not the Richtek die and is not covered by this datasheet.
  - Instead, check stock again or buy at LCSC for consignment. RT9080-28GJ5 (C965899, 1 961 at JLC) is the nearest Richtek voltage and is not a substitute for 3.0 V.

---

## Open items for Giorgio

1. Accept Murata's "disaster prevention" exclusion, or move to the 1411 non-Murata pair (B4300 + TA0757A)?
2. Reflow peak for the Murata SAWs is not published. Ask JLC/Murata together with the existing reflow question (spec 21).
3. Measure LoRa-to-GNSS isolation at 869.5 MHz in M8 (*initial guess* 10–20 dB). The SAW power rating needs ≥ 7 dB with AC0F0A.
4. Lifecycle of B4300 and KB0F0A not verified (2011 and 2012 datasheets).

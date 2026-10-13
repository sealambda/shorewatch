# Rescue-beacon tag enclosure: purchased parts research

Snapshot taken 2026-10-08. It covers the parts that cross the shell or sit inside it (spec 23), and it is input for the parametric enclosure model (`hw/enclosure/`, build123d). The parts are compared here; spec 23 and its ADRs record the choices. Prices and stock are what the named vendor showed today and go stale fast. **UNVERIFIED** marks what could not be confirmed from a drawing or a data sheet.

## 0. Method and caveats

- **Sources.**
  - Data sheets and drawings were downloaded and read with `pdftotext` where possible. Otherwise the distributor page (DigiKey, Mouser, LCSC, RS, Bossard) was used.
  - Each fact carries its URL inline, in the section where it appears.
  - Marketplace listings (AliExpress, Amazon, eBay, Walmart) often blocked automated fetching. Facts taken only from their titles, photos or search snippets are marked **UNVERIFIED**.
- **Masses.** The float check in CI (23.2) needs a mass for every part.
  - Where the maker publishes none, the section gives an estimate and its method (volume × density, or a gross shipping weight), marked as an estimate.
  - Weigh the real parts and replace the estimates.
- **Prices.** Each price names the currency, the quantity and the vendor. Several are from DigiKey's Swiss, Australian, Japanese or Spanish sites, so currencies differ; convert them before comparing.
- **Not a GoPro specification.** GoPro publishes no drawing of its mount. The numbers in section 11 come from open parametric CAD and agree only to about ±0.3 mm across sources.
- **molex.com timed out today.** Molex data comes from Molex documents mirrored by distributors.
- **Parker.** Parker's own PDF links answered "Access Denied" or a stub page. The gland numbers come from third-party copies of ORD 5700 and of the European O-Ring Guide (ODE 5712), cited in section 9.

## 1. LiPo pouch cell

**What the size name does and does not give.** "503450" and "603450" name the cell body only: thickness × width × length, in mm (spec 23.5). The data sheets below give *maximum* body dimensions. None of the generic pack listings found publishes a drawing of the **protection board (PCM) folded over the top seal**. Where a pack length is published, it is quoted; everything else about the fold is marked UNVERIFIED.

**Charging up to 50 °C: no manufacturer data sheet found allows it.** Every manufacturer data sheet read today allows 45 °C at most (EEMB, PKCELL for Adafruit, Jauch). The only higher figure is a retailer's claim (Electrokit, 0–55 °C), with no data sheet behind it. So either the TS divider is retuned to 45 °C (rev C, spec 23.10), or a vendor has to confirm 50 °C in writing.

### Candidates

**1a. EEMB LP603449 (1100 mAh, 603449 body), sold with PCM and a JST-PH 2.0 plug as "LP603449-PCM"**
- Bare-cell data sheet (EEMB doc. ZJQM-RD-SPC-H0482, 2019-04-26): <https://eemb.oss-accelerate.aliyuncs.com//uploads/20230311/02fb7ee3e9c911840613a2a78b2d1483.pdf>, linked from <https://www.eemb.com/product-147>
  - 1100 mAh nominal and 1000 mAh minimum (0.2 C), 3.7 V, approx. 22 g.
  - Body T ≤ 6.3, W ≤ 34.5, L ≤ 50 mm. L1 (body plus the top seal) ≤ 51 mm. Tabs: L2 10 ± 1 mm long, M = 20 ± 1 mm apart, N = 4 ± 0.5 mm wide.
  - Charge temperature, verbatim: "Operation … Charge 充电温度 0 ~ 45 ℃". Discharge: −20 ~ +60 ℃.
- The low-temperature variant LP603449LC has the same size and mass and the same "Charge 0 ~ 45 ℃": <https://eemb.oss-accelerate.aliyuncs.com//uploads/20230311/a44f5b597a7fa715abd6897327272900.pdf> (<https://www.eemb.com/product-163>).
- PCM and JST-PH version:
  - Retail listings name "LP603449-PCM" with a "JST PHR 2.0mm connector" (<https://ebay.com/itm/205403968596>) and claim UN 38.3 and UL (<https://www.desertcart.lk/products/244034199-603449>). Desertcart gives the pack as 34 × 51 × 6 mm.
  - **UNVERIFIED:** no EEMB drawing of the PCM pack, its lead length or its polarity was found.
  - SOS Electronic stocks LP603449 (no. 157437), but the price did not load: <https://soselectronic.com/en-sn/products/eemb/lp603449-1-157437>.
- Paperwork: EEMB's LP503450 page lists "UL1642, UN38.3, IEC62133" (<https://www.eemb.com/product-138>). The LP603449 page leaves the compliance field blank. Ask EEMB for the UN 38.3 test summary and the IEC 62133-2 report for the PCM pack's own part number.
- Price: **UNVERIFIED**. EEMB quotes on request only.

**1b. Jauch LP523450JU + PCM + 2 WIRES 70MM (Jauch no. 246513): the best paperwork**
- Data sheet (Rev. 1.1, 08/2024): <https://www.jauch.com/downloadfile/66ceda96442a1c785f8065e3071765d28/matd_246513_lp523450jupcm2_wires_70mm.pdf>
  - "UN 38.3 YES", "IEC62133-2:2017 YES", "UL1642/UL2054 YES/NO".
  - 1000 mAh typical, 950 mAh minimum, approx. 25 g.
  - **Charge temperature, verbatim: "Operating Temperature 10°C to +45°C".** Charging stops below 10 °C, which is worse than the board's 0 °C window. Discharge: −20 to +60 °C.
  - PCM: overcharge detection 4.28 V ± 0.02 V, overdischarge 3.00 V ± 0.05 V, discharge overcurrent 3.1–6.0 A, plus a second protection IC.
- Pack size, from DigiKey: 52.5 × 34.8 × 5.8 mm, so 52.5 mm is the length including the PCM. Termination: 70 mm wire leads, **no plug**, so a JST-PHR-2 has to be crimped on. <https://www.digikey.com/en/products/detail/jauch-quartz/LP523450JU-PCM-2-WIRES-70MM/9560988>
- Price, DigiKey: USD 11.45 (1 pc), 9.52 (10), 8.37 (50). 1,465 in stock; 28-week factory lead time; no air shipping (same URL).
- No drawing in the data sheet: **UNVERIFIED** where the PCM sits and where the leads exit.

**1c. Electrokit "Battery LiPo 3.7V 1200mAh" (art. 41019154), the only listing found that claims 50 °C**
- <https://www.electrokit.com/en/batteri-lipo-3.7v-1200mah>
  - 50 × 35 × 6 mm, 21.6 g, JST-PH plug on a 50 mm cable, built-in PCM.
  - **Charge 0 to 55 °C**, discharge −20 to 55 °C.
  - SEK 139 incl. VAT (1–9 pcs), SEK 104.25 (25+); 101 in stock.
- **UNVERIFIED:** no data sheet, maker, polarity, UN 38.3 or IEC 62133. Use it as a prototype cell only, unless the maker's data sheet confirms 55 °C.

**Reference: Adafruit 258 (1200 mAh)**
- <https://www.adafruit.com/product/258>: "34mm x 62mm x 5mm", 23 g, 2-pin JST-PH, PCM included.
  - USD 9.95 (1–9), 8.96 (10–99).
  - Adafruit links a UN 38.3 report (<https://cdn-shop.adafruit.com/product-files/258/258_LP503562+UN38.3.pdf>) and an MSDS. **IEC 62133 is not listed.**
  - The page does not give the lead length (**UNVERIFIED**).
- Cell: PKCELL "Li-Polymer 503562 1200mAh 3.7V with PCM", doc. QA.S.0228: <https://cdn-shop.adafruit.com/product-files/258/C101-_Li-Polymer_503562_1200mAh_3.7V_with_PCM_APPROVED_8.18.pdf>. "Operation temperature range: Charge: 0~45℃, Discharge: -20~60℃". The drawing in it is an image, not text.
- **It is 62 mm long, not 50 mm.** It is a 503562, not a 503450, so it needs a 12 mm longer pocket.
- **Polarity.**
  - SparkFun: "polarized connectors with pin 1 as +VBATT (red wire) and pin 2 connected to ground (black wire)", with the warning "depending on the manufacturer they may be reversed". <https://learn.sparkfun.com/tutorials/single-cell-lipo-battery-care/jst-ph-connectors>
  - A DigiKey forum thread finds Adafruit and SparkFun the same: the red + wire is on the right when you look at the plug's mating face with the latch bump on top. <https://forum.digikey.com/t/polarity-standard-for-jst-ph-connectors-on-lipo-batteries/64548>
  - Adafruit's product page says its polarity "matches" its own boards and that other brands may be reversed.
  - That is consistent with spec 23.5's "pin 1 = plus".

### CAD envelope (for `hw/enclosure/`)

| Dimension | Value | Basis |
| --- | --- | --- |
| Body, 603449/603450 | 6.3 × 34.5 × 50 mm max (L1 51 with the top seal) | EEMB data sheet, 1a |
| Body, 503450 | 5.3 × 34.5 × 51 mm max (L1 52) | EEMB LP503450 data sheet, <https://eemb.oss-accelerate.aliyuncs.com//uploads/20230311/9b4528f45ac3cb1d13483e978793975b.pdf> |
| Pack with PCM folded, 50 mm class | 52.5 mm long, 5.8 mm thick (Jauch 523450) | DigiKey, 1b |
| Suggested pocket (603450 class) | 36 × 55 × 7.3 mm (the 6.3 mm maximum plus spec 23.2's 1 mm swell), plus foam | **Estimate:** 54 mm for the PCM fold (Jauch's +2.5 mm over the body, rounded up) and 1 mm for leads leaving from the top edge |
| Leads | 50–70 mm to the JST-PHR-2 (housing 6 × 4.5 × 7.8 mm nominal, **UNVERIFIED**, from JST's PH catalogue, not read today) | Electrokit 50 mm, Jauch 70 mm |
| Mass | 22 g (603449), 19 g (503450 bare), 25 g (Jauch pack), 23 g (Adafruit 258) | Data sheets above. Add about 1 g for the PCM, leads and plug on a bare-cell figure (**estimate**) |

**Recommendation:**
- **EEMB LP603449 with PCM and a JST-PH 2.0 plug** (1a).
  - Its data sheet has the 1100 mAh, a 50 mm body that fits the 85 mm long side, and a 0 °C charge floor.
  - EEMB claims UN 38.3 and IEC 62133 for its range.
  - Before ordering, get the PCM-pack drawing (overall length, lead exit, polarity) and the pack's UN 38.3 summary and IEC 62133-2 report in writing.
- **Jauch 1b is the fallback** when paperwork matters more than the plug. It has both documents today, but it charges only from 10 °C and needs a plug crimped on.
- **Plan on 45 °C.** No data sheet allows charging to 50 °C, so retuning the TS divider is the likely outcome.

## 2. Panel-mount waterproof USB-C receptacle

**Two findings decide this item.**

1. **No generic panel-mount USB-C part with leads has both a published drawing and a pinout with CC1 and CC2 brought out separately.** Only one maker offers that wiring on paper (2a), as a configuration, without a drawing of it.
2. **The common AliExpress and Amazon "waterproof Type-C with screw holes" parts (2b) come in 2-wire (VBUS, GND) or 4-wire (VBUS, GND, D+, D−) versions.**
   - The 4-wire drawing found (2a's own) wires V, D−, D+, G only.
   - Neither type brings CC out. To charge from a C-to-C cable, a 2- or 4-wire part must therefore carry Rd internally.
   - That conflicts with spec 23.6: the board's Rd would sit in parallel with the receptacle's.

**Industrial parts were rejected.** They are too large or too costly for an 85 × 55 × 25 mm box.
- Amphenol LTW USC-00PMFY-SC7001: front-nut bulkhead, PCB termination, USD 51.71 each at a 60-piece minimum. <https://www.digikey.com/en/products/detail/amphenol-ltw/USC-00PMFY-SC7001/21310276>
- RS PRO 2317892: 16 mm cut-out and bayonet coupling, AUD 65. Its listing does say rear potting keeps it IP67 "even when … unmated and the sealing cap is off". <https://int.rsdelivers.com/product/rs-pro/rs-pro-straight-panel-female-1-port-type-usb-type/2317892>
- Amphenol Socapex USB3CFTV72ZN: jam-nut, IP68, a 20 mm-class shell. <https://azcus.digikey.com/en/products/detail/amphenol-socapex/USB3CFTV72ZN/18635393>

### Candidates

**2a. Xiamen Jinbeili USB-20C-F-06F series: a 2-hole flange, screwed from inside, with an O-ring and wire leads**
- **Part-number caveat.** The page that offers the 6-wire, resistor-free configuration is the USB-20C-F-06F06L page. The only drawing found is USB-20C-F-06F159L, the 4-wire version. The part number of the 6-wire variant, and whether it shares that drawing's dimensions, are **UNVERIFIED**: ask Jinbeili.
- Product page: <https://www.jbl-ec.com/usb-20c-f-06f06l-screw-panel-mount-usb-type-c-jack-product/>
  - Configurations: "VBUS, GND" / "VBUS, GND, D+, D-" / "**VBUS, GND, D+, D-, CC1, CC2**" / "VBUS, GND, D+, D-, SUB1, SUB2".
  - Rd: the jack "can be customized with two 5.1 kΩ pull-down resistors from CC1 and CC2 to GND". A "resistor-free" version is also offered.
  - Wire: 22 or 24 AWG, 50–400 mm (customisable from 50 to 1000 mm).
  - 24 V DC, 3 A.
- **Rating wording.**
  - The short description says "IPX7".
  - The body says: "O-ring gasket provides IP67 waterproof protection when properly installed with a compatible panel and sealing structure".
  - **Neither says mated or unmated.**
  - The contacts sit in a moulded body with the wires leaving its back, so the rating should hold unmated. **UNVERIFIED.**
- Drawing: <https://www.jbl-ec.com/uploads/USB-20C-F-06F159L.pdf>. It is drawn as the 4-wire version: red V, blue D−, green D+, black G, UL1007 24 AWG.

  | Feature | Value |
  | --- | --- |
  | Flange length | 19 mm |
  | Fixing | 2 × M2 holes, 14.5 mm apart, corner radius R1.8 |
  | Snout through the wall | The bare USB-C shell, **8.94 × 3.16 mm** (the O-ring's inner size) |
  | O-ring | Rounded rectangle, ID 8.94 × 3.16 (R1.30), OD 10.55 × 5.05 (R1.05), 1.50 mm thick, silicone, 45 Shore |
  | Body | 5.2 mm thick, 15.4 mm long (side view) |
  | Housing / shell / contacts | PVC / stainless steel / bronze, Au plated |
  | Insertion and extraction force | 5–20 N |

  - The 1.7, 1.5 and 2.7 mm steps on the flange are probably the snout's protrusion, the O-ring seat and the flange thickness. **Reading UNVERIFIED.**
  - Taking 15.4 mm as the depth behind the wall is also **UNVERIFIED**; ask for the STEP, which is "available on request".
- CAD use:
  - Wall cut-out: stadium 9.1 × 3.3 mm (+0.15 mm clearance; **estimate**).
  - Two M2 bosses inside, 14.5 mm apart.
  - The O-ring is compressed between the flange and the inside of the wall.
  - **The wall at the port must be thin enough for the snout to reach the outer surface**, about 1.5–2 mm (**UNVERIFIED**).
- Mass: **UNVERIFIED estimate 3 g** (stainless shell plus PVC body of about 1.5 cm³, plus 6 × 100 mm of 24 AWG at about 0.15 g each).
- Price and minimum order: not published. Free samples are offered (product page).
- A6/B6 and A7/B7 joined: not stated (**UNVERIFIED**). With a single D+/D− pair brought out, they are almost certainly joined inside, but ask.

**2b. Generic "Type-C waterproof female with screw holes" (AliExpress and Amazon, many sellers): the 2-wire and 4-wire types**
- They have the same 2-hole flange form factor as 2a, with an O-ring, sold in 5–25 piece packs:
  - 2-pin "IPX8 Waterproof Female USB Type-C Socket Port with Screw Hole", with one sealing ring: <https://www.ebay.com/itm/365292967039>
  - "TypeC 2Pin Waterproof … With Screw Hole … H11.5mm", IP67, 3 A / 5 A: <https://www.walmart.com/ip/TypeC-2Pin-Waterproof-Female-USB-C-Socket-Port-With-Screw-Hole-Fast-Charge-Charging-Interface-USB-Connector-With-Cable-H11-5mm/5077112200>
  - 25-piece AliExpress pack: <https://www.aliexpress.us/item/3256805036265564.html>
  - 4-pin version with a PH2.0 tail (QCCAN): <https://www.amazon.com/clp/B0D4DH5JVR>
- **Pinout and Rd: UNVERIFIED** (all the listings were blocked or were snippets only).
  - 2-wire = VBUS and GND. For a C-to-C charger to give power at all, Rd must be fitted on the part's small PCB. Search snippets describe a 4-pin Type-C female adapter as having "dual 5.1kΩ resistors connected to the CC pins" (<https://makerselectronics.com/product/usb-type-c-female-connector-solder-w/>, snippet only).
  - 4-wire = VBUS, GND, D+, D− (2a's 4-wire drawing), so Rd is internal as well.
  - **Neither brings out CC1 or CC2.**
- **The trade-off for Giorgio:**
  - **(i)** Buy a 4-wire part, which presumably has Rd inside, and leave rev B's two 5.1 kΩ resistors unfitted. Measure CC to GND on the sample first.
  - **(ii)** Use 2a's 6-wire, resistor-free configuration and keep Rd on the board, as spec 23.6 says.
  - (i) loses nothing functionally: the board never reads CC. It only breaks the spec's statement that Rd lives on the board.
- Dimensions: assume 2a's flange (19 mm, 2 × M2 at 14.5 mm), but measure the sample (**UNVERIFIED**). The Walmart title gives "H11.5mm". Mass: **estimate 2–3 g**.
- Price: **UNVERIFIED**. The listings above did not load. Typically well under EUR 1 each in packs of 10 or more.

**2c. Alternative with a full drawing: GCT USB4730-GF-A-KIT on a small daughterboard, sealed to the wall by its gasket**
- This is a board-mount receptacle, not a panel part. It goes on a separate small board behind the wall, not on rev B, so rev B's 1.6 mm thickness does not rule it out.
- Rating: "IP67-rated whether mated or unmated". Kit price AUD 2.71; gasket USBTJ-04 alone AUD 0.19; 15,261 kits in stock. <https://www.digikey.com.au/en/product-highlight/g/gct/usb4720-and-usb4730-ip67-usb-type-c-connectors-for-usb-2-0>
- Drawing: <https://gct.co/files/drawings/usb4730.pdf>
  - USB 2.0, 16 pins, top-mount SMT, **CC1 (A5) and CC2 (B5) on separate pads**, Dp1/Dn1 (A6/A7) and Dp2/Dn2 (B6/B7) on separate pads. The daughterboard joins A6/B6 and A7/B7 and fits no Rd.
  - Body 10.00 wide × 9.79 long, 3.16 ± 0.10 high (4.66 with the shell stakes). Receptacle opening 8.34 × 2.56.
  - Recommended PCB "Thickness 1.20±0.10mm".
  - Gasket: silicone, Shore 60A.
  - 20,000 cycles, −30 to +85 °C.
- Spec <https://gct.co/files/specs/usb4730-spec.pdf>, test 6.3.8: "Immerse the sample that be mounted in the specified enclosure … Water depth:1m, Time:30 minutes, In accordance with IEC60529:2013". That is IPX7 depth, not 2 m.
- CAD use:
  - A daughterboard of about 14 × 12 × 1.2 mm with two M2 screws pulls the gasket against the inside of the wall.
  - The cut-out is the gasket's mating outline. The gasket drawing was not read today: get USBTJ-04's outline from <https://gct.co/files/specs/usb4715-spec.pdf>. **UNVERIFIED**
- Mass: **estimate 1 g** for the receptacle and gasket, plus about 0.5 g for the daughterboard.
- Cost: a second small board in the JLC order (it can be panelised with rev B), plus six wires to J1.

**Recommendation:**
- **Prototypes:** buy 2b samples for fit checks now. Ask Jinbeili for 2a samples in the 6-wire "VBUS, GND, D+, D-, CC1, CC2", resistor-free configuration with 100 mm leads, and for its STEP and its wording on the unmated rating.
- **Long term: 2c**, because it is the only option with a manufacturer drawing, an explicit "mated or unmated" IP67 and CC1/CC2 on separate pins, at about EUR 2.
  - Its cost is a 1.2 mm daughterboard.
  - It is still only 1 m / 30 min tested, against E1's 2 m plus a pressure pot, so the M8 pressure-pot test (23.9) decides.
- **If only 2b parts are available, decide (i) or (ii) above.** Fitting a 4-wire part with internal Rd and leaving rev B's Rd unfitted is a one-line change.

## 3. SOS pushbutton

**What matters for the CAD:** the cutout, the flange diameter and thickness (it sits on the outside face), how far the actuator stands proud (snag and "held by a strap" risk, spec 7 and 23.3), the depth behind the panel including the terminals, and the nut. All candidates below thread M12 × 0.75 into a 12 mm hole.

**Red flag for E1:** every 12 mm part found is rated IP65 or IP67 **from the front**, which means 1 m for 30 min. None is rated for the 1 bar pressure-pot test (about 10 m) or the 112 kPa crash load in E1. Survival at 1 bar is **UNVERIFIED** for all of them, and the 23.9 seal check has to prove it. A silicone boot over the actuator (Onpow M12-12F, below) adds a second barrier.

### 3.1 E-Switch PV0 series (stainless anti-vandal, 12 mm), e.g. PV0H240SS

Source: E-Switch PV0 data sheet (rev 1.30.2018), <https://www.e-switch.com/wp-content/uploads/2022/06/PV0.pdf>. Dimensions were read from the rendered drawing on page 4 (non-illuminated).

| Item | Value | Source |
| --- | --- | --- |
| Panel cutout | Ø12.00 +0.20/−0.00 mm, round, no anti-rotation flat | DS p. 4 |
| Panel thickness | 1–6 mm | DS p. 1 |
| Thread | M12 × 0.75 | DS p. 4 |
| Flange (on the outside) | Ø14.0 mm, 1.5 mm thick | DS p. 4 |
| Actuator | Ø9.0 mm, stands 1.5 mm above the flange ("H" = high actuator). The front stack is 3.0 mm above the panel | DS p. 4 |
| Behind the panel | 18.0 mm from the underside of the flange to the terminal tips. Add about 3 mm for soldered wires (estimate) | DS p. 4 |
| Terminals | 2 solder tabs, 6.5 mm apart, 2.0 × 0.5 mm | DS p. 4 |
| Nut | Not drawn. Across-flats and thickness **UNVERIFIED** (a generic M12 × 0.75 nut is about 14 mm AF × 2 mm) | — |
| O-ring | Not listed in the data sheet. **UNVERIFIED** whether one is supplied | — |
| Travel / force | 1.50 mm / 4 N | DS p. 1 |
| IP | **Conflict.** Data sheet rev 2018: "IP65". E-Switch's PV series page: "PV0 Series: IP67 rated; −40 °C to +85 °C" | DS p. 1; <https://www.e-switch.com/news-events/blog/new-product/pv-series-antivandal-switch-stainless-steel-pushbutton-tamper-proof/> |
| Rating / function | 2 A 36 VDC, SPST off-(on) momentary, 1,000,000 cycles mechanical | DS p. 1 |
| Mass | ≈6 g. TME lists a **gross** weight of 6.15–6.27 g for PV0H240SS variants, which includes packaging (net **UNVERIFIED**) | <https://www.tme.eu/en/details/pv0h240ss/push-button-switches/e-switch/> (search snippet; the page returns 403 to fetchers) |
| Price | DigiKey JP: ¥1,542 @1, about ¥989 @1000, 4,065 in stock. DigiKey ES snapshot: €8.23 @1, out of stock. Lead time 13 weeks. DigiKey PN EG5385-ND | <https://www.digikey.jp/en/products/detail/e-switch/PV0H240SS/5964412>, <https://www.digikey.es/en/products/detail/e-switch/PV0H240SS/5964412> |

### 3.2 Onpow GQ12-AF-10/J/S and the generic 12 mm metal button (stainless, flush actuator)

Source: Onpow GQ12-A catalogue pages, <https://static.chipdip.ru/lib/173/DOC042173068.pdf>. Dimensions were read from the rendered drawing on page 2.

| Item | Value | Source |
| --- | --- | --- |
| Cutout / thread | Ø12 mm / M12 × 0.75 | Catalogue p. 1–2 |
| Panel thickness | 6 mm max. | p. 2 drawing |
| Flange | Ø14 mm. "AF" (flat) has a 1.5 mm flange with the actuator about flush. "AH" (high) is 3 mm | p. 2 drawing |
| Behind the panel | 18 mm non-illuminated, 19 mm illuminated, from the underside of the flange | p. 2 drawing |
| Nut | Hex, drawn as "15.6" (whether that is across flats or across corners is not stated); actuator Ø9 | p. 2 drawing |
| Travel / force | "About 1.5 mm" / force not given (the "Torque about 1.5 N" line is probably a mistranslated operating force, **UNVERIFIED**) | p. 1 |
| IP | "IP65 (IP67 can be customized), IK07" | p. 1 |
| Housing | C = chrome-plated brass, S = stainless steel, A = zinc alloy (black); base PA | p. 1 |
| Accessory | Silicone sealing cover **M12-12F** (flat head) or **M12-12H** (high head) | p. 2 |
| Temperature | −25 to +55 °C (non-freezing): only just covers E6's −10 to 50 °C | p. 1 |
| Mass | ≈6–8 g, **UNVERIFIED** (estimated by analogy with PV0; the brass version is heavier) | — |
| Price | Onpow: no distributor price found. The equivalent generic 12 mm waterproof momentary button costs €1.50 @1, €1.35 @10, €1.20 @50 at Olimex, but it is IP65 | <https://www.olimex.com/Products/Components/Switches/BUTTON-12MM-RED/> |

### 3.3 APEM IP series, IPR3SAD… (sealed, zamak bezel and PA actuator, 12 mm bushing)

Source: APEM IP series data sheet, latching variant, <https://www.farnell.com/datasheets/2609208.pdf>. Dimensions are from the rendered drawing on p. 4, and the hardware note is from p. 3. The momentary IPR3 has the same body.

| Item | Value | Source |
| --- | --- | --- |
| Cutout | Ø13.60 mm with a 12.90 mm flat (D-cut, anti-rotation) | DS p. 2 |
| Panel thickness | 1.5–5.5 mm | DS p. 2 |
| Thread | Ø12.00 × 0.75 | DS p. 4 |
| Bezel | Ø17.5 mm. The front stack is 7.0 mm above the panel (tall, so it needs a recess) | DS p. 4 |
| Behind the panel | 16.0 mm max. (illuminated), 14.1 mm (non-illuminated round). Flying leads are 500 ± 10 mm. "Behind panel depth less than 20mm" | DS p. 4; <https://www.element14.cn/en-CN/apem/ipr1sad2/switch-spst-4a-12vdc-solder/dp/1082441> |
| Nut / seal | "Standard hardware supplied: 1 hex nut 14 mm (.551) across flats and 1 O-Ring". Front panel sealing is a flat seal | DS p. 3, p. 2 |
| Travel / force | Latching: 2.5 ± 0.3 mm, 10 N typ. Momentary IPR3SAD: 1.5 mm, 2.0–5.0 N | DS p. 2; Bürklin IPR3SAD6 listing <https://buerklin.com/en/p/apem/pushbutton-switches/ipr3sad6/12G1602> (search snippet; the page returns 403) |
| IP | IP67 (IEC 60529); some variants IP69K. Terminal seal is epoxy | DS p. 1–2; <https://uk.rs-online.com/web/p/push-button-switches/2873695> |
| Materials | Case thermoplastic UL94-V0, PA 6/6 actuator, black-painted zamak bezel, gold-plated silver contacts | DS p. 2 |
| Temperature | −40 to +85 °C | DS p. 1 |
| Mass | element14 lists "0.01 kg", which is rounded. Estimate 6–10 g, **UNVERIFIED** | element14 link above |
| Price | IPR1SAD2 (latching): CNY 133.28 @1, CNY 118.97 @50 at element14 China, 463 in stock, 20-week lead time. IPR3 (momentary) price **UNVERIFIED** | element14 link above |

### 3.4 16 mm options (not researched in depth)

- **E-Switch PV3:** 16 mm cutout, IP67 (or IP40 versions), SPDT/DPDT, 200,000 cycles. Source: E-Switch PV series page above.
- **APEM IZ:** "rear mounted sealed pushbutton switches", bushing Ø16 mm, metal, momentary, IP67, −40 to +85 °C. Source: <https://www.mouser.com/datasheet/2/26/APPMS00409_1-2538265.pdf> (search snippet).
- **Schurter MSM 16:** stainless anti-vandal, "IP67 to the front side". Cutout 16.1 mm (the ST variant). Source: <https://uk.rs-online.com/web/p/push-button-switches/8673978>.

The 16 mm parts are bigger and heavier, and they buy nothing a 12 mm part does not give here.

**Recommendation:** E-Switch **PV0H240SS** (12 mm, stainless). It has a full drawing (Ø14 × 1.5 mm flange, 18 mm deep, M12 × 0.75, 1.5 mm travel at 4 N) and is stocked at DigiKey. Put it in a raised ring at least 2 mm higher than the actuator top so a strap cannot hold it. Confirm the IP67 claim (the data sheet says IP65) and the nut and O-ring before ordering. The Onpow GQ12-AF/S with an M12-12F silicone boot is the cheap, flush second source, and the APEM IPR3 is the documented IP67 option with a 14 mm nut and O-ring if its 7 mm front height can be recessed.

## 4. ePTFE vent membrane

**Red flag: there is no single purchasable membrane with both a published WEP ≥ 100 kPa and a published low acoustic loss.**
- Gore's distributor-stocked adhesive vents (VE7/8/9) publish airflow and IP rating, but no WEP or acoustic data.
- Gore's acoustic vents publish insertion loss, and only GAW331 is rated beyond 2 m (30 m / 10 min, ISO 22810). GAW331 is an OEM part sold through Gore, not through distributors (**UNVERIFIED**).
- Gore's automotive adhesive and acoustic vents state WEP ≥ 60 kPa / 30 s at most.

**A baffle does not fix the static case.** A baffle stops jets and the dynamic crash load, but in the 1 bar pressure pot the water fills the baffle and the membrane still sees the full static pressure, unless the baffle traps an air pocket (diving-bell geometry). So for the 1 bar test, the membrane's own WEP has to be ≥ 100 kPa.

### 4.1 Gore GAW331 (acoustic, immersion), part GAW3310204

Source: Gore, "Portable Electronic Vents for Acoustics – Immersion Applications" (Aug 2017), <https://kr.gore.com/sites/g/files/ypyipe116/files/2017-08/GORE%C2%AE%20Acoustic%20Vents_Immersion%20Application_Aug2017.pdf>.

- **Size:** ID 1.6 mm (active area) × OD 4.2 mm, 0.28 mm thick.
- **Water:** IP67 and IP68 (2 m for 1 h), and **ISO 22810 "30 m water @ 10 min"** (about 300 kPa, which meets E1).
- **Acoustics:** insertion loss < 4 dB at 1 kHz (ID 1.6 mm, typical MEMS microphone system).
- **Construction:** oleophobic ePTFE, black, PET support, acrylic adhesive, −40 to 85 °C.
- **Hole:** ≤ the 1.6 mm active ID (**UNVERIFIED**; Gore's general guidance is a hole no larger than the active area).
- **Airflow:** not published, so the pressure-equalisation rate is **UNVERIFIED**. ePTFE is porous, but an immersion-grade membrane at 1.6 mm ID passes very little air.
- **Price and availability:** samples through Gore (portableelectronics@wlgore.com, per Gore's GAW337/338 sheet); no distributor price found, **UNVERIFIED**.

For comparison, the other parts in the same sheet:
- **GAW334:** IP68 2 m / 1 h, < 1.8 dB at ID 1.6 mm. Sizes 1.6×3.2, 2.0×3.6, 2.4×5.0 and 3.0×6.0 mm, 0.31–0.36 mm thick.
- **GAW333:** < 1.5 dB.
- **GAW337 and GAW338:** < 1.3 dB.

All of these are rated to 2 m only, about 20 kPa.

### 4.2 Gore Protective Vents Adhesive Series VE7 (e.g. VE70308), distributor-stocked

Source: Gore data sheet and installation guide, <https://www.gore.com/sites/default/files/resources/pdf/2026-09/gore-ptv-adhesive-series-datasheet-en.pdf>.

- **Construction:** VE7 is black oleophobic ePTFE with no backing and silicone adhesive, 0.34 mm thick. It can be mounted inside or outside. (VE8 is acrylic and inside mount only.)
- **Airflow:** VE7 typical airflow is 290 ml/min/cm² at 70 mbar.
- **Standard sizes (ID × OD, mm):**

| Size | Part | Airflow |
| --- | --- | --- |
| 2.0 × 5.0 | VE70205 | 9 ml/min |
| 3.3 × 7.6 | VE70308 | 25 ml/min |
| 5.5 × 10.2 | VE70510 | 69 ml/min |
| 8.0 × 14.0 | VE70814 | — |

- **Installation:** compress with ≥ 4 N (2.0 × 5.0) or ≥ 8 N (3.3 × 7.6) for more than 5 s. Use a hole of at least 1 mm; several 1 mm holes may be used for larger vents. Mount on a vertical surface where water does not pool. A raised ridge or target frame around the vent is recommended.
- **IP:** "IP64–IP68" for the series. The datasheet table did not extract cleanly, so which IP code applies to VE7 inside or outside mount is **UNVERIFIED**.
- **Not published:** WEP and acoustic loss.
- **Price (RS):** VE70308 £184.58 per pack of 50 (UK, ex VAT), €221.50 per 50 (IE). VE80308 is about £3.08 each in packs of 50 (UK). Sources: RS listings via search, <https://no.rs-online.com/web/p/enclosure-ventilation/2836170>, <https://dk.rs-online.com/web/p/ventilation-til-skabe/2842971> (403 to fetchers; prices from search snippets).

### 4.3 Other makers

- **Gore automotive adhesive vents** (AVS 44: AVE20307, ID 3.0 / OD 7.0 mm, 0.30 mm):
  - Minimum WEP is "≥ 60 kPa / 30 sec". AVS 110 is ≥ 50 kPa / 30 s, and the high-airflow AVS 97 is ≥ 34.5 kPa / 60 s.
  - Adhesive is silicone, AD104E. Sold in rolls of 5,000–10,000.
  - Source: <https://kr.gore.com/sites/g/files/ypyipe116/files/2017-05/APG_Adhesive%20Vents%20Datasheet_Electronics%20Applications_EN_FINAL_0.pdf>.
- **Gore automotive acoustic vents** (AVS 700: AAV10307, OD 7.0 / support ring ID 3.5 / active ID 3.0 mm, 0.26 mm):
  - WEP ≥ 60 kPa / 30 s.
  - Frequency response: < 2 dB change through 1.5 kHz, < 3 dB through 5 kHz.
  - IP6K8, 2 m for 1 h.
  - Source: <https://www.gore.com/sites/default/files/resources/pdf/2025-09/gore-auto-acoustics-datasheet-us.pdf>.
- **Nitto TEMISH:**
  - The membrane S-NTF8031 (0.13 mm) is listed at WEP 100 kPa. Regional pages disagree on S-NTF810A/820A (100 vs 150 kPa).
  - It is sold as material; die-cut adhesive vents in small quantities are **UNVERIFIED**. No acoustic data was found.
  - Source: <https://www.nitto.com/us/en/products/group/temish/001/> (via search snippet; the page timed out).
- **Donaldson Tetratex "Press-Fit" adhesive vents:**
  - "Water entry pressure (WEP) up to 70 PSI" (about 480 kPa), with the value per part not published. "Material data sheets available upon request".
  - No acoustic data.
  - Source: <https://www.donaldson.com/en/products/venting/press-fit/>.
- **Generic (Chinese) adhesive ePTFE "acoustic" vent stickers:**
  - Claimed IP67, no WEP. Seller claims are **UNVERIFIED**.
  - Source: <https://china.org.ru/product/60732106393>. Takachi's adhesive vent states WEP ≥ 20 kPa: <https://takachi-enclosure.com/products/VSC>.

**Mass:** negligible. VE70308 is about 0.02 g, estimated as 45 mm² × 0.34 mm × about 1.5 g/cm³ (**UNVERIFIED**). Use 0.05 g in the float model.

**Recommendation:**
- Request **Gore GAW331** samples (GAW3310204: 1.6 / 4.2 mm, 30 m rating, < 4 dB) for the buzzer port. It is the only documented part that meets E1's 100 kPa.
- Until samples arrive, prototype with **Gore VE70308** from RS (3.3 / 7.6 mm, inside mount over 1–3 holes of 1 mm). Treat its WEP as unknown and let the 23.9 pressure-pot test decide.
- If the barometer needs faster equalisation than GAW331 gives, use a second, larger pressure vent (VE7) away from the buzzer.

## 5. LoRa 868 MHz flexible antenna

All prices are DigiKey Switzerland, CHF excluding VAT, fetched 2026-10-08, unless another vendor is named. All candidates have a 1.13 mm cable and an I-PEX MHF1 / U.FL plug.

### 5.1 Taoglas FXP280.07.0100A (flexible, 868 MHz only)

Source: Taoglas datasheet SPE-13-8-060-C, <https://www.taoglas.com/datasheets/FXP280.07.0100A.pdf>.

- **Band:** 863–870 MHz. **Efficiency 52 %, peak gain 1.8 dBi, return loss −16 dB,** linear polarisation. All measured on 2 mm ABS (spec table, p. 4).
- **Size:** 75 × 45 mm nominal. The mechanical drawing (p. 9) gives **75.4 ± 0.3 × 45.4 ± 0.2 mm**. Thickness is 0.1 mm in the spec table but 0.2 mm on the cover page: model it as 0.2 mm.
- **Cable and plug:**
  - The cable leaves along the long top edge, about 3–3.5 mm in from it, and exits past the right short edge.
  - Cable length 100 ± 2.5 mm.
  - U.FL plug body (Detail A): 2.1 ± 0.2 mm tall, 3 ± 0.2 mm wide, 5.2 ± 0.5 mm long.
- **Mounting:** 3M 467 adhesive across the whole back. Taoglas says it is "designed to be flexible and fit in many different enclosures and be mounted on many different surfaces". It can follow a gentle curve. No minimum bend radius is given (**UNVERIFIED**).
- **Mass:** 1.5 g (spec table).
- **Price:** CHF 7.53 for 1, CHF 6.53 each for 10. 138 in stock, 16-week lead time. <https://www.digikey.ch/en/products/result?keywords=FXP280.07.0100A>

### 5.2 Molex 206764-0100 (flexible dipole, 868/915 MHz)

Sources:
- Molex part sheet: <https://static.chipdip.ru/lib/364/DOC012364980.pdf>
- Sales drawing SD-2067640100 rev A: <https://www.farnell.com/cad/2608801.pdf>
- Application specification AS-2067640100: <https://docs.rs-online.com/1697/A700000014531315.pdf>

molex.com timed out on every fetch today, so these are Molex documents hosted by distributors.

- **Type:** "868/915MHz Dipole Flexible Antenna". Bands 863–870 and 902–928 MHz.
- **Performance:** total efficiency **> 70 %**, peak gain **1.2 dBi**, S11 < −9 dB.
  - Measured with a 100 mm cable on a 2 mm PC/ABS block (AS §4).
  - Spec 23.4 quotes "over 65 %". The part sheet and the AS both say > 70 %.
- **Size (drawing):**
  - The flex is **87.40 × 12.40 mm**, 0.10 mm thick (part sheet). The release liner is 100.00 × 17.00 mm.
  - Material stack (Detail A): solder mask 10 µm, Cu 18 µm, PI 25 µm, 3M 9077 adhesive 50 µm, release paper 150 µm.
  - **Max 2.0 mm thick at the soldered feed.**
- **Cable:**
  - The cable leaves the middle of a long edge, **perpendicular to the flex**.
  - Cable length L2 = 100 mm, and L1 = 93.3 mm, both −2 mm tolerance.
  - The U.FL body is 2.15 mm tall and 3.00 × 2.62 mm in plan, with a 4.10 mm cable stub.
- **Placement rules (AS):**
  - **"cannot be placed on a metallic surface"**, on a surface with Ra < 1.6 µm.
  - **Minimum distance to a parallel ground plane: 20 mm** (AS §7). That is larger than spec 23.4's 10 mm initial guess.
  - AS Fig. 5.2: bend the cable only in the recommended range, and never bend it more than once.
- **Mass:** 0.872 g (part sheet).
- **Price:** CHF 4.38 for 1, CHF 3.75 each for 12. 2,716 in stock. <https://www.digikey.ch/en/products/result?keywords=2067640100>

### 5.3 Molex 211140-0100 (checked: a small monopole, not a dipole)

Source: Molex AS-2111400100, <https://docs.rs-online.com/2867/A700000014531430.pdf>.

- AS §2: "211140 is a **monopole** flexible antenna for ISM 868/915MHz dual band. Antenna size **38x10x0.1mm** … cable standard length 100mm … 'peel and stick' on non-metal surface."
- **Performance:** peak gain **0.3 dBi at 868 MHz**, average total efficiency **> 55 %** at 868 MHz (> 60 % at 915 MHz). Measured on 1.5 mm PC/ABS.
- **Minimum distance to a parallel ground plane:** 5 mm (AS §6).
- **Mass:** 0.626 g. Source: RS / distributor summary, <https://uk.rs-online.com/web/p/wifi-antennas/1883438>. **UNVERIFIED** against a Molex sheet.
- **Price:** CHF 2.16 for 1 (DigiKey CH search result; no price breaks shown). <https://www.digikey.ch/en/products/result?keywords=2111400100>
- **Note:** a monopole uses the cable shield as its counterpoise, so its tuning depends on how the cable is routed. It is not the ground-plane-independent dipole that spec 23.4 asks for.

### 5.4 Cheaper alternatives

**Quectel YFNF868F3AM (FPC PIFA, 863–870 MHz)**

Source: Quectel datasheet v1.3, <https://cdn.soselectronic.com/productdata/b3/da/e460ef0d/yfnf868f3am.pdf>.

- **Size:** 70 × 40 mm. Thickness is not given (**UNVERIFIED**; assume about 0.2 mm, like FXP280).
- **Performance:** average efficiency 68.8 %, peak 70.4 %. Peak gain 1.3 dBi, average gain −1.6 dB.
- **Cable:** Ø1.13, black, 150 mm, IPEX MHF1. Adhesive mount.
- **Mass:** 1.43 g typical.
- **Design note:** Quectel calls it a PIFA intended for "many different mounting scenarios". Whether it is ground-plane independent is not stated (**UNVERIFIED**).
- **Price and stock:**
  - DigiKey CH: CHF 1.77 for 1, CHF 1.53 each for 10, but only 3 in stock. <https://www.digikey.ch/en/products/result?keywords=YFNF868F3AM>
  - Maritex (PL): PLN 4.73 for 1, 199 in stock. <https://www.maritex.eu/en/product/yfnf868f3am-antennas>

**RAKwireless RAKARB04 "PCB Antenna for LoRa MHF-1", SKU 926017, 863–870 MHz variant**

Source: RAK store, <https://store.rakwireless.com/products/pcb-antenna-for-lora-ipex-1-mhf-1>.

- **Build:** a rigid PCB, **not flexible**, 35 × 7.0 × 0.5 mm.
- **Performance:** peak gain 0.7 dBi, efficiency 41.6 %.
- **Cable:** 100 mm. The MHF-1 plug fits the RAK4630.
- **Price:** USD 3.00.
- **Mass:** not published. **Estimate ≈ 0.6 g, UNVERIFIED.** Method: the FR4 body is 0.12 cm³ × 1.85 g/cm³ ≈ 0.23 g. The cable and plug add about 0.4 g, which is the Molex 206764's 0.87 g minus its 0.1 mm flex.
- **Design note:** the vendor search summary calls it adhesive-mounted (<https://docs.rakwireless.com/product-categories/accessories/rakarg13/datasheet/>, a search hit only). The store page does not say. Its size suggests a monopole that uses the cable as counterpoise (**UNVERIFIED**).

**Ebyte TX900-FPC-4420 / TX915-FPC-4510**

- Listed at 2–3 dBi with a 150 mm cable, by resellers only, e.g. <https://hubtronics.in/iot-equipments/ebyte-tx900-fpc-4420>. The page returned 403 to a direct fetch.
- No drawing or efficiency was found: **UNVERIFIED**, not recommended until a datasheet is in hand.

**Recommendation:**
- **Taoglas FXP280 as the M8 baseline.** It is the only one that is 868-only, flexible and fully specified with a drawing (52 %, 1.8 dBi, 1.5 g).
- **Molex 206764 as the second M8 candidate.** It has the higher efficiency (> 70 %) and a narrow 87 × 12 mm strip that could run along the 85 mm side.
  - At 87.4 mm it does **not fit inside an 85 mm-long shell** unless it is bent around a corner, or the shell grows.
  - Its AS asks for 20 mm from a parallel ground plane.
- **Quectel YFNF868F3AM as the cheap third** (CHF 1.77, 70 × 40 mm, about 69 %).
- **Red flag:** 211140 is a monopole, not a dipole.

## 6. BLE 2.4 GHz flexible antenna

### 6.1 Taoglas FXP73.07.0100A "Blue Diamond"

Source: <https://www.taoglas.com/datasheets/FXP73.07.0100A.pdf>.

- **Band:** 2400–2500 MHz. **Efficiency 60 %,** average gain 2.5 dB.
- **Size:** 47 × 7 × 0.1 mm.
- **Cable:** 100 mm, 1.13 mm, white, I-PEX MHF I. Adhesive: 3M 467.
- **Mass:** 1.2 g.
- **Price:** CHF 4.48 for 1, CHF 3.88 each for 10. 7,878 in stock. <https://www.digikey.ch/en/products/result?keywords=FXP73.07.0100A>

### 6.2 Taoglas FXP74.07.0100A "Black Diamond"

Source: <https://www.taoglas.com/datasheets/FXP74.07.0100A.pdf>.

- **Band:** 2400–2483.5 MHz. Efficiency 50 %, peak gain 4 dBi.
- **Size:** 47 × 7 × 0.1 mm. The datasheet's intro text says 14 × 7 mm, which contradicts its own spec table. Use the table.
- **Cable:** 100 mm, black. Adhesive: 3M 467.
- **Mass:** 1.2 g.
- **Price:** CHF 4.41 for 1, CHF 3.82 each for 10. 3,590 in stock. <https://www.digikey.ch/en/products/result?keywords=FXP74.07.0100A>

### 6.3 Molex 146187-0100 (checked: rigid, screw-mounted)

- Molex's data, via a distributor mirror, describes it as a "2.4/5 GHz **balanced PCB antenna**": 40.95 × 9.00 × **0.70 mm**, **mounting style screw-nut**.
  - Peak gain 3.2 dBi (2.4 GHz). Total efficiency > 80 % (2.4 GHz). 100 mm cable. 0.893 g.
  - Source: <https://www.mymectronic.com/part-detail/MOLEX/1461870100>, a mirror of Molex data, **UNVERIFIED** on molex.com, which timed out.
- DigiKey lists it as "RF ANT 2.4/5.5GHZ PCB TRACE U.FL": CHF 2.43 for 1, 1,968 in stock. <https://www.digikey.ch/en/products/result?keywords=1461870100>
- It is **not a flexible adhesive antenna**. The flexible Molex equivalent is 206994.

### 6.4 Molex 206994-0100 (flexible, smallest)

Source: Molex part sheet, <https://static.chipdip.ru/lib/644/DOC013644125.pdf>.

- **Size:** 15.40 × 6.40 × 0.15 mm.
- **Performance:** 2400–2483.5 and 5150–5850 MHz. Total efficiency **> 55 % at 2.4 GHz**. Peak gain 3.6 dBi (quoted at 5 GHz).
- **Cable and mounting:** 100 mm cable, adhesive mount.
- **Mass:** 0.571 g.
- **Type:** a side-fed monopole, per the search summary of Molex data (<https://www.mouser.ie/molex-206994-antennas>). **UNVERIFIED.**
- **Price:** CHF 2.14 for 1, CHF 1.85 each for 10. 9,668 in stock. <https://www.digikey.ch/en/products/result?keywords=2069940100>

### 6.5 Generic: Ebyte TX2400-FPC family

- Retailer listings give a family of sizes:
  - FPC-1908: 19 × 8 mm, 1.5 dBi;
  - FPC-4008: 40 × 8 mm, 2.5 dBi, 110 mm cable;
  - FPC-4405: 44 × 4.5 mm, 2.5 dBi.
- All have IPEX-1 plugs. Sources: <https://www.robotshop.com/products/ebyte-tx2400-fpc-4405-built-in-antenna> and <https://hubtronics.in/iot-equipments/tx2400-fpc-4008>.
- Both pages returned 403 to a direct fetch, so **UNVERIFIED**. No efficiency or mass is published.

**Recommendation:**
- **Molex 206994-0100.** It is the smallest (15.4 × 6.4 mm), weighs 0.57 g, costs CHF 2.14 and is plentiful. BLE is idle in v0 (ADR 0052), so size and cost win.
- **FXP73** is the fully documented alternative if space allows a 47 mm strip.
- **Red flag:** 146187 is rigid and screw-mounted, not a flexible part.

## 7. GNSS passive patch

### 7.1 Taoglas CGGBP254.07.0100A (25 × 25 × 4 mm passive patch on a 35 × 35 mm PCB)

Source: Taoglas datasheet SPE-24-8-223-A, <https://docs.rs-online.com/354c/A700000014455954.pdf>. Drawing on p. 6.

- **Ceramic:** 25.1 ± 0.2 mm square.
- **Ground plate:** an FR4 PCB, black, **35 ± 0.2 mm square, 1.0 ± 0.2 mm thick**. The ceramic plus PCB stand **4 ± 0.2 mm**; the drawing marks both as critical dimensions.
- **Underside:** **0.5 mm max** below the PCB at the solder joint.
- **Mounting holes:** four, one in each corner. The drawing shows 30 ± 0.2 mm across them.
- **Cable:**
  - FEP 1.13 mm, grey, 100 ± 9 mm.
  - It is soldered on the **bottom** of the PCB, near the middle, and exits from one edge, parallel to the board.
  - The plug sits 2 ± 0.2 mm tall; the cable-to-plug offset is 3 ± 0.2 mm (Detail A).
- **Performance at 1575.42 MHz:** efficiency 63.98 %, zenith gain 1.74 dBi, RHCP.
  - The axial ratio is **17.3 dB on the 35 mm ground plane**, which is poor circularity. Taoglas also gives curves for a 70 × 70 mm ground plane.
- **Mass: 15 g** (spec table). Heavy for a float budget.
- **Price:** CHF 8.92 for 1, CHF 7.74 each for 10. 263 in stock, 16-week lead time. <https://www.digikey.ch/en/products/result?keywords=CGGBP254.07.0100A>

### 7.2 Quectel YFGA018E3BM (18 × 18 mm passive, in a buckle housing)

- **Size and cable:** 18 × 18 × **7.5 mm**, including the plastic buckle or adhesive housing. Ø1.13 black cable, 100 mm, IPEX MHF1.
- **Performance:** 1559–1606 MHz, RHCP, peak gain −0.3 dBi, efficiency up to 51 %.
- **Mass:** 7.7 g.
- Sources:
  - <https://www.everythingrf.com/products/gps-gnss-antennas/quectel/666-439-yfga018e3bm>
  - <https://www.quectel.com/product/yfga018e3m-passive-gnss-l1l5-buckle-mount-antenna/>
  - The datasheet itself was not read: **UNVERIFIED** for drawing details.
- **Price:** CHF 5.23 for 1, CHF 4.54 each for 10. 71 in stock. Height 7.50 mm max. <https://www.digikey.ch/en/products/result?keywords=YFGA018E3BM>

### 7.3 Cheaper or smaller alternatives

**Embedded Works EW-GPS-PASSIVE1**

- 20 × 20 × 4 mm passive, 100 mm 1.13 cable, U.FL, 1 dBi. USD 6.00.
- Ground plate size not given. The listed weight, "0.1 lbs", is a shipping weight.
- Source: <https://embeddedworks.net/product/ante545/>.
- **Mass estimate ≈ 8–9 g, UNVERIFIED.** Method: 1.6 cm³ of ceramic at about 4.8 g/cm³, back-calculated from the CGGBP254 (15 g − 2.3 g FR4 − about 0.5 g cable ≈ 12 g for 2.5 cm³). Plus a PCB.

**SR Passives GPS-ANT045**

- Passive, 13 mm ceramic on a 15 × 15 mm PCB. 1575.42 ± 3 MHz, 0 dB zenith gain, RHCP. 1.13 cable, IPEX.
- Height and cable length are not given (**UNVERIFIED**).
- Price: SEK 89 incl. VAT at Electrokit.
- Sources: <https://www.electrokit.com/en/gnss-ceramic-passive-antenna-l1-ufl> and the datasheet <https://www.electrokit.com/upload/quick/8b/b3/f731_41037123-tds.pdf>.
- **Mass estimate ≈ 3–4 g, UNVERIFIED** (same density method, about 0.7 cm³ of ceramic).
- Too small to be the first choice.

**Waveshare "GNSS ceramic antenna" (25 × 25 × 4 mm)**

- Sold as 25 × 25 × 4 mm, but it lists a 21 ± 2 dB gain, so it is **active**, not passive.
- Source: <https://www.waveshare.com/product/accessories/adapters-cables-antennas/antennas/gnss-ceramic-antenna.htm>.
- Many "25×25×4 GPS antenna" listings are active. Check for an LNA before buying.

**Recommendation:**
- **Taoglas CGGBP254 for M8:** it is the only fully drawn passive 25 mm part with a cable.
  - It has a 35 × 35 mm footprint, a 5 mm stack (4 mm plus a 0.5 mm solder bump, plus 1–2 mm of air per 23.4) and **15 g**.
  - The float check must carry those 15 g near the top, sky-facing side. That works against E2's "cell low as ballast".
- **Quectel YFGA018E3BM (18 mm, 7.7 g)** is the fallback if mass or area is too much.
- **No branded 18 × 18 × 4 passive patch with a cable was found.** TE L000953-01 is 18 × 18 × 4 mm but SMT with no cable (<https://www.distrelec.ch/en/te-connectivity-l000953-01-patch-omni-directional-gps-antenna-gnss-te-connectivity-l000953-01/p/30529406>).

## 8. Vibration motor

### 8.1 Precision Microdrives 310-103 (10 mm × 2.7 mm coin)

Source: datasheet, <https://precisionmicrodrives.com/cdn/catalog_product/59072e84-3ff3-4155-a98a-733d7a611a29/310-103.pdf>. Product page: <https://www.precisionmicrodrives.com/product/310-103-10mm-vibration-motor-3mm-type>.

- **Size:** Ø10 ± 0.1 mm × **2.7 ± 0.1 mm**.
- **Electrical:** 3 V rated, **58 mA** typical, 12,200 rpm. Normalised amplitude 1.3 G.
- **Mounting:** a self-adhesive sheet.
- **Leads:** 40 ± 2 mm, 32 AWG, straight, stripped 1.5 mm.
- **Mass:** **1 g**.
- **Price:** not shown on the page (**UNVERIFIED**; quote on request).
- The older 310-101 (in the brief) is listed in a 2008 copy as 10 × 3.4 mm, 1.2 g, 75 mA: <https://proto-pic.co.uk/content/310-101_datasheet.pdf>. The current PMD page for 310-101 returns 404, so treat it as superseded by 310-103.

### 8.2 LEADER LCM1027A2445F (LCSC C2759984)

- **Size and drive:** Ø10 mm × 2.7 mm, 3 V, 80 mA, 13,500 rpm, −20 to +60 °C. Leaded.
- **Price:** USD 0.567 for 1, USD 0.444 each for 10. 5,977 in stock. Source: JLCPCB parts API query today (`selectSmtComponentList`, keyword `LCM1027A2445F`).
- **Datasheet:** <https://wmsc.lcsc.com/wmsc/upload/file/pdf/v2/lcsc/2103261932_LEADER-LCM1027A2445F_C2759984.pdf>. Its dimension and weight tables are images and were not read.
- **Electrokit (SE)** sells the same MPN at SEK 19.50 incl. VAT, out of stock today. It gives **27 mm leads**, 70 mA rated and 120 mA maximum start, and calls it 3.4 mm thick in one place and 2.7 mm in another. <https://www.electrokit.com/vibrationsmotor-3.3v-10000rpm>
- **Mass:** not published. **Estimate ≈ 1 g, UNVERIFIED:** the same size as PMD 310-103 (1 g). A reseller lists a generic 1027 at 0.8 g (<https://thingbits.in/products/1027-flat-vibrating-mini-motor-disc>).
- Other 10 mm stock on LCSC: LEADER LCM1027B3605F (C7528806, 70 mA, USD 0.515) and KOTL C1027B1015F (C22386130, 90 mA, USD 0.72). Same API query.

### 8.3 LEADER LCM0827A3038F (8 mm, LCSC C2759981)

- **Size and drive:** Ø8 mm × 2.7 mm (the "0827" size), 3 V, 80 mA, 14,000 rpm.
- **Price:** USD 0.626 for 1, USD 0.506 each for 10. 964 in stock. Source: JLCPCB API query.
- **Datasheet:** <https://wmsc.lcsc.com/wmsc/upload/file/pdf/v2/lcsc/2103261932_LEADER-LCM0827A3038F_C2759981.pdf>.
- **Mass estimate ≈ 0.65 g, UNVERIFIED:** 1 g × (8/10)², scaled from 310-103 by face area.

**Recommendation:**
- **LEADER LCM1027A2445F** (10 × 2.7 mm, about 1 g, USD 0.57, plentiful on LCSC).
- **PMD 310-103** is the documented reference with a full drawing and mass, if a Western source is wanted.
- The 80 mA start-up load is fine for the AO3400A driver on 3V3 (spec 21).
- **Leads are only 27–40 mm,** so the motor must sit within about 3 cm of J5, or the leads must be extended.

## 9. O-ring and face-seal gland

### 9.1 Which table applies

- **Parker's US handbook (ORD 5700, 2007) has a face-seal chart, but in inch sizes only.** Design Chart 4-3 ("O-Ring Face Seal Glands") covers the AS568 cross-sections 1.78, 2.62, 3.53, 5.33 and 6.99 mm. It has no 1.5 or 2.0 mm rows. Source: Parker O-Ring Handbook ORD 5700, p. 4-18, third-party copy <https://www.hdslippers.com/cgi-bin/pdf/Catalogues/ORD%205700.pdf>. Parker's own link (<https://www.parker.com/ORD5700>, via <https://discover.parker.com/Parker-ORing-Handbook-ORD-5700>) answered with a stub, not the PDF.
- **Parker Europe's O-Ring Guide has the metric axial (face) table, and it includes 1.50 and 2.00 mm.** Source: Parker Hannifin O-Ring Division Europe, *O-Ring Guide* (ODE 5712), p. 38, "Static seal – axial". The copy fetched is <https://www.hdslippers.com/cgi-bin/pdf/Catalogues/03%20Parker%20O-Ring.pdf>. Parker's own copies (<https://parkerstoretest.parker.com/parkerimages/Parker.com/Literature/Praedifa/Catalogs/Catalog_O-Ring-Guide_ODE5712-EN.pdf>, <https://www.parker.com/Literature/Praedifa/Catalogs/Catalog_O-Ring-Handbook_PTD5705-EN.pdf>) returned "Access Denied" today. The fetched copy has no date or revision number; it says only "This edition supersedes all prior documents". **UNVERIFIED** that it is the current edition.

### 9.2 Gland dimensions (CAD numbers)

Parker O-Ring Guide (Europe), axial static seal. h is the groove depth, b the groove width, r1 the groove bottom radius and r2 the edge break. Source: the ODE 5712 copy above, p. 38.

| d2 (cross-section) | h (+0.1) | b (+0.2) | r1 | r2 | Nominal squeeze (d2 − h)/d2 | Squeeze at h max | Gland fill at nominal h × b |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1.50 | 1.10 | 1.9 | 0.2–0.4 | 0.2–0.4 | 26.7 % | 20.0 % | 84 % |
| 1.80 | 1.30 | 2.4 | 0.2–0.4 | 0.2–0.4 | 27.8 % | 22.2 % | 82 % |
| 2.00 | 1.50 | 2.6 | 0.2–0.4 | 0.2–0.4 | 25.0 % | 20.0 % | 81 % |

The squeeze and fill columns are calculated here from Parker's h and b, treating the groove as a rectangle. They are not Parker's figures.

The US chart for comparison: ORD 5700 Design Chart 4-3, 1.78 mm (AS568 004–050), p. 4-18 (copy above).
- Gland depth L: 0.050–0.054 in (1.27–1.37 mm).
- Squeeze: 0.013–0.023 in, 19–32 %.
- Groove width G: 0.101–0.107 in (2.57–2.72 mm) for liquids, 0.084–0.089 in for vacuum and gases.
- Groove radius R: 0.005–0.015 in.
- Wall draft: 0–5°.
- Surface finish: 32 µin RMS on the sealing faces for liquids, 63 µin RMS on the groove sides.

Surface roughness, static axial seal. Source: ODE 5712, p. 38 (copy above).
- Contact area A: Ra 1.6 µm, Rmax 6.3 µm (non-pulsating).
- Groove diameters and sides B: Ra 3.2 µm, Rmax 12.5 µm.
- The as-printed roughness of MJF PA12 against Ra 1.6 µm was not checked (**UNVERIFIED**). Expect to smooth the lid's sealing face, or to print it on the smooth side, if MJF is used.

Squeeze and fill rules. Source: ORD 5700 §3.6–3.7, p. 3-9 (copy above).
- **Squeeze.** The maximum recommended static squeeze is 30 % for most elastomers. In a face seal, "a 30% squeeze is often beneficial". Going "much more than 30%" risks early deterioration.
- **Gland fill.** Aim for 60–85 %, with 75 % optimal. "It is essential to allow at least a 10% void in any elastomer sealing gland."

**Red flag: 1.5 mm cross-section at Parker's nominal groove is 84 % full.** A ring at the top of its cross-section tolerance would overfill a groove printed exactly to nominal. Tolerances follow:
- **The ring.** ±0.20 mm is listed for 1.5–2.5 mm EPDM cord at mw.dk (<https://ehandel.mw.dk/en/o-ring-cords/o-ring-cord-250-mm>). Moulded ISO 3601 rings are tighter, but that was not checked (**UNVERIFIED**).
- **The print.** SLA and MJF are typically ±0.1–0.2 mm (**UNVERIFIED**).

What to do about it:
- Put h and b in the CAD at mid-tolerance (for example h = 1.55, b = 2.7 for d2 = 2.0).
- Prefer **2.0 mm** over 1.5 mm. A ±0.1 mm print error moves the squeeze of a 2.0 mm ring by ±5 points, against ±6.7 for a 1.5 mm ring.

### 9.3 Pressure direction: the tag is pressed from outside

- **Parker ORD 5700, Design Chart 4-3:** "For External Pressure (inward pressure direction) dimension the groove by its inside diameter (Hi) and width: (H)i = Mean I.D. of O-ring … Tolerance = Plus 1% of Mean I.D., but not more than +.060". For internal pressure, the groove is dimensioned by its outside diameter instead. Source: p. 4-18 (copy above).
- **ORD 5700 §4.3:** "when the pressure is inward, the groove inside diameter is primary. This design technique minimizes movement of the O-ring in the groove due to pressure, thereby virtually eliminating wear and pumping leakage." Source: p. 4-2 (copy above).
- **ODE 5712:** "If pressure acts from outside, then the O-Rings inside diameter should be in contact with the internal diameter of the gland (up to 6 % stretched)." Source: p. 38 (copy above).
- **CAD rule for the tag (the groove is a rounded rectangle, not a circle):**
  - Model the groove's *inner* wall as the primary edge.
  - Pick the standard ring whose inner circumference π·d1 is 1–5 % shorter than the length of that inner wall, so the ring hugs it.
  - The groove's outer wall then sits at inner wall + b.
  - The corner radius of the inner wall should be at least about 3·d2. This is a rule of thumb, not from Parker (**UNVERIFIED**), so the ring does not kink.
  - Worked example: an inner wall of 72 × 42 mm with an 8 mm corner radius is 2·(72 + 42) − 8·8 + 2π·8 = 214.3 mm long. That calls for d1 ≈ 214.3 / π / 1.03 ≈ 66 mm, a 66 × 2 ring at 3 % stretch.

### 9.4 Stretch

- **Limit.** ORD 5700 §3.5: "An assembled stretch greater than five percent is not recommended because the internal stress on the O-ring causes more rapid aging." Where high stretch is unavoidable, EPDM is among the better choices. ODE 5712 allows "up to 6 %" for the external-pressure case. Source: ORD 5700 p. 3-8/3-9 and ODE 5712 p. 38 (copies above).
- **Stretch.** X % = (L_inner_wall / (π·d1) − 1) × 100.
- **Loss of cross-section** (Y, the percent reduction in d2), from ORD 5700 Figure 3-3, empirical "observed" curve:
  - 0 to 3 % stretch: Y = −0.005 + 1.19X − 0.19X² − 0.001X³ + 0.008X⁴.
  - 3 to 25 % stretch: Y = 0.56 + 0.59X − 0.0046X².
  - The "calculated" curve assumes a round section of constant volume: Y = 100·(1 − √(100/(100 + X))).
  - Above 2–3 % stretch, apply the squeeze to the reduced section d2·(1 − Y/100) and reduce the gland depth to match.
  - Source: ORD 5700 p. 3-8 (copy above).
- **Worked example.** At X = 3 %, Y = 0.56 + 1.77 − 0.04 = 2.29 %. A 2.00 mm ring becomes 1.954 mm, and at h = 1.50 the squeeze is 23 %.

### 9.5 Moulded ring versus spliced cord

- **Use a moulded endless ring, not spliced cord.**
- Global O-Ring and Seal says spliced, vulcanised rings are acceptable for *static* seals when moulded sizes are unavailable. Field splicing kits are "a temporary sealing solution" (<https://www.globaloring.com/what-are-spliced-vulcanized-o-rings/>, <https://www.globaloring.com/o-ring-splicing-kits/>).
- An Eng-Tips thread notes that a cyanoacrylate joint "may crack as the EPDM deforms" (<https://www.eng-tips.com/threads/do-splicing-o-rings-affect-properties.220797/post-1112941>).
- No quantitative leak data was found (**UNVERIFIED**).
- For a user-replaceable seal (E8), a catalogue moulded size is also what anyone can reorder. Cord makes sense only as a field spare.

### 9.6 Purchasable parts

| Item | Listing | Price (2026-10-08) | Notes |
| --- | --- | --- | --- |
| EPDM 70, 70 × 1.5 mm, moulded | 123bearing OR-70X1.50-EPDM70, <https://www.123bearing.co.uk/seals/seal/o-ring-seal/or-70x1.50-epdm70> | £0.80 per piece incl. VAT (1 pc), down to £0.32 at volume. Lead time 8–10 days | The page says only "EPDM". The "70" hardness is in the part code |
| EPDM 70, 70 × 2 mm, moulded | 123bearing OR-70X2-EPDM70, <https://www.123bearing.co.uk/seals/seal/o-ring-seal/or-70x2-epdm70> | £0.88 (1–19) → £0.44 (500+) per piece incl. VAT. "In stock" | 72 × 2 is £0.86 per piece (<https://www.123bearing.co.uk/seals/seal/o-ring-seal/or-72x2-epdm70>). 68 × 1.5 is listed but showed no price |
| EPDM 70 cord, 2 mm (spare or prototype only) | 123bearing CORDE-2-EPDM70, <https://www.123bearing.co.uk/seals/seal/rope/corde-2-epdm70> | £2.98 per m incl. VAT (1 m), £1.44 per m at 100+ (search snapshot) | RS PRO 2 mm EPDM cord, 10 m: <https://se.rs-online.com/web/p/o-ring-cords/2309661> |
| Dichtomatik / FST EPDM 70 in 1.5 mm cross-section | e.g. 24 × 1.5 EP702705, <https://products.fst.com/na/en/categories/ordhh/products/67021973> | Not shown | Shows that the 1.5 mm metric series is a stock line at a major maker. A 66–72 mm ID in 1.5 mm was not confirmed there (**UNVERIFIED**) |

**Mass.** A ring's volume is (π²/4)·d2²·(d1 + d2). EPDM density is taken as 1.1–1.2 g/cm³ (**UNVERIFIED**, a typical compound range, not from a data sheet).
- 70 × 2.0: 711 mm³ ≈ **0.8 g**.
- 70 × 1.5: 397 mm³ ≈ **0.45 g**.

Silicone was not researched further. The spec's choice (23.2) is EPDM 70, and Parker lists EPDM among the compounds that tolerate stretch best (ORD 5700 §3.5).

**Recommendation:** a moulded EPDM 70 O-ring with a **2.0 mm cross-section**, in a groove with h = 1.50 (+0.1) and b = 2.6 (+0.2) mm, r1 0.2–0.4 (Parker ODE 5712). In the CAD, put h and b at mid-tolerance. Set the groove's inner wall as primary, for external pressure, and choose the standard d1 for 1–5 % stretch. Example: 123bearing OR-70X2-EPDM70, about £0.88. Why 2.0 mm: it is more forgiving of print tolerance than 1.5 mm, and is still small enough for the 85 × 55 mm footprint.

## 10. Fasteners for a plastic shell in sea water

### 10.1 Material decides the insert

- **SLA resin is a thermoset, so heat-set inserts are the wrong process.**
  - Formlabs: heat-set inserts "are designed to be installed into thermoplastics". For thermosets it recommends sizing the boss "for a press-fit as we recommend here for thermoset plastics", plus glue (<https://formlabs.com/blog/adding-screw-threads-3d-printed-parts/>).
  - SPIROL: thermosets "decompose rather than melt". Install inserts cold, and press-in inserts are the most effective choice. Self-tapping inserts are an alternative with lower back-out torque (<https://www.spirol.com/resources/white-papers/how-to-select-a-threaded-insert-for-your-3d-printed-assembly/>).
- **MJF PA12 takes heat-set inserts.**
  - JLC3DP: "MJF parts generally tolerate heat-set inserts very well"; resin is "Not ideal for heat installation" (<https://jlc3dp.com/blog/threaded-inserts-3d-printing>).
  - JLC3DP's insert service installs **brass** M3/M4/M5 inserts only. No stainless or M2.5 is mentioned (same page).
  - Hole sizes for an M3 insert, from the same page: 4.2–4.3 mm in MJF and 4.1–4.2 mm in SLA, with a 6 mm boss. It recommends a wall of 1.5× the insert diameter, 2× preferred.
- **Thread-forming screws work in both.**
  - Bulten's EJOT DELTA PT sheet says it is "designed for superior performance in thermoplastic and thermoset materials" (<https://www.bulten.com/media/b5eby1nc/deltapt-version-250422.pdf>).
  - Whether that covers brittle SLA resin was not checked (**UNVERIFIED**).

### 10.2 Stainless heat-set inserts (MJF PA12)

They exist, but in 300-series stainless (likely 303 / A1), not A4. No 316 heat-set insert was found.

| Part | Source | Thread | Material as written | Hole | Min. hole depth | Price |
| --- | --- | --- | --- | --- | --- | --- |
| PEM IUTC-M2.5 (straight wall, thru-thread, heat stake or ultrasonic) | <https://www.pemnet.com/products/product-finder/iutc-m2-5/> | M2.5 × 0.45 | "HI-TORQUE INSERT, STAINLESS" | Not on the page. The brass twin IUTB-M2.5 is Ø4.01 (+0.08) mm (<https://devaws.pemnet.com/de/products/product-finder/iutb-m2-5/>); the same hole for IUTC is likely but **UNVERIFIED** | 6.5 mm | Not found |
| PEM IUTFC-M2.5 (flanged) | <https://www.pemnet.com/products/product-finder/iutfc-m2-5/> | M2.5 | Stainless | Ø4.01 (+0.08) mm (per search extract) | 6.5 mm | Not found |
| PEM IUTC-M3 | Bossard US, <https://americas.bossard.com/products/iutc-m3-by-penn-engineering.html> | M3 × 0.5 | "300 SERIES STAINLESS STEEL", passivated per ASTM A380 | Not on the page | — | US$0.431 each (1–249), US$0.2625 at 20k. 29,386 in stock |
| McMaster 303 / 18-8 stainless heat-set | <https://www.mcmaster.com/products/male-threaded-inserts>, <https://www.mcmaster.com/inserts/thread-size~m3-5/> | M3 listed | "303 stainless steel" / "18-8" | Male M3 row: max hole 4.7 mm | — | Not captured |
| Generic "304 stainless heat-set insert" | Walmart listing, <https://www.walmart.com/ip/16997459047> | M2.5 and up | "304" (seller claim) | — | — | — (**UNVERIFIED**) |

Further notes:
- **Performance.** PEM IUTA/B/C M2.5: 730 N pull-out and 1.6 N·m torque-out in ABS; 823 N and 1.8 N·m in PC (IUTC-M2.5 page above). A PA12 value was not given.
- **Mass** of IUTC-M2.5, estimated as a 4.1 mm OD × 2.5 mm ID × 5.8 mm tube in steel (8.0 g/cm³): **≈0.4 g** (**UNVERIFIED**).
- **Grade.** 303 (A1) is less resistant to chloride pitting than 316 (A4). Because the inserts sit outside the seal (23.2), expect tea-staining after sea use. The spec rejects brass for dezincification; a 303 insert is a smaller version of the same trade-off (judgement, not sourced).

### 10.3 Press-fit, bonded and captive-nut options (SLA)

- **Captive A4 hex nut in a printed hex pocket, with an A4 machine screw.**
  - All A4, installed cold, and indefinitely reusable. Every hardware shop sells the parts.
  - ISO 4032 dimensions, from Fabory and fasten.it (<https://www.fabory.com/en-GB/p/01104025001>, <https://fasten.it/norms/norm/din_en_iso_4032>):
    - M2.5: s = 5.0 mm (min 4.82), e min 5.45, m max 2.00 (min 1.75).
    - M3: s = 5.5 mm (min 5.32), e min 6.01, m max 2.40 (min 2.15).
  - Mass, estimated from the hex prism less the bore at 8.0 g/cm³ (**UNVERIFIED**): M2.5 ≈ 0.27 g, M3 ≈ 0.4 g.
- **Kerb-Konus Ensat self-tapping inserts.**
  - They come in stainless 1.4305 (A1/303), M2.5–M16 (Ensat-S 302 catalogue, <https://pdf.directindustry.com/pdf/kerb-konus/ensat-s/5001-946123.html>).
  - Bossard lists A1 stainless as suitable for soft plastics (<https://bossard.com/en/assembly-technology-expert/technical-information-and-tools/technical-resources/construction-recommendations/selection-criteria-for-self-tapping-ensat-inserts>).
  - The M2.5 hole size for plastic was not extracted (**UNVERIFIED**), and is "to be determined through application testing" (Bossard).
- **Press-in knurled inserts bonded with epoxy.**
  - Formlabs' recommended route for SLA (link above).
  - Tappex Multisert, the common press-in line, is brass only at Bossard (<https://www.bossard.com/eshop/ch-en/threaded-inserts-for-pressin-for-plastic-materials/tappex-multisert-071072073/p/37901>), so it fails the no-brass rule.
  - Böllhoff sells stainless inserts at RS, but only in M4 and up (<https://sg.rs-online.com/web/p/threaded-inserts/4257604>).

### 10.4 Thread-forming screws for plastic

- **A4 thread-forming screws with a plastics thread were not found in M2.5 or M3. They are A2 everywhere looked.**
  - **EJOT PT** via Böllhoff: "Stainless steel A2 … Self-tapping thread", sizes 3 / 3.5 / 4 / 5 mm, lengths 10–20 mm. The smallest is d = 3, with countersunk head d1 5.5 and k 1.66 (<https://eshop-hu.boellhoff.com/out/media/pdf/E_1413_Edelstahl_A2___en.pdf>).
  - **Würth WÜPLAST** WN1451, A2, 2.5 × 5 mm, TX6, head 5 mm × 1.62 mm, pitch 1.12 mm. Trade customers only, in packs of 20,000 (<https://eshop.wuerth.de/WUPLAST-pan-head-screw-with-flange-and-hexagon-socket-WN1451-A2-stainless-steel-SCR-FLG-W1451-T6-A2-25X5/423525%205.sku/en/US/EUR>).
  - **"PT-style" generics**: M2.5-1.12, 18-8 (A2) only (<https://www.fastenersuperstore.com/products/552941/thread-forming-screws>).
  - **McMaster**: 18-8 M2.5 thread-forming screws for plastic (<https://www.mcmaster.com/product/99461A931/>).
- **A4 tapping screws (60° sheet-metal thread) are easy to buy.**
  - ISO 7049 / DIN 7981 C, ST2.9 × 6.5 A4, PH1: PLN 0.067 each, 608 in stock (Maritex, <https://www.maritex.eu/en/product/sp-st2.9x6.5-din7981c-a4-screws>).
  - ST2.2 × 13 A4 at Würth (<https://eshop.wuerth.ee/Pan-head-self-tapping-screws-with-recessed-head-ISO-7049-A4-70-stainless-steel-plain-SCR-PANHD-ISO7049-C-A4-20H-H0-22X13/505132213.sku/en/US/EUR>).
  - Heads: ST2.9 k max 2.4 (min 2.15); ST2.2 dk ≈ 4.0, k ≈ 1.6 (fasten.it ISO 7049, <https://www.fasten.it/en/norms/norm/iso_7049>, via search extract). ST2.9 dk is about 5.6 mm (**UNVERIFIED**).
  - A 60° thread puts more radial stress on a boss than a 30° PT thread (DELTA PT sheet above).
- **Boss and pilot hole** (EJOT DELTA PT, Bulten sheet above):
  - "The most favorable hole diameter has, in most cases, proven to be 0.8 x d … may range from 0.72 to 0.88 x d". A counterbore is required.
  - EJOT's PT flyer, as quoted in search (the PDF returned 403 to direct fetch, <https://www.ejot.de/medias/sys_master/Industry_Flyer/Industry_Flyer/h54/h3c/9331729760286/EJOT-PT-Flyer-08.23-en.pdf>):
    - dh = 0.7–0.8 × d1, depending on material;
    - boss OD dT = 2 × d1;
    - counterbore dC = 1.05 × d1.
  - Engagement depth of about 2 × d1 is suggested by the flyer's diagram but not confirmed (**UNVERIFIED**).
  - For d = 2.5: pilot 1.8–2.0 mm, boss OD 5.0 mm, counterbore Ø2.6 mm, engagement ≈5 mm.
  - For ST2.9 (60° thread): the 0.8·d rule gives about a 2.3 mm pilot. That rule is for the PT profile, not ST threads (**UNVERIFIED**).
  - DELTA PT sizes run from d = 2.0 mm (pitch 0.78) and 2.5 mm (pitch 0.95) (Bulten sheet). Its stainless availability: "Different materials … available upon request".
- **Reuse.** A screw re-forming its thread in plastic wears the boss on each opening, and E8 / 23.5 make opening routine (battery swaps). The safe number of re-assemblies for printed PA12 or resin was not found (**UNVERIFIED**). A metal thread (insert or captive nut) avoids the question.

### 10.5 ISO 7380 A4 button-head screws

- **ISO 7380-1 covers M3 to M16 only.** M2.5 is a vendor extension. The spec line "M2.5 ISO 7380 … (2 mm key)" is inconsistent: M2.5 button heads take a **1.5 mm** key, and M3 takes 2 mm. Sources:
  - fasten.it: "threads from M3 up to and including M16" (<https://fasten.it/norms/norm/din_en_iso_7380-1>);
  - Accu M2.5 (below).

| Size | dk | k | Hex s | t min | Source |
| --- | --- | --- | --- | --- | --- |
| M2.5 | 4.7 (+0/−0.2) | 1.5 (+0/−0.14) | 1.5 | 1.0 | Accu, SSB-M2.5-3-A2, "ISO 7380-1", <https://accu-components.com/us/socket-button-screws/8089-SSB-M2-5-3-A2> (via search extract; the page returned 403 to direct fetch). A Bambu Lab listing gives 4.4 × 1.9, which conflicts (<https://us.store.bambulab.com/en/products/m2-5-button-head-cap-machine-screws-bhcs>) |
| M3 | 5.4–5.7 | 1.4–1.65 | 2 | 1.04 | fasten.it ISO 7380-1 table, <https://fasten.it/norms/norm/din_en_iso_7380-1> |

A4 availability and price:
- **M2.5 × 8, A4**, "~ISO 7380-1": SFS (CH), CHF 27.70 per 100, minimum order 1,000 (<https://www.sfs.ch/CH/en/dl/p/289788>).
- **Small quantities**: eBay A4 lots, about €3.4–3.9 per lot plus shipping (<https://www.ebay.de/itm/404593986299>, **UNVERIFIED** per piece or per lot).
- **M3, A4, ISO 7380-1**: Bauhaus Marinetech (<https://www.bauhaus.at/gewindeschrauben/marinetech-gewindeschraube/p/23679018>), price not captured.

Mass, estimated from shank, head and socket volumes at 8.0 g/cm³ (**UNVERIFIED**):
- M2.5 × 8 A4: **≈0.4 g**.
- M3 × 8 A4: **≈0.6 g**.

**Recommendation:**
- **Screws.** Use **M3 ISO 7380-1 A4** button heads. M3 is inside the standard, takes the 2 mm key the spec already names (E8: one tool), and is the size for which JLC's insert hole table and a stocked stainless PEM insert exist.
- **SLA:** **captive ISO 4032 A4 M3 nuts** (s 5.5 mm, m 2.4 mm) in printed hex pockets.
- **MJF PA12:** **PEM IUTC-M3** stainless heat-set inserts, with a Ø4.2–4.3 mm hole per JLC and a 6 mm boss, as the neater option.
  - Accept that this is 300-series stainless, not A4.
  - Or use the captive A4 nut here too, which keeps everything A4.
- **Avoid thread-forming screws** for a shell opened for battery swaps. If used, A4 exists only as ISO 7049 ST2.9 (60° thread), in a 2.3 mm pilot with a 6 mm boss (**UNVERIFIED** for printed plastics).

## 11. GoPro mount geometry

GoPro publishes no drawing of the interface. The numbers below come from three open OpenSCAD libraries, taken from their variables, and one Fusion model. They agree to within about ±0.3 mm.

**Device side:** the tag carries the **2-prong** ("male", two fingers). The **3-prong** accessory ("female") carries the M5 nut and takes the thumbscrew. So the tag needs no metal: just two plastic fingers with a clearance hole.

| Dimension | ridercz GoProScad v1.2.2 | MoonCactus | j-h-a go-pro-mounts | Printables 93976 (Fusion) |
| --- | --- | --- | --- | --- |
| Finger thickness, 2-prong | 3.0 (`__gopro_leg_width`) | 2.85 (`gopro_connector_th2`) | 3.0 (`prongThicknesses[1,3]`) | 3.02 |
| Gap between the two fingers of the 2-prong (takes the middle prong of the 3-prong) | 3.5 incl. tolerance (`__gopro_slit_width`) | 3.3 (computed: th3_middle + 2 × (gap − th2)/2) | 3.6 (`prongThicknesses[2]`) | 3.12 ("gap") |
| 3-prong outer prongs / middle prong / gaps | 3.0 / 3.0 / 3.5 | 2.75 / 3.2 / 2.95 | 3.0 / 3.6 / 3.0 (prongs are layers 1, 3, 5)* | — |
| Ring (end) outer diameter | 15 (`__gopro_outer_diameter`) | 14.6 (`gopro_connector_z` = 2·2.75 + 3.2 + 2·2.95) | 14.9 (`ringDiameter`) | 14.88 (listed as "outer radius"; must be a diameter) |
| Hole | 5 + 0.5 print tolerance = 5.5 | 5.2 (2-prong), 5.5 (3-prong) | 5.3 | 5.09 |
| Hole axis above the base surface (2-prong) | 9.5 (leg height 17 − 15/2, on a 3 mm base) | 7.3 + 0.5 = 7.8 (ring radius plus wall tolerance, to the base plate) | plate length 20 | slot depth 15.66 |
| Overall stack width, 2-prong | 9.5 (2·3 + 3.5) | 9.0 | — | — |
| M5 nut (in the 3-prong) | 11.5 mm pocket, square, 3 deep (default) | 9.2 hex pocket (circumscribed; ≈ 8 mm AF = ISO 4032 M5), 2 deep | 10 hex (circumscribed) × 3.5 | "hexagon 9.5" |
| Thumbscrew | M5. Head Ø9.5 × 3.5. 18 mm of thread sticks out (`__gopro_screw_extension_length`) | — | — | — |

\* j-h-a stacks five layers [3, 3, 3.6, 3, 3]. The 3.6 mm is its middle 3-prong layer, so its gaps (the 2-prong fingers) are 3.0.

Sources (raw files at fixed commits):
- ridercz: <https://raw.githubusercontent.com/ridercz/GoProScad/98c0161e58d4d912481cdf280b573563e221b2a7/GoPro.scad>
- MoonCactus: <https://raw.githubusercontent.com/MoonCactus/gopro_customizable_mounts/b19ad1a5c4e4265ef13538c473b51d6bbb7dec19/gopro_mounts_mooncactus.scad>
- j-h-a: <https://raw.githubusercontent.com/j-h-a/go-pro-mounts/2f3ed0496ab826104b039165ee1c667a9cda9552/lib/mounting_prongs.scad>
- Fusion model: <https://www.printables.com/model/93976-parametric-gopro-attachments>. Its values come from a search snippet (the page returns 403), so they are **UNVERIFIED**. Its author notes that "some compatible mounts have tighter gaps".

**Thumbscrew:**
- The stock thread is M5 × 0.8. Third-party replacements use M5 × 25–50 bolts, and one gives 19 mm of thread protruding.
- GoPro's own thumbscrew length is not published, so it is **UNVERIFIED**.
- Sources: <https://thangs.com/m/46626>, <https://makerworld.com/en/models/1528681-replacement-gopro-thumbscrew>, <https://www.getfpv.com/brain3d-thumb-screw-nut-combo.html>.

**Values for the CAD** (2-prong on the tag base; these are synthesised from the four sources, not from a GoPro spec):

| Feature | Value |
| --- | --- |
| Finger thickness | 3.0 mm |
| Gap between fingers | 3.3 mm (3.2 fits the tightest mounts) |
| Finger end | full radius of 7.5 mm (Ø15) |
| Hole | Ø5.3–5.5 mm |
| Hole axis above the base surface | ≥ 9.5 mm |
| Edges | 0.5 mm chamfers |

- **Axis height.** The 3-prong's ring radius is about 7.5 mm, so it needs at least 9.5 mm to swing past the tag body. ridercz uses 9.5; MoonCactus's 7.8 is only enough when the mating part is not rotated towards the base.
- **Footprint on the base:** 9.6 × 15 mm, plus root fillets.
- **Mass** of a PA12 2-prong: about 1.5 g. Estimate: two fingers 3 × 15 × 17 mm minus the hole, about 1.4 cm³ at 1.01 g/cm³ (**UNVERIFIED**).
- **Mass of the mount kit**, which counts toward E3's 100 g "with the mount": a plastic thumbscrew with an M5 steel bolt is about 5 g, and a 3-prong buckle about 5–10 g (both estimates, **UNVERIFIED**; weigh them).

**Recommendation:** model the 2-prong as 2 × 3.0 mm fingers with a 3.3 mm gap, R7.5 ends, a Ø5.4 mm hole and its axis 9.5 mm above the base, following ridercz's numbers with MoonCactus's gap. Print one fit-test coupon before the full shell, and keep the gap and the finger thickness as parameters.

## 12. Tether

| Cord | Diameter | Strength | Source |
| --- | --- | --- | --- |
| GoSafe stainless GoPro tether | 1/16 in ≈ 1.6 mm, double-looped, 12 in loop to loop | — | <https://www.walmart.com/c/kp/gopro-tether> (search snippet) |
| VXB stainless camera safety tether | 7 × 7 cable, Ø0.08 in ≈ 2.0 mm | 15 kg | <https://vxb.com/de/products/stainless-steel-camera-safety-tether-built-tough-w> |
| Atwood Micro Cord (polyester/nylon) | 1.18 mm | 46 kg (100 lb) | <https://lightweightoutdoor.com/product/atwood-rope-mfg-1-18mm-micro-cord/>, <https://varusteleka.com/en/products/atwood-rope-1-18-mm-micro-cord-38-m-125-ft> |
| Atwood Nano Cord | 0.75 mm | ≈ 16 kg | <https://lightweightoutdoor.com/product/atwood-rope-mfg-0-75mm-nano-cord/> |
| Paracord 550 type III | ≈ 4 mm (5/32 in) | 550 lb | <https://www.ravenox.com/products/genuine-mil-spec-mil-c-5040-type-iii-paracord> |

Phone and camera wrist lanyards attach with a thin string loop tied as a lark's head. No maker publishes that loop's diameter (search found none, **UNVERIFIED**; about 1 mm by eye).

**Recommendation:** make the tether eyelet **Ø4 mm**, larger than the spec's ≥ 3 mm.
- A lark's head passes the loop through doubled. A 1.6 mm stainless tether doubled is 3.2 mm, which does not fit a 3 mm hole, while 2 × 1.18 mm micro cord does.
- The eyelet bridge needs ≥ 2.5 mm of material around the hole, outside the O-ring, with no path into the sealed volume.
- Paracord (4 mm) needs a Ø5 mm hole, which is optional.

## 13. Red flags for the spec

1. **No cell data sheet allows charging to 50 °C** (section 1). EEMB and PKCELL stop at 45 °C, and Jauch's window is 10–45 °C. Only a retailer page without a data sheet claims 55 °C. E6 and spec 23.5 assume 50 °C; the likely outcome is the rev C TS-divider retune to 45 °C, or a vendor's written confirmation.
2. **No compact generic USB-C panel part brings out CC1 and CC2 with a drawing** (section 2).
   - The common screw-hole parts are 2-wire or 4-wire. To charge from a C-to-C cable they must carry Rd inside (**UNVERIFIED**, measure a sample).
   - Only Jinbeili offers a 6-wire, resistor-free configuration, on paper and without a drawing of it.
   - The GCT USB4730 kit is the only part with an explicit "IP67 whether mated or unmated" and separate CC pads, but it needs a 1.2 mm daughterboard.
   - None with a data sheet or drawing is rated beyond 1 m for 30 min. Some marketplace listings claim IPX8 without a document. Choice for Giorgio: fit the 4-wire part and leave rev B's Rd unfitted, or keep Rd on the board and source the 6-wire part.
3. **No off-the-shelf vent publishes both a water-entry pressure of at least 100 kPa and low acoustic loss** (section 4). Gore GAW331 is rated for immersion at 30 m for 10 min with under 4 dB loss, but is sample-only. A baffle does not reduce static immersion pressure unless it traps an air pocket, so spec 23.3's fallback is weaker than it reads. GAW331's airflow is unpublished too. If it barely vents, the barometer and the condensation argument of 23.3 fail, so the vent choice is still open.
4. **No button is rated for the 1 bar pressure pot** (section 3). All are IP65 to IP67 from the front. The E-Switch PV0 data sheet says IP65 while its web page says IP67.
5. **Spec 23.2's screw size is inconsistent** (section 10). An M2.5 button head takes a 1.5 mm key, not 2 mm, and ISO 7380-1 starts at M3. M3 A4 with a 2 mm key fixes both.
6. **Neither a 316 heat-set insert nor an A4 thread-forming screw for plastic was found** (section 10).
   - Stainless heat-set inserts are 300-series or 303.
   - EJOT PT and WÜPLAST come in A2 only.
   - SLA resin cannot take heat-set inserts at all.
   - Captive A4 hex nuts in printed pockets avoid all three problems.
7. **Antenna part numbers in spec 23.4 need care** (sections 5 and 6).
   - Molex 211140 is a small monopole (0.3 dBi), not a ground-independent dipole.
   - Molex 146187 is a rigid, screw-mounted PCB antenna.
   - Molex 206764 is 87.4 mm long, too long to lie flat in an 85 mm shell. Its application note asks for 20 mm from a parallel ground plane, where spec 23.4 guesses 10 mm.
8. **The 25 mm passive patch on its 35 × 35 mm plate weighs 15 g and sits on the sky side** (section 7). That works against the cell being the ballast for E2. The 18 mm Quectel part is 7.7 g but 7.5 mm tall.
9. **The tether eyelet should be Ø4 mm, not 3 mm** (section 12). A 1.6 mm tether doubled in a lark's head is 3.2 mm.
10. **Mass budget is tight.**
    - The purchased picks above total about 55 g: cell 23, GNSS 15, button 6, USB-C 3, screws and nuts 4, antennas 2, motor 1, O-ring 1.
    - The GoPro thumbscrew and buckle add about 10–15 g if E3's "with the mount" includes them.
    - That leaves about 30 g for the board and the shell. A 1.5 mm PA12 shell of 85 × 55 × 25 mm alone is about 25 g: about 163 cm² of wall × 0.15 cm × about 1.0 g/cm³, an estimate here.
    - The E2 float condition needs the mass in grams to be under the outside volume in cm³, at most about 117 cm³ for that box before rounding. The CAD float check decides.

## 14. Summary

| part | pick | key dims | mass | price |
| --- | --- | --- | --- | --- |
| LiPo cell | EEMB LP603449 + PCM + JST-PH 2.0 (fallback Jauch LP523450JU+PCM, 52.5 × 34.8 × 5.8 mm) | Body ≤ 6.3 × 34.5 × 50 mm (L1 51); pocket 36 × 55 × 7.3 mm (estimate); charge 0–45 °C, none to 50 °C | 22 g (+≈1 g PCM and leads, estimate) | EEMB on request; Jauch USD 11.45 (1 pc, DigiKey) |
| USB-C | Proto: Jinbeili USB-20C-F-06F series, 6-wire resistor-free configuration to order (P/N **UNVERIFIED**; dims from the 4-wire 06F159L drawing). Long term: GCT USB4730-GF-A-KIT on a 1.2 mm daughterboard | 2a: flange 19 mm, 2 × M2 at 14.5 mm, snout 8.94 × 3.16 mm, O-ring 10.55 × 5.05 × 1.5 mm. 2c: 10.00 × 9.79 × 3.16 mm body | 2a ≈3 g, 2c ≈1.5 g (estimates) | 2a: quote; 2c: AUD 2.71 (DigiKey AU) |
| Face-seal O-ring | Moulded EPDM 70, 2.0 mm cross-section, d1 chosen for 1–5 % stretch on the groove's inner wall (e.g. 123bearing OR-70X2-EPDM70) | Groove h 1.50 (+0.1), b 2.6 (+0.2), r1 0.2–0.4; inner wall primary (external pressure); stretch ≤5 % | ≈0.8 g (70 × 2, calc.) | £0.88 / pc incl. VAT (1–19) |
| Screws | M3 ISO 7380-1 A4 button head, 2 mm key (×4) | dk 5.4–5.7, k 1.4–1.65, s 2 | ≈0.6 g each (calc.) | M2.5 A4: CHF 27.70 / 100 (SFS, MOQ 1,000); M3 not captured |
| Thread in SLA | ISO 4032 A4 M3 hex nut, captive in a hex pocket | s 5.5, e min 6.01, m 2.4 | ≈0.4 g each (calc.) | Not captured |
| Thread in MJF PA12 (alternative) | PEM IUTC-M3, 300-series stainless heat-set | Hole Ø4.2–4.3 (JLC MJF), boss Ø6 | ≈0.5 g each (est., **UNVERIFIED**) | US$0.431 / pc (Bossard, 1–249) |
| LoRa antenna | Taoglas FXP280.07.0100A (M8 also: Molex 206764-0100) | 75.4 × 45.4 × 0.2 mm, 100 mm cable; 206764: 87.4 × 12.4 × 0.1 mm, 2.0 mm at feed | 1.5 g (206764: 0.87 g) | CHF 7.53 (206764: CHF 4.38), DigiKey CH, qty 1 |
| BLE antenna | Molex 206994-0100 | 15.4 × 6.4 × 0.15 mm, 100 mm cable | 0.57 g | CHF 2.14, DigiKey CH, qty 1 |
| GNSS patch | Taoglas CGGBP254.07.0100A (fallback Quectel YFGA018E3BM) | 25.1 mm ceramic on 35 × 35 × 1.0 mm PCB, 4.0 mm stack + 0.5 mm below, 100 mm cable from the underside | 15 g (YFGA018E3BM: 7.7 g, 18 × 18 × 7.5 mm) | CHF 8.92 (CHF 5.23), DigiKey CH, qty 1 |
| Vibration motor | LEADER LCM1027A2445F (LCSC C2759984) | Ø10 × 2.7 mm, 27 mm leads | ≈ 1 g (estimate) | USD 0.57, LCSC/JLC, qty 1 |
| SOS button | E-Switch PV0H240SS (alt.: Onpow GQ12-AF-10/J/S plus an M12-12F boot) | Cutout Ø12.0 +0.2; M12 × 0.75; flange Ø14 × 1.5; actuator Ø9, +1.5 proud; 18.0 behind the flange; 1.5 mm at 4 N | ≈6 g (gross 6.2, **UNVERIFIED** net) | ¥1,542 @1 DigiKey JP; €8.23 @1 DigiKey ES snapshot |
| Vent / buzzer port | Gore GAW331 (GAW3310204) by sample request; VE70308 for prototypes | GAW331: ID 1.6 / OD 4.2 × 0.28, 30 m / 10 min, < 4 dB at 1 kHz. VE70308: ID 3.3 / OD 7.6 × 0.34, holes ≥ 1 mm | ≈0.05 g (estimate) | GAW331: sample, no price. VE70308: £184.58 per 50, RS UK |
| GoPro 2-prong (on the base), superseded by section 15 | Printed per the CAD values | 2 × 3.0 mm fingers, 3.3 gap, R7.5 ends, Ø5.4 hole, axis 9.5 above the base | ≈1.5 g PA12 (estimate) | — (printed) |
| Thumbscrew plus 3-prong (accessory), with a 1/4"-to-GoPro adapter since section 15 | Any GoPro-compatible | M5 × 0.8, about 18 mm of thread protruding; M5 nut 8 AF in the 3-prong | ≈10–15 g (estimate, weigh it) | — |
| Tether eyelet | Ø4 mm through-hole outside the seal | Takes a 1.6 mm stainless tether doubled, or 1.18 mm cord | — | — |

Masses marked ≈ or "estimate" are not from a data sheet: weigh the parts. Prices use the vendor's currency and the quantity given in each section.

## 15. Camera socket, 1/4"-20 (2026-10-13)

Replaces the GoPro fingers of section 11 (spec 23.8, ADR 0083 as amended).

**Thread.** 1/4"-20 UNC is the tripod thread of DIN 4503-1 / ISO 1222 (<https://threadingtoolsguide.com/en/blog/tripod-thread-din-4503-1-iso-1222/>). ISO 1222's own text was not read.

**Nut.** ASME B18.2.2 finished hex nut, 1/4"-20, in 316 stainless:

| Dimension | Value | Source |
| --- | --- | --- |
| Across flats | 7/16" = 11.11 mm nominal, 0.428–0.438" (10.87–11.13 mm) | Olander 25CHNTS <https://www.olander.com/items/25CHNTS>; Fastener Superstore 170138 <https://www.fastenersuperstore.com/products/170138/finished-hex-nuts> |
| Thickness | 7/32" = 5.56 mm nominal, 0.212–0.226" | Same |
| 316 stock | Fastener Superstore, Bolts & Nuts, CDE Fasteners (a 3/16"-thick 316 machine-screw nut also exists) | <https://boltsandnuts.com/products/1-4-20-316-stainless-steel-finished-hex-nuts>, <https://cdefasteners.com/product/145081> |
| Mass | ≈2.4 g (estimate, **UNVERIFIED**) | — |

No 316 jam nut (5/32") was found. The finished nut gives about 4.4 engaged threads, above the 3 a camera forum post asks for (<https://dvinfo.net/forum/open-dv-discussion/27305-standard-tripod-thread-size.html>).

**Screw reach.**
- Camera sockets are about 6 mm deep: 6 mm on Sony consumer cameras (same forum post) and 6.7 mm on the Ricoh Theta X (<https://support.ricoh360.com/faq/x-specification-002>).
- A retailer review says ISO 1222:2010 sets tripod screws at 4.5 mm long (<https://www.thomann.se/km_21920_reviews.htm?rating=3>). This is **UNVERIFIED**.
- Plate screws are up to 3/8" (9.5 mm) long, for example RRS HBH188SS25C28 (<https://reallyrightstuff.com/hbh188ss25c28-1-4-20-x-3-8-screw>), less the plate they pass through.
- Since camera sockets stop at about 6.5 mm, the CAD's `screw_reach` is 6.5 mm. The socket is 7.8 mm deep to its cap, and 23.9 checks a longer screw against the cap.

**Retention.** The nut drops in through a hex opening beside the socket and slides over a 0.3 mm detent onto its shelf. SLA is ±0.3 mm, so the fit cannot be set from the drawing: the fit coupon sets `pocket_af` and `detent` (spec 23.9, 11). For the vacuum-cast pilot, a knurled 316 1/4"-20 insert is cast in instead (insert supplier not yet searched).

**Adapter mass** (what stays on the socket when a mount lets go; spec 23.8):
- Hero Gear ABS tripod adapter with thumbscrew: 11 g (<https://herogear.com.au/tripod-adapter-for-gopro-hero-cameras-thumbscrew>).
- Froggi 1/4"-20 adapter: 9 g (<https://www.adorama.com/fraca1420.html>).
- FotodioX GoTough aluminium adapter: 0.8 oz, about 23 g (<https://www.bhphotovideo.com/c/product/1065616-REG/fotodiox_gt_tripod_bl_gotough_tripod_adapter_mount.html>).
- GoPro's own 1/4"-20 Mounting Finger Adapter (ABTFR-001) is aluminium, with no mass published (<https://gopro.com/en/es/shop/mounts-accessories/mounting-finger-adapter/ABTFR-001.html>).

All are listing values, **UNVERIFIED**: weigh them.

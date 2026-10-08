# Enclosure manufacturing: JLC3DP and PCBWay

*Research date: 2026-10-08. Labels:* **[F]** *fact read on the cited page that day*, **[S]** *seen only in a search-engine snippet of the cited page (page not opened, or it refused the fetch)*, **[E]** *my estimate or arithmetic*. **UNVERIFIED** *marks what I could not confirm.*

Part under study (spec 23.2, ADR 0083): a lid and a base, about 85 × 55 × 25 mm overall. Four screws sit outside one EPDM face-seal O-ring. The material must be translucent and high-visibility (E5), for fresh water, salt water and sun (E7), from −10 to 50 °C (E6).

**Prices are not a 2026-10-08 snapshot.** Neither vendor publishes per-gram resin prices, and both instant quotes need an uploaded model. The only published per-gram figure is a year old (§3). The numbers in §3 are estimates. Quote the real STEP files before ordering.

---

## 0. TL;DR

- **Only one option found meets E5 at JLC3DP: 8001 resin in its *transparent* grade, dyed.** Dyeing works only on transparent 8001, in black, green, purple, brown, red, yellow or blue. Orange isn't offered. The part stays translucent ([dyeing service](https://jlc3dp.com/help/article/transparent-resin-color-dyeing-service)). **[F]**
- **JLC's own pages say every resin we would use is "not suitable for outdoor use, high temperatures, strong sunlight, and UV light"** ([8001](https://jlc3dp.com/help/article/photosensitive-8001-resin), [8228](https://jlc3dp.com/help/article/photosensitive-8228-resin)). 8001's HDT is 53 °C at 66 psi, just above E6's 50 °C. SLA is therefore a prototype material here, not a field material. **[F]**
- **JLC3DP's MJF PA12 comes only in natural grey or dyed black** ([PA12 vs SLS](https://jlc3dp.com/help/article/what-are-the-differences-between-mjf-pa12-nylon-and-sls-3201pa-f-nylon), [PA12-HP](https://jlc3dp.com/help/article/pa12-hp-nylon)). It cannot meet E5. **[F]/[S]**
- **JLC3DP's insert service covers only 8 fixed types: M3, M4 and M5. It has no M2.5 and states no insert material.** It needs a 3.0 mm wall around the insert hole and a 14 × 14 mm flat area per insert ([insert service](https://jlc3dp.com/help/article/threaded-insert-service)). Our M2.5 stainless initial guess (23.2) is not available as a service, and brass, the likely default, is excluded by 23.2. **[F]** (insert material **UNVERIFIED**)
- **As-printed SLA misses the O-ring land finish.** Parker's static-seal limit is 32 µin rms, about 0.8 µm, for liquids. PCBWay quotes SLA at 3–10 µm Ra. The seal land and the mating lid face must be sanded or machined. **[S]/[F]**
- **For the 20–50 unit pilot, PCBWay vacuum casting in a tinted translucent PU is the likely route.** Each silicone mould gives up to 25 copies, at ±0.3 mm, with walls of 0.75 mm minimum and 1.5 mm recommended. Translucent PU grades and their UV stability are **UNVERIFIED**: they are not named on the page, so ask. **[F]**
- **"JLC3DP ships with a board order" (spec 23.2) is only half confirmed.** JLC documents a combined cart and *payment* for JLC3DP and JLCPCB items. Combined *shipping* is **UNVERIFIED** ([combine orders](https://jlc3dp.com/help/article/how-to-combine-orders-for-jlc3dp-and-jlcpcb-products)). **[S]**

---

## 1. JLC3DP (jlc3dp.com) and JLCCNC (jlccnc.com)

### 1.1 Processes and materials

| Process | Materials found | Colours | Source |
| --- | --- | --- | --- |
| SLA | Grey, Black, JLC Black, 9600, X Resin, LEDO 6060, CBY, Imagine Black, 8228, 8001, Full-Color (WJP); the design-guideline page also lists JLC Temp and 9000HE | 8001: transparent or translucent. 8228: cream-yellow. CBY: faint yellow. Others named by colour | [SLA page](https://jlc3dp.com/3d-printing/stereolithography) [F], [design guideline](https://jlc3dp.com/help/article/3d-printing-design-guideline) [F] |
| MJF | PA12-HP, PA12S-HP, PA11-HP, PAC-HP (full colour) | PA12: natural grey or dyed black. PA12S: black or grey | [MJF page](https://jlc3dp.com/3d-printing/multi-jet-fusion) [F], [PA12S-HP](https://jlc3dp.com/help/article/pa12s-hp-nylon) [S] |
| SLS | 3201PA-F, 3301PA, 1172 Pro, 3401GB | not stated | [design guideline](https://jlc3dp.com/help/article/3d-printing-design-guideline) [F] |
| FDM | ABS, ABS-ESD, PA12-CF, PEEK, **ASA**, PLA-P, TPU, PEBA | not stated | same [F] |
| CNC (JLCCNC) | POM, PC, ABS, PMMA, PA6, FR4, Bakelite. PC is called "tough, transparent" and PMMA "clear, … UV-stable" | not stated | [JLCCNC capabilities](https://jlccnc.com/capabilities/cnc-machining-service) [F] |
| Vacuum casting | none found | | **UNVERIFIED** (one search found no JLC page) |
| Injection moulding | none found | | **UNVERIFIED** (one search found no JLC page) |

**Resins that matter here:**

| Resin | Colour | HDT | Tensile / elongation | Notched Izod | Water abs. | Notes | Source |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 8001 | Transparent or translucent | 53 °C (66 psi) | 48 MPa / 12 % | 28 J/m [S] | 0.48 % (D570) | **Transparent:** sanding and oil spray applied by default. **Translucent:** supports removed, no sanding. Bubbles possible. Not for outdoor or UV use | [8001](https://jlc3dp.com/help/article/photosensitive-8001-resin) [F] |
| 8228 | Cream-yellow [S] | 56.4 °C | 62.4 MPa / 6.8 % | 42 J/m | not stated | "Excellent yellowing resistance." Not for outdoor or UV use. Wall 0.8 mm. Build time 48 h | [8228](https://jlc3dp.com/help/article/photosensitive-8228-resin) [F] |
| CBY | Faint yellow | 72–80 °C | 25–30 MPa / 12–20 % | 58–70 J/m | not stated | The toughest resin found, with the highest HDT | [CBY](https://jlc3dp.com/help/article/cby-photosensitive-resin) [S] |

**PA12-HP (MJF):** natural grey, HDT 175 °C, 48 MPa, 20 % elongation, wall 1 mm, "from $1.00", build time 72 h ([PA12-HP](https://jlc3dp.com/help/article/pa12-hp-nylon)). **[F]**

### 1.2 Design guidelines

From the [design guideline page](https://jlc3dp.com/help/article/3d-printing-design-guideline) **[F]**, unless noted:

| Rule | SLA | MJF | FDM |
| --- | --- | --- | --- |
| Wall, by part size 50×50 / 100×100 mm | 1.0 / 1.5 mm | 1.5 / 2.0 mm | 1.6 / 2.0 mm |
| Protrusions, snaps, fastener features | > 1.5 mm | > 1.5 mm | > 1.5 mm |
| Min hole Φ (depth h) | 1.0 (h 1–3), 2.0 (h 2–6) | 1.5 (h 1.5–4.5), 2.0 (h 2–6) | as MJF |
| Holes on oil-sprayed parts | ≥ 2.0 mm | n/a | n/a |
| Min column D (height H) | 1.0 (H 1), 2.0 (H 2–4) | 2.0 (H 2–4), 3.0 (H 3–6) | as MJF |
| Clearance, assembled / moving | 0.2 / 0.5 mm | 0.2–0.4 / 0.6 mm | 0.5 / 0.5 mm |
| Embossed or engraved detail | 0.8 deep × 0.8 wide | 0.8 × 0.8 | 1.0 × 1.0 |
| Model tolerance ≤100 mm | ±0.2 mm | ±0.3 mm | ±0.3 mm |
| Hole tolerance | ±0.3 mm (holes generally shrink) | ±0.3 mm | ±0.4 mm |
| SLA drift over time | 0.15 mm or 0.15 % in 1–3 days; 0.2 mm or 0.2 % in 3–7 days | | |
| Printed threads | Not below M6 | Not below M6 | Not below M6 |
| Escape holes | ≥ 2.5 mm; two holes if under 3 mm | same | |
| Build size, min / max | 5×5×5 mm / 780×780×530 mm (8001, CBY) or 580×580×380 mm (8228) | 5×5×5 mm / 370×276×360 mm | 30×30×10 mm / 250×250×300 mm (ASA) |

- Tolerances assume no warping, oil spray or paint ([same page](https://jlc3dp.com/help/article/3d-printing-design-guideline)). **[F]** So transparent 8001, dyed or oil-sprayed, has no guaranteed tolerance.
- The page gives no overhang or support rules. **[F]**
- **Support side of translucent 8001 [E]:** it gets "supports removal… no sanding". Any support contact on the seal land or the lid face leaves nubs there. Whether a support side can be specified is **UNVERIFIED**.

### 1.3 Threaded inserts and tapping

- **Inserts.** JLC offers the [Threaded Insert Service](https://jlc3dp.com/help/article/threaded-insert-service) **[F]**:
  - Only 8 types: five M3, two M4 and one M5. Each has a fixed hole size and depth. For example, M3×4×3 needs a Φ3.6 × 5.0 mm hole, and M3×4×5 a Φ3.6 × 7.0 mm hole.
  - Custom types are not supported.
  - The insert hole needs a wall of at least 3.0 mm and a flat area of at least 14 × 14 mm.
  - Specify inserts by uploading a 2D PNG or PDF drawing that marks each type and location.
  - Orders of 500 or more inserts add lead time.
- **What the service page leaves out:** insert material (brass or stainless), price, and which processes it applies to. All **UNVERIFIED**.
- **SLA and heat-set inserts.** JLC's own insert guides say heat installation suits thermoplastics, PA12 included. For resin they suggest press-fit or adhesive-set inserts ([guide 1](https://jlc3dp.com/blog/threaded-inserts-3d-printing), [guide 2](https://jlc3dp.com/blog/threaded-inserts-3d-prints)). **[S]** **[E]:** cured SLA resin is a thermoset and does not re-melt around a heat-set knurl.
- **Tapping.** JLC recommends tapping only for 316L metal parts. No tapping service for plastics was found ([guideline](https://jlc3dp.com/help/article/3d-printing-design-guideline)). **[F]**
- **JLCCNC** says "threaded insert services available when required", with no detail ([capabilities](https://jlccnc.com/capabilities/cnc-machining-service)). **[F]**

### 1.4 Post-processing

- **Sanding.** At checkout you choose sanding or not. Sanding includes bead blasting. Without it, only the supports are removed ([home](https://jlc3dp.com/)). **[S]** Black resins are oil-treated by default. **[S]**
- **Transparent 8001 dyeing.** The sequence is print, remove supports, wet-sand at 320–600–800 grit, blast, oil-spray, dye, rinse, air-dry and inspect ([dyeing service](https://jlc3dp.com/help/article/transparent-resin-color-dyeing-service)). **[F]**
  - The whole part takes one colour, up to 200 mm per axis.
  - Only "colour-range consistency" is guaranteed between batches.
  - Fading and UV behaviour are not stated.
- **Spray painting and oil spraying** exist as paid finishes. Their prices rose 16.67 % and 14.29 % on 2026-07-24 ([pricing update](https://jlc3dp.com/news/materials-finishing-pricing-update-july2026)). **[F]** Absolute fees are not published.
- **MJF.** The finishes are media blasting, tumbling and black dye. Vapour smoothing is mentioned in a JLC blog post ([MJF guide](https://jlc3dp.com/blog/mjf)) but was not found as an orderable option. **UNVERIFIED** **[S]**
- **No UV-protective clear coat option was found.** **UNVERIFIED**

### 1.5 Files and ordering

- **Formats.** STL (recommended), STP/STEP, OBJ and 3MF. **[S]**
  - **One model per file**, so the lid and the base are two files.
  - Each file can be up to 100 MB, and up to 10 files can be uploaded at once ([how to order](https://jlc3dp.com/help/article/how-to-place-a-3d-printing-order), [quote page](https://jlc3dp.com/3d-printing-quote)).
  - Material and finish are chosen per file in the quote.
- **JLCCNC** takes STEP for 3D models and DWG or DXF for 2D drawings ([capabilities](https://jlccnc.com/capabilities/cnc-machining-service)). **[F]**

---

## 2. PCBWay (pcbway.com)

### 2.1 Processes and materials

Source: [3D printing overview](https://www.pcbway.com/rapid-prototyping/3D-Printing/). **[F]**

| Process | Materials found | Colours |
| --- | --- | --- |
| SLA | UTR 8360 (white), UTR Imagine Black, **UTR-8100 transparent**, **UTR-8100 translucent**, PWR Dark Black, Somos Ledo, UTR 8220, UTR 3000, UTR Therm (150 °C), Somos EvoLVe 128 (ABS-like), Somos PerFORM, Formlabs ESD, UFSH100, UFSH220, FR42 | White, black, clear |
| DLP | UTR Flex, TDS EvoDent | |
| MJF | HP PA12, plus a filled grade listed as "HP PA12 40% GF" (probably HP's glass-bead PA12, **UNVERIFIED**) | not stated. The MJF page (`3D-Printing-MJF.html`) returns 404 |
| SLS | PA12 (white or black), Formlabs PA12, PA8088, PA12 + 35 % GF, TPU | White, black; dye or primer on request ([SLS page](https://www.pcbway.com/rapid-prototyping/3D-Printing/3D-Printing-SLS.html)) |
| FDM | PLA, ABS, PETG, PC, PC-FR, **ASA**, ASA-CF, PA6-CF/GF, TPU, PEEK, PPS-CF and others | not stated |
| CNC | PC, POM-C, PMMA, ABS, PA, PP, PTFE. PMMA has 90–92 % light transmittance and better UV tolerance than PC ([CNC plastics](https://www.pcbway.com/rapid-prototyping/cnc-machining/plastic/), [PMMA](https://www.pcbway.com/rapid-prototyping/cnc-machining/plastic/pmma-acrylic/)) | Transparent PC as CNC stock: **UNVERIFIED** |
| Vacuum casting | Two-part PU in silicone moulds, sold as ABS-, POM-, PA-, PC-, PE-, PP-, PS-, TPU- and rubber-like ([VC page](https://www.pcbway.com/rapid-prototyping/3D-Printing/3D-Printing-VC.html)) | Custom colour by spray paint from a Pantone reference. A "transparent" colour option appears on the PC vacuum-casting page **[S]** ([VC PC](https://www.pcbway.com/rapid-prototyping/vacuum-casting/plastic/polycarbonate/polycarbonate/)). Tinted translucent PU: **UNVERIFIED** |
| Injection moulding | From one prototype up to 10,000 parts; PC, ABS, PC/ABS and others; "molds ready in 15 days" ([IM page](https://www.pcbway.com/rapid-prototyping/injection-molding/)) | not stated |

**UTR-8100 translucent** ([page](https://www.pcbway.com/rapid-prototyping/3d-printing/plastic/resin/UTR-8100-translucent/)) **[F]**:

- HDT 52 °C at 0.455 MPa; tensile 41.6 MPa; elongation 9 %; notched impact 24 J/m².
- Water absorption 0.5 %; density 1.3 g/cm³.
- Build time 2–3 business days.
- "Difficult to be completely transparent in complex structures."
- UV behaviour not stated.

### 2.2 Design guidelines

| Rule | Value | Source |
| --- | --- | --- |
| SLA minimum wall | 0.8 mm | [SLA page](https://www.pcbway.com/rapid-prototyping/3D-Printing/3D-Printing-SLA.html) [F] |
| SLA recommended wall | ≥ 1.0 mm, 2 mm recommended (blog posts, which conflict with each other) | [wall thickness blog](https://www.pcbway.com/blog/3D_Printing/Introduction_of_3D_Printing_Wall_Thickness_7b2c643f.html) [S] |
| Wall for transparent parts | ≥ 0.8 mm, because sanding and varnish can break thin walls | [help centre](https://www.pcbway.com/helpcenter/3d_engineering_questions/Wall_thickness_requirements_for_transparent_materials.html) [F] |
| SLS minimum wall | 1 mm | [SLS page](https://www.pcbway.com/rapid-prototyping/3D-Printing/3D-Printing-SLS.html) [F] |
| Tolerance <100 mm | SLA ±0.2; MJF ±0.25; SLS ±0.25; FDM ±0.2; DLP ±0.1 mm | [overview](https://www.pcbway.com/rapid-prototyping/3D-Printing/) [F] |
| SLA surface finish | 3–10 µm Ra, typical | [SLA page](https://www.pcbway.com/rapid-prototyping/3D-Printing/3D-Printing-SLA.html) [F] |
| Vacuum casting | Min wall 0.75 mm, 1.5 mm recommended. ±0.3 % with a ±0.3 mm floor. Up to 25 copies per mould | [VC page](https://www.pcbway.com/rapid-prototyping/3D-Printing/3D-Printing-VC.html) [F] |
| Enclosures | PCB to wall ≥ 0.5 mm. Connector openings 0.2–0.3 mm over size. Snap-fit clearance 0.1–0.3 mm. Moving parts 0.5–1 mm | [enclosure guide](https://www.pcbway.com/blog/PCB_Design_Layout/PCB_Enclosure_Design_Guide_Materials_IP_Ratings_and_DFM_Considerations_3349fb77.html) [S] |
| Holes, text, escape holes, minimum pin | Not published for 3D printing | **UNVERIFIED** |

### 2.3 Threaded inserts and tapping

- **Inlay nut.** The SLA, SLS and vacuum-casting pages list an "Inlay nut" service: "At the specific bottom hole position that needs to be processed, the internal thread is processed" ([SLA](https://www.pcbway.com/rapid-prototyping/3D-Printing/3D-Printing-SLA.html), [VC](https://www.pcbway.com/rapid-prototyping/3D-Printing/3D-Printing-VC.html)). **[F]** Sizes, insert material and price are **UNVERIFIED**.
- **SLS page** offers "taps and inserts" as secondary options ([SLS](https://www.pcbway.com/rapid-prototyping/3D-Printing/3D-Printing-SLS.html)). **[F]**
- **Specifying inserts.** The quote form asks you to "specify the standard inserts in your part" and any threads ([threads blog](https://www.pcbway.com/blog/3D_Printing/Designing_Threads_Inserts_Joints_for_3D_Printing_Essential_Tips_for_Reliabil_2a5eac23.html)). **[S]** Plan on a drawing that names the insert part number per hole.
- **Insert design advice** ([brass inserts blog](https://www.pcbway.com/blog/3D_Printing/What_Are_Brass_Inserts_in_3D_Printing_Uses_Benefits_and_Basic_Design_Tips_f708ac97.html), [threads blog](https://www.pcbway.com/blog/3D_Printing/Designing_Threads_Inserts_Joints_for_3D_Printing_Essential_Tips_for_Reliabil_2a5eac23.html)). **[S]**
  - Leave a sidewall of at least 1.5 mm, or an edge distance of at least 1.5 × the insert diameter.
  - Heat-set inserts suit ABS, nylon, PETG and PC.

### 2.4 Post-processing

- **SLA.** The [SLA page](https://www.pcbway.com/rapid-prototyping/3D-Printing/3D-Printing-SLA.html) lists these finishes. **[F]**
  - Spray painting: matte, high-gloss, imitation electroplating, **varnish**, leather paint, or a customer colour pattern.
  - Polishing, which improves light transmission on transparent parts.
  - Electroplating, glazing assembly and reinforced coating.
  - Dyeing and silk-screen, on UTR 8360 and UTR 3000.
- **SLS/MJF.** Bead blast as standard; dyeing, painting, polishing and plating on request ([SLS](https://www.pcbway.com/rapid-prototyping/3D-Printing/3D-Printing-SLS.html)). **[F]** Vapour smoothing was not found.
- **UV clear coat.** None named. Whether the varnish is UV-inhibited is **UNVERIFIED**.

### 2.5 Files

- The 3D-printing page mentions "CAD or STL" ([overview](https://www.pcbway.com/rapid-prototyping/3D-Printing/)). **[F]** STEP acceptance and the per-file rule are **UNVERIFIED**.
- Vacuum-casting orders take quantity, material "and other simply parameters" ([help](https://www.pcbway.com/helpcenter/injection_molding_vacuum_casting_ordering/How_do_I_place_injection_molding_or_vacuum_casting_order_.html)). **[S]**

---

## 3. Prices, lead times and shipping

**Published anchors (none is a current absolute price):**

- **JLC3DP MJF PA12: $0.275/g** ex. tax, cut from $0.35/g on **2025-08-13** ([announcement](https://jlc3dp.com/blog/drastic-material-price-cuts-and-adjusted-post-processing-service-fees)). **[F] (stale)**
  - The 2026-07-24 update gave only percentage changes, and none for PA12 or the SLA resins ([update](https://jlc3dp.com/news/materials-finishing-pricing-update-july2026)). **[F]**
- **SLA** "from $0.3" per part ([8228](https://jlc3dp.com/help/article/photosensitive-8228-resin)). **[F]**
- **User report:** a PicoCalc back cover in translucent 8001 cost about $6, plus about $14 shipping ([ClockworkPi forum](https://forum.clockworkpi.com/t/picocalc-case-for-swapping-microcontrollers/17238)). **[S]**
- **Injection moulding:** neither vendor publishes tooling prices. PCBWay says that under 1,000 pcs a steel mould costs far more than the parts. It folds the mould into the first invoice and stores the mould for 2 years ([IM vs VC](https://www.pcbway.com/blog/Injection_Molding/Injection_molding_Vs_Vacuum_casting__how_to_choose.html)). **[S]**
  - Competitor anchor: Protolabs injection moulding "starts around $1,495" ([Protolabs](https://www.protolabs.com/help-center/pricing-and-payment-options/)). **[S]**

**Estimate [E]:**

- **Material volume.** A box of 85 × 55 × 25 mm has 2·(85·55 + 85·25 + 55·25) = 16,350 mm² of surface. At a 2.0 mm wall that is about 33 cm³ for the pair of shells. Bosses, flange and standoffs add about 5–15 cm³, for **35–50 cm³ per set**.
- **Mass and price per set:**

  | Material | Density | Mass per set | Price per set |
  | --- | --- | --- | --- |
  | MJF PA12 | ≈ 1.0 g/cm³ (**UNVERIFIED** at JLC) | 35–50 g | $10–14 at the stale $0.275/g |
  | SLA, e.g. UTR-8100 | 1.3 g/cm³ | 45–65 g | about $8–20 (no per-gram price) |

  Transparent 8001 adds sanding, oil spray and dye: guess +$5–15 per set (**UNVERIFIED**).

- **Order totals before shipping and import:**

  | | 5 sets | 20 sets |
  | --- | --- | --- |
  | SLA 8228 or 9600, unfinished | $40–100 | $160–400 |
  | SLA 8001 transparent, dyed | $65–175 | $260–700 |
  | MJF PA12, grey | $50–70 | $200–280 |

- **Inserts:** add the per-insert fee, which is not published.

**Lead times:**

| Vendor | Process | Lead time | Source |
| --- | --- | --- | --- |
| JLC3DP | SLA, MJF | From 2 days | [SLA](https://jlc3dp.com/3d-printing/stereolithography), [MJF](https://jlc3dp.com/3d-printing/multi-jet-fusion) [F] |
| JLC3DP | 8228 | 48 h | [8228](https://jlc3dp.com/help/article/photosensitive-8228-resin) [F] |
| JLC3DP | PA12-HP | 72 h | [PA12-HP](https://jlc3dp.com/help/article/pa12-hp-nylon) [F] |
| JLC3DP | 8001 | 72 h | [8001](https://jlc3dp.com/help/article/photosensitive-8001-resin) [S] |
| JLCCNC | CNC | From 3 business days | [capabilities](https://jlccnc.com/capabilities/cnc-machining-service) [F] |
| PCBWay | UTR-8100 | 2–3 business days | [UTR-8100](https://www.pcbway.com/rapid-prototyping/3d-printing/plastic/resin/UTR-8100-translucent/) [F] |
| PCBWay | SLS | Ships in 3–4 days | [SLS](https://www.pcbway.com/rapid-prototyping/3D-Printing/3D-Printing-SLS.html) [F] |
| PCBWay | Vacuum casting | Up to 10 copies in 15 working days | [VC](https://www.pcbway.com/rapid-prototyping/3D-Printing/3D-Printing-VC.html) [F] |
| PCBWay | Injection moulding | Mould in 15 days, then parts in 1–15 days | [IM](https://www.pcbway.com/rapid-prototyping/injection-molding/) [F] |

**Shipping and import:** I did not research these again. Use [2026-10-06-manufacturing.md](2026-10-06-manufacturing.md) §1.6 for DHL estimates of about $22–35 per parcel, and its CH/IT import section. **Switzerland:** 8.1 % VAT plus a CHF 19 DHL disbursement fee. **Italy:** 22 % VAT plus a DHL fee of at least €16. Shipping the shells in the same parcel as a board order is **UNVERIFIED** (§0).

---

## 4. Watertightness, UV and salt water

- **SLA resin.** Cured photopolymer is a dense solid, not a sintered powder. 8001 absorbs 0.48 % water ([8001](https://jlc3dp.com/help/article/photosensitive-8001-resin)) **[F]** and UTR-8100 0.5 % ([UTR-8100](https://www.pcbway.com/rapid-prototyping/3d-printing/plastic/resin/UTR-8100-translucent/)) **[F]**. PCBWay calls UTR 8360 and Somos Ledo "waterproof" ([SLA](https://www.pcbway.com/rapid-prototyping/3D-Printing/3D-Printing-SLA.html)). **[F]** Neither vendor states an IP rating. The caveats are bubbles or pinholes, which JLC mentions for 8001, and the as-printed roughness at the seal.
- **MJF PA12: watertight in tests, but depends on wall thickness and print orientation.** A peer-reviewed study ([Morales-Planas et al. 2018](https://pmc.ncbi.nlm.nih.gov/articles/PMC6120015/)) **[F]** found:

  | Wall | Printed horizontal | Printed vertical |
  | --- | --- | --- |
  | 0.7 mm | No leak up to 0.4 MPa | No leak up to 0.4 MPa |
  | 0.6 mm | No leak up to 0.4 MPa | Leaked at 0.357 MPa |
  | 0.5 mm | No leak up to 0.4 MPa | Leaked at 0.044 MPa |
  | 0.4 mm | Leaked at 0.052 MPa | Leaked at 0.003 MPa |

  - Vertical builds carry more pores. Coatings and infiltrations reached only about 0.45 MPa.
  - Our walls of 2 mm or more against 0.1 MPa (E1) are well inside the safe region. **[E]**
  - Protolabs gives water absorption of 0.5 ± 0.2 % (20 °C, 50 % RH) and 2.0 ± 0.3 % after 24 h in boiling water ([Protolabs MJF PA12](https://Protolabs.com/media/xy3l2loj/mjf-pa-12-black-120821.pdf)). **[S]**
  - Practitioners report ingress through porous PA parts and recommend vacuum impregnation over spray sealers ([Xometry forum](https://xometry.pro/en/topic/best-process-to-3d-print-electronic-card-casing)). **[S]**
- **FDM.** Layer gaps leak (the spec already says so). JLC's own guide needs 3–5 perimeters, 100 % infill and epoxy coating to get FDM watertight ([JLC watertight](https://jlc3dp.com/blog/make-watertight-prints)). **[F]**
- **Seal surface.** Parker's limit for static seals is 32 µin rms (about 0.8 µm) for liquids, and 16 µin for face-type gas seals. Machining lay matters as much as the number ([Parker static sealing](https://www.parker.com/us/en/divisions/o-ring-and-engineered-seals-division/resources/oring-ehandbook/static-oring-sealing.html)). **[S]** The page returned 403, and the values came from a search snippet. The [arizona.edu mirror](https://wp.optics.arizona.edu/optomech/wp-content/uploads/sites/53/2016/10/Parker-O-ring-handbook.pdf) of the handbook was not opened.
  - Face-seal squeeze is 20–30 % per [Marco Rubber](https://www.marcorubber.com/assets/site/userAssets/file/O-Ring_Gland_General_Design_Considerations02.pdf) **[S]**, or 15–30 % per a groove calculator citing Parker and ISO 3601-2 ([Global O-Ring](https://www.globaloring.com/pt/groove-design-calculator/)) **[S]**.
  - Neither vendor publishes Ra values for 3D-printed parts, except PCBWay's 3–10 µm for SLA.
  - JLCCNC machines plastics to Ra 0.8, 1.6 or 3.2 µm ([capabilities](https://jlccnc.com/capabilities/cnc-machining-service)). **[F]**
- **UV and yellowing.**
  - JLC states that 8001, 8228 and CBY are not for outdoor, sun or UV use (§0). **[F]**
  - Clear photopolymers yellow under UV, and more with longer post-cure. A UV-inhibiting clear coat is the usual mitigation, and not all clear coats contain UV inhibitors ([Formlabs forum](https://forum.formlabs.com/t/any-luck-protecting-clear-resin-pieces/1104), [Xometry](https://xometry.pro/en/topic/sla-material-for-outdoor-indicator-lenses/)). **[S]**
  - PMMA is the UV-tolerant transparent plastic ([PCBWay PMMA](https://www.pcbway.com/rapid-prototyping/cnc-machining/plastic/pmma-acrylic/)). **[S]**
  - The claim that HP PA12 is UV-resistant comes only from a reseller and is **UNVERIFIED** ([Infomir](https://community.infomir.com/en/hp-polyamide)).
- **Salt water.** HP PA12 has "excellent chemical resistance to oils, greases, aliphatic hydrocarbons, and alkalies" ([Prospector](https://plastics.ulprospector.com/plastics/en/datasheet/398134/hp-3d-high-reusability-pa-12)). **[S]**
  - No salt-water or salt-spray data was found for either vendor's resins. **UNVERIFIED**
  - The real salt-water risk is the metal: brass inserts (23.2).
- **Heat.** 8001 and UTR-8100 have an HDT of 52–53 °C at the 66 psi load. JLC also warns that resin parts "are easy to be heated and deformed during the shipment and daily usage" ([search summary of JLC resin pages](https://jlc3dp.com/help/article/photosensitive-8001-resin)). **[S]** A shell left in a car or on hot sand can creep at the seal flange. **[E]**

---

## 5. Recommendation [E]

| Stage | Process and material | Why | Watch out |
| --- | --- | --- | --- |
| **(a) Fit prototypes** | JLC3DP SLA 8228 (or 9600/grey), no sanding. Optionally one set in translucent 8001 to judge how the LED shows through | ±0.2 mm, the cheapest resin, 48 h, can be paid together with the board order | Not a seal test. Holes shrink, so check the inserts and the USB-C and button cut-outs |
| **(b) M8 float and field prototypes, 5 units** | JLC3DP SLA **8001 transparent, dyed yellow** (or red). Sand or face-mill the O-ring land and the lid face by hand to Ra ≤ 0.8 µm. Fit the inserts ourselves: stainless M2.5 press-fit or bonded, or A4 self-tapping screws into bosses. Optional UV clear coat | The only translucent high-vis option found. The resin is dense, and short trials limit the UV and heat exposure | HDT 53 °C and "not for UV" are accepted risks for a few weeks of trials. Keep the units out of hot cars. The oil spray voids the tolerance table, so check the fit. Fallback if E5 is relaxed: **MJF PA12** (grey or black, proven watertight), with heat-set stainless inserts and a light-pipe or window for the LED |
| **(c) Pilot, 20–50 units** | **PCBWay vacuum casting** in a tinted translucent PU, with a UV-stable grade requested (**UNVERIFIED**, ask). At ≤ 25 shots per mould, 50 sets needs about 2 moulds per half. Alternative: CNC PC (tough), or PMMA (UV-stable but brittle), from JLCCNC or PCBWay, with the seal land machined to Ra 0.8 | Real engineering plastic, consistent colour, inserts moulded in or added, ±0.3 mm | Get a written answer on the translucent PU colour, UV stabiliser and insert material. Injection moulding only once the design is frozen. Tooling prices are unpublished; Protolabs starts around $1,495 |

**Spec conflicts the caller should resolve (23.2):**

1. JLC installs only M3, M4 and M5 inserts, so an M2.5 insert means installing it ourselves. If JLC does install them, it needs a 3.0 mm wall and a 14 × 14 mm flat outside the O-ring at each of four corners, on an 85 × 55 footprint.
2. Heat-set inserts suit MJF and FDM, not SLA.
3. "SLA (tough resin)" in 23.2 does not meet E5. Only transparent 8001 does.
4. The combined shipping claim is unverified.

### 5.1 Design rules for `hw/enclosure/`

Where the vendors differ, the stricter value is used.

| Rule | Value | Source |
| --- | --- | --- |
| Wall thickness | ≥ 2.0 mm (≥ 1.5 mm locally at ribs and lips) | JLC MJF 100 × 100 row 2.0 mm, SLA 1.5 mm ([JLC](https://jlc3dp.com/help/article/3d-printing-design-guideline)); PCBWay SLA recommends 2 mm ([blog](https://www.pcbway.com/blog/3D_Printing/Introduction_of_3D_Printing_Wall_Thickness_7b2c643f.html)); PCBWay VC recommends 1.5 mm ([VC](https://www.pcbway.com/rapid-prototyping/3D-Printing/3D-Printing-VC.html)) |
| Snaps, bosses, protrusions | > 1.5 mm | [JLC](https://jlc3dp.com/help/article/3d-printing-design-guideline) |
| Minimum hole Φ, vent hole included | ≥ 2.0 mm, depth ≤ 3 × Φ | JLC: oil-sprayed parts need holes ≥ 2.0 mm; MJF h ≤ 3Φ ([JLC](https://jlc3dp.com/help/article/3d-printing-design-guideline)) |
| Hole tolerance | ±0.3 mm. Holes shrink, so model critical holes undersize and ream | [JLC](https://jlc3dp.com/help/article/3d-printing-design-guideline) |
| Minimum pin or column Φ | ≥ 2.0 mm, height ≤ 2 × Φ | [JLC](https://jlc3dp.com/help/article/3d-printing-design-guideline) |
| Clearance, assembled | ≥ 0.4 mm | JLC MJF/SLS 0.2–0.4 mm ([JLC](https://jlc3dp.com/help/article/3d-printing-design-guideline)) |
| Clearance, moving (lid-to-base slip, button) | ≥ 0.6 mm | JLC MJF 0.6 mm ([JLC](https://jlc3dp.com/help/article/3d-printing-design-guideline)) |
| PCB edge to wall | ≥ 0.5 mm | [PCBWay enclosure guide](https://www.pcbway.com/blog/PCB_Design_Layout/PCB_Enclosure_Design_Guide_Materials_IP_Ratings_and_DFM_Considerations_3349fb77.html) |
| Embossed or engraved text | ≥ 0.8 mm deep and 0.8 mm stroke (1.0 mm if FDM) | [JLC](https://jlc3dp.com/help/article/3d-printing-design-guideline) |
| General tolerance, for fits | ±0.3 mm (≤ 100 mm) | JLC MJF ±0.3 ([JLC](https://jlc3dp.com/help/article/3d-printing-design-guideline)); PCBWay VC ±0.3 mm ([VC](https://www.pcbway.com/rapid-prototyping/3D-Printing/3D-Printing-VC.html)) |
| SLA post-print drift | Allow 0.2 mm | [JLC](https://jlc3dp.com/help/article/3d-printing-design-guideline) |
| Printed threads | None below M6. Use inserts or self-tapping screws | [JLC](https://jlc3dp.com/help/article/3d-printing-design-guideline) |
| Insert boss, vendor-installed (JLC) | Wall ≥ 3.0 mm around the hole, flat ≥ 14 × 14 mm, JLC type hole size and depth only (M3 and up) | [JLC insert service](https://jlc3dp.com/help/article/threaded-insert-service) |
| Insert boss, self-installed | Insert maker's hole size. Sidewall ≥ 1.5 mm beyond the hole, and edge distance ≥ 1.5 × insert OD | [PCBWay insert blog](https://www.pcbway.com/blog/3D_Printing/What_Are_Brass_Inserts_in_3D_Printing_Uses_Benefits_and_Basic_Design_Tips_f708ac97.html) |
| O-ring land and mating face | Ra ≤ 0.8 µm (32 µin), sanded or machined. No support contact on it | [Parker](https://www.parker.com/us/en/divisions/o-ring-and-engineered-seals-division/resources/oring-ehandbook/static-oring-sealing.html) [S]; SLA as printed is 3–10 µm ([PCBWay](https://www.pcbway.com/rapid-prototyping/3D-Printing/3D-Printing-SLA.html)) |
| Face-seal squeeze | 20–30 %. Aim for 25 % or more, to cover ±0.3 mm print tolerance on a 1.5–2.0 mm cord | [Marco Rubber](https://www.marcorubber.com/assets/site/userAssets/file/O-Ring_Gland_General_Design_Considerations02.pdf) [S]; tolerance [E] |
| Escape holes | None: both shells are open. If a closed hollow is ever added: ≥ 2.5 mm, two of them | [JLC](https://jlc3dp.com/help/article/3d-printing-design-guideline) |
| MJF build orientation | Seal walls horizontal (in the XY plane) | [Morales-Planas 2018](https://pmc.ncbi.nlm.nih.gov/articles/PMC6120015/) |
| Files | One part per file. STEP and STL for each of the lid and the base, plus a PDF insert drawing | [JLC](https://jlc3dp.com/help/article/how-to-place-a-3d-printing-order) [S], [insert service](https://jlc3dp.com/help/article/threaded-insert-service) |

**Squeeze check [E]:** on a 2.0 mm cord, ±0.3 mm of tolerance is ±15 % squeeze. Even 25 % nominal can fall to 10 % or rise to 40 %. Use a 2.0 mm cord in preference to 1.5 mm, and measure the first prints before freezing the gland depth.

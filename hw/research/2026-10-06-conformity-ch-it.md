# Putting the rescue tag on the market in Switzerland and Italy: regulatory facts and test costs

Research notes, fetched 2026-10-06. They report facts and neutral implications only, with no recommendation. Every claim carries a source URL. **UNVERIFIED** marks anything not confirmed by a quoted primary source: a search-engine summary only, a page that blocked the fetch, or my own inference.

**How the EU texts were fetched.** eur-lex.europa.eu returned an AWS WAF bot challenge (HTTP 202, empty body). EU legal texts were therefore fetched from the Publications Office cellar (`https://publications.europa.eu/resource/celex/<CELEX>` with `Accept: application/xhtml+xml`). The cellar serves the same Official Journal text as EUR-Lex. The canonical EUR-Lex URL is given for each.

**Two axes recur throughout:**
- **Phase:**
  - bench R&D (early 2027);
  - the developer's own field test (April 2027);
  - a pilot with third-party riders at a school (May–June 2027);
  - sale and rental.
- **Manufacturer entity:** a Swiss-domiciled or an Italian-domiciled manufacturer. Section 4 lays the facts out on both axes.

---

## 0. Key facts at a glance

1. **The RAK4630 module certificate does not cover 22 dBm.** EU-type examination certificate B2011135 was issued by NB 1313 (BACL) on 2020-11-23. Its appendix lists:
   - LoRa output power "13.26 dBm", with a "3.0 dBi" external rod antenna;
   - Article 3.3 delegated acts: "Not Applicable";
   - 869.525 MHz among the assessed frequencies.

   The tag's 22 dBm conducted is outside the assessed conditions (§1.2).
2. **The pilot has no clean exclusion.** EU law (Blue Guide 2022 §2.2) treats loans, hire and gifts as making available. Free supply counts too. Rental counts once, at the first rental. Two carve-outs come closest:
   - "transferred for testing or validating pre-production units considered still in the stage of manufacture";
   - prototypes operated "under controlled conditions" with "expert operators, restrictions to public contact".

   No primary source addresses third-party riders using pre-production tags at a school (§1.1).
3. **Switzerland has a radio-trial licence (Funkversuchskonzession) for non-conforming equipment** (VNF Art. 31).
   - Fees: CHF 48/yr licence fee plus CHF 450/yr spectrum-administration fee, pro-rated for licences of 30 days or less.
   - It needs a named technical lead with an ETH/FH/HTL electrical-engineering diploma (or equivalent).
   - Equipment under it "dürfen nicht auf dem Markt bereitgestellt werden" (may not be made available on the market; FAV Art. 25(3)) (§2.4).
4. **Italy has a "sperimentazione" temporary authorisation** (Codice art. 123): up to 180 days, renewable, obtained by declaration.
   - Fees in Allegato 25 art. 39: €250 or €600 to apply, plus €150 or €350 for supervision. Whether these amounts are current is UNVERIFIED.
   - No MIMIT page or form specific to art. 123 was found (§3.2).
5. **SRD use of 869.40–869.65 MHz is licence-exempt in both countries:**
   - CH: RIR1008-09 Ed. 7.0, "License exempt", 500 mW e.r.p., "Duty cycle max.10 % or LBT + AFA".
   - IT: PNRF note 110B, "libero uso" under Codice art. 105(1)(o).
   - PNRF note 110F puts LPWAN systems in the same band under general authorisation, triggered by a "concentratore" (gateway) (§2.3, §3.1).
6. **Cybersecurity applies to the tag now.** Delegated Regulation 2022/30 Art. 1(2)(d) applies RED Art. 3(3)(e) to body-worn radio equipment that can process location data, internet connection or not.
   - It has applied since 1 Aug 2025.
   - It is repealed from 11 Dec 2027 (Delegated Regulation 2026/339), when the CRA applies in full. CRA vulnerability reporting (Art. 14) has applied since 11 Sep 2026.
   - Switzerland adopted the same 3(3)(e) wearable scope in VFAV Annex 1 Ziff. 8 and is drafting a CRA-style law (§1.3, §2.5).
7. **A Swiss manufacturer selling to Italy runs into two texts.** Regulation 2019/1020 Art. 4 lists RED. On its face it requires an EU-established economic operator before a product is placed on the EU market. The EU–CH MRA Chapter 7 (2017 text) says an EU-or-CH manufacturer address suffices for RED marking. Whether the MRA satisfies Art. 4 is UNVERIFIED (§1.4).
8. **Costs: the only published RED radio price is €1,000 flat per frequency band** (Baudisch, DE, 02/2026), covering four radio tests. Estimates for a full EN 300 220 or EN 300 328 run €4k–15k per band. EN 18031 runs €0–8k self-assessed or €15k–40k at a lab (§5).
9. **Finished-device alternative: no finished tracker's CE document states 869.40–869.65 MHz at any power.**
   - Devices checked: RAK WisMesh Tag and Pocket, Seeed T1000-E and Wio Tracker L1, LilyGO T-Echo, Elecrow ThinkNode M1.
   - Most of these files are lab attestations, not DoCs, and none lists EN 18031.
   - The RAK WisMesh Tag "CE" file is a lab statement issued to MOKO for an "LW010-CT" card tracker.
   - The T1000-E uses an LR1110, not an SX1262.
   - Reflashing under your own name makes the product "new" (Blue Guide §2.1; RED Art. 14; FAV Art. 2(8)) (§6).

---

## 1. EU baseline (applies in Italy; Switzerland mirrors it, see §2)

### 1.1 Making available, placing on the market, putting into service, and trial exclusions

**RED 2014/53/EU** (https://eur-lex.europa.eu/legal-content/EN/TXT/HTML/?uri=CELEX:32014L0053):
- Art. 2(1)(9): "'making available on the market' means any supply of radio equipment for distribution, consumption or use on the Union market in the course of a commercial activity, whether in return for payment or free of charge".
- Art. 2(1)(10): "'placing on the market' means the first making available of radio equipment on the Union market".
- Art. 2(1)(11): "'putting into service' means the first use of radio equipment in the Union by its end-user". RED covers putting into service as well as placing on the market (Art. 1: "making available on the market and putting into service").
- Art. 9(2), trade fairs: "Member States shall not create any obstacles to the display of radio equipment which does not comply with this Directive, provided that a visible sign clearly indicates that such radio equipment may not be made available on the market or put into service until it has been brought into conformity with this Directive. Demonstration of radio equipment may only take place provided that adequate measures, as prescribed by Member States, have been taken to avoid harmful interference…"
- **Annex I, item 4** (the brief said item 3), equipment not covered: "Custom-built evaluation kits destined for professionals to be used solely at research and development facilities for such purposes."
- Annex I item 1 (radio-amateur equipment) is the only own-construction exclusion.

**Blue Guide 2022** (OJ C 247, 29.6.2022; https://eur-lex.europa.eu/legal-content/EN/TXT/HTML/?uri=CELEX:52022XC0629(04)):
- §2.2: "This transfer can be for payment or free of charge, and it can be based on any type of legal instrument. Thus, a transfer of a product is considered to have taken place, for instance, in the circumstances of sale, loan, hire (45), leasing and gift."
- Footnote 45: "In case of the making available of a product taking place through renting, repeated renting of the same product does not constitute a new placing on the market. That product would need to be in compliance with the applicable Union harmonisation legislation at the time the first renting takes place."
- §2.3, "Placing on the market is considered not to take place where a product is:" The relevant bullets are:
  - "manufactured for one's own use unless Union harmonisation legislation covers products manufactured for own use in its scope (48)". Footnote 48 names Machinery, Measuring Instruments, ATEX and Civil Explosives, not RED.
  - "transferred for testing or validating pre-production units considered still in the stage of manufacture"
  - "displayed or operated under controlled conditions (53) at trade fairs, exhibitions or demonstrations (54)"
- Footnote 53: "The prototype must be safe and under complete control and supervision. Controlled conditions would mean expert operators, restrictions to public contact with the product, avoiding inappropriate interaction with other neighbouring products etc."
- Footnote 54: "a visible sign must clearly indicate that the product in question may not be placed on the market or put into service until it has been made to comply."
- §2.6: "Putting into service takes place at the moment of first use within the Union by the end user for the purposes for which it was intended… The concept is used, for example, in the field of … Radio equipment".
- §2.2, on commercial activity (quoted by the Italy researcher): "Non-profit organisations may be considered as carrying out commercial activities … case by case … regularity of the supplies".

**Neutral reading:**
- The April field test by the developer on his own boards maps most closely to "own use" and "pre-production units considered still in the stage of manufacture".
- The school pilot sits between two texts. Free loans to third-party riders match "loan … free of charge". Pre-production validation with "expert operators" matches the exclusion.
- The Guide gives no example of pre-production units used by members of the public.
- RED also covers putting into service (first use by the end user), so for a rider-operated unit both concepts are in play.

### 1.2 Manufacturer obligations and integrating the pre-certified module

**Duties of the finished-product manufacturer.**
- RED Art. 10(1)–(3): the manufacturer ensures the essential requirements are met, "shall draw up the technical documentation … and carry out the relevant conformity assessment procedure referred to in Article 17", then draws up the EU DoC and affixes the CE marking.
- RED Art. 17(1): "Where the radio equipment is capable of taking different configurations, the conformity assessment shall confirm whether the radio equipment meets the essential requirements set out in Article 3 in all possible configurations."
- RED Art. 17(3)–(4): Module A (internal production control) is available for Art. 3(2)/3(3) only where harmonised standards cited in the OJ are applied in full. Otherwise EU-type examination (Annex III, Module B+C) or full QA (Annex IV) is required.
- Blue Guide §2.1 on finished products made from other products: "When a finished product incorporating another product is placed on the Union market, the manufacturer is responsible for the compliance of the complete product with the applicable legislation. The manufacturer of this finished product can rely on the conformity assessment of the integrated product to build the Declaration of Conformity…" It also says: "The fact that components or parts are CE marked does not automatically guarantee that the finished product also complies."

**The RAK4630/RAK4631 certificate (primary, fetched and read).**

Source: zip at https://downloads.rakwireless.com/LoRa/RAK4630/Certification/RAK4630_RAK4631_CE_Certification.zip, linked from https://docs.rakwireless.com/certification/product-compliance-certification/wisblock/rak4630-rak4631/

| Field | Value on the certificate |
|---|---|
| Certificate | "EU TYPE EXAMINATION CERTIFICATE / NOTIFIED BODY: 1313 / Certificate No.: B2011135 / Date of Issue: 2020-11-23", Bay Area Compliance Laboratories Corp. (BACL), Sunnyvale. "issued in according with Annex III, Module B" |
| Manufacturer | Shenzhen Rakwireless Technology Co., Ltd., "Product Designation: RAK4630, RAK4631", "LoRa Module" |
| Articles examined | 3.1(a) safety, 3.1(a) health, 3.1(b) EMC, 3.2 radio: "Conform". "RED Delegated Acts Article 3.3: Not Applicable" |
| LoRa TX frequencies (125 kHz) | "863.1-864.9 MHz, 865.1-867.9 MHz, 868.1-868.5 MHz, 868.8-869.1 MHz, 869.5-869.55 MHz, 869.8-869.9 MHz"; 250 kHz list includes "869.525 MHz" |
| Output power | "LoRa: 13.26 dBm"; "Bluetooth LE: 6.26 dBm (1M), 6.29 dBm (2M)" |
| Antennas | "LoRa: External Rod Antenna, 3.0 dBi"; "Bluetooth: Internal Antenna, 2.23 dBi" |
| Standards (per the costs researcher's reading of the appendix) | EN 300 328 V2.2.2; EN 300 220-1 V3.1.1, EN 300 220-2 V3.2.1; EN 301 489-1 V2.2.3, -3 V2.1.1, -17 V3.2.4; EN 62368-1:2014+A11:2017; health "BS EN IEC 62311:2020". Not EN 62479; no EN 18031 |
| Note | "This radio module is for professional installation only. When installing this radio module permanently into a host product to a create new radio equipment device; the manufacturer responsible for placing the final radio product on the market in the EU must assess if the combination of this radio module and the host product complies with the essential requirements of the RE Directive 2014/53/EU." |

The appendix's "13.26 dBm" does not say whether it is conducted or e.r.p. **UNVERIFIED** which. Either way the tag's 22 dBm conducted is about 9 dB above it.

**Guidance on host integration.**
- **Commission RED Guide.** The only version on the Commission site is dated 19 December 2018: https://single-market-economy.ec.europa.eu/document/download/a0c7e4c5-27db-4c59-9c43-a380ed21563f_en?filename=20181219%20RED%20guide.pdf
  - §1.6.3.9 names "RF Modules" as radio equipment and says it "is without prejudice to any new obligations that might arise when the above components (radio equipment) are integrated into another product".
  - It does not list host-integration tests. A newer guide covering 2022/30 is **UNVERIFIED**.
- **ETSI EG 203 367 V1.1.1 (2016-06)**, "combined equipment": https://www.etsi.org/deliver/etsi_eg/203300_203399/203367/01.01.01_60/eg_203367v010101p.pdf
  - §6.1: "if the conditions… deviate from the assessment conditions, then the manufacturer… should re-assess… using the applicable radio harmonised standard(s)."
  - NOTE 1 examples: "host not equivalent to the one used for the assessment of the radio product, use of an antenna not included in the original assessment and not following the installation instructions".
  - NOTE 2: "An assessment needs not necessarily lead to testing."
  - §6.2: "In cases of more than one transmitter operating at the same time then a re-assessment of the spurious emissions and consideration of potential effects of intermodulation should be performed."
  - §5.1.1.2 (EMC): under equivalent conditions, "no additional assessment of the radio function… against ETSI EN 301 489-1… Assessment of the non-radio function of the combined equipment… would still need to be carried out."
- **Radiocrafts**, module vendor blog, 2017-08-08 (https://radiocrafts.com/?p=3515): "Conducted spurious emission on DC /AC cable must also be evaluated" and "it must be evaluated if the new antenna give more output power/spurious."

**Neutral implication.** Three things differ from the module's assessed conditions: the TX power (22 dBm vs 13.26 dBm), the antenna (a tag antenna instead of the 3.0 dBi rod), and the host (LiPo, GNSS, USB charging). Under EG 203 367 §6.1 each is a listed trigger for re-assessing Art. 3.2 against EN 300 220-2. The module certificate also excludes Art. 3.3. It therefore contributes nothing to the cybersecurity requirement in §1.3.

### 1.3 Cybersecurity: RED Art. 3(3)(d)/(e), EN 18031, CRA

**Delegated Regulation (EU) 2022/30** (https://eur-lex.europa.eu/legal-content/EN/TXT/HTML/?uri=CELEX:32022R0030).
- Art. 1(1): 3(3)(d) applies to "any radio equipment that can communicate itself over the internet, whether it communicates directly or via any other equipment ('internet-connected radio equipment')".
- Art. 1(2), as corrected by 2023/2444: 3(3)(e) applies "if that radio equipment is capable of processing … personal data … or traffic data or location data". The categories that follow include:
  - "(d) radio equipment designed or intended, whether exclusively or not exclusively, to be worn on, strapped to, or hung from any of the following: (i) any part of the human body…; (ii) any clothing…"
- Recital: "wearable radio equipment pose security risks even in the absence of an internet connection."
- Date of application: 1 August 2025, set by Delegated Regulation (EU) 2023/2444 Art. 1 ("It shall apply from 1 August 2025."; https://eur-lex.europa.eu/legal-content/EN/TXT/HTML/?uri=CELEX:32023R2444).
- **Repealed with effect from 11 December 2027** by Delegated Regulation (EU) 2026/339 of 16 Feb 2026, OJ L 29.4.2026 (https://eur-lex.europa.eu/legal-content/EN/TXT/HTML/?uri=CELEX:32026R0339). Art. 1: "Delegated Regulation (EU) 2022/30 is repealed with effect from 11 December 2027."
  - Recital: the repeal "does not affect … market surveillance … of radio equipment … placed on the Union market between 1 August 2025 … and 10 December 2027".
- Whether the tag is also "internet-connected" under 3(3)(d) is not settled by any source found. It talks to an offline station over LoRa and to a phone over BLE. **UNVERIFIED**.

**EN 18031 citation: Implementing Decision (EU) 2025/138** (https://eur-lex.europa.eu/legal-content/EN/TXT/HTML/?uri=CELEX:32025D0138). It adds EN 18031-1/-2/-3:2024 to Decision 2022/2191, with restrictions. For EN 18031-2 (3(3)(e), "…wearable radio equipment"):
- "Notice 2: This harmonised standard does not confer a presumption of conformity … if, by applying its clauses 6.2.5.1 and 6.2.5.2, the user is allowed not to set and use any password."
- "Notice 3: For the classes or categories of radio equipment covered by clause 6.1.3, 6.1.4, 6.1.5 or 6.1.6 … parental or guardian access control is not ensured."
- The recital places clauses 6.1.3–6.1.6 under "toy radio equipment and … childcare radio equipment".
- This settles the conflict the costs researcher found between Intertek (who said wearables were covered) and Ezurio. On the OJ text, Notice 3 targets toys and childcare.
- Consequence via RED Art. 17(3)–(4): if the design relies on a password-skip option, presumption is lost for 3(3)(e), and a notified body (Module B or H) becomes necessary for that requirement.

**Cyber Resilience Act, Regulation (EU) 2024/2847** (https://eur-lex.europa.eu/legal-content/EN/TXT/HTML/?uri=CELEX:32024R2847), Art. 71(2):
- "This Regulation shall apply from 11 December 2027. However, Article 14 shall apply from 11 September 2026 and Chapter IV (Articles 35 to 51) shall apply from 11 June 2026."
- Art. 14 contains the vulnerability and incident reporting obligations.
- Not researched: the tag's CRA product class (default vs Annex III "important"). **UNVERIFIED**.

**Timeline implication (arithmetic, not advice):**
- A tag first placed on the market between 1 Aug 2025 and 10 Dec 2027 falls under RED 3(3)(e) and EN 18031-2.
- From 11 Dec 2027 it falls under the CRA instead.
- The planned pilot (May–June 2027) and first sales fall in the RED window. Sales continuing past 11 Dec 2027 fall under the CRA.

### 1.4 EU-established economic operator (relevant if the manufacturer is Swiss)

**Regulation (EU) 2019/1020** (https://eur-lex.europa.eu/legal-content/EN/TXT/HTML/?uri=CELEX:32019R1020):
- Art. 4(1): "a product subject to legislation referred to in paragraph 5 may be placed on the market only if there is an economic operator established in the Union who is responsible for the tasks set out in paragraph 3 in respect of that product."
- Art. 4(2): that operator is "(a) a manufacturer established in the Union; (b) an importer, where the manufacturer is not established in the Union; (c) an authorised representative who has a written mandate …; (d) a fulfilment service provider established in the Union … where no other economic operator … is established in the Union."
- Art. 4(4): its "name, registered trade name or registered trade mark, and contact details, including the postal address … shall be indicated on the product or on its packaging, the parcel or an accompanying document."
- Art. 4(5) list includes "2014/53/EU".
- Art. 6: "Products offered for sale online … shall be deemed to be made available on the market if the offer is targeted at end users in the Union."

**RED Art. 12(3), importers:** "Importers shall indicate on the radio equipment their name, registered trade name or registered trade mark and the postal address at which they can be contacted or, where that is not possible, on its packaging or in a document accompanying the radio equipment."

**EU–CH MRA, Chapter 7 "Funkanlagen und Telekommunikationsendgeräte"** (SR 0.946.526.81, consolidation Stand 22.12.2017): https://fedlex.data.admin.ch/filestore/fedlex.data.admin.ch/eli/cc/2002/276/20171222/de/html/fedlex-data-admin-ch-eli-cc-2002-276-20171222-de-html-7.html
- Section V 2.1: "unterliegen Wirtschaftsakteure mit Sitz in der EU oder in der Schweiz den gleichen Pflichten" (economic operators based in the EU or Switzerland are subject to the same obligations).
- Section V 2.1(a): "für die Zwecke der Pflichten gemäss Artikel 10 Absatz 7 und Artikel 12 Absatz 3 der Richtlinie 2014/53/EU … genügt die Angabe des Namens … sowie der Kontaktanschrift eines im Gebiet der Europäischen Union oder der Schweiz ansässigen Herstellers." (For the marking duties in RED Art. 10(7) and 12(3), the name and contact address of a manufacturer established in the EU or in Switzerland is sufficient.)
- Section V 2.1(b) does the same for keeping the documentation for 10 years.
- Section V 2.3 defines "Bevollmächtigter" (authorised representative) as anyone "in der Europäischen Union oder in der Schweiz ansässige" (established in the EU or in Switzerland).

**The conflict (UNVERIFIED how it resolves).**
- The 2017 MRA text predates Regulation 2019/1020, which applies from 16 July 2021, and does not mention Art. 4.
- The Federal Council factsheet of 13.06.2025 says the EU "verweigert … seit Mai 2021 grundsätzlich die Aktualisierung des Abkommens" (has refused in principle since May 2021 to update the agreement). It names medical devices as the sector "konkret betroffen" (specifically affected). Source: https://www.europa.eda.admin.ch/dam/de/sd-web/5ux6SWfoouHr/005%20Faktenblatt%20Technische%20Handelshemmnisse%20(MRA)%20(DE).pdf
- The Commission's Art. 4 guidelines (2021/C 100/01; https://eur-lex.europa.eu/legal-content/EN/TXT/HTML/?uri=CELEX:52021XC0323(01)) contain no mention of Switzerland. I checked the full text for "Switzerland", "Swiss" and "Mutual Recognition".
- So no source found says whether a Swiss-domiciled RED manufacturer needs an EU-established Art. 4 operator. **UNVERIFIED**.

**GPSR (EU) 2023/988** (https://eur-lex.europa.eu/legal-content/EN/TXT/HTML/?uri=CELEX:32023R0988):
- Art. 2(1)(b): for products under Union harmonisation legislation, "Chapter III, Section 1 … do[es] not apply". The GPSR responsible person (Art. 16) is therefore not separately required for RED equipment.
- Art. 19 (online offers), Art. 20 (accident notification via the Safety Business Gateway) and Chapter IV still apply.
- Art. 19(b): the online offer must show, "where the manufacturer is not established in the Union, the name, postal and electronic address of the responsible person within the meaning of Article 16(1) of this Regulation or Article 4(1) of Regulation (EU) 2019/1020."

### 1.5 Spectrum conditions for 869.40–869.65 MHz

**Commission Implementing Decision (EU) 2022/180**, amending 2006/771/EC (https://eur-lex.europa.eu/legal-content/EN/TXT/HTML/?uri=CELEX:32022D0180), band 54: "869,4-869,65 MHz | Non-specific short-range devices | 500 mW e.r.p. | Requirements on techniques to access spectrum and mitigate interference apply [7]. Alternatively, a Duty cycle limit of 10 % may also be used. | 1 January 2020".

**EN 300 220-2 V3.3.1 is now cited.**
- Implementing Decision (EU) 2025/2499 of 9 Dec 2025 (OJ 11.12.2025; https://eur-lex.europa.eu/legal-content/EN/TXT/HTML/?uri=CELEX:32025D2499) inserts row "10a. EN 300 220-2 V3.3.1".
- It deletes row 10, the older EN 300 220-2 V3.1.1 reference. Art. 2 defers that withdrawal: "Point (1) of the Annex shall apply from 11 June 2027."
- The RAK4630 certificate was assessed against EN 300 220-2 V3.2.1. Whether V3.2.1 was ever cited in the OJ, versus V3.1.1, is **UNVERIFIED**.
- The costs researcher quotes V3.3.1 band O: "869,400 MHz to 869,650 MHz 500 mW e.r.p." with "≤ 10 % duty cycle or polite spectrum access" (https://www.etsi.org/deliver/etsi_en/300200_300299/30022002/03.03.01_60/en_30022002v030301p.pdf).

---

## 2. Switzerland

**Texts used** (Fedlex filestore HTML; the Swiss researcher found them via the Fedlex SPARQL endpoint):
- FAV, SR 784.101.2, Stand 15.08.2024: https://fedlex.data.admin.ch/filestore/fedlex.data.admin.ch/eli/cc/2016/24/20240815/de/html/fedlex-data-admin-ch-eli-cc-2016-24-20240815-de-html-10.html
  - Fedlex metadata lists a future consolidation dated 01.07.2028 with no text. The amending act is **UNVERIFIED**.
- VFAV (BAKOM ordinance), SR 784.101.21, Stand 01.01.2026: https://fedlex.data.admin.ch/filestore/fedlex.data.admin.ch/eli/cc/2016/307/20260101/de/html/fedlex-data-admin-ch-eli-cc-2016-307-20260101-de-html.html
- VNF ("Verordnung über die Nutzung des Funkfrequenzspektrums", formerly VFnK/OUS), SR 784.102.1, Stand 01.01.2024: https://fedlex.data.admin.ch/filestore/fedlex.data.admin.ch/eli/cc/2020/1024/20240101/de/html/fedlex-data-admin-ch-eli-cc-2020-1024-20240101-de-html-6.html
- VVNF, SR 784.102.11, Stand 01.01.2026: https://fedlex.data.admin.ch/filestore/fedlex.data.admin.ch/eli/cc/2020/914/20260101/de/html/fedlex-data-admin-ch-eli-cc-2020-914-20260101-de-html.html
- GebV-FMG, SR 784.106, Stand 01.01.2024: https://fedlex.data.admin.ch/filestore/fedlex.data.admin.ch/eli/cc/2020/1028/20240101/de/html/fedlex-data-admin-ch-eli-cc-2020-1028-20240101-de-html-3.html

I re-fetched and checked these FAV quotes myself: Art. 2(1)(f), 18(6), 25(1)(b) and (i), 25(3), 28a and 29(1).

### 2.1 FAV: making available, putting into service, conformity, marking, addresses

**Definitions.**
- Art. 2(1)(e), "Anbieten" (offering): "jedes auf die Bereitstellung von Fernmeldeanlagen auf dem Markt gerichtete Verhalten, sei es durch Ausstellen in Geschäftsräumen oder an Veranstaltungen, durch Abbilden in Werbeprospekten…" (any conduct aimed at making equipment available, whether by display in shops or at events, or by depiction in brochures…)
- Art. 2(3): "Das Anbieten einer Fernmeldeanlage ist der Bereitstellung auf dem Markt gleichzusetzen." (Offering equipment counts as making it available on the market.)
- Art. 2(1)(f), "Bereitstellung auf dem Markt" (making available): "jede entgeltliche oder unentgeltliche Lieferung von Fernmeldeanlagen zum Vertrieb, zum Verbrauch oder zur Verwendung auf dem Schweizer Markt" (any supply, paid or free, for distribution, consumption or use on the Swiss market).
- Art. 2(1)(g), "Inverkehrbringen" (placing on the market): "die erstmalige Bereitstellung" (the first making available).
- Art. 2(1)(h), "Inbetriebnahme" (putting into service): "das erstmalige Erstellen und Betreiben einer Fernmeldeanlage" (first setting up and operating the equipment).
- Art. 2(2): "Der Import von Fernmeldeanlagen für den Schweizer Markt ist dem Inverkehrbringen gleichzusetzen." (Importing for the Swiss market counts as placing on the market.)

**Conditions.**
- Art. 6(1): "Funkanlagen dürfen nur auf dem Markt bereitgestellt werden, wenn sie … dieser Verordnung entsprechen." (Radio equipment may only be made available if it meets this ordinance.)
- Art. 9: equipment must meet "die Anforderungen an die Nutzung des Frequenzspektrums von mindestens einer der vom BAKOM bestimmten technischen Vorschriften für Funkschnittstellen" (the spectrum-use requirements of at least one BAKOM radio interface regulation).
- Art. 32(1): equipment that is "in Betrieb genommen" (put into service) "müssen dieser Verordnung entsprechen" (must meet this ordinance).

**Essential requirements.** Art. 7 mirrors RED Art. 3. Art. 7(3)(d)–(i) are designated by BAKOM "unter Berücksichtigung der entsprechenden delegierten Rechtsakte der Europäischen Kommission" (taking into account the corresponding Commission delegated acts).

**USB-C.**
- Art. 7(2bis): "Mit Kabel aufladbare Funkanlagen, die im Markt verbreitet sind, müssen über einen USB-C-Anschluss aufgeladen werden können." (Cable-charged radio equipment common on the market must charge via USB-C.)
- VFAV Annex 7(1) lists 13 categories, including "Tragbare Navigationssysteme" (portable navigation systems).
- Whether a GNSS safety tag counts as one is **UNVERIFIED**. The tag already uses USB charging.

**Conformity routes.**
- Art. 13(1): Module A (Anhang 2), B+C (Anhang 3) or H (Anhang 4).
- Art. 13(3): if designated standards for Art. 7(2)/(3) are "nicht oder nur zum Teil angewandt" (not applied, or only in part), only Anhang 3 or 4 may be used.
- Art. 12(1): "Die Herstellerin führt eine Konformitätsbewertung der Funkanlagen durch" (the manufacturer carries out the conformity assessment).
- Art. 2(1)(l): the manufacturer is whoever places the equipment on the market "unter ihrem Namen oder ihrer Handelsmarke" (under its own name or trade mark).

**Harmonised standards.**
- FAV Art. 4(2) and 8(1): BAKOM designates standards by reference in the Bundesblatt, and applying them gives presumption of conformity.
- Latest designation: BBl 2025 3694, 30.12.2025 (https://fedlex.data.admin.ch/filestore/fedlex.data.admin.ch/eli/fga/2025/3694/de/html/fedlex-data-admin-ch-eli-fga-2025-3694-de-html-1.html). It reads: "Das BAKOM bezeichnet hiermit im Einvernehmen mit dem SECO: a. die technischen Normen, die in den Veröffentlichungen der EU nach Ziffer 1.2 aufgeführt sind" (BAKOM, in agreement with SECO, designates the standards listed in the EU publications under point 1.2).
  - Point 1.2 is Implementing Decision 2022/2191, as amended up to 2025/2499, and includes 2025/138 (EN 18031).
  - **Answer to "does CH reference the RED harmonised standards": yes, by reference to the EU OJ lists.**

**Marking.**
- Art. 18(1): "das Konformitätskennzeichen nach Anhang 1 Ziffer 1 oder das ausländische Konformitätskennzeichen nach Anhang 1 Ziffer 2" (the Swiss conformity mark under Annex 1 point 1, or the foreign mark under point 2).
- Annex 1(1.1) defines the Swiss mark: "«CH»" in an ellipse.
- Annex 1(2.1): "Zugelassen ist das Konformitätskennzeichen, das in Anhang II der Verordnung (EG) Nr. 765/2008 festgelegt ist" (the mark defined in Annex II of Regulation 765/2008 is permitted). **CE is accepted.**
- SECO (https://www.seco.admin.ch/de/mra-schweiz-eu): "kann das CE-Kennzeichen aber alternativ zum Schweizer Konformitätszeichen angebracht werden" (the CE mark may be used instead of the Swiss mark).
- VFAV Art. 2a(3): restrictions are shown with an Annex 6 pictogram or "«Beschränkungen oder Anforderungen in»" (restrictions or requirements in) plus a country code.
- DoC language, Art. 15(3): "in einer der Amtssprachen der Schweiz oder in Englisch" (in a Swiss official language or English). Annex 5(2): with the foreign mark, the DoC follows RED Annex VI.

**Swiss domicile and addresses.**
- Art. 2(1)(m): the authorised representative is "jede in der Schweiz ansässige … Person" (a person established in Switzerland).
- Art. 2(1)(n): the importer is "jede in der Schweiz ansässige … Person, die eine Fernmeldeanlage aus dem Ausland auf dem Schweizer Markt in Verkehr bringt" (a person established in Switzerland who places foreign equipment on the Swiss market).
- Art. 18(5): manufacturer name and postal address on the device, otherwise on packaging or an accompanying document.
- Art. 18(6), verified: "Wenn die Herstellerin nicht in der Schweiz ansässig ist, muss jede Funkanlage zusätzlich den Namen, die Firma oder die eingetragene Handelsmarke der Importeurin und die Postadresse, unter der sie erreicht werden kann, enthalten." (If the manufacturer is not established in Switzerland, each device must also carry the importer's name and postal address.)
- Art. 16(1): the manufacturer, its representative "oder, wenn keiner diesen beiden Personen in der Schweiz niedergelassen ist, die Importeurin" (or, if neither is established in Switzerland, the importer) holds the DoC and technical file for 10 years.
- **MRA qualification:** MRA Ch. 7 §V 2.1(a)–(b) (§1.4) says an EU-or-CH manufacturer address and file-holder suffice. That is the treaty basis on which an Italy-domiciled manufacturer's address would satisfy the Swiss marking rule.
- Art. 21(2): supply-chain identification records are kept for 10 years.
- Art. 19(5): user information must be in "der Amtssprache des Verkaufsorts" (the official language of the place of sale).
- Art. 28a, verified: "Gesuchstellerinnen mit Sitz im Ausland müssen eine Korrespondenzadresse in der Schweiz angeben" (foreign-based applicants must give a correspondence address in Switzerland). It sits in the FAV chapter on permits. Its relevance to an Italian applicant for a Swiss trial licence is my inference (**UNVERIFIED**).
- Neutral implication of Art. 2(1)(n): a Swiss school or shop receiving tags from an Italy-domiciled manufacturer fits the definition of "Importeurin".

**Registration and notification.**
- FAV Art. 11(2) requires registration only for categories BAKOM designates as showing "ein geringes Mass an Konformität" (a low level of compliance). The VFAV (Stand 01.01.2026) designates none: the Swiss researcher searched it for "Registr".
- The old notification regime for non-harmonised frequencies is legacy. https://www.bakom.admin.ch/en/equipment-which-does-not-have-to-be-notified (16.04.2019) cites a former "art. 9 para 1 TIO". The current FAV has no notification article.
- The 869 MHz band is harmonised in any case.

**BAKOM's role.** https://www.bakom.admin.ch/en/purchase-of-radio-equipment-abroad-for-resale-in-switzerland (19.03.2019):
- "the Office is not involved in the assessment of conformity of radio equipment"
- "radio systems which comply with the provisions of the European Directive may also be placed on the Swiss market."

### 2.2 EU–CH MRA, Chapter 7, in 2026

- **Scope.** Chapter 7 covers "Richtlinie 2014/53/EU". Bodies are designated against "Anhang IV der Richtlinie 2014/53/EU". Source: the MRA consolidation, Stand 22.12.2017, at the URL in §1.4.
- **How recognition works.** SECO (https://www.seco.admin.ch/de/mra-schweiz-eu): "In den meisten Produktsektoren wird das Recht der Schweiz und der EU als gleichwertig anerkannt." (In most product sectors, Swiss and EU law are recognised as equivalent.) Assessment is done once, "von einer durch das Abkommen anerkannten Konformitätsbewertungsstelle" (by a body recognised under the agreement).
- **EU certificates count in Switzerland.** FAV Art. 17(1)(b) accepts bodies "in der Schweiz aufgrund internationaler Abkommen anerkannt" (recognised in Switzerland under international agreements). That covers EU notified bodies such as NB 1313.
- **No Swiss bodies under Chapter 7.** The SECO list (https://www.seco.admin.ch/dam/de/sd-web/ifblwwmSRP0T/Schweizer%20Liste%20Konformit%C3%A4tsbewertungsstellen%20f%C3%BCrs%20Internet%20(2).pdf; listed 3 June 2026, PDF created 8 July 2025) says: "Kapitel 7: Funkanlagen und Telekommunikationsendgeräte … keine bezeichnete CH - Stelle" (Chapter 7: no designated Swiss body). The "vice versa" direction therefore has no Swiss body to apply to. NANDO could not be checked (JavaScript-only app; **UNVERIFIED**).
- **The EU freeze.** The Federal Council factsheet of 13.06.2025 says the EU "verweigert … seit Mai 2021 grundsätzlich die Aktualisierung des Abkommens. Konkret betroffen sind gegenwärtig die Medizinprodukte." (The EU has refused in principle since May 2021 to update the agreement; currently, medical devices are specifically affected.) The factsheet does not say Chapter 7 is impaired.
- **The 2026 package.**
  - EC IP/26/505 (https://ec.europa.eu/commission/presscorner/api/documents?reference=IP/26/505&language=en): "Today, on 2 March 2026, … von der Leyen and the President of the Swiss Confederation Guy Parmelin signed a broad package of agreements". The package includes "mutual recognition of conformity assessment".
  - QANDA/26/506: it "will enter into force together with the rest of the package, once both sides complete their ratification procedures".
  - Federal Council Botschaft (message to Parliament), 13.03.2026: https://www.europa.eda.admin.ch/de/botschaft-paket-schweiz-eu
  - Parliament business 26.023 (https://ws.parlament.ch/odata.svc/Business?$filter=BusinessShortNumber%20eq%20'26.023'): the Ständerat debated on 28–29.09.2026 and passed a "Beschluss" (decision) on 30.09–01.10.2026. Drafts are now "In Kommission des Nationalrats" (in the Nationalrat committee).
  - A referendum is expected. The Ständerat vote of 23:17 for a mandatory referendum "sui generis" comes from news only (watson.ch) and is **UNVERIFIED**.
  - **Status on 2026-10-06: signed, not ratified, not in force.** The MRA in force is the 2002 agreement as amended up to 2017.

### 2.3 Spectrum: RIR1008-09 (869.40–869.65 MHz)

I fetched RIR1008-09, Edition 7.0, valid from 01.01.2026, myself: https://www.ofcomnet.ch/api/RIR/1008/09 (overview at https://www.ofcomnet.ch/api/RIR/1008).

| RIR item | Value |
|---|---|
| Application | "Non-specific SRDs … For any type of application which fulfils the technical conditions (typical uses are telemetry, telecommand, alarms, data in general…)" |
| Frequency band | "869.400 - 869.650 MHz" |
| Channelling | "-" |
| Modulation / occupied bandwidth | "-" |
| Transmit power | "Max. 500 mW e.r.p." |
| Channel access | "Duty cycle max.10 % or LBT + AFA." |
| Authorisation regime | "Switzerland: License exempt. Liechtenstein: General authorisation. Operation on NIB / NPB." |
| Reference | "EN 300 220-2 /-/ ERC/REC 70-03, Annex 1" |
| Notification number | "G/TBT/N/CHE/298 2025/9021/CH" |
| Normative part | "1 to 11" |

**Notes:**
- The brief guessed RIR1010. The VFAV Annex 2 list has "RIR1008 Allgemeiner Kurzstreckenfunk 24" (general short-range radio, edition 24) for this band. RIR1010 "Breitband-Datenübertragungssysteme" (wideband data transmission systems) is the 2.4 GHz regulation.
- **BLE.** RIR1010-01 (https://www.ofcomnet.ch/api/RIR/1010/01) covers 2400–2483.5 MHz at "Max. 100 mW e.i.r.p." and is "License exempt".
- **GNSS.** RIR0809 covers satellite navigation. VNF Art. 8(2)(e) exempts "nicht ortsfesten reinen Funkempfangsanlagen" (non-fixed receive-only equipment).
- **Legal basis for licence-free use.** VNF Art. 8(2)(b) gives no licence requirement "mit Funkanlagen geringer Leistung in bestimmten Frequenzbereichen" (for low-power equipment in certain bands). VVNF Annex 1 ("Fassung 8 vom 12. November 2025", https://fedlex.data.admin.ch/eli/oc/2025/736) lists the bands.
- **Discrepancy, not resolved.** The Swiss National Frequency Allocation Plan 2026 (https://www.bakom.admin.ch/dam/de/sd-web/Y3GtudExOtP2/Swiss_National_Frequency_Allocation_Plan_2026.pdf) gives the note "869.40-869.65 MHz: 500 mW, ≤ 10 % Duty Cycle, 25 kHz BW, RIR1008-09". The normative RIR1008-09 gives "-" for channelling and bandwidth. LoRa at 125 kHz is wider than 25 kHz.

### 2.4 Testing and trialling non-conforming equipment in Switzerland

**FAV Art. 25(1)** exempts the following from Chapter 2 (market requirements):
- "(b) Funkanlagen, die ausschliesslich zu technischen Versuchszwecken aufgrund einer diesbezüglich erteilten Funkkonzession erstellt und betrieben werden" (radio equipment set up and operated solely for technical trials under a licence granted for that purpose). Verified.
- "(g)" equipment "von Personen mit Wohnsitz oder Sitz im Ausland provisorisch erstellt und nicht länger als drei Monate betrieben" (set up provisionally by persons living or based abroad and operated for no more than three months). Conditions: operation "im betreffenden Staat erlaubt ist" (is allowed in that state) and power and frequencies meet BAKOM's rules. This is relevant only if the operator is foreign-domiciled.
- "(i) massgefertigte Erprobungsmodule, die von Fachleuten ausschliesslich in Forschungs- und Entwicklungseinrichtungen für solche Zwecke verwendet werden" (custom-built evaluation modules used by professionals solely at R&D facilities). Verified. This mirrors RED Annex I item 4.
- "(j)" measuring and testing transmitters operated by telecom specialists.

**FAV Art. 25(3)**, verified: "Die Funkanlagen nach Absatz 1 Buchstaben b und g dürfen nicht auf dem Markt bereitgestellt werden." (Equipment under (b) and (g) may not be made available on the market.)

**Own-use or self-built equipment.** The only own-use exemptions in Art. 25(1) are for amateur radio, (d)–(f). No general self-build exemption was found.

**Fairs.**
- FAV Art. 29(1), verified: "Wer eine Funkanlage ausstellt, die den Voraussetzungen für ihre Bereitstellung auf dem Markt nicht entspricht, muss deutlich darauf hinweisen, dass die betreffende Anlage die Vorschriften nicht erfüllt und nicht auf dem Markt bereitgestellt oder in Betrieb genommen werden darf." (Whoever displays non-conforming equipment must state clearly that it does not comply and may not be made available or put into service.)
- Art. 29(2): operating it for demonstrations requires "die erforderliche Konzession erlangen (Art. 30 VNF)" (obtaining the required licence).
- **Discrepancy, not resolved.** VNF Art. 30 (demonstration licence) speaks of equipment "die den Vorschriften entsprechen" (that complies with the rules). VNF Art. 31 covers non-conforming equipment.

**Radio-trial licence (Funkversuchskonzession), VNF Art. 31–32.**
- Art. 31(1): frequencies are used "um neue Technologien, neue Angebote oder Funkanlagen zu entwickeln, zu erproben und vorzuführen. Diese … Funkanlagen müssen in diesem Zeitpunkt nicht den Vorschriften entsprechen." (to develop, test and demonstrate new technologies, offers or equipment; the equipment need not comply at that point.)
- Art. 31(3): BAKOM "schränkt die Versuche insbesondere in räumlicher und zeitlicher Hinsicht ein" (restricts trials, in particular in space and time).
- Art. 32(1)(b): a technical lead is required. Art. 32(2) accepts "diplomierte Ingenieurinnen und Ingenieure ETH, FH oder HTL der Ausbildungsrichtung Elektrotechnik" (graduate electrical engineers from ETH, FH or HTL) and physicists. Art. 32(3) allows equivalent qualifications case by case.
- VNF Art. 8(2)(j): no licence "für Funkversuche in abgeschirmten Absorber-Kammern" (for radio trials in shielded absorber chambers).

**BAKOM procedure.** Page https://www.bakom.admin.ch/de/funkversuche (24.06.2022): "Die Funkversuchskonzession berechtigt die Konzessionärin, eine Funkanlage für Funkversuche (Abstrahlversuche, Ausbreitungsmessungen etc.) während der Entwicklung … zu benützen." (The licence lets the holder use radio equipment for trials, such as radiation tests and propagation measurements, during development.)
- Form: https://www.bakom.admin.ch/dam/de/sd-web/CX2h7GiO94lg/Funkversuchskonzession_d.pdf
- It asks for: applicant and UID number; the technical lead, with "Eine Kopie des Diploms" (a copy of the diploma); frequency, bandwidth, transmission system and power; "Einsatzgebiet" (area of operation); and "Gültigkeitsdauer vom … bis" (validity from … to).
- Applications go to kf-fk@bakom.admin.ch.

**Fees, GebV-FMG (Stand 01.01.2024).**
- Art. 16: "Die Funkkonzessionsgebühr für Landradar, Funkversuche und Vorführungen von Funkanlagen beträgt jährlich 48 Franken." (The licence fee for radio trials is CHF 48 per year.)
- Art. 32: "Bei Funkversuchen beträgt die Gebühr für die Verwaltung und die technische Kontrolle des Frequenzspektrums jährlich 450 Franken pro Konzession." (CHF 450 per year per licence for spectrum administration and technical control.)
- Art. 33: demonstrations cost "jährlich 312 Franken pro Konzession" (CHF 312 per year per licence).
- Art. 4: licences of 30 days or less are billed at one third, two thirds or one full month of the fee.
- Art. 20: CHF 50 extra if the application is filed "zwei Werktage oder weniger" (two working days or less) before the start.
- Art. 6(2): "Der Stundenansatz beträgt 210 Franken" (the hourly rate is CHF 210), applicable "Soweit diese Verordnung keine Gebührenansätze vorsieht" (where no specific fee is set).
- A one-off grant fee is **UNVERIFIED**. Applying the hourly rate to the grant is my reading.

**The pilot, side by side (not resolved by any source).**
- FAV Art. 2(1)(f) counts "unentgeltliche Lieferung … zur Verwendung" (free supply for use) as making available.
- FAV Art. 25(3) forbids making trial-licence equipment available.
- FAV Art. 25(1)(i) is limited to use "ausschliesslich in Forschungs- und Entwicklungseinrichtungen" (solely at R&D facilities).
- No source says whether lending tags to third-party riders under a trial licence is "Bereitstellung" (making available).

### 2.5 Cybersecurity in Switzerland

**VFAV Annex 1 implements the RED delegated act.**
- Ziff. 7 covers equipment "die direkt oder indirekt mit dem Internet verbunden sind" (connected directly or indirectly to the internet) and maps to FAV 7(3)(d).
- Ziff. 8 maps to 7(3)(e). It covers equipment "sofern diese personenbezogene Daten verarbeiten können" (if it can process personal data), including equipment "dazu konzipiert oder bestimmt …, an Folgendem getragen, festgeschnallt oder befestigt zu werden: – einem Teil des menschlichen Körpers" (designed or intended to be worn on, strapped to or attached to a part of the human body).
- Ziff. 9 covers money transfer and maps to 7(3)(f).
- Annex version: "Fassung gemäss … V des BAKOM vom 21. Juli 2022, in Kraft seit 1. Sept. 2022 (AS 2022 437)".
- VFAV Art. 10b: non-compliant equipment "dürfen bis zum 31. Juli 2025 in Verkehr gebracht werden" (may be placed on the market until 31 July 2025).
- **So Switzerland applies the same wearable 3(3)(e) scope from 1 Aug 2025.** The EN 18031 standards are designated through BBl 2025 3694 (§2.1).

**Divergence after December 2027.**
- The EU repeals 2022/30 from 11 Dec 2027 (§1.3).
- VFAV Annex 1 (Stand 01.01.2026) still cites 2022/30. No Swiss text on the post-2027 transition was found.

**CRA-type law.** These come from Federal Council press releases. admin.ch returned 403 to direct fetches, so the researcher read them through a summarising fetch. Treat as secondary.
- 20.08.2025 (https://www.admin.ch/de/newnsb/QHVUxTqE5DMteBjfCqLlM): BACS, with BAKOM and SECO, is to prepare "bis Herbst 2026 eine Vernehmlassungsvorlage zur «Schaffung einer Gesetzgebung zur Cyberresilienz von digitalen Produkten»" (a consultation draft on cyber-resilience legislation for digital products by autumn 2026).
- 25.09.2026 (https://www.admin.ch/de/newnsb/zX9oNK8tuI-Z): VBS is to draft "bis im Juni 2027 eine Vernehmlassungsvorlage für ein neues, eigenständiges Bundesgesetz über die Cybersicherheit" (a consultation draft for a new stand-alone federal cybersecurity law by June 2027). "Die Regelung orientiert sich am europäischen Cyber Resilience Act (CRA)" (the rules follow the EU CRA), with "verbindliche Anforderungen für Hersteller, Importeure und Händler" (binding requirements for manufacturers, importers and distributors).

**Unrelated consultation.** Fedlex proj/2026/39, "Erhöhung der Netzsicherheit…" (raising network security), ran 27.05–17.09.2026 and touches FAV/VFAV. It targets telecom networks, especially mobile and core networks, not end devices.

### 2.6 Batteries and WEEE in Switzerland

**VREG, SR 814.620.** Latest consolidation Stand 01.09.2023: https://fedlex.data.admin.ch/filestore/fedlex.data.admin.ch/eli/cc/2021/633/20230901/de/html/fedlex-data-admin-ch-eli-cc-2021-633-20230901-de-html-3.html
- Art. 3(c): producers are those who "Geräte … beruflich oder gewerblich herstellen oder zur gewerblichen Abgabe in die Schweiz einführen" (make devices professionally or commercially, or import them for commercial supply).
- Art. 4: the separate-collection symbol goes on the device, or on packaging and instructions where size requires (Art. 4(3)).
- Art. 6(1): "Herstellerinnen und Hersteller müssen Geräte … der von ihnen hergestellten oder eingeführten Marken kostenlos zurücknehmen." (Producers must take back devices of the brands they make or import, free of charge.)
- Art. 9(4): producers who do not pay "Beiträge an eine Branchenorganisation" (contributions to an industry organisation) must finance disposal themselves and keep a sales and take-back register for "die letzten fünf Jahre" (the last five years).
- Art. 15 (interim scope) includes "g. Sport- und Freizeitgeräte" (sports and leisure equipment).
- **The VREG contains no registration duty.** No revised VREG in force was found.

**The advance recycling fee is voluntary.** BAFU (https://www.bafu.admin.ch/de/elektrische-und-elektronische-geraete, 14.07.2025): "Aufgrund freiwilliger Branchenlösungen ist im Kaufpreis aller VREG-Geräte ein vorgezogener Recyclingbeitrag enthalten." (Under voluntary industry schemes, an advance recycling fee is included in the price of all VREG devices.)

**SENS eRecycling tariff 2026, valid 1.1.2026, excl. VAT.** Source: https://erecycling-prod.mironet.ch/dam/jcr:835a36f5-3200-469d-b891-5b5b8263dff4/260101_1_SENS-eRecycling-EN-tariff-and-appliance-list-2026_EN.2025-11-19-08-30-08.pdf
- "100090 < 0.250 kg CHF 0.19"; "100100 ≥ 0.250 kg to < 5 kg CHF 0.68".
- The sports and leisure category lists "GPS trackers".
- "Batteries are taken into consideration in the ARC tariff for a sales unit. Loose batteries must be settled directly with Inobat."
- "In principle, the producer or importer pays the ARC to SENS as the initial distributor." "The declaration is always due in the following month."
- Swico's 2026 amounts are **UNVERIFIED**.

**ChemRRV Annex 2.15, batteries (Stand 16.07.2026).** Source: https://fedlex.data.admin.ch/filestore/fedlex.data.admin.ch/eli/cc/2005/478/20260716/de/html/fedlex-data-admin-ch-eli-cc-2005-478-20260716-de-html-1.html
- Ziff. 4.1: collection marking on the battery, and capacity marking for rechargeable portable batteries.
- Ziff. 6.1(1)(b): "Herstellerinnen von Fahrzeugen oder Geräten, die Batterien enthalten" (makers of vehicles or devices containing batteries) pay a "vorgezogene Entsorgungsgebühr" (advance disposal fee) to the BAFU-mandated organisation (INOBAT). Under Ziff. 6.1(2) this lapses where third parties have taken over the duty.
- Ziff. 6.2: "mindestens 0,1 und höchstens 7 Franken je Kilogramm …, mindestens aber 0,03 Franken pro Batterie" (CHF 0.10–7 per kg, but at least CHF 0.03 per battery).
- Ziff. 6.3(1): "Die Meldung erfolgt monatlich" (reporting is monthly).
- Ziff. 6.6bis: refund on export.

**INOBAT tariff from 1 Jan 2026.** Source: https://www.inobat.ch/jwa/vfs/web/inobat.ch/media/recyclingpartner/hersteller-importeure/gebuehren-beitraege/Geb%C3%BChrentarif%20alle%20Batterien_01%2001%202026_DE.pdf
- Item 62000, Li-ion including packs: 1–24 g CHF 0.05; 25–49 g CHF 0.05; 50–74 g CHF 0.10.
- When declared via SENS or Swico, the fee "wird automatisch die VEG an die INOBAT bezahlt" (is passed on to INOBAT automatically). Line "70005 E+E-Geräte (Lithium-Ionen-Akkumulatoren) 1.60" CHF/kg.

**Pending reform, not in force.** The "Verordnungspaket Umwelt Herbst 2026" consultation (22.12.2025–12.04.2026; canton of Schwyz response: https://www.sz.ch/public/upload/assets/91971/Vernehmlassung_Verordnungspaket%20Umwelt%20Herbst%202026.pdf?fp=1) proposes VVEA Art. 6a–6h. Swico's response (secondary; https://www.swico.ch/media/filer_public/00/ab/00abdd4a-078e-42e1-80e5-d11c6f1dc6ad/swico_vl_antwort_verordnungspaekt_herbst_2026_branchenanerkennung_definitiv.pdf) describes these as rules on recognising industry organisations and on contributions by non-members. The VVEA Stand 01.08.2026 does not yet contain them.

---

## 3. Italy

### 3.1 SRD use of 869.40–869.65 MHz

**Codice delle comunicazioni elettroniche** (D.Lgs. 259/2003). D.Lgs. 207/2021 replaced only arts 1–98, so **art. 105 keeps its number**. The brief guessed art. 99. Source: D.Lgs. 207/2021 art. 1, "al Titolo I e al Titolo II, gli articoli da 1 a 98 sono sostituiti dai seguenti", via the regional mirror https://regione.lazio.it/sites/default/files/documentazione/2025/D.lgs_.%20n.%20207.2021%20modifica%20Cod.%20Com.%20259.2003%20in%20attuaz.%20direttiva%20UE%202018.1972.pdf

**Art. 105, "Libero uso"** (https://www.normattiva.it/uri-res/N2Ls?urn:nir:stato:decreto.legislativo:2003-08-01;259~art105):
- c.1: "Sono di libero uso le apparecchiature che impiegano frequenze di tipo collettivo, senza alcuna protezione, per collegamenti a brevissima distanza con apparati a corto raggio, compresi quelli rispondenti alla raccomandazione CEPT/ERC/REC 70-03, tra le quali rientrano in particolare: … o) apparati non destinati ad impieghi specifici".
- c.2(b): "gli apparati radioelettrici solo riceventi" (receive-only radio apparatus).
- c.3: "Le bande di frequenze e le caratteristiche tecniche delle apparecchiature sono definite a norma del piano nazionale di ripartizione delle frequenze."
- Art. 99 c.5: "Sono in ogni caso libere le attività di cui all'articolo 105".
- The text sets no registration or declaration duty for libero-uso equipment.

**Art. 104** (https://www.normattiva.it/uri-res/N2Ls?urn:nir:stato:decreto.legislativo:2003-08-01;259~art104) requires a general authorisation for some low-power cases, "senza alcuna protezione, mediante dispositivi di debole potenza". These include:
- "2.4) apparecchiature per collegamenti riguardanti la sicurezza della vita umana in mare, o comunque l'emergenza, fra piccole imbarcazioni e stazioni collocate presso sedi di organizzazioni nautiche"
- "2.5) apparecchiature in ausilio alle attività sportive ed agonistiche"
- "2.8-bis) installazione o esercizio di apparati concentratori in tecnologie LPWAN rispondenti alla raccomandazione … CEPT/ERC/REC 70-03 … ((A tal fine il Ministero, con proprio decreto, adottato di concerto con il Ministero della difesa definisce apposite linee guida entro il 30 giugno 2024.))"

**Neutral note.** Points 2.4 (sea-safety or emergency links between small boats and stations at nautical organisations) and 2.5 (equipment supporting sports activities) describe this product's use case closely. They sit alongside PNRF note 110B. No source was found that reconciles 2.4/2.5 with 110B for the 869 MHz band (**UNVERIFIED** which regime MIMIT applies to a kite-school shore station).

**PNRF.**
- DM 31 August 2022, GU SO n.35 of 13.09.2022. MIMIT page, modified 13 July 2026: https://www.mimit.gov.it/it/digitale/gestione-spettro-radio/piano-nazionale-ripartizione-frequenze
- Tabella B, 862–876 MHz, lists notes "110 110A 110B 110C 110D 110E 110F 111 112B": https://www.mimit.gov.it/images/stories/digitale/03-Tabella_B.docx.pdf
- **Note 110B** (I fetched it myself from https://www.mimit.gov.it/images/stories/digitale/05-Note.pdf): "In accordo con la decisione della Commissione Europea 2006/771/CE e successive modifiche le bande di frequenze 862-863 MHz, 863,0-865,0 MHz, 865,0-868,0 MHz, 868,0-868,6 MHz, 868,7-869,2 MHz, 869,40-869,65 MHz e 869,7-870,0 MHz … possono essere impiegate ad uso collettivo da apparati a corto raggio destinati ad impieghi non specifici, aventi le caratteristiche tecniche della raccomandazione della CEPT ERC/REC 70-03 (Annesso 1). … Tali applicazioni rientrano nel regime di "libero uso" ai sensi dell'art. 105, comma 1, lettera o)".
- **Note 110F** (same PDF): "Le bande di frequenze 865,0-868,0 MHz, 868,0-868,6 MHz e 869,40-869,65 MHz possono essere impiegate … da apparati a corto raggio destinati ad impieghi non specifici per sistemi LPWAN … Tali applicazioni rientrano nel regime di 'autorizzazione generale' ai sensi dell'art. 104, comma 1, lettera c. numero 2.8-bis) … Nel caso di sistemi LPWAN utilizzati, in tutto o in parte, per traffico svolto per conto terzi è propedeuticamente richiesto il conseguimento dell'autorizzazione generale quale operatore di rete o servizi ai sensi dell'art.11".
- **Neutral implications:**
  - The same band carries two regimes: libero uso for generic SRD (110B) and general authorisation for LPWAN concentrators (110F / art. 104 2.8-bis).
  - Art. 105 c.2(b) frees receive-only apparatus.
  - The shore station transmits SEEN frames at 14 dBm (spec §5). Whether it counts as an "LPWAN concentratore" is **UNVERIFIED**.
  - Whether the MIMIT/Difesa LPWAN guidelines decree (due 30 June 2024) has been adopted is **UNVERIFIED**.

### 3.2 Trials and experiments with non-CE equipment

**Codice art. 123, "Sperimentazione".** In force since 16-9-2003, unamended. I fetched it myself: https://www.normattiva.it/uri-res/N2Ls?urn:nir:stato:decreto.legislativo:2003-08-01;259~art123
- "È consentita la sperimentazione di sistemi e di apparecchiature di radiocomunicazione, previa autorizzazione temporanea, che consegue alla presentazione di apposita dichiarazione. L'autorizzazione temporanea ha validità massima di centottanta giorni, rinnovabile previa presentazione di ulteriore dichiarazione al Ministero da effettuare sessanta giorni prima della scadenza, il quale si riserva di valutare le motivazioni addotte, anche sulla base dei risultati conseguiti, entro quarantacinque giorni da tale presentazione."
- The text says nothing about third-party users or about CE status.

**Codice art. 12** (new; formerly art. 39 of the 2003 Codice) covers experiments with networks or services. Source is secondary (Brocardi, as amended by D.Lgs. 48/2024): https://brocardi.it/codice-delle-comunicazioni-elettroniche/titolo-i/capo-ii/art12.html
- Prior "segnalazione" (allegato 13).
- Duration "non superiore a sei mesi".
- Users "non può superare le tremila unità".
- "l'obbligo di comunicare all'utente la natura sperimentale del servizio".
- This is a networks-and-services regime, separate from art. 123.

**Fees: Allegato 25, art. 39 "Sperimentazione".** Source: MASE copy of the Codice, https://www.mase.gov.it/sites/default/files/D.Lgs_._1-8-2003_n._259.pdf
- Application: "euro 250,00 ove trattasi di attivita' soggetta ad autorizzazione generale; b) euro 600,00 ove trattasi di attivita' soggetta ad autorizzazione generale con concessione del diritto d'uso delle frequenze".
- Supervision: "a euro 150,00 … b) a euro 350,00".
- c.8: "Rientrano nella sperimentazione le prove di radiopropagazione o per ricerche ed esperienze radioelettriche".
- Whether these amounts are current is **UNVERIFIED**; the PDF still names the "Ministero delle comunicazioni".
- No MIMIT page, form or office specific to art. 123 was found (**UNVERIFIED**).

**MIMIT temporary authorisations for private use under one year.** Source: https://www.mimit.gov.it/it/comunicazioni/servizi-alle-imprese/autorizzazioni-temporanee-uso-frequenze
- "Autorizzazione generale temporanea per l'impiego di bande collettive con utilizzo di apparati di debole potenza e/o a corto raggio … ERC/REC 70-03". Technical evaluation is by DGTEL-ISCTI Div. VII; Div. VIII issues the authorisation.
- "è dovuto il pagamento di diritti amministrativi e/o contributi". No amounts are given.
- Form: `RICHIESTA_USO_TEMPORANEO_SRD_BANDA_COLLETTIVA_RADIOMICROFONI_E_DECT_2025.docx`.
- "L'uso delle frequenze senza autorizzazione è sanzionato ai sensi dell'art. 102".

**D.Lgs. 128/2016 (Italy's RED transposition), art. 9 c.2** (https://www.normattiva.it/uri-res/N2Ls?urn:nir:stato:decreto.legislativo:2016-06-22;128~art9): "In occasione di fiere, esposizioni ed eventi simili, è ammessa l'esposizione di apparecchiature radio che non rispettano il presente decreto, purché un'indicazione visibile segnali chiaramente che tali apparecchiature non possono essere messe a disposizione sul mercato o messe in servizio … La dimostrazione … può avvenire solo a condizione che siano state adottate misure adeguate … per evitare interferenze dannose…"
- Art. 1 c.2 excludes "le apparecchiature elencate nell'allegato I". The Italian Annex I text is **UNVERIFIED**; presumably it mirrors RED Annex I, including item 4.
- No separate article on test equipment.

### 3.3 Market surveillance

**MIMIT is the authority.** Page modified 24 Sept 2026: https://www.mimit.gov.it/it/comunicazioni/radio/apparati-radio/sorveglianza-sul-mercato
- "Unità organizzativa: Divisione VI - Controllo emissioni radioelettriche. Autorità di sorveglianza sugli apparati radio"
- "Direzione generale per il digitale e le telecomunicazioni- Istituto superiore delle comunicazioni e delle tecnologie dell'informazione, con compiti di coordinamento e direzione; Ispettorati territoriali, che svolgono funzioni di accertamento e controllo nonché di autorità sanzionatoria"
- It works "in collaborazione con la Polizia postale e delle comunicazioni".
- DM 101/2017 was last amended by DM 21 July 2026 n. 161. Its content is **UNVERIFIED**.

**D.Lgs. 128/2016 art. 39** (URN ~art39):
- c.1: "Il Ministero è l'autorità di sorveglianza del mercato ed effettua tale attività anche in collaborazione con gli organi di Polizia di cui all'articolo 1, commi 13 e 15, della legge 31 luglio 1997, n. 249". That law is the AGCOM statute, but art. 39 gives AGCOM no surveillance role of its own.
- c.7: the economic operator pays test, storage and transport costs when non-conformity is found.

**Sanctions, art. 46** (URN ~art46; in force from 11-7-2024):
- c.1: making available equipment that fails art. 3 or lacks conformity assessment: "da euro 5.292 a euro 31.755 e … da euro 26 a euro 158 per ciascuna apparecchiatura … non può superare … euro 132.316".
- c.2: formal non-conformities, €1,322–15,877 plus €13–78 per unit.
- c.8: advertising non-compliant equipment, €3,308–19,847.
- c.9: "Chiunque utilizza apparecchiature … non le utilizza per i fini previsti dal fabbricante o apporta per uso personale modifiche …" carries €331–1,984. This is relevant to reflashing (§6).
- c.10: "Le apparecchiature radio messe a disposizione del mercato o in esercizio che presentano … non conformità … sono assoggettate al sequestro amministrativo". Seizure reaches equipment in use, not only equipment on sale.
- c.13: amounts are revalued every five years by the ISTAT index. Whether a revaluation decree exists is **UNVERIFIED**.

**Not researched:** Italian RED campaigns, ADCO RED participation and ICSMS practice (**UNVERIFIED**).

### 3.4 WEEE: Registro AEE (D.Lgs. 49/2014)

**Producer definition.** Art. 4(1)(g)(4) (https://www.normattiva.it/uri-res/N2Ls?urn:nir:stato:decreto.legislativo:2014-03-14;49~art4) includes anyone who "è stabilita in un altro Stato membro dell'Unione europea o in un paese terzo e vende sul mercato nazionale AEE mediante tecniche di comunicazione a distanza direttamente a nuclei domestici o a utilizzatori diversi dai nuclei domestici". The same text appears on https://www.registroaee.it/. Art. 4 shows "in vigore dal 24-1-2026"; what that amendment changed is **UNVERIFIED**.

**Registration, art. 29:**
- c.2: "Sono tenuti ad iscriversi al Registro nazionale, i produttori prima che inizino ad operare nel territorio italiano".
- c.4: the producer "può immettere sul mercato dette apparecchiature solo a seguito di iscrizione presso la Camera di commercio di competenza … nonché il sistema attraverso il quale intende adempiere agli obblighi di finanziamento".
- c.5: registration is online only, "dal produttore o dal rappresentante autorizzato ai sensi dell'articolo 30".

**Authorised representative, art. 30 (in force 26-5-2019):**
- c.1: "Il produttore avente sede legale in un altro Stato membro dell'Unione europea **può** … designare con mandato scritto un rappresentante autorizzato…"
- c.2: Italian producers selling in other Member States "deve designare … un rappresentante autorizzato presso quello Stato".
- The text does not address third-country producers, so a Swiss seller is not covered. No quote was found making appointment mandatory for them (**UNVERIFIED**).
- The RENAP manual mentions a "produttore estero" / "rappresentante nazionale" route, not verified in detail.

**Compliance scheme.** Art. 10 c.1: "I produttori che non adempiono ai propri obblighi mediante un sistema individuale devono aderire a un sistema collettivo."

**Fees.** Camera di Commercio di Bologna (https://www.bo.camcom.gov.it/it/node/2107): "Imposta di bollo: € 16,00 … Diritti di segreteria: € 30,00 … Tassa di concessione governativa: € 168,00". Changes cost €16 + €30. Collective-scheme membership fees were not researched (**UNVERIFIED**).

**Sanctions, art. 38 (in force 8-10-2025):** (g) placing EEE on the market without registration, "da euro 30.000 ad euro 100.000"; (h) missing or incorrect communications, €2,000–20,000.

### 3.5 Batteries

**EU Batteries Regulation (EU) 2023/1542** (https://eur-lex.europa.eu/legal-content/EN/TXT/HTML/?uri=CELEX:32023R1542):
- Art. 96: "Chapter VIII shall apply from 18 August 2025."
- Portable battery: "a battery that is sealed, weighs 5 kg or less, is not designed specifically for industrial use…"
- Producer, art. 3(1)(47)(d): includes anyone who "sells batteries, including those incorporated in appliances … by means of distance contracts directly to end-users … in a Member State, and is established in another Member State or in a third country".
- Art. 55(2): register "in each Member State where they make a battery available on the market for the first time".
- Art. 56(3): "A producer as defined in Article 3, point (47)(d) shall appoint an authorised representative for extended producer responsibility in each Member State in which it sells batteries."
- **Art. 11, user-removable portable batteries, "shall apply from 18 February 2027".**
  - The 11(2)(a) derogation covers "appliances specifically designed to operate primarily in an environment that is regularly subject to splashing water, water streams or water immersion, and that are intended to be washable or rinseable … only … where … required to ensure the safety of the user and the appliance".
  - This date falls before the planned sales.

**Italian implementation: D.Lgs. 10 febbraio 2026, n. 29**, in force 7-3-2026 per Normattiva.
- Art. 20 (https://www.normattiva.it/uri-res/N2Ls?urn:nir:stato:decreto.legislativo:2026-02-10;29~art20):
  - A new "Registro dei produttori di batterie", part of RENAP, "sostituisce" the D.Lgs. 188/2008 register.
  - c.4: producers, "compreso quelle incorporate in apparecchi", "sono obbligati ad iscriversi … presso la Camera di commercio di competenza".
  - c.9: registration requires "la conferma della avvenuta adesione al sistema collettivo indicato".
  - c.10: apply "entro sessanta giorni dalla comunicazione di apertura delle iscrizioni … ovvero prima di immettere i prodotti sul mercato".
- Art. 25 c.4: the 47(d) distance seller "**deve designare** con mandato scritto … un rappresentante autorizzato per la responsabilità estesa del produttore". The battery decree says "deve" (must); the WEEE decree says "può" (may).
- Art. 35 c.4: the 188/2008 register "rimane attivo fino alla completa implementazione del Registro dei produttori di cui all'articolo 20".
- Art. 34 c.5(b): placing batteries on the market without registration costs €36,000–120,000.
- **CDCNPA is the coordination centre**, not a compliance scheme. Arts 22 and 35(2) set up the "Centro di coordinamento batterie", and collective systems (art. 27) must join it. Names of collective systems are **UNVERIFIED**.

**Practice in late 2026.**
- RENAP (https://www.renap.gov.it/it/registro-pile-e-accumulatori) and Camera di Commercio Riviere di Liguria (modified 29 Sep 2026; https://www.rivlig.camcom.gov.it/print/pdf/node/5023) still describe the 188/2008 route, with a 31 March annual communication.
- Legacy fees (Camera di Commercio Ferrara-Ravenna, https://www.fe.camcom.it/print/pdf/node/812): "tassa di concessione governativa pari a 168 € … imposta di bollo pari a 16,00 €".
- Whether the art. 20 "apertura delle iscrizioni" notice has been published is **UNVERIFIED**.

---
## 4. Facts by phase and by manufacturer entity

This section rearranges facts from §1–§3. It adds no new sources and makes no recommendation. "Gap" means no source found resolves the point.

### 4.1 Phase A: bench R&D (early 2027, about 5 boards, the developer only)

| | Switzerland | Italy / EU |
|---|---|---|
| Market law | **FAV Art. 25(1)(i)** exempts "massgefertigte Erprobungsmodule, die von Fachleuten ausschliesslich in Forschungs- und Entwicklungseinrichtungen … verwendet werden" (custom-built evaluation modules used by professionals solely in R&D facilities) | **RED Annex I item 4** has the same wording. Blue Guide §2.3: own use, and "pre-production units considered still in the stage of manufacture", are not placing on the market |
| Spectrum | Licence-exempt use under RIR1008-09 / VNF Art. 8(2)(b), "unter Einhaltung der … Schnittstellen-Anforderungen" (provided the interface requirements are met). Inside a shielded absorber chamber no licence is needed (VNF Art. 8(2)(j)) | Libero uso under PNRF 110B / art. 105(1)(o). No source says whether libero uso requires CE-conforming equipment (**gap**) |
| Trial route if needed | Funkversuchskonzession (radio-trial licence), VNF Art. 31 | Sperimentazione (experimental authorisation), Codice art. 123 |

### 4.2 Phase B: developer's own field test on the water (April 2027)

| | Switzerland | Italy / EU |
|---|---|---|
| Fit with R&D exemption | FAV 25(1)(i) says "ausschliesslich in Forschungs- und Entwicklungseinrichtungen" (solely in R&D facilities); a lake is not obviously one (**gap**). FAV 25(1)(b) covers equipment "ausschliesslich zu technischen Versuchszwecken aufgrund einer … Funkkonzession" (solely for technical trials under a radio licence) | Blue Guide "own use" and "pre-production units" exclusions. RED Annex I item 4 says "solely at research and development facilities" (same **gap**) |
| Trial licence | VNF Art. 31. Needs a technical lead with an ETH/FH/HTL electrical-engineering diploma (Art. 32). BAKOM limits trials "in räumlicher und zeitlicher Hinsicht" (by area and time) | Art. 123: up to 180 days, by declaration, renewable |
| Foreign-domicile carve-out | FAV 25(1)(g) covers equipment "von Personen mit Wohnsitz oder Sitz im Ausland provisorisch erstellt und nicht länger als drei Monate betrieben" (set up provisionally by persons living or based abroad, operated for at most three months). Conditions: operation "im betreffenden Staat erlaubt ist" (is allowed in that state), and power and frequency meet BAKOM's rules. It may not be made available (25(3)). Whether an Italy-domiciled developer's Italian art. 123 authorisation would satisfy "erlaubt" (allowed) is a **gap** | — |
| Fees | CHF 48/yr licence fee plus CHF 450/yr spectrum fee. Licences of 30 days or less are pro-rated (GebV-FMG Art. 4, 16, 32). If both fees pro-rate by month, one month costs about CHF 41.50 (my arithmetic, **UNVERIFIED**). Any processing charge at CHF 210/h is **UNVERIFIED** | €250 application plus €150 supervision. The rate is €600 + €350 where a frequency right of use is involved (Allegato 25 art. 39). Whether these amounts are current is **UNVERIFIED** |

### 4.3 Phase C: pilot at one school with third-party riders (May–June 2027)

| | Switzerland | Italy / EU |
|---|---|---|
| Is lending "making available"? | FAV Art. 2(1)(f): "entgeltliche oder unentgeltliche Lieferung … zur Verwendung" (paid or free supply for use) counts | RED Art. 2(1)(9) "free of charge" counts. Blue Guide §2.2: "loan, hire, leasing and gift" |
| Closest carve-outs | FAV 25(1)(b), equipment under a trial licence. But 25(3) says such equipment "dürfen nicht auf dem Markt bereitgestellt werden" (may not be made available on the market) | Blue Guide: "transferred for testing or validating pre-production units"; "operated under controlled conditions" with "expert operators, restrictions to public contact" |
| Resolved by a source? | **No (gap)** | **No (gap)**. RED also covers putting into service: "first use … by its end-user" |
| Spectrum | RIR1008-09 licence-exempt. Shore-station SEEN transmissions fall in the same band | PNRF 110B libero uso for the tags. Possibly 110F / art. 104 2.8-bis general authorisation if the shore station counts as an LPWAN "concentratore" (gateway) (**UNVERIFIED**). Art. 104 2.4/2.5 (emergency links at nautical organisations; equipment supporting sports activities) are worded close to this use case (**gap**) |

### 4.4 Phase D: sale to riders and rental through schools

**Common to both entities:**
- **Rental.** The first rental is the placing on the market. Repeated rental is not a new placing (Blue Guide footnote 45).
- **Cybersecurity.** RED 3(3)(e) and EN 18031-2 apply until 10 Dec 2027; the CRA applies from 11 Dec 2027. Switzerland has the same 3(3)(e) scope (VFAV Annex 1 Ziff. 8). Its post-2027 position is not yet set.
- **Removable batteries.** EU Batteries Regulation Art. 11 (user-removable portable batteries) applies from 18 Feb 2027, with a derogation for equipment used in water.

| | Manufacturer domiciled in **Italy** | Manufacturer domiciled in **Switzerland** |
|---|---|---|
| EU economic operator (2019/1020 Art. 4) | The manufacturer itself, "established in the Union" | An EU-established operator is needed for Italian sales (Art. 4(5) lists RED). The MRA Ch. 7 §V 2.1 relief covers RED Art. 10(7)/12(3) marking, not Art. 4 explicitly (**UNVERIFIED** interaction) |
| Swiss market | The Swiss school or shop is an "Importeurin" (importer) under FAV Art. 2(1)(n). Under MRA Ch. 7 §V 2.1(a), an EU manufacturer's name and address suffices for marking | Swiss manufacturer: FAV applies directly |
| Italian WEEE | Producer registers with the Registro AEE before operating (art. 29): €16 + €30 + €168. Must join a collective scheme unless it runs an individual one | A third-country distance seller to Italian users is a "produttore" (art. 4(1)(g)(4)). Art. 30's representative clause ("può", may) covers only EU-based producers; the third-country route is **UNVERIFIED** |
| Italian batteries | Registers in the battery register (art. 20 D.Lgs. 29/2026; the legacy 188/2008 register stays active until then). Collective scheme | Producer under Reg. 2023/1542 Art. 3(1)(47)(d). **Must** appoint an EPR authorised representative (Art. 56(3); D.Lgs. 29/2026 art. 25 c.4 "deve designare") |
| Swiss WEEE / batteries | An importer bringing goods into Switzerland is the "Hersteller" (producer) under VREG Art. 3(c). Take-back duty (Art. 6). SENS fee is voluntary: CHF 0.19 per unit under 250 g. INOBAT VEG via SENS at CHF 1.60/kg of Li-ion | The Swiss manufacturer is the VREG producer. Same fees |

---

## 5. Test-lab costs (EU/CE scope; FCC kept separate)

**Labels.** LIST = published price list. EST = vendor or consultancy estimate. ANEC = anecdotal quote.

**Dating.** Dates are the source's own date where shown. Every figure was gathered by the costs researcher on 2026-10-06. Figures I did not see quoted verbatim are **UNVERIFIED**.

**One source, not two.** spilma.com and aestechno.com are written by the same author (Hugues Orgitello, AESTECHNO) and are counted once, as "Spilma".

### 5.1 Summary table

| Item | Range found | Currency, source date | Scope | Type, source |
|---|---|---|---|---|
| (a) EN 300 220-1/-2 at 868 MHz | 5,000–10,000 | EUR, 2026-09-05 | "RED 3.2 sub-GHz 868 MHz (EN 300 220)" | EST, Spilma |
| | 4,000–15,000 "per band" | EUR, 2026-09-05 | radio, any band | EST, Spilma |
| | 3,000–8,000 | EUR, 2026-08-03 | "radio & spectrum testing" | EST, RobotUNO |
| | 1,000 flat per frequency range | EUR net, 02/2026 | four radio tests only: RF output power, out-of-band emissions, spurious emissions, receiver spurious. Not a full EN 300 220 suite | LIST, Baudisch (DE) |
| | 5,000–12,000 for the whole CE-RED job | CNY, 2024-07-04 | total, not itemised | EST, Blue Asia (Shenzhen) |
| (b) EN 300 328 BLE | 5,000–10,000 | EUR, 2026-09-05 | "RED 3.2 BLE 2.4 GHz" | EST, Spilma |
| | 639 per test, net | EUR, undated | lab not named | marketplace listing (testxchange) |
| | 1,000 flat per standard | EUR, 02/2026 | same four-test scope as above | LIST, Baudisch |
| (c) EN 301 489-1/-3/-17 EMC | 4,000–12,000 "Residential EMC" | EUR, 2026-09-05 | emissions and immunity | EST, Spilma |
| | 1,500–10,000 | EUR, 2026-08-03 | EMC | EST, RobotUNO |
| | 1,830 | EUR, 2026-04-14 | "NB-IoT gateways and LoRa sensors (EMC testing)" | EST, JJR Lab (Guangzhou) |
| | 1,760 per day (8 h) in a full-absorber hall, 275 per extra hour; 1,400 per day for conducted tests | EUR net, 02/2026 | hire-rate basis | LIST, Baudisch |
| | 147 per hour for radiated emissions 30 MHz–6 GHz or EN 61000-4-3, 66 per hour ESD, plus 120 per hour specialist | EUR, 01.01.2026 | hire-rate basis | LIST, RS Schwarze (DE, DAkkS) |
| | EN 303 413 (GNSS receiver) and EN 301 489-19 | — | no published price found | — |
| (d) EN 62368-1 safety | 5,000–15,000 | EUR, 2026-09-05 | "LVD safety EN 62368-1" | EST, Spilma |
| | 800–3,000 | EUR, 2026-08-03 | "if the product connects to mains" | EST, RobotUNO |
| (d) battery, IEC 62133 | "Start from $8225" per cell, "$8220" per pack | USD, updated 2024-02-16 | US lab | LIST, BatterySpace |
| | "$6,000 – 10,000" | USD, undated | | EST, Epec |
| (d) battery, UN 38.3 | "$5,000 - 7,000" | USD, undated | | EST, Epec |
| (e) RF exposure (EN 62479 / EN 50663) | 350 flat, "EMF-Messungen im Labor" | EUR net, 02/2026 | lab EMF measurement | LIST, Baudisch |
| (e) SAR, if needed | 3,000–10,000 per configuration | EUR, 2026-09-05 | SAR | EST, Spilma |
| (f) EN 18031-1/-2 | 0–8,000 self-assessed (simple product) | EUR, 2026-09-05 | | EST, Spilma |
| | 15,000–40,000 at a third-party lab | EUR, 2026-09-05 | | EST, Spilma |
| | 40,000–100,000+ via a notified body | EUR, 2026-09-05 | | EST, Spilma |
| | 6,000–9,500 for a "small basic device" | USD, 2025-10-28 | EN 18031-1 | EST, Blue Asia (English page) |
| | 20,000–80,000 | EUR, 2025-03-26 | Bluetooth device, EN 18031 | EST, Blue Asia (Chinese page); conflicts with the line above, not averaged |
| (g) reduced plan for a host with a pre-certified module | 1,000 per frequency band, flat | EUR net, 02/2026 | the four radio tests listed under (a) | LIST, Baudisch |
| | about 3,000 per day | EUR | WLAN module integration, DE/US/CA | ANEC, **UNVERIFIED** (mikrocontroller.net returned 403) |
| (h) notified-body EU-type examination | 3,000–8,000 "Notified Body/TCB fees" | EUR, 2026-09-05 | | EST, Spilma |
| | "Examine technical file – 700 to 2000 EUR" | EUR, 2026-09-22 | generic NB review, not RED-specific | EST, ComplianceGate |
| | 1,500–5,000 NB audit fee | EUR, 2025-10-28 | in the EN 18031 context | EST, Blue Asia |
| | Module B "€8,000–18,000" or "€8,000–25,000" | EUR | | **UNVERIFIED** (search summary only) |

### 5.2 Published German price lists (the only list prices found)

**Baudisch Electronic GmbH, Wäschenbeuren.** "PREISLISTE EMV-LABOR STAND 02 | 2026": https://www.baudisch-electronic.de/preisliste-emv-baudisch-electronic-gmbh/
- "EMV-LOHN-PRÜFUNG IN VOLLABSORBERHALLE 1.760,- € Tagespauschale (max. 8 Std.)" (contract EMC testing in a full-absorber hall, 1,760 € day rate, up to 8 hours). Each further hour costs "275,- €".
- "FUNKPRÜFUNG NACH RED 1.000,- € pauschal" (radio testing to RED, 1,000 € flat). The flat fee covers four tests:
  - "RF Output Power";
  - "unwanted emissions in the out of band domain";
  - "unwanted emissions in the spurious domain";
  - "Receiver spurious emissions".
- It applies "an einem Prüfling … für einen Frequenzbereich / Übertragungsstandard" (on one test sample … for one frequency range or transmission standard).
- "EMF-MESSUNGEN IM LABOR 350,- €" (EMF measurements in the lab, 350 €).
- Reports cost 100, 250 or 500 €. A DoC template costs 150 €. All prices "zzgl. 19 % MwSt." (plus 19% VAT).

**RS Schwarze Industrieelektronik GmbH (DAkkS-accredited).** "Datum: 01.01.2026 Revision 0.5": https://www.rs-schwarze.de/_hilfsartikel/download/?file=preisliste_emv_2026_rev0.5.pdf
- 147 € per hour for radiated emissions (30 MHz–6 GHz) or radiated immunity.
- 66 € per hour for ESD.
- 120 € per hour for the EMC specialist.
- Reports from 185 €. Late cancellation costs "1.750 € / Tag" (per day).

### 5.3 What "reduced test plan" means in guidance (§1.2)

- **ETSI EG 203 367.**
  - Re-assess Art. 3.2 when conditions "deviate from the assessment conditions": a different host, a different antenna, or installation instructions not followed.
  - "An assessment needs not necessarily lead to testing."
  - With more than one transmitter operating at once, re-assess spurious emissions and intermodulation.
  - EMC for the non-radio function is still needed.
- **Radiocrafts** adds battery and enclosure safety, ESD, and conducted spurious emissions on the DC cable.

**Neutral note.** The tag differs from the RAK4630 certificate in TX power (22 vs 13.26 dBm) and antenna (vs the 3.0 dBi rod). So the deviation conditions in EG 203 367 §6.1 are met for LoRa. BLE (6.26 dBm, 2.23 dBi internal antenna) deviates only if the tag's BLE antenna and power differ from those, which was not examined.

### 5.4 RF exposure arithmetic (facts and my inference)

- **IEC 62479:2010** (iTeh sample: https://cdn.standards.iteh.ai/samples/15198/dc6692ba4f514bd1875b78839d172e96/IEC-62479-2010.pdf):
  - available power is "averaged over a time interval equal to the averaging time";
  - "Time average shall be taken during continuous or maximum duty cycle transmission at maximum power to the extent possible for a given technology."
  - Annex B gives alternative P_max′ values for devices "operated close to a person's body".
- **P_max = "20 mW… for the general public exposure"** (Verkotan, 2022-04-12): https://verkotan.com/2022/when-to-show-rf-exposure-compliance-with-calculations/
- **Arithmetic:** 22 dBm ≈ 158 mW conducted. At 10 % duty cycle that averages to 15.8 mW.
- **Precedent.** HUAK report HK2010142887-2EH (Dragino, 2020-10-29) passed EN 62479/EN 50663 at "20.00mW(13.01dBm)".
- **Inference (UNVERIFIED).** The ICNIRP/1999/519/EC averaging time below 10 GHz is commonly 6 minutes; that value was not fetched here.
  - The tag spec enforces 10 % "over a rolling hour" (spec §5). A 6-minute window can therefore hold more than 10 % airtime.
  - Whether the 20 mW exclusion holds then depends on burst behaviour within 6 minutes.
- **Data point:** Seeed's T1000-E test documents list EN 50566 and EN 62209-2 (SAR), not EN 62479 (§6.1).

### 5.5 Labs near Lake Como and pre-compliance

**Swiss labs (no published prices found):**
- Eurofins Electrosuisse Product Testing AG, Fehraltorf. Its NB number 1258 is **UNVERIFIED**.
- Montena EMC, Rossens (**UNVERIFIED**).
- EMC-Testcenter AG, Regensdorf (**UNVERIFIED**).

**Italian labs.** IMQ, TÜV Italia, TÜV Rheinland Italia and Nemko Italy appear only in announcements of new chambers, with no prices. ISCOM as an RED NB is **UNVERIFIED**.

**Austria.** Seibersdorf publishes no EMC price list.

**China.** BACL Shenzhen tested the RAK4630. HUAK, JJR and Blue Asia figures are above.

**University and public chambers (no published rates):**
- OST ESA (CH): shielding cabin, "GTEM cell… calibrated up to 6 GHz", pre-compliance service.
- FHNW (CH): 3×3 m Faraday cage, near-field scanner.
- PoliMi EMCLab: in **Milan** (Building 7, Piazza Leonardo da Vinci 32), not the Como campus. "a semi-anechoic chamber", pre-compliance consultancy.
- SUPSI: no EMC lab found.
- ZHAW antenna chamber and the UniFi tariff: **UNVERIFIED**.

**Commercial chamber time:**
- Baudisch 1,760 €/day; RS Schwarze 147 + 120 €/h.
- RobotUNO: "A single day in an accredited anechoic chamber runs somewhere around €2,000 – €4,000" (EST, 2026-08-03).
- SAMD Solutions (emc-labs.de) advertises "EMV-Halle mieten" (EMC hall for hire), no price.

**Instruments (EUR):**
- Tekbox TBPS01 near-field probe set: €218.00 net / €259.42 incl. VAT (Batronix).
- Rigol DSA815-TG (to 1.5 GHz): €861.52 excl. VAT. Its DSA800-EMI option is free "until December 31st 2026".
- Siglent SSA3021X (to 2.1 GHz): "€1,299.00 (excl. VAT)", plus €389 for the EMI kit.
- tinySA Ultra: "US$119 + shipping… or $129.95 from R&L" (rtl-sdr.com, about Dec 2022).
- Langer probes and Rigol RSA3015N: not verified.

**Excluded as misleading:**
- UniFe "€1,100/day" is for an acoustic chamber.
- VDE PM103 lists mark fees, not test prices.
- Hacker News "€6K" (2024-07-01) was for a non-radio dev board, so it covers EMC/LVD only. The same thread cites a Chinese lab at "$300" and Poland at "€2,000-€3,000".

**Not searched:** Schaffner, CSA Group CH, Emitec, Phoenix Testlab, IBL-Lab, 7layers/BV, EMV Testhaus, Beta Lab, Würth, TÜV Austria, CTTL, Waltek, Anbotek, Morlab, LCS, CSI-Cert, Laboratorio Elettrofisico, Intertek Italy, Element Italy.

### 5.6 When a notified body is needed (facts)

- RED Art. 17(3)–(4): Module A is available for Art. 3(2)/3(3) only if harmonised standards cited in the OJ are applied in full.
- The EN 18031 restrictions (§1.3) remove presumption if the user may skip setting a password (clauses 6.2.5.1/6.2.5.2).
- The Commission's EN 18031 guidance (hosted at https://digital.gob.es/content/dam/portal-mtdfp/avance-digital/telecomunicacion-e-infraestructuras-digitales/areas_interes/equipos-telecomunicacion/documents/Guia-aplicacion-EN-18031.pdf) states: "Self-assessment is allowed only if the relevant harmonised standards… is applied… and is not affected by the restrictions".
- For Art. 3.1(a)/(b), Module A always remains available (RED Guide 2018, pp. 23–24).

### 5.7 FCC/US figures (not applicable to CE; kept for comparison)

| Figure | Source | Date | Type |
|---|---|---|---|
| Pre-certified module integration "$3,000 – $10,000"; host testing "$1,500 – $3,000" | https://markready.io/learn/fcc-certification-cost | 2026-04-18 | EST |
| "FCC Part 15B Class B SDoC only $1,500 – $3,500"; CE EN 55032+EN 55035 at a US lab "$3,000 – $6,000" | https://www.celectronics.com/Resources/EMC-Testing-Cost-Guide | undated | EST |
| FCC Part 15 "$4,000"; ISED "$3,000"; "CE Testing & Certification (RED)" $2,800; package "FCC/ISED/CE for $12,200" | https://news.sparkfun.com/3124 | 2019-12-03 | ANEC (older than the 2023 cut-off) |
| "three thousand to eight thousand dollars" with pre-certified modules | https://predictabledesigns.com/certification-costs-what-it-really-takes/ | 2026-01-17 | EST |

---

## 6. Alternative: a CE-marked finished tracker running own firmware

### 6.1 Candidate devices and what their CE documents say

The device researcher fetched these documents on 2026-10-06. I checked the RAK4630 certificate and the WisMesh Tag statement myself.

**Specs from secondary sources.** Some specs (prices, IP ratings, chipsets) come from retailers, cnx-software or meshtastic.org.

| Device | MCU / LoRa / GNSS | Battery, IP, price | CE document found | LoRa band / power on the document | Standards listed | Notified body |
|---|---|---|---|---|---|---|
| RAK WisMesh Tag | nRF52840 / SX1262 / AT6558R | 1000 mAh, IP66, $39 | KST "Technical Compliance Statement" KST250428R002Q01, 2025-07-07. **Holder "MOKO TECHNOLOGY Ltd", product "LoRaWAN Card Tracker", models "LW010-CT, LW010-R", trade name "MOKO SMART"** (verified). "does not imply an assessment of the whole production". That the Tag is an OEM MOKO LW010 is **UNVERIFIED** | none stated | EN IEC 62368-1:2020+A11:2020; EN 50663:2017, EN 62479:2010; EN 301 489-1 V2.2.3, -3 V2.3.2, -17 V3.3.1; EN 300 328 V2.2.2; EN 303 413 V1.2.1; EN 300 220-1 V3.1.1, -2 V3.2.1 | no |
| RAK WisMesh Pocket V3 (RAK10727) | nRF52840 (runs RAK4631 firmware) / SX1262 | 3200 mAh | KST attestation KST260525R001Q01, 2026-07-20, holder Shenzhen RAKwireless. "This Attestation does not replace the regulatory EU Declaration of Conformity (DoC) and does not allow for CE marking." | none | as the Tag, plus EN 301 489-19 | no |
| RAK4630/4631 module | nRF52840 + SX1262 | n/a | BACL EU-type examination certificate B2011135 | **869.525 MHz listed; "LoRa: 13.26 dBm"; 3.0 dBi rod** | §1.2 | **yes, NB 1313** |
| Seeed SenseCAP T1000-E | nRF52840 / **LR1110, not SX1262** / AG3335 | 700 mAh, IP65, $39.90 | Seeed DoC (Sept 2024) plus BALUN BL-SZ2471155D01 (2024-08-27) | none | EN 300 220-1/-2; EN 300 328; EN 303 413; "Draft ETSI EN 301 489-17 V3.2.6"; EN 50566; EN 62209-2 | no |
| Seeed Wio Tracker L1 / Pro / Lite | nRF52840 / Wio-SX1262 / L76K | 2000 mAh (L1, Pro) | Seeed DoC 2026-01-21 plus BALUN BL-SZ2560703D01 (2025-08-15) | none | EN 300 220-1/-2; EN 300 328; EN 303 413; EN 301 489-1/-3/-17 V3.3.1/-19; EN 50566+A1:2023 | no |
| LilyGO T-Echo | nRF52840 / SX1262 / L76K | 850 mAh, $44.61 | BACL "Attestation of Conformity" SZ1220803-35313E-RF, 2022-11-18 | none | EN 300 220-1 V3.1.1/-2 V3.2.1; EN 300 328; EN 303 413; EN 301 489-1/-3/-17/-19; EN IEC 62311 | no |
| Elecrow ThinkNode M1 | nRF52840 / SX1262 | 1200 mAh, $53.90 | CTB Verification CTB25072304403, 2025-08-28 | **EN 300 220 report: band "863-870MHz", tested only at 868.00 MHz, ERP 12.610 dBm against a 14 dBm limit; "Software Version: V1.0"** | EN 300 220-1/-2; EN 300 328; EN 301 489-1/-3; EN IEC 62368-1:2024; no EN 303 413 despite having GPS | no |
| Elecrow ThinkNode M3 | nRF52840 / **LR1110** | 770 mAh, IP66, $39.90 | download returned HTML | — | — | — |
| Heltec T114 / MeshPocket / Mesh Node T1 | nRF52840 / SX1262 | various | **no CE document or claim found** | — | — | — |
| Muzi Works R1 Neo | nRF52840 / SX1262 | 1500 mAh, $89 | **no CE claim** ("Designed and assembled in USA") | — | — | — |
| Station G2 | **ESP32-S3** / SX1262 + PA | — | none found | — | — | — |

**Document URLs:**
- WisMesh Tag: https://downloads.rakwireless.com/Meshtastic/Certifications/WisMesh_Tag/WisMesh_Tag_CE_Certification.pdf
- Pocket V3: https://downloads.rakwireless.com/LoRa/RAK10727/Certification/RAK10727_CE_Certification.pdf
- T1000-E: https://files.seeedstudio.com/Seeed_Certificate/documents_certificate/114993369-EUDOC.pdf (and -CE.pdf)
- Wio Tracker L1 Pro: https://files.seeedstudio.com/Seeed_Certificate/documents_certificate/114993649-EUDOC.pdf
- T-Echo: https://cdn.shopify.com/s/files/1/0617/7190/7253/files/T-ECHO_CE.pdf
- ThinkNode M1: https://www.elecrow.com/download/product/CIL12901M/CE_Report.zip

**Facts that cut across the table:**
- **No band and power at the tag's operating point.** No finished-device document states 869.40–869.65 MHz, or any power near 27 dBm ERP. Under RED Art. 10(8) band and power belong in the instructions, not the DoC: "(a) frequency band(s) in which the radio equipment operates; (b) maximum radio-frequency power transmitted". So their absence from DoCs is expected. The manuals checked (Elecrow) leave power to the user.
  - ThinkNode M3 manual: "Set 'Transmit Power' to a maximum of 22" (https://www.elecrow.com/download/product/ILO13903D/ThinkNode_M3_User_Manual.pdf).
- **The firmware's own default.** Meshtastic's EU_868 profile is "869.4 - 869.65 MHz … 10% … 27 dBm". On TX power: "If zero, then use default max legal continuous power" (https://meshtastic.org/docs/configuration/radio/lora/).
- **No firmware named.** No DoC names a firmware. The RED Guide 2018 says: "If the radio equipment has software … that can affect its compliance … and the manufacturer intends and offers the possibility to the user to freely change it or modify it, then the software shall be named in the DoC."
- **No EN 18031.** None of the documents lists EN 18031 or Art. 3(3)(e), including those dated after 1 Aug 2025 (Wio Tracker L1 2026-01-21; Pocket V3 2026-07-20).
- **Lab statements are not DoCs.** CTB (ThinkNode M1): "The CE markings … can be affixed on product after manufacturer carry out all stipulation activities … as well as the conformity declaration."

### 6.2 Reflashing: when does the reflasher become the manufacturer?

**Blue Guide 2022 §2.1, repairs and modifications** (verified):
- "A product, which has been subject to important changes or overhaul after it has been put into service must be considered as a new product if:
  - i) its original performance, purpose or type is modified, without this being foreseen in the initial risk assessment;
  - ii) the nature of the hazard has changed or the level of risk has increased in relation to the relevant Union harmonisation legislation; and
  - iii) the product is made available (or put into service if the applicable legislation also covers putting into service within its scope)."
- "In any case, a modified product sold under the name or trademark of a natural or legal person different from the original manufacturer, should be considered as new and subject to Union harmonisation legislation. The person who carries out important changes to the product carries the responsibility for verifying whether or not it should be considered as a new product… If the product is to be considered as new, this person becomes the manufacturer with the corresponding obligations."
- "It is not necessary to repeat tests and produce new documentation in relation to aspects not impacted by the modification. It is up to the natural or legal person who carries out changes … to demonstrate that not all elements of the technical documentation need to be updated."
- Software: "Software updates or repairs could be assimilated to maintenance operations provided that they do not modify a product already placed on the market in such a way that compliance with the applicable requirements may be affected. As is the case for physical repairs or modifications, a product should be considered as substantially modified by a software change where:
  - i) the software update modifies the original intended functions, type or performance of the product and this was not foreseen in the initial risk assessment;
  - ii) the nature of the hazard has changed or the level of risk has increased because of the software update; and
  - iii) the product is made available (or put into service where this is covered by the specific Union harmonisation legislation)."
- §3.1: "the responsibility of the manufacturer is placed on any person who changes the intended use of a product in such a way that different essential or other legal requirements will become applicable, or substantially modifies or re-builds a product (thus creating a new product), with a view to placing it on the market or for putting it into service".

**RED Art. 14** (verified; the brief said Art. 15): "An importer or distributor shall be considered a manufacturer for the purposes of this Directive … where he places radio equipment on the market under his name or trade mark or modifies radio equipment already placed on the market in such a way that compliance with this Directive may be affected."

**Commission RED Guide (19 Dec 2018)**, per the device researcher's extraction:
- On technical documentation: "version of software or firmware affecting compliance … only if the software or firmware has an influence on the conformity … (such as a change of software that would allow operation in a different frequency range or at higher output power). The manufacturer has the responsibility to assess the compliance … in combination with the embedded software".
- §1.6.3.11, installers: "An installer who is a professional acting for a client shall undertake the responsibilities of the manufacturer when: the intended function or performance of the radio equipment, already placed on the EU market, is modified; or the radio equipment is or shall be considered as a new product…"
- §1.2.2.1: "A product placed on the market in Switzerland is not considered as being placed on the EU market."

**RED Art. 3(3)(i) and Art. 4 (software combinations).**
- Neither has a delegated act. RED Guide 2018: "currently no delegated act".
- The device researcher reports that the Commission initiative to apply Art. 3(3)(i)/4 to reconfigurable radio is marked "ABANDONED", published 2026-01-20 (https://ec.europa.eu/info/law/better-regulation/brpapi/groupInitiatives/14610). The same record still shows `initiativeStatus: ACTIVE`, and no reason is given (**UNVERIFIED**).
- RED recital 19: "Verification by radio equipment of the compliance of its combination with software should not be abused in order to prevent its use with software provided by independent parties."

**GPSR Art. 13** (substantial modification): a modification "by physical or digital means" is substantial where it is not foreseen in the initial risk assessment, changes the hazard or raises the risk, and "(c) the modifications have not been made by the consumers themselves or on their behalf for their own use". **GPSR Art. 2(1)(b) disapplies Chapter III Section 1 (Arts 9–18) for products under harmonisation legislation.** Art. 13 is therefore not the operative rule for RED equipment.

**Switzerland** (FAV Stand 15.08.2024; I checked both texts myself):
- Art. 2(8): "Eine Importeurin oder eine Händlerin ist einer Herstellerin gleichzusetzen, wenn sie: a. eine Fernmeldeanlage unter ihrem eigenen Namen oder ihrer eigenen Handelsmarke in Verkehr bringt; oder b. eine bereits auf dem Markt befindliche Anlage so verändert, dass die Konformität mit dieser Verordnung beeinträchtigt werden kann." (An importer or distributor counts as the manufacturer if it places equipment on the market under its own name or mark, or changes equipment already on the market in a way that may affect conformity.)
- Art. 34(2): "Eine gebrauchte Fernmeldeanlage, bei der für ihre Funktion wichtige Bauteile geändert wurden, unterliegt den gleichen Bestimmungen wie eine neue Anlage." (Used equipment whose functionally important parts have been changed is treated like new equipment.)
- The BAKOM page on non-compliant equipment (https://www.bakom.admin.ch/en/non-compliant-equipment): "They may not be used, sold, given away, imported or advertised in any way … risks a fine". No BAKOM FAQ specific to reflashing was found.

**Italy:** D.Lgs. 128/2016 art. 46 c.9 sanctions "Chiunque utilizza apparecchiature … non le utilizza per i fini previsti dal fabbricante o apporta per uso personale modifiche …" (anyone who uses equipment other than for the manufacturer's intended purposes, or modifies it for personal use) with €331–1,984. No MIMIT statement on reflashing was found.

**Commentary (secondary):**
- Obelis, 5 June 2020 (https://obelis.net/news/the-upload-of-software-into-radio-equipment-commissions-clarifications/): "compliance with RED requirements will not have to be re-assessed. However, it will have to be reassessed from scratch, if the radio equipment has been subject to any significant change." It attributes this to a Commission document (40822) that now returns 404.
- No ADCO RED, notified-body or law-firm commentary was found on firmware that stays within an assessed radio envelope (**gap**).

**Neutral implications:**
- The firmware sets frequency, TX power and duty cycle. Those are the Art. 3.2 parameters assessed under EN 300 220-2.
- "Staying within the assessed envelope" needs a documented envelope. Among the finished devices found:
  - the only document stating band and power at 869.525 MHz is the RAK4630 *module* certificate (13.26 dBm);
  - the one finished-device RF report (ThinkNode M1) assessed 868.0 MHz at 12.6 dBm ERP.
- Supplying reflashed devices to riders or schools under the developer's own name falls within the Blue Guide sentence "a modified product sold under the name or trademark of a natural or legal person different from the original manufacturer, should be considered as new".
- None of the finished devices' documents covers RED Art. 3(3)(e). A body-worn GNSS tracker needs it from 1 Aug 2025 (§1.3).

---

## 7. Open items and UNVERIFIED points (consolidated)

1. **2019/1020 Art. 4 vs the MRA.** Whether a Swiss-domiciled manufacturer needs an EU-established operator for RED goods sold into Italy, given MRA Ch. 7 §V 2.1 (§1.4).
2. **Third-party pilot.** Whether lending pre-production tags to riders counts as making available or putting into service. Applies under both EU and CH law (§4.3).
3. **Art. 123 practice and fees.** The MIMIT procedure, form and office for Codice art. 123 sperimentazione, and whether the Allegato 25 fees are current.
4. **Italian regime for the shore station.** Libero uso (110B), LPWAN general authorisation (110F / art. 104 2.8-bis), or art. 104 2.4/2.5. Also whether the 2024 LPWAN guidelines decree exists.
5. **Swiss licence fees.** The one-off grant fee for a Swiss trial licence, and how GebV-FMG Art. 4 pro-rates both annual fees.
6. **Swiss bandwidth note.** The NAP 2026 "25 kHz BW" note vs RIR1008-09, which sets no bandwidth limit.
7. **Module power figure.** Whether the RAK4630 certificate's "13.26 dBm" is conducted or e.r.p. Also whether EN 300 220-2 V3.2.1 was ever cited in the OJ.
8. **Internet connection.** Whether the tag is "internet-connected" (3(3)(d)) through a BLE phone link. Also its CRA product class.
9. **Swiss cybersecurity after 2027.** VFAV Annex 1 still cites 2022/30 after the EU repeal on 11 Dec 2027.
10. **RF exposure averaging.** The averaging time, and whether the 20 mW EN 62479 exclusion holds with a rolling-hour duty ledger.
11. **Italian WEEE route for a Swiss producer.** RENAP "produttore estero" / "rappresentante nazionale" route for a third-country WEEE producer. Also whether the new battery-register enrolment has opened.
12. **USB-C.** Whether "Tragbare Navigationssysteme" (VFAV Annex 7) covers the tag in Switzerland.
13. **NB numbers and chambers.** Notified-body numbers and prices for Swiss and Italian labs, and chamber hire rates at Swiss and Italian universities.
14. **Lab EN 18031 prices.** No Swiss, Italian, German or Austrian lab published an EN 18031 price.

# EU regulatory framework for the rider tag (RED, CRA, batteries, environment): research notes

Research date: 6 October 2026. Scope: facts and verbatim wording only. This file makes no compliance recommendation.

## 0. Method and caveats

- **Where the legal texts came from.** EUR-Lex returned an AWS WAF challenge to scripted requests. All EU legal texts were therefore downloaded as XHTML from the Publications Office **Cellar** endpoint (`http://publications.europa.eu/resource/celex/<CELEX>`). That endpoint serves the same documents as EUR-Lex. Citations below give the EUR-Lex/ELI URL, and the CELEX number where it is a consolidated version.
- **How "latest" was checked.** Consolidated versions and recent amending acts were found by querying the Cellar SPARQL endpoint (`https://publications.europa.eu/webapi/rdf/sparql`) on 2026-10-06. If an act was published in the last few days and not yet indexed, it may be missing.
- **What was downloaded.** ETSI deliverables came from `etsi.org/deliver` and are free. CEN/CENELEC standards are paywalled and were not read: EN 18031-x, EN 62368-1, EN 62479, EN IEC 62311, EN 50566 and EN 50663. Statements about their content are marked **UNVERIFIED**.
- **The RAK4630 evidence.** The caller's description matches the certificate package published by RAK: <https://downloads.rakwireless.com/LoRa/RAK4630/Certification/RAK4630_RAK4631_CE_Certification.zip>, linked from <https://docs.rakwireless.com/certification/product-compliance-certification/wisblock/rak4630-rak4631/>. The package contains the EU-type examination certificate B2011135 and its Appendix A. It does **not** contain the underlying test reports. The spectrum report is RSZ200716006-22B.
- **Labels.** "Analysis" marks my reading of a text. It is not a quotation and not a recommendation.

---

## 1. RED 2014/53/EU: conformity routes and manufacturer documents

Sources:
- RED original text: <https://eur-lex.europa.eu/eli/dir/2014/53/oj>.
- Consolidated text of 30.05.2026 (CELEX 02014L0053-20260530): <https://eur-lex.europa.eu/eli/dir/2014/53/2026-05-30/eng>. Amendments since 2014 are M1 Reg. 2018/1139, M2 Dir. 2022/2380 (common charger), M3 Del. Reg. 2023/1717, M4 Dir. 2024/2839 and M5 Dir. 2024/2749. None of them changes Art. 17, 21, Annex II or Annex V.

### 1.1 Article 17: who may self-assess

Art. 17(1), verbatim:
> "The manufacturer shall perform a conformity assessment of the radio equipment with a view to meeting the essential requirements set out in Article 3. The conformity assessment shall take into account all intended operating conditions and, for the essential requirement set out in point (a) of Article 3(1), the assessment shall also take into account the reasonably foreseeable conditions. Where the radio equipment is capable of taking different configurations, the conformity assessment shall confirm whether the radio equipment meets the essential requirements set out in Article 3 in all possible configurations."

- **Art. 17(2), for Art. 3(1)(a) safety/health and 3(1)(b) EMC.** The manufacturer may *always* choose one of:
  - "(a) internal production control set out in Annex II" (Module A);
  - "(b) EU-type examination that is followed by the conformity to type based on internal production control set out in Annex III" (Module B+C);
  - "(c) conformity based on full quality assurance set out in Annex IV" (Module H).
- **Art. 17(3), for Art. 3(2) and 3(3).** The same three options apply only "Where, in assessing the compliance of radio equipment with the essential requirements set out in Article 3(2) and (3), the manufacturer has applied harmonised standards the references of which have been published in the Official Journal of the European Union".
- **Art. 17(4), the notified body trigger.** Verbatim:
  > "Where, in assessing the compliance of radio equipment with the essential requirements set out in Article 3(2) and (3), the manufacturer has not applied or has applied only in part harmonised standards the references of which have been published in the Official Journal of the European Union, or where such harmonised standards do not exist, radio equipment shall be submitted with regard to those essential requirements to either of the following procedures: (a) EU-type examination [...] Annex III; (b) conformity based on full quality assurance set out in Annex IV."

**RED Guide (version of 19 December 2018, §2.6(b), p. 23–24)**, verbatim:
> "Hence, for the essential requirements set out in Article 3.1.a and 3.1.b of the RED, the possibility to demonstrate conformity with these essential requirements by means other than using the harmonised standards is not linked to the use of a notified body, because the manufacturer has always the discretion to use Modula A (Annex II of the RED) which does not involve a notified body. With respect to the requirements set out in Articles 3.2 and 3.3 of the RED, a conformity assessment involving a notified body shall be used, if such harmonised standards are partially applied or not applied or do not exist, because Module B+C (Annex III of the RED) and Module H (Annex IV of the RED) involve a notified body."

Restated for this product (analysis):
- A notified body is required only for Art. 3(2), and for Art. 3(3)(d)/(e)/(f) where the Delegated Regulation applies, and only if OJ-cited harmonised standards are not applied *in full*.
- A harmonised standard applied with one of its OJ "restriction notices" triggered counts as not applied in full for the restricted part. See §2 and §5.

The Commission has published the RED Guide in only one version, dated 19 Dec 2018. On 2026-10-06 the Commission RED page still links that version and no later one:
- <https://single-market-economy.ec.europa.eu/document/download/a0c7e4c5-27db-4c59-9c43-a380ed21563f_en?filename=20181219%20RED%20guide.pdf>
- Page: <https://single-market-economy.ec.europa.eu/sectors/electrical-and-electronic-engineering-industries-eei/radio-equipment-directive-red_en>
- Also at <https://ec.europa.eu/docsroom/documents/33162>

### 1.2 What the manufacturer must hold

| Item | Provision | Key wording |
|---|---|---|
| Technical documentation | Art. 21; content Annex V | Art. 21(1): "shall contain all relevant data or details of the means used by the manufacturer to ensure that radio equipment complies with the essential requirements set out in Article 3. It shall, at least, contain the elements set out in Annex V." Art. 21(2): "drawn up before radio equipment is placed on the market and shall be continuously updated." |
| Annex V list | Annex V (a)–(i) | (a) general description: (i) photos of external features, marking, internal layout; (ii) "versions of software or firmware affecting compliance with essential requirements"; (iii) user info and installation instructions. (b) design and manufacturing drawings. (c) explanations. (d) list of OJ-cited harmonised standards applied in full or in part, or a description of the solutions adopted; for partly applied standards, "the parts which have been applied". (e) copy of the DoC. (f) NB certificate if Annex III used. (g) design calculations and examinations. (h) test reports. (i) "an explanation of the compliance with the requirement of Article 10(2) and of the inclusion or not of information on the packaging in accordance with Article 10(10)." |
| Risk assessment | Annex III Module B, point 3(c); RED Guide §2.6; Blue Guide §4.1.1 | Module B: the technical documentation "shall include an adequate analysis and assessment of the risk(s)". Annex V (Module A) has no explicit item. However, the RED Guide (p. 24) states: "an assessment needs to be performed for ensuring that radio equipment complies with the essential requirements set out in Article 3 of the RED (that includes an assessment of the risks and aspects covered by Article 3). Based on the wording of Article 21 and Annex V of the RED, this assessment (whether Module A, B+C or H has been followed) shall be included in the technical documentation." The Blue Guide 2022 §4.1.1 says manufacturers "have to carry out a risk analysis [...] This analysis has to be documented and included in the technical documentation." |
| Module A itself | Annex II | Point 1: the manufacturer "ensures and declares on his sole responsibility that the radio equipment concerned satisfies the essential requirements set out in Article 3." Points 2–4 cover technical documentation (Art. 21), manufacturing control, CE marking and a written DoC per type, kept 10 years. |
| EU DoC | Art. 18; model Annex VI; simplified Annex VII | Art. 18(3): "Where radio equipment is subject to more than one Union act requiring an EU declaration of conformity, a single EU declaration of conformity shall be drawn up in respect of all such Union acts." The DoC must be translated as required by each Member State. |
| DoC with each unit | Art. 10(9) | Each unit is "accompanied by a copy of the EU declaration of conformity or by a simplified EU declaration of conformity" containing "the exact internet address" of the full DoC. |
| Retention | Art. 10(4) | Technical documentation and DoC kept "for 10 years after the radio equipment has been placed on the market." |
| Instructions | Art. 10(8) | Language of the Member State. Must include, for transmitters, "(a) frequency band(s) in which the radio equipment operates; (b) maximum radio-frequency power transmitted in the frequency band(s)". |
| Identification | Art. 10(6), (7) | Type, batch or serial number. Manufacturer name and postal address on the product, or on packaging or an accompanying document if size does not allow. |
| CE marking | Art. 19–20 | May be under 5 mm. Must be on the product or its data plate, and also on the packaging. The NB number follows the CE mark **only for Annex IV** (Art. 20(3)), not for Annex III. |
| Series production | Art. 10(5) | Changes in design and in harmonised standards "shall be adequately taken into account". |

Related point (analysis). The common-charger rule (Art. 3(4), Annex Ia Part I) applies only to the listed categories. The list is: phones, tablets, cameras, headphones, headsets, handheld consoles, portable speakers, e-readers, keyboards, mice, "portable navigation systems", earbuds and laptops. A position tag with no display is not obviously one of them. Whether "portable navigation systems" could be read to include it is **UNVERIFIED**; no guidance was checked on this point.

---

## 2. Harmonised standards cited in the OJEU (state as of 6 October 2026)

### 2.1 The acts

- **Base list:** Commission Implementing Decision (EU) **2022/2191** of 8 Nov 2022 (OJ L 289, 10.11.2022). <https://eur-lex.europa.eu/eli/dec_impl/2022/2191/oj>
- **Amended by:**

  | Decision | Date | OJ | Relevance here |
  |---|---|---|---|
  | (EU) 2023/2392 | 3 Oct 2023 | 4.10.2023 | — |
  | (EU) 2023/2669 | 27 Nov 2023 | 1.12.2023 | — |
  | (EU) **2025/138** | 28 Jan 2025 | 30.1.2025 | EN 18031 |
  | (EU) **2025/893** | 14 May 2025 | 15.5.2025 | EN 301 489-3/-17/-19 |
  | (EU) 2025/1741 | 13 Aug 2025 | 14.8.2025 | — |
  | (EU) **2025/2499** | 9 Dec 2025 | 11.12.2025 | EN 300 220-2 V3.3.1 |
  | (EU) **2026/2003** | 4 Sep 2026 | 7.9.2026 | EN 50566 A2 |

  A corrigendum to 2025/2499 was published on 7.9.2026.
- **Latest amending decision found:** **(EU) 2026/2003 of 4 September 2026**, <https://eur-lex.europa.eu/eli/dec_impl/2026/2003/oj>. A SPARQL check for later amendments to 2022/2191 returned nothing.
- **Consolidated text:** CELEX **02022D2191-20261115**, 15.11.2026, version "008.001". It is dated in the future because point (2) of the Annex to 2025/893 applies from 15 Nov 2026; that point deletes rows not relevant here. URL: <https://eur-lex.europa.eu/legal-content/EN/TXT/?uri=CELEX:02022D2191-20261115>
- **Commission summary page:** <https://single-market-economy.ec.europa.eu/single-market/goods/european-standards/harmonised-standards/radio-equipment_en>. Its last summary list is dated 13.10.2025; the Commission notes the summary lists are not maintained after April 2025.

### 2.2 Standards relevant to this product

| Standard | Status in the RED list (2022/2191 as amended) | Restriction / notes |
|---|---|---|
| **EN 300 220-2** | **V3.3.1** (2025-03), row 10a, inserted by 2025/2499 (in force 11.12.2025), title "...with power levels ranging up to 500 mW e.r.p.; Part 2: Harmonised Standard for access to radio spectrum for non specific radio equipment". **V3.1.1**, row 10, is deleted by 2025/2499 point (1) **with effect from 11 June 2027**. | **No restriction notice on V3.3.1.** **V3.2.1 (2018-06) does not appear** anywhere in the base or consolidated decision (Annexes I–III). It was not found in any list checked. The RAK4630 spectrum report was made against V3.2.1. |
| EN 300 220-1 | Not listed. Part 1 contains measurement methods only. EN 300 220-2 V3.3.1 is "Self-standing ... with no reference to EN 300220-1" (ETSI change history). | — |
| **EN 300 328** | **V2.2.2**, row 16 | No notice. V2.2.2 is the latest published ETSI version. |
| EN 301 489-1 | **Not listed** in the RED list. Also not in the EMCD list (2019/1326, consolidated 10.06.2022). | Parts 3, 17 and 19 cite "ETSI EN 301 489-1 (V2.2.3) (11-2019)" as normative reference [1], so Part 1 applies through them. |
| **EN 301 489-3** | **V2.3.2**, row 168, added by 2025/893 (in force 15.5.2025) | Notice 1: "This harmonised standard does not address emission requirements in frequency bands below 9 kHz and does not therefore confer a presumption of conformity as regards this parameter in this band." Notice 2: "This harmonised standard does not confer a presumption of conformity to the essential requirement set out in Article 3(1), point (b), of Directive 2014/53/EU, if its clause 6 is applied." |
| **EN 301 489-17** | **V3.3.1**, row 169 (2025/893) | Same two notices. |
| EN 301 489-19 (GNSS receivers EMC) | **V2.2.1**, row 170 (2025/893) | Same two notices. |
| EN 303 413 (GNSS receivers, Art. 3.2) | **V1.2.1**, row 155 | No notice. Relevant because the u-blox receiver is itself radio equipment (radiodetermination). |
| EN 55035:2017 | Row 5 (immunity) | — |
| Safety: EN 62368-1 / EN IEC 62368-1 | **Not listed in the RED list.** In the **LVD** list (Implementing Decision (EU) 2023/2723, consolidated 30.04.2026, CELEX 02023D2723-20260430, row 555) only **EN 62368-1:2014 + EN 62368-1:2014/AC:2015** appears. | **EN IEC 62368-1:2020+A11:2020 and later editions: not found in the RED or LVD lists checked.** LVD list: <https://eur-lex.europa.eu/eli/dec_impl/2023/2723/oj> |
| RF exposure: **EN 50566** (hand-held and body-mounted devices, 30 MHz–6 GHz) | RED list row **4a**: EN 50566:2017 + A1:2023. Row **4a is deleted from 7 March 2028** by 2026/2003 point (1). Row **4b**: EN 50566:2017 + A1:2023 + **A2:2025**, inserted by 2026/2003, in force 7.9.2026. | The RED-cited product standard for body-worn devices. |
| EN 62479 | **Not in the RED list.** LVD list row 561: **EN 62479:2010**. | — |
| EN 62311 / EN IEC 62311 | **Not in the RED list.** LVD list row 554: **EN 62311:2008** only. **EN IEC 62311:2020 not found** in any list checked. | The RAK4630 "Health" assessment used BS EN IEC 62311:2020. |
| EN 50663 | **Not found** in the RED or LVD lists checked. | — |
| **EN 18031-1/-2/-3:2024** | Rows 164–166, added by **2025/138** (OJ 30.1.2025, in force on publication) | Restrictions quoted verbatim in §2.3. |

**Why Notice 2 exists ("clause 6").** 2025/893 recital (30) says these EMC parts "lay down performance-based criteria on a subjective basis". Clause 6 of EN 301 489-3 is "Performance Criteria". The notice means there is no presumption for 3.1(b) if the manufacturer relies on clause 6's criteria. The manufacturer has to define and document objective performance criteria.

Practical effect (analysis): Art. 3(1)(b) can always be assessed under Module A (Art. 17(2)). So this restriction affects only the presumption, not whether a notified body is needed.

**Do LVD-cited safety standards give a presumption under RED?** RED Art. 16 refers to standards "the references of which have been published in the Official Journal of the European Union". EN 62368-1, EN 62479 and EN 62311 are cited only under the LVD. Whether that confers a presumption for RED Art. 3(1)(a) is an interpretive question. No Commission statement on it was found: **UNVERIFIED**. Either way, Art. 3(1)(a) never requires a notified body (Art. 17(2)).

### 2.3 EN 18031 restriction notices (verbatim, 2025/138 Annex, rows 164–166)

**EN 18031-1:2024**, "Common security requirements for radio equipment – Part 1: internet connected radio equipment":
> "Notice 1: The sections named 'rationale' and 'guidance', in this harmonised standard, do not confer a presumption of conformity with the essential requirement set out in Article 3(3), first subparagraph, point (d), of Directive 2014/53/EU.
> Notice 2: This harmonised standard does not confer a presumption of conformity with the essential requirement set out in Article 3(3), first subparagraph, point (d), of Directive 2014/53/EU if, when applying its clauses 6.2.5.1 and 6.2.5.2, the user is allowed not to set and use any password."

**EN 18031-2:2024**, "...Part 2: radio equipment processing data, namely internet connected radio equipment, childcare radio equipment, toys radio equipment and wearable radio equipment":
> "Notice 1: The sections named 'rationale' and 'guidance', in this harmonised standard, do not confer a presumption of conformity with the essential requirement set out in Article 3(3), first subparagraph, point (e), of Directive 2014/53/EU.
> Notice 2: This harmonised standard does not confer a presumption of conformity with Article 3(3), first subparagraph, point (e), of Directive 2014/53/EU if, by applying its clauses 6.2.5.1 and 6.2.5.2, the user is allowed not to set and use any password.
> Notice 3: For the classes or categories of radio equipment covered by clause 6.1.3, 6.1.4, 6.1.5 or 6.1.6 of this harmonised standard, this harmonised standard does not confer a presumption of conformity with the essential requirement set out in Article 3(3), first subparagraph, point (e), of Directive 2014/53/EU if, by applying its clauses 6.1.3.4.2, 6.1.4.4.2, 6.1.5.4.2 and 6.1.6.4.2, parental or guardian access control is not ensured."

**EN 18031-3:2024** (virtual money): Notices 1–2 have the same pattern for 3.3(f). Notice 3: "As regards the assessment criteria set out in clause 6.3.2.4 of this harmonised standard, this harmonised standard does not confer a presumption of conformity with the essential requirement set out in Article 3(3), first subparagraph, point (f)".

2025/138 recital (6) gives the reason:
> "Clauses 6.2.5.1 and 6.2.5.2 [...] deal with default passwords. Those clauses offer manufacturers the possibility to allow a user not to set or use any password. It is considered that, if this option is implemented, the relevant authentication risks will not be properly addressed".

Recital (7) concerns access control for toy and childcare radio equipment and parental control. Decision: <https://eur-lex.europa.eu/eli/dec_impl/2025/138/oj>

Consequence via Art. 17(4) (analysis): if the "no password" option, or another restricted option, is used, EN 18031-2 is "applied only in part" for 3.3(e). A notified body (Module B+C or H) is then required for 3.3(e).

---

## 3. EN 300 220 receiver categories

### 3.1 EN 300 220-1 V3.1.1 (2017-02), the latest Part 1

ETSI shows no later Part 1 version. Source: <https://www.etsi.org/deliver/etsi_en/300200_300299/30022001/03.01.01_60/en_30022001v030101p.pdf>

**Clause 4.2.5.1**, verbatim:
> "SRDs are used in a wide range of applications; therefore a range of receiver categories is available with different levels of performance. The performance level chosen is related to the ability of the system to operate in the presence of other signals. For the same application, the equipment level of performance may vary in different operational frequency bands. [...] The choice of receiver category should be performed paying particular attention to the risk for interference from other systems operating in the same or adjacent bands, in particular where operation of SRD may have inherent safety of human life implications. Where risk assessment shows that equipment may not function in accordance with its intended use, information to users is to be provided."

**Table 1: Receiver categories**, verbatim:
- "1 — Category 1 is a high performance level of receiver. In particular to be used where the operation of a SRD may have inherent safety of human life implications."
- "1.5 — Category 1.5 is an improved performance level of receiver category 2."
- "2 — Category 2 is standard performance level of receiver."
- "3 — Category 3 is a low performance level of receiver. [...]"
- "NOTE: The receiver category should be stated in both the test report and in the user's manual for the equipment. Receiver category 3 will be withdrawn after December 31st, 2018."

**The phrase "may result in a physical risk to a person" is NOT in V3.1.1.** It comes from older and other SRD standards:
- **EN 300 220-1 V2.4.1 (2012-05)**, Table 2, Category 1: "Highly reliable SRD communication media; e.g. serving human life inherent systems (may result in a physical risk to a person)." Category 2: "Medium reliable SRD communication media e.g. causing Inconvenience to persons, which cannot simply be overcome by other means." Category 3: "Standard reliable [...] which can simply be overcome by other means (e.g. manual)." The same table assigns receiver clauses: Category 1 → 8.3, 8.4, 8.5 and 8.6; Categories 2 and 3 → 8.4, 8.6. Source: <https://www.etsi.org/deliver/etsi_en/300200_300299/30022001/02.04.01_60/en_30022001v020401p.pdf>
- **EN 300 440 V2.2.1 (2018-07)** (1–40 GHz SRDs), Table 5: identical Category 1 wording. Source: <https://www.etsi.org/deliver/etsi_en/300400_300499/300440/02.02.01_60/en_300440v020201p.pdf>

**Who chooses the category:**
- V2.4.1 §4.1.1 is explicit: "Manufacturers when designing their SRD receivers shall choose one of the three receiver categories [...] the provider shall specify the receiver category of his choice and this shall be declared in the product literature".
- V3.1.1 keeps the choice implicit ("The choice of receiver category should be performed ...") and requires the category to be stated in the test report and the user manual.

**Receiver tests in V3.1.1 Part 1 by category** (clause titles):
- 5.14 RX sensitivity: all categories.
- 5.15 Adjacent channel selectivity: limit for category 1 only.
- 5.16 Saturation at adjacent channel: category 1 only.
- 5.17 Spurious response rejection: category 1 only.
- 5.18 Blocking: separate limits per category.
  - Cat 2: ≥ −69 dBm at ±2 MHz; ≥ −44 dBm at ±10 MHz; ≥ −44 dBm at ±5 % or 15 MHz.
  - Cat 1.5: −43 / −33 / −33 dBm.
  - Cat 1: −20 / −20 / −20 dBm, plus a +40 dB repetition.
- 5.19 Behaviour at high wanted signal level: category 1 only.
- 5.21 Polite spectrum access.

### 3.2 What Part 2 actually requires for Art. 3(2)

| Part 2 version | Receiver requirements | OJ status |
|---|---|---|
| **V3.1.1 (2017-02)** | Blocking "applies to all receivers" at category 3 limits. NOTE: "After December 31st, 2018, the receiver category 3 will be withdrawn, therefore receiver category 2 will be the minimum applicable level." Annex E.2: ACS, saturation and spurious response rejection "not specified in the present document because only applicable to category 1 receivers." | Cited until 10 June 2027 |
| **V3.2.1 (2018-06)** | §4.4.2.2: "The blocking level shall be better or equal to category 2 reference limits level defined in ETSI EN 300 220-1 [1], clause 5.18.3." Change history: "Minimum receiver category for compliance to Directive 2014/53/EU article 3.2 is set to category 2." | Not found in any OJ list checked |
| **V3.3.1 (2025-03)** | **No receiver categories at all.** Introduction: "New receiver requirements have been added according to the ETSI EG 203 336 [i.4] on Rx parameters. Some of these parameters were previously only applicable to specific life critical application with extremely high receiver performances also called Receiver Category 1. Although the requirements are now applied generally, the limits have been adapted to non specific SRD category." See below for the list. | Cited from 11.12.2025, no restriction |

V3.3.1 receiver requirements (clause 4.5):
- 4.5.1 Sensitivity, "applies to all receivers". Limit ≤ −60 dBm for equipment not using polite access; S = 10·log(OCW kHz) − 117 dBm for polite-access equipment.
- 4.5.2 Dynamic range ≥ 60 dB, all receivers.
- 4.5.3 Adjacent channel selectivity: only "receivers using band D or band J in Table 4, or other bands where channel spacing is specified in NRI".
- 4.5.4 Blocking, all receivers: ≥ −69 dBm at ±2 MHz and ≥ −44 dBm at ±10 MHz / ±5 % or ±15 MHz. These equal the former Cat 2 values.
- 4.5.5 Spurious response rejection, all receivers: −79 dBm within ±2 MHz of the operating-channel edges, −54 dBm beyond.
- 4.5.6 Intermodulation rejection, 25 dB: bands D/J only.

**Band O in V3.3.1 Table 4:**
> "O — 869,400 MHz to 869,650 MHz — 500 mW e.r.p. — ≤ 10 % duty cycle or polite spectrum access — [max occupied bandwidth] 250 kHz"

No channel spacing is given, so ACS and intermodulation do not apply. The corresponding Annex B row references SRD band 54.

Spectrum basis: Commission Decision 2006/771/EC, consolidated 23.01.2025, last amended by Implementing Decision (EU) 2025/105. Band **54**: "869,4 -869,65 MHz — Non-specific short-range devices — 500 mW e.r.p. — Requirements on techniques to access spectrum and mitigate interference apply [7]. Alternatively, a duty cycle ≤ 10 % applies." Source: <https://eur-lex.europa.eu/eli/dec/2006/771/oj>

Part 2 sources:
- V3.3.1: <https://www.etsi.org/deliver/etsi_en/300200_300299/30022002/03.03.01_60/en_30022002v030301p.pdf>
- V3.2.1: <https://www.etsi.org/deliver/etsi_en/300200_300299/30022002/03.02.01_60/en_30022002v030201p.pdf>
- V3.1.1: <https://www.etsi.org/deliver/etsi_en/300200_300299/30022002/03.01.01_60/en_30022002v030101p.pdf>

---

## 4. Integrating a pre-assessed radio module, and the 22 dBm vs 13.26 dBm question

### 4.1 What the RAK4630 certificate actually covers

From the certificate and Appendix A (RAK zip above):
- "EU TYPE EXAMINATION CERTIFICATE — NOTIFIED BODY: 1313 — Certificate No.: B2011135 — Date of Issue: 2020-11-23 — Product Description: LoRa Module".
- Results: RED 3.1(a) safety "Conform", 3.1(a) health "Conform", 3.1(b) "Conform", 3.2 "Conform". **3.3 Delegated Acts: "Not Applicable"** (issued 2020, before 2022/30).
- "This EU-Type Examination Certificate is issued in according with Annex III, Module B [...] The scope of EU Type Examination only relates to the submitted documentation."
- Note: "This radio module is for professional installation only. When installing this radio module permanently into a host product to a create new radio equipment device; the manufacturer responsible for placing the final radio product on the market in the EU must assess if the combination of this radio module and the host product complies with the essential requirements of the RE Directive 2014/53/EU."
- Appendix A, TX frequencies (LoRa 125 kHz) include "869.5-869.55 MHz", and (250 kHz) include "869.525 MHz". **The band-O frequency was examined.**
- "Output Power: [...] LoRa: 13.26 dBm"; "Antenna: [...] LoRa: External Rod Antenna, 3.0 dBi"; Bluetooth LE "6.26 dBm (1M), 6.29 dBm (2M)", "Internal Antenna, 2.23 dBi".
- Standards: radio EN 300 328 V2.2.2; spectrum "EN 300 220-1 V3.1.1 (2017-02), EN 300 220-2 V3.2.1 (2018-06)"; EMC EN 301 489-1 V2.2.3, -3 V2.1.1, -17 V3.2.4; safety "EN 62368-1:2014+A11:2017"; health "BS EN IEC 62311:2020".

Analysis:
- 13.26 dBm + 3.0 dBi is about 16.3 dBm EIRP, about 14.1 dBm ERP, roughly 25 mW. That matches the 25 mW e.r.p. sub-bands. It is about 13 dB below the band-O limit of 27 dBm e.r.p. (500 mW).
- At 22 dBm conducted with a 2–3 dBi antenna, ERP is about 22–23 dBm, roughly 150–200 mW. That is +8.7 dB over the assessed power, though still within band O's 500 mW.
- Whether report RSZ200716006-22B includes measurements at settings above 13.26 dBm is **UNVERIFIED**. The report was not available; only the certificate states "13.26 dBm".
- EN 300 220-2 V3.2.1 was not found in any OJ list. The module's Art. 3(2) evidence therefore never carried a presumption of conformity under Art. 16. This is consistent with RAK using a notified body (Annex III).
- That certificate is issued to RAK, for RAK's type. A host manufacturer cannot use it to place its own product under Module A for Art. 3(2). For a Module A route the host must itself apply OJ-cited standards in full (Art. 17(3)/(4)).

### 4.2 ETSI EG 203 367 V1.1.1 (2016-06)

This is the only version ETSI has published (the deliver directory lists only 01.01.00/01.01.01). Source: <https://www.etsi.org/deliver/etsi_eg/203300_203399/203367/01.01.01_60/eg_203367v010101p.pdf>

**Clause 3.1, definition**, verbatim:
> "equivalent assessment conditions: those assessment conditions applied to a product during the conformity assessment procedure with the aim to transfer the same product into a different but equivalent environment
> NOTE: Those conditions may cover operational temperature range, material of housing, form factor, supply voltage, cycle time, **nominal RF output power, antenna performance**, antenna connector, application and control software, I/O lines, etc."

**Clause 6.1, Art. 3.2: non-radio products combined with a radio product**, verbatim:
> "The conformity assessment performed on a radio product can be used as part of the conformity assessment of the combination of that radio product with a non-radio product.
> If the manufacturer of the combined equipment installs the radio product in a host non-radio product in equivalent assessment conditions (i.e. host equivalent to the one used for the assessment of the radio product) and according to the installation instructions for the radio product, then no additional assessment of the combined equipment against article 3.2 of the RED [i.1] is required.
> However, if the conditions in which the radio product is used in the combined equipment deviate from the assessment conditions, then the manufacturer of the combined equipment should re-assess the combined equipment against article 3.2 of the RED [i.1] using the applicable radio harmonised standard(s).
> NOTE 1: Examples of deviations include, but are not limited to, host not equivalent to the one used for the assessment of the radio product, use of an antenna not included in the original assessment and not following the installation instructions for the radio product.
> Furthermore, if the manufacturer of the combined equipment changes any other aspect of the original radio product design and/or physical layout, then the manufacturer of the combined equipment should perform a re-assessment of the combined equipment against article 3.2 of the RED [i.1] using the applicable radio harmonised standard.
> NOTE 2: An assessment needs not necessarily lead to testing."

**Clause 6.2, multi-radio** (LoRa + BLE in one device):
> "In cases of more than one transmitter operating at the same time then a re-assessment of the spurious emissions and consideration of potential effects of intermodulation should be performed."

**Clause 5.1.1.2 / 5.1.1.3, Art. 3.1(b) EMC.**
- Re-use is possible when the module is installed "in equivalent assessment conditions [...] and according to the installation instructions". Even then, "Assessment of the non-radio function of the combined equipment [...] would still need to be carried out".
- If the radio and non-radio parts "never operate at the same time", no extra 3.1(b) assessment is needed.
- Otherwise: "if during normal operation of the combined equipment the constituent radio product and the constituent non-radio product of the combined equipment operate at the same time, then the combined equipment would need a re-assessment against article 3.1b". 5.1.2.2.2 adds that radiated emission from the enclosure port "is already covered by the relevant harmonised standard covering article 3.2".
- §4 asks that "the selection of the CAP for the combined equipment done by the manufacturer [...] should be properly documented in the technical documentation".

**Answer to item 4 (analysis of the quoted text).**
- EG 203 367 lists "nominal RF output power" and "antenna performance" among the conditions that define equivalence.
- Running the module at 22 dBm where it was assessed at 13.26 dBm is a deviation from the assessment conditions. Per clause 6.1, the combined product "should [be] re-assess[ed] [...] against article 3.2 [...] using the applicable radio harmonised standard(s)".
- The module's Art. 3(2) reports therefore cannot be relied on for the power-dependent transmitter parameters at 22 dBm. These are: e.r.p.; unwanted emissions in the spurious domain; operating-channel and band-edge spectrum masks; adjacent-channel power; duty cycle and polite-access behaviour in the new configuration.
- Note 2 ("need not necessarily lead to testing") leaves room, under the manufacturer's responsibility, to re-use results for parameters not affected by power. Examples might be some frequency-stability or receiver results, if the RF path and firmware are unchanged. **UNVERIFIED** which ones a notified body or lab would accept.
- A different antenna from the 3.0 dBi rod, such as a 2–3 dBi helmet or vest-mounted antenna, is itself listed as a deviation in NOTE 1.
- BLE: the module's EN 300 328 results are re-usable only if the BLE power setting and antenna are equivalent (2.23 dBi internal antenna).

### 4.3 RED Guide (19 Dec 2018) and Blue Guide on modules

The RED Guide contains no module-integration conditions about antenna, power or settings. Its only module text is §1.6.3.9 "Specific components (radio)":
> "RF Modules (Radio Frequency Modules) as well as components that have an embedded RF Module [...] are radio equipment and are covered by the RED [...] the economic operator who is, or is considered to be, their manufacturer is required to: perform an assessment of the risks than can be possibly identified at the stage of placing the above components (radio equipment) on the EU market [...]; and provide instructions which, if followed, will ensure that they remain compliant. This section is without prejudice to any new obligations that might arise when the above components (radio equipment) are integrated into another product."

**Blue Guide 2022 §2.1** (OJ C 247, 29.6.2022; <https://eur-lex.europa.eu/legal-content/EN/TXT/?uri=CELEX:52022XC0629(04)>):
> "When a finished product incorporating another product is placed on the Union market, the manufacturer is responsible for the compliance of the complete product with the applicable legislation. The manufacturer of this finished product can rely on the conformity assessment of the integrated product to build the Declaration of Conformity, conformity assessment and documentation of the product."
> "The fact that components or parts are CE marked does not automatically guarantee that the finished product also complies. Manufacturers must choose components and parts in such a way that the finished product itself complies."

Commission "Supplementary Guidance on the LVD/EMCD/RED", 26.04.2018, <https://ec.europa.eu/docsroom/documents/29121>:
> "if the radio equipment is incorporated in a fixed and permanent way in the non-radio product at the moment of its placing on the EU market (i.e. in such a way that it cannot be easily accessed and readily removed) [...] this product is deemed to be a single product."

RED Art. 17(1) (quoted in §1.1) adds that the assessment must cover "all possible configurations". A firmware-selectable 14 or 22 dBm setting is therefore part of what must be assessed.

### 4.4 What still has to be done on the final product (from the texts above)

- **Art. 3(2), LoRa:** EN 300 220-2 **V3.3.1**, transmitter and receiver, on the final product with its own antenna. Radiated measurement applies for integral antennas (Annex D). V3.1.1 remains usable only for units placed on the market before 11 June 2027. Receiver set for band O: sensitivity, dynamic range, blocking, spurious response rejection; ACS and IM do not apply.
- **Art. 3(2), BLE:** EN 300 328 V2.2.2, unless equivalent conditions to the module assessment hold.
- **Art. 3(2), GNSS:** EN 303 413 V1.2.1. The module certificate does not cover the u-blox receiver.
- **Multi-radio:** re-assess spurious emissions and intermodulation if LoRa and BLE can transmit at the same time (EG §6.2).
- **Art. 3(1)(b):**
  - EN 301 489-1 V2.2.3 applied via -3 V2.3.2, -17 V3.3.1 and -19 V2.2.1, with manufacturer-defined objective performance criteria (Notice 2).
  - Re-assessment is required where the radio and host operate simultaneously (EG §5.1.1.3).
  - The charging port (USB through a magnetic connector) is a new port on the host.
- **Art. 3(1)(a), safety:** the module's EN 62368-1 report covers the module only. The host includes the LiPo, the charging circuit and the enclosure.
- **Art. 3(1)(a), RF exposure:** the module was assessed with EN IEC 62311:2020 at 13.26 dBm. The final product transmits at 22 dBm and is worn on the head or trunk. The RED-cited body-worn standard is EN 50566 (+A1, +A2:2025).
  - Whether the EN 62479 low-power exclusion threshold of about 20 mW is available on a time-averaged basis is **UNVERIFIED**. The standard was not read. At 22 dBm, a 10 % duty cycle gives about 16 mW average.
- **Art. 3(3)(e):** see §5. The module certificate says "Not Applicable".

---

## 5. Delegated Regulation (EU) 2022/30 (RED Art. 3(3)(d), (e), (f))

Sources:
- Original: <https://eur-lex.europa.eu/eli/reg_del/2022/30/oj> (OJ L 7, 12.1.2022).
- Consolidated 27.10.2023 (CELEX 02022R0030-20231027), incorporating Delegated Regulation (EU) **2023/2444** of 20 July 2023 (OJ 27.10.2023), <https://eur-lex.europa.eu/eli/reg_del/2023/2444/oj>.

### 5.1 Article 1, verbatim (consolidated)

> "1. The essential requirement set out in Article 3(3), point (d), of Directive 2014/53/EU shall apply to any radio equipment that can communicate itself over the internet, whether it communicates directly or via any other equipment ('internet-connected radio equipment').
> 2. The essential requirement set out in Article 3(3), point (e), of Directive 2014/53/EU shall apply to any of the following radio equipment, if that radio equipment is capable of processing, within the meaning of Article 4(2) of Regulation (EU) 2016/679, personal data, as defined in Article 4(1) of Regulation (EU) 2016/679, or traffic data or location data, as defined in Article 2, points (b) and (c), of Directive 2002/58/EC:
> (a) internet-connected radio equipment, other than the equipment referred to in points (b), (c) or (d);
> (b) radio equipment designed or intended exclusively for childcare;
> (c) radio equipment covered by Directive 2009/48/EC;
> (d) radio equipment designed or intended, whether exclusively or not exclusively, to be worn on, strapped to, or hung from any of the following:
> (i) any part of the human body, including the head, neck, trunk, arms, hands, legs and feet;
> (ii) any clothing, including headwear, hand wear and footwear, which is worn by human beings.
> 3. The essential requirement set out in Article 3(3), point (f), [...] shall apply to any internet-connected radio equipment, if that equipment enables the holder or user to transfer money, monetary value or virtual currency [...]."

Two changes from the 2022 original, both made by 2023/2444:
- The original read "personal data [...] **or traffic data and location data**". The consolidated text, with the M1 marker on Art. 1(2), reads "**or traffic data or location data**".
- Art. 3, application date: "It shall apply from **1 August 2025**". It was originally 1 August 2024.

Art. 2 derogations cover MDR/IVDR for (d)(e)(f), and aviation (2018/1139), vehicle type-approval (2019/2144) and road tolling (2019/520) for (e)(f). None of them applies here.

### 5.2 (a) "Internet-connected radio equipment"

Recital (5), verbatim:
> "(i) is capable itself to communicate over the internet, regardless if it communicates directly or via any other equipment ('internet-connected radio equipment'), i.e., such internet-connected equipment operates protocols necessary to exchange data with the internet either directly or by means of an intermediate equipment".

**ADCO RED guidance**, "Interpretation of 'internet-connected radio equipment' under the Radio Equipment Directive (RED)", Version 01.02.2026, by the Group of Administrative Co-operation under the RED (market surveillance authorities). It is non-binding and says it "is intended to be integrated in the RED Guide (when it is updated)". Hosted by the Spanish ministry: <https://digital.gob.es/content/dam/portal-mtdfp/avance-digital/telecomunicacion-e-infraestructuras-digitales/areas_interes/equipos-telecomunicacion/documents/Guia-interpretacion-Equipo-conectado-Internet.pdf>

- **Case 4.** The diagram shows a device with a "Non-Internet Ready" protocol talking wirelessly to "Intermediate equipment B", which connects to the internet:
  > "Is it internet-connected radio equipment? No. The equipment does not operate a protocol (open or proprietary) that allows communication over the internet. In this case the risk assessment performed by the manufacturer shall determine if the radio equipment is not capable to communicate with the internet or be accessed from the internet. Illustrative examples: Asset tracking using Sigfox, temperature sensor using LoRaWAN."
- **Case 5:** same "No" answer. Examples: "Standalone door lock using NFC, standalone light bulb using Zigbee, wireless headphones using Bluetooth".
- **Cases 1–2:** "Yes" where "The equipment operates a protocol (open or proprietary) that allows communication over the internet via intermediate equipment (indirectly connected)". Examples: hotel NFC door lock system, smart TV on Wi-Fi.
- The document also states: "it remains under the responsibility of the manufacturer to assess their radio equipment on a case-by-case basis."

**A contrary industry reading** (UL Solutions FAQ, secondary and non-official, <https://www.ul.com/resources/red-cybersecurity-requirements-faqs>):
> Q: "If you have a radio frequency (RF) product (A) that doesn't connect to the internet but communicates via RF protocol to another RF product (B) which connects to the internet through LAN/Wi-Fi, is product A within the scope [...]?" A: "Yes, Product A would be in scope. [...] Product A communicates with the internet via Product B and would therefore be in scope."

No official Commission FAQ on 2022/30 was found. The Commission RED page links no FAQ for the Delegated Regulation.

For this product (analysis of the ADCO criteria):
- The test is whether the *tag's own protocol* allows communication over, or access from, the internet once the station syncs.
- The proprietary encrypted LoRa frames to an offline station resemble ADCO Case 4.
- The same check applies to the BLE firmware-update path, for example a phone app relaying firmware downloaded from the internet. ADCO's Bluetooth headphones example (Case 5) answers "No".
- The manufacturer's risk assessment must document the conclusion.

### 5.3 (b) The wearable limb, and 3.3(e) without internet

Recital (12), verbatim:
> "Additionally, as regards the protection of personal data and privacy, radio equipment for childcare, radio equipment covered by Directive 2009/48/EC and wearable radio equipment pose security risks even in the absence of an internet connection. Personal data can be intercepted when that radio equipment emit or receive radio waves and lack safeguards that ensure personal data and privacy protection. [...] The radio equipment for childcare, the radio equipment covered by Directive 2009/48/EC and the wearable radio equipment should also ensure protection of personal data and privacy, when they are capable of processing [...] personal data [...] or traffic data and location data [...]. Article 3(3), point (e), of Directive 2014/53/EU should therefore apply to that radio equipment."

Recital (5) gives examples of wearables: "wrist watch, ring, wristband, headset, earphone or glasses". Recital (6) says implants are not wearables.

**Is "location data" the right limb?** Directive 2002/58/EC Art. 2(c) (consolidated 19.12.2009, <https://eur-lex.europa.eu/eli/dir/2002/58/oj>):
> "'location data' means any data processed in an electronic communications network or by an electronic communications service, indicating the geographic position of the terminal equipment of a user of a publicly available electronic communications service".

Analysis: a GNSS fix computed on the device and sent over a private LoRa link to an offline station may not fall within that network-based definition. The personal-data limb is broader. GDPR Art. 4(1) (<https://eur-lex.europa.eu/eli/reg/2016/679/oj>):
> "'personal data' means any information relating to an identified or identifiable natural person [...] an identifiable natural person is one who can be identified, directly or indirectly, in particular by reference to an identifier such as a name, an identification number, location data, an online identifier [...]".

A position linked to a tag ID assigned to a rider is information relating to an identifiable person. Encryption does not change whether the device is "capable of processing" it.

**Item 5 answer (from the text):**
- Art. 1(2)(d) requires no internet connection.
- A tag "designed or intended, whether exclusively or not exclusively," to be worn on a helmet (headwear) or vest (clothing), or strapped to the body, falls within (d).
- If it processes rider-linked position data, **Art. 3(3)(e) applies** to units placed on the market from 1 Aug 2025 to 10 Dec 2027.
- A variant intended *only* for board mounting is not covered by the wording of (d). That is a factual observation on the text, not a recommendation.
- Art. 3(3)(d) and (f) apply only if the tag is "internet-connected" (see 5.2); (f) also needs money transfer, which is absent here.
- The relevant harmonised standard is EN 18031-2:2024, with the restrictions in §2.3. Using its "no password" option, or applying it in part, brings in Art. 17(4) and a notified body.

### 5.4 (c) Dates and repeal

- Application: **1 August 2025** (Art. 3 as amended by 2023/2444).
- **Repealed by Commission Delegated Regulation (EU) 2026/339 of 16 February 2026** (OJ L, 29.4.2026), <https://eur-lex.europa.eu/eli/reg_del/2026/339/oj>. Art. 1: "Delegated Regulation (EU) 2022/30 is repealed with effect from 11 December 2027."
- 2026/339 recital (4): repeal is needed "to prevent radio equipment covered by Delegated Regulation (EU) 2022/30 from being simultaneously subject to requirements also concerning cybersecurity set out in Regulation (EU) 2024/2847 [...] with effect from the date from which Regulation (EU) 2024/2847 applies in full."
- 2026/339 recital (5), verbatim:
  > "The repeal of Delegated Regulation (EU) 2022/30 does not affect the Union market surveillance and control, under Directive 2014/53/EU, of the compliance of radio equipment with the essential requirements set out in Article 3(3), first subparagraph, points (d), (e) and (f), of that Directive, if that radio equipment was or is placed on the Union market between 1 August 2025 [...] and 10 December 2027, the day before Regulation (EU) 2024/2847 applies, and was subject to any of those essential requirements."
- The Commission RED page confirms: "The repeal will be effective as of 11 December 2027, corresponding to the date the CRA takes effect."

---

## 6. Cyber Resilience Act, Regulation (EU) 2024/2847

Sources:
- <https://eur-lex.europa.eu/eli/reg/2024/2847/oj> (OJ L, 20.11.2024). Only consolidated version: 20.11.2024. Corrigenda were published in 2025.
- Implementing Regulation (EU) **2025/2392** of 28 Nov 2025 (OJ 1.12.2025), technical descriptions of important and critical products: <https://eur-lex.europa.eu/eli/reg_impl/2025/2392/oj>

### 6.1 Dates (Art. 71(2))

> "This Regulation shall apply from 11 December 2027. However, Article 14 shall apply from 11 September 2026 and Chapter IV (Articles 35 to 51) shall apply from 11 June 2026."

The Regulation entered into force 20 days after publication on 20.11.2024.

Transitional rules, Art. 69:
- (1) EU type-examination certificates "regarding cybersecurity requirements for products with digital elements that are subject to Union harmonisation legislation other than this Regulation shall remain valid until 11 June 2028".
- (2) "Products with digital elements that have been placed on the market before 11 December 2027 shall be subject to the requirements set out in this Regulation only if, from that date, those products are subject to a substantial modification."
- (3) "By way of derogation from paragraph 2 [...] the obligations laid down in Article 14 shall apply to all products with digital elements [...] placed on the market before 11 December 2027."

Art. 14 requires manufacturers to notify actively exploited vulnerabilities and severe incidents through the single reporting platform. Deadlines: early warning "within 24 hours", notification "within 72 hours", final report "no later than 14 days after a corrective or mitigating measure is available" (for vulnerabilities).

"Placing on the market" applies per individual unit (Blue Guide §2.3, see §7). Units of the same type placed from 11 Dec 2027 must meet the full CRA.

### 6.2 Scope

- Art. 2(1): "applies to products with digital elements made available on the market, the intended purpose or reasonably foreseeable use of which includes a direct or indirect logical or physical data connection to a device or network."
- Art. 3(9): "'physical connection' means a connection between electronic information systems or components implemented using physical means, including through electrical, optical or mechanical interfaces, wires or radio waves".

Analysis: an internet connection is not required for CRA scope.

- Art. 3(1)–(2): a "product with digital elements" includes "its remote data processing solutions". 'Remote data processing' means "data processing at a distance for which the software is designed and developed by the manufacturer, or under the responsibility of the manufacturer, and the absence of which would prevent the product with digital elements from performing one of its functions". This is relevant to the station software.
- Art. 2(4): "This Regulation does not apply to equipment that falls within the scope of Directive 2014/90/EU" (marine equipment).

### 6.3 Default class or "important"

- Art. 7(1): products "which have the core functionality of a product category set out in Annex III shall be considered to be important products".
- **Annex III Class I, point 19**, verbatim: "Personal wearable products to be worn or placed on a human body that have a health monitoring (such as tracking) purpose and to which Regulation (EU) 2017/745 or (EU) No 2017/746 do not apply, or personal wearable products that are intended for the use by and for children".
- **2025/2392 technical description**, verbatim:
  > "Personal wearable products to be worn or placed on a human body that have a health monitoring purpose are products with digital elements that are worn on the body directly or via clothing or accessories and that can, regularly or continuously, sense and further process information, including body metrics, relevant to the user's health [...]. This category includes but is not limited to fitness trackers, smartwatches, smart jewellery, smart clothing and sports apparel that meet this description."
  > "Personal wearable products that are intended for the use by and for children are products with digital elements which can be worn or placed on the body, directly or via clothing or accessories, of individuals under the age of 14. This category includes but is not limited to child safety wearables."

Analysis of the text:
- A position-only tag that does not sense health-relevant information does not match the "health monitoring" description. That leaves it in the **default** category.
- If the intended use includes riders **under 14** (for example junior lessons at schools), it matches the children limb. It is then **Class I important**.

Conformity routes:
- **Default products**, Art. 32(1): "(a) the internal control procedure (based on module A) set out in Annex VIII", or B+C, H, or an EU certification scheme. Self-assessment is allowed.
- **Class I**, Art. 32(2): Module A is possible only if harmonised standards, common specifications or a European cybersecurity certification scheme (at least 'substantial') are applied in full. Otherwise B+C or H with a notified body.
- No Commission implementing decision citing CRA harmonised standards was found (SPARQL, 2026-10-06).

Other obligations: support period "at least five years" (Art. 13(8)); cybersecurity risk assessment documented (Art. 13(2)–(3)); technical documentation per Annex VII; EU DoC per Annex V.

### 6.4 Interplay with the RED Delegated Act

CRA recital (citing 2022/30), verbatim:
> "The essential cybersecurity requirements set out in this Regulation include all the elements of the essential requirements referred to in Article 3(3), points (d), (e) and (f), of Directive 2014/53/EU. [...] when the Commission repeals or amends Delegated Regulation (EU) 2022/30 [...] the Commission and the European standardisation organisations should take into account the standardisation work carried out in the context of Implementing Decision C(2022) 5637 [...]."

The repeal took the form of 2026/339 (§5.4). Result:
- Units placed **1 Aug 2025 – 10 Dec 2027**: RED 3.3(d)/(e)/(f) under 2022/30, plus CRA Art. 14 reporting from 11 Sep 2026.
- Units placed from **11 Dec 2027**: CRA in full; 2022/30 no longer applies.

---

## 7. "Making available on the market", rental, pilots and the R&D-kit exclusion

### 7.1 Definitions

- RED Art. 2(1)(9): "'making available on the market' means any supply of radio equipment for distribution, consumption or use on the Union market in the course of a commercial activity, whether in return for payment or free of charge".
- (10): "'placing on the market' means the first making available".
- (11): "'putting into service' means the first use of radio equipment in the Union by its end-user".
- RED Art. 1(1) covers "the making available on the market **and putting into service** in the Union of radio equipment".
- Art. 7: "Member States shall allow the putting into service and use of radio equipment if it complies with this Directive [...]".

### 7.2 Blue Guide 2022 (OJ C 247, 29.6.2022), verbatim

§2.2:
> "A product is made available on the market when supplied for distribution, consumption or use on the Union market in the course of a commercial activity, whether in return for payment or free of charge."
> "Commercial activity is understood as providing goods in a business related context. Non-profit organisations may be considered as carrying out commercial activities if they operate in such a context. This can only be appreciated on a case by case basis taking into account the regularity of the supplies, the characteristics of the product, the intentions of the supplier, etc. In principle, occasional supplies by charities or hobbyists should not be considered as taking place in a business related context."
> "The concept of making available refers to each individual product, not to a type of product".
> "Thus, a transfer of a product is considered to have taken place, for instance, in the circumstances of sale, loan, hire (45), leasing and gift."

Footnote 45, rental:
> "In case of the making available of a product taking place through renting, repeated renting of the same product does not constitute a new placing on the market. That product would need to be in compliance with the applicable Union harmonisation legislation at the time the first renting takes place."

§2.3, placing on the market:
> "Even though a product model or type has been supplied before new Union harmonisation legislation laying down new mandatory requirements entered into force, individual units of the same model or type, which are placed on the market after the new requirements have become applicable, must comply with these new requirements."

§2.3, cases where placing on the market is considered not to take place. The list includes:
> "manufactured for one's own use unless Union harmonisation legislation covers products manufactured for own use in its scope"
> "**transferred for testing or validating pre-production units considered still in the stage of manufacture**"
> "displayed or operated under controlled conditions (53) at trade fairs, exhibitions or demonstrations"

Footnote 53: "The prototype must be safe and under complete control and supervision. Controlled conditions would mean expert operators, restrictions to public contact with the product, avoiding inappropriate interaction with other neighbouring products etc."

§2.6, putting into service:
> "Putting into service takes place at the moment of first use within the Union by the end user for the purposes for which it was intended. The concept is used, for example, in the field of [...] Radio equipment [...] and results in the scope of Union harmonisation legislation being extended beyond the moment of making available of a product."
> "Where the product is put into service by an employer for use by his employees, the first use is considered as putting into service."
> The need to demonstrate compliance at putting into service applies to products "which have not been placed on the market prior to their putting into service (for example products manufactured for own use where own use is within the scope of the applicable Union harmonisation legislation)".

### 7.3 RED Guide (19 Dec 2018)

- §1.3: "When radio equipment is constructed for own use [...] it is not considered to be placed on the market."
- §1.5 cites the Blue Guide on trade fairs and RED Art. 9(2). It adds: "If the radio equipment contains a transmitter, the relevant national spectrum authorities have to be contacted if a manufacturer wishes to demonstrate the use of such equipment".

**RED Annex I point 4**, exact wording:
> "Custom-built evaluation kits destined for professionals to be used solely at research and development facilities for such purposes."

**RED Guide §1.6.2.5**, verbatim:
> "The exemption includes several elements and only if the products fulfil all the elements can be exempted [...]:
> **Custom-built**: i. A kit that has been built on the basis of a specific request from a specific customer or from a group of customers involved in a joint research and development project as for all or certain characteristics of the evaluation kit OR ii. A kit that has been built for the specific requirements of a specific customer or a group of customers involved in a joint research and development project [...]. The unique design and characteristics of the kit makes it solely suitable for that research and development project. If that evaluation kit is later on provided on a regular basis or once the kit is not used for that joint research and development project purpose, it can no longer be considered a custom-built evaluation kit.
> **Evaluation kits**: A printed circuit board with an integrated circuit and support components to produce a working circuit for evaluation and development.
> **Destined for professionals (customers), to be used solely at research and development facilities**: Research and development facilities meaning public or private research and development bodies.
> **For research and development purposes**: Evaluation kits to be used in testing for further development/ improvement of the function of the equipment under research and development."

Non-exempt examples given: "All devices/equipment used on a regular basis (such as laboratory equipment) [...]" and "Evaluation equipment for users in general in R&D departments".

Applying the cumulative elements to a pilot at a school with riders (analysis):
- *Evaluation kit = "printed circuit board ... for evaluation and development"*: a finished, enclosed wearable tag does not match.
- *Professionals*: riders and school customers are not R&D professionals.
- *"solely at research and development facilities ... public or private research and development bodies"*: a kite or wing school and open water are not R&D bodies.
- *Custom-built for a joint R&D project*: possible only if the school is formally a party to a joint R&D project; the other elements would still fail.

No guide text was found that applies Annex I(4) to field trials with members of the public.

Separately, the Blue Guide "pre-production units [...] transferred for testing or validating" carve-out concerns *placing on the market*. RED also regulates *putting into service* (Art. 1(1), 7; Blue Guide §2.6). Any transmitter operating outside RED compliance needs the national spectrum authority's permission (RED Guide §1.5 footnote).
- Italy's procedure for such permission: **UNVERIFIED**.
- Switzerland's procedure for such permission: **UNVERIFIED**.

CRA equivalents: Art. 4(2), prototypes at "trade fairs, exhibitions, demonstrations or similar events" with a visible sign; Art. 4(3), "unfinished software [...] made available only for a limited period required for testing purposes with a visible sign".

### 7.4 Switzerland (brief)

RED Guide §1.2.2.1:
- "A product placed on the market in Switzerland is not considered as being placed on the EU market".
- The EU–CH MRA, Annex 1, Chapter 7, as amended by Decision No 1/2017, adapts the RED obligations. For example, a manufacturer or importer "established within the territory of either the European Union or Switzerland" may hold the documentation and give its address.

Whether Switzerland has adopted equivalents of the RED Delegated Act or the CRA is **UNVERIFIED**; it was not researched.

---

## 8. Batteries Regulation (EU) 2023/1542

Sources:
- Regulation: <https://eur-lex.europa.eu/eli/reg/2023/1542/oj>.
- Consolidated 13.08.2026 (CELEX 02023R1542-20260813), with amendments M1 2024/1781, M2 **2025/1561** (due-diligence postponement) and M3 2026/1738 (end-of-life vehicles; amends Annex I restrictions).

### 8.1 Article 11 (applies from **18 February 2027**, Art. 96(2)(a))

Art. 11(1):
> "Any natural or legal person that places on the market products incorporating portable batteries shall ensure that those batteries are readily removable and replaceable by the end-user at any time during the lifetime of the product. [...] A portable battery shall be considered readily removable by the end-user where it can be removed from a product with the use of commercially available tools, without requiring the use of specialised tools, unless provided free of charge with the product, proprietary tools, thermal energy, or solvents to disassemble the product."

Instructions "shall be made available permanently online, on a publicly available website".

**Art. 11(2), wet-environment exemption, verbatim (text in force):**
> "By way of derogation from paragraph 1, the following products incorporating portable batteries may be designed in such a way as to make the battery removable and replaceable only by independent professionals:
> (a) appliances specifically designed to operate primarily in an environment that is regularly subject to splashing water, water streams or water immersion, and that are intended to be washable or rinseable;
> (b) professional medical imaging and radiotherapy devices [...] and in vitro diagnostic medical devices [...].
> The derogation set out in point (a) of this paragraph shall only be applicable where such derogation is required to ensure the safety of the user and the appliance."

**Art. 11(3):**
> "The obligations laid down in paragraph 1 shall not apply where continuity of power supply is necessary and a permanent connection between the product and the respective portable battery is required to ensure the safety of the user and the appliance or, for products that collect and supply data as their main function, for data integrity reasons."

Further paragraphs:
- Art. 11(6): definition of "readily replaceable".
- Art. 11(7): batteries must be available as spare parts "for a minimum of five years after placing the last unit of the equipment model on the market".
- Art. 11(8): "Software shall not be used to impede the replacement of a portable battery".
- "Portable battery" (Art. 3): "sealed, weighs 5 kg or less, is not designed specifically for industrial use".

**Commission guidelines C(2026) 5032 final, 14.7.2026**, "Commission guidelines to facilitate the harmonised application of provisions on the removability and replaceability of portable and LMT batteries in Regulation (EU) 2023/1542". Page: <https://environment.ec.europa.eu/publications/guidelines-facilitate-harmonised-application-provisions-removability-and-replaceability-portable-and_en>. PDF: <https://environment.ec.europa.eu/document/download/17491562-50cc-443a-897f-b50848ab0a8a_en?filename=C_2026_5032_1_EN_ACT_part1_v13.pdf>

- §3.2.1 lists five cumulative indicators: (i) "'specifically'"; (ii) "'primarily' [...] 'for the majority of the active service of the appliance' [...] not just an environment in which the device may only coincidentally or accidentally operate"; (iii) "'washable or rinseable'"; (iv) "'compromising safety': there is evidence in the product documentation [...]"; (v) "'no way to redesign' [...]".
- On IP ratings:
  > "'splashing water' [...] is equivalent to an IPX4 rating [...] 'water streams' is equivalent to IPX5 and IPX6 [...] 'water immersion' is equivalent to an IPX7 rating"
  > "the IP rating alone is not considered as sufficient".
  > "Other examples of wet appliances [...] can be wearable devices, such as wireless earbuds, heart rate monitor straps, smart glasses, or watches [...] if they meet the five indicators referred to above."
- §4.2, data integrity (Art. 11(3)): "the main function of the product needs to be data collection and supply, and that a loss of data integrity needs to be at stake". The examples given are professional weather stations, laboratory devices, cold-chain temperature and humidity sensors, CMOS backup batteries and quantum key distribution.
- §3.2.3 refers to an Art. 11(2)(c) for wearables ("if the conditions laid out in Article 11(2)(c) are met"). That point is **not yet in the consolidated text** (13.08.2026); see the next item.

**Pending Delegated Regulation C(2026) 5031 of 14.7.2026**, transmitted to the Council on 14/17 July 2026 (Council doc ST 12056/26, DELACT 119, <https://data.consilium.europa.eu/doc/document/ST-12056-2026-INIT/en/pdf>). It would replace Art. 11(2):
> "(a) appliances, including wearable devices, specifically designed to operate primarily in an environment that is regularly subject to splashing water, water streams or water immersion, and that are intended to be washable or rinseable; [...]
> (c) wearable devices for which the safety, durability, or water resistance may be compromised by user access to the battery and which: (1) due to their nature, size or form, are considered to be too small to allow the end-user to properly and safely handle a battery replacement; or (2) rely on a compact, sealed enclosure to maintain functional integrity, including protection against dust, and shock; [...]
> The derogations set out in points (a), (c), (d), (e), (f), (g) and (h) of this paragraph shall only be applicable where such derogation is required to ensure the safety of the user and the appliance."

Its recital (3):
> "Where the nature of the product hinders its redesign (anatomic or ergonomic considerations), it is justified that such small batteries be removable and replaceable only by independent professionals."

**Status: adopted by the Commission, under Parliament/Council scrutiny. Not found in the OJ as of 2026-10-06 (SPARQL), so not yet in force. UNVERIFIED** whether it will be published before 18 Feb 2027.

### 8.2 Other battery obligations

- **Labelling (Art. 13).**
  - General-information label (Part A of Annex VI) and capacity label for rechargeable portable batteries: "From 18 August 2026 or 18 months after the date of entry into force of the implementing act referred to in paragraph 10, whichever is the latest". The Art. 13(10) implementing act was not found in the SPARQL results, so the effective date is **UNVERIFIED**.
  - Separate-collection symbol "From 18 August 2025". If it would be smaller than 0.47 × 0.47 cm, a 1 × 1 cm symbol goes on the packaging instead.
  - Cd/Pb marking above the thresholds.
  - **QR code "From 18 February 2027"**.
  - Art. 13(7): if marking on the battery is not possible, use the packaging and accompanying documents.
- **Battery conformity, DoC and CE (Arts 17, 18, 20, 38, 41).**
  - Conformity assessment covers Arts 6 (substances), 9, 10, 12, 13 and 14 (Art. 17).
  - EU DoC per Annex IX "drawn up in electronic format" (Art. 18).
  - CE marking on the battery, or packaging and documents (Art. 20).
  - Battery manufacturer obligations (Art. 38) and importer obligations (Art. 41). These apply to whoever places the LiPo pack on the market, including an importer of a pack from outside the EU.
  - Analysis: who counts as "manufacturer" or "importer" of an incorporated battery was not checked against Commission FAQs: **UNVERIFIED**.
- **EPR and producer registration (Arts 55–56).**
  - "Producer" (Art. 3(47)) includes a person established in a Member State who supplies batteries "including those incorporated in appliances [...] for the first time under its own name or trademark", and a distance seller to end-users in another Member State.
  - Art. 55(2): "Producers shall only make available batteries, including those incorporated in appliances [...] on the market of a Member State, if they [...] are registered in that Member State."
  - Art. 56(3): distance sellers must appoint an "authorised representative for extended producer responsibility" in each Member State of sale.
  - Chapter VIII (EPR) applies from 18 August 2025 (Art. 96(2)(c)).
- **Due diligence (Arts 47–48).**
  - Art. 47: "This Chapter does not apply to economic operators that had a net turnover of less than EUR 40 million in the financial year preceding the last financial year, and that are not part of a group [...] which, on a consolidated basis, exceeds the limit of EUR 40 million."
  - Start date: "From 18 August 2027" (Art. 48(1) as amended by Reg. (EU) 2025/1561, <https://eur-lex.europa.eu/eli/reg/2025/1561/oj>).
  - A further simplification proposal COM(2025) 981 of 10.12.2025 is pending. Its content was not checked: **UNVERIFIED**.
- **Substances (Annex I).**
  - Mercury ≤ 0.0005 %.
  - Portable batteries Cd ≤ 0.002 %.
  - Portable batteries Pb ≤ 0.01 % "From 18 August 2024".

### 8.3 UN 38.3 (transport)

Source: IATA "Lithium Battery Guidance Document — Transport of Lithium Metal, Lithium Ion and Sodium Ion Batteries — Revised for the 2026 Regulations", based on the 2025-2026 ICAO Technical Instructions and the 67th (2026) IATA DGR. <https://www.iata.org/contentassets/05e6d8742b0047259bf3a700bc9d42b9/lithium-battery-guidance-document.pdf>

- "To be permitted in transport all lithium cell and battery types must have passed the applicable tests set out in Subsection 38.3 of the UN Manual of Tests and Criteria."
- Test summary:
  > "except for button cells installed in equipment (including circuit boards), manufacturers and subsequent distributors of cells or batteries and equipment powered by cells and batteries manufactured after 30 June 2003 must make available the test summary as specified in the UN Manual of Tests and Criteria, Revision 8, Part III, sub-section 38.3, paragraph 38.3.5."
  > "compliance may be achieved by placing the test summary on a website and providing a QR code or URL".
- Li-ion batteries contained in equipment ship under **PI 967**. Section II applies to cells ≤ 20 Wh and batteries ≤ 100 Wh. The detailed Section II marking and documentation exemptions were not extracted: **UNVERIFIED**.
- Road (ADR) and sea (IMDG) equivalents: not checked, **UNVERIFIED**.

---

## 9. RoHS, WEEE, GPSR, PPE and Marine Equipment (brief)

### 9.1 RoHS 2011/65/EU

Source: <https://eur-lex.europa.eu/eli/dir/2011/65/oj>

- Art. 7: manufacturers ensure EEE complies with Art. 4 (Annex II substances). They "draw up the required technical documentation and carry out the internal production control procedure in line with module A of Annex II to Decision No 768/2008/EC", draw up an EU DoC and affix CE.
- Art. 7(c): "Where other applicable Union legislation requires the application of a conformity assessment procedure which is at least as stringent, compliance [...] may be demonstrated within the context of that procedure. A single technical documentation may be drawn up".
- Records: keep the documentation and DoC for 10 years; keep a register of non-conforming EEE and recalls.
- Annex I category 11: "Other EEE not covered by any of the categories above."
- The DoC is combined with RED per RED Art. 18(3).

### 9.2 WEEE 2012/19/EU

Source: <https://eur-lex.europa.eu/eli/dir/2012/19/oj>

- Producers must register in the national register of each Member State where they place EEE, including distance sellers (Art. 16).
- Art. 14(4): mark EEE "preferably in accordance with the European standard EN 50419" with the crossed-out wheeled bin of Annex IX. "In exceptional cases, where this is necessary because of the size or the function of the product, the symbol shall be printed on the packaging, on the instructions for use and on the warranty of the EEE".
- Art. 17: an authorised representative is required in other Member States for distance sellers.
- Annex III categories: 5 "Small equipment (no external dimension more than 50 cm)", including "toys, leisure and sports equipment"; 6 "Small IT and telecommunication equipment".
- Italian national register procedures were not checked: **UNVERIFIED**.

### 9.3 GPSR (EU) 2023/988 (applies from 13 Dec 2024)

Source: <https://eur-lex.europa.eu/eli/reg/2023/988/oj>

- Art. 3 'product': "any item [...] supplied or made available, whether for consideration or not, **including in the context of providing a service**, which is intended for consumers or is likely, under reasonably foreseeable conditions, to be used by consumers even if not intended for them".
- Art. 2(1), harmonised products:
  > "Where products are subject to specific safety requirements imposed by Union law, this Regulation applies only to those aspects and risks or categories of risks which are not covered by those requirements. With regard to products subject to specific requirements imposed by Union harmonisation legislation [...]: (a) Chapter II does not apply insofar as the risks or categories of risks covered by Union harmonisation legislation are concerned; (b) Chapter III, Section 1, Chapters V and VII and Chapters IX to XI do not apply."
- Provisions that therefore **still apply** to a CE-marked radio product:
  - Chapter III Section 2. This includes Art. 19 (distance-sales information) and **Art. 20**: "The manufacturer shall ensure that, through the Safety Business Gateway, an accident caused by a product placed or made available on the market is notified, without undue delay [...]" covering "death or [...] serious adverse effects on that individual's health and safety".
  - Chapter VIII (Arts 33–37), including Art. 35 on direct recall notices.
  - Chapter VI (Safety Gate).
  - Chapter II, for risks not covered by RED.

### 9.4 PPE Regulation (EU) 2016/425

Source: <https://eur-lex.europa.eu/eli/reg/2016/425/oj>

- Art. 3(1)(a): PPE means "equipment designed and manufactured to be worn or held by a person for protection against one or more risks to that person's health or safety". It also covers (b) "interchangeable components [...] which are essential for its protective function".
- Annex I Category III includes "drowning". Essential requirements 3.4.1 (prevention of drowning) and 3.4.2 (buoyancy aids) apply.

**PPE Regulation Guidelines, 5th edition, October 2025** (Commission and PPE Expert Group): <https://single-market-economy.ec.europa.eu/document/download/ff1d0861-a59c-4415-94db-48e5631cb866_en?filename=PPE%20Regulation%20%28EU%29%202016_425%20Guidelines%20-%205th%20Edition%20October%202025.pdf>. Verbatim (same text in the 4th edition, Oct 2024):
> "PPE is used 'for protection' of the individual. Generally the equipment forms a shield between part of the body and the hazard [...] On the other hand, equipment warning against risks, but which do not have a protective function, such as stand-alone alarm devices e.g., gas detectors or oxygen depletion detectors, are not classed as PPE. However if these devices are integrated in the PPE then they are to be considered as integral part of the PPE."

The same Guidelines, on 3.4.1, note that lifejackets "must also satisfy [...] a light or sound-signalling device" where foreseeable conditions require. They also state: "Buoys and life jackets not carried permanently by people on board of aircrafts and ships are not subject to the PPE Regulation (see Article 2) but to other specific Directives (e.g. the Marine Equipment Directive 2014/90/EU)." The PPE Regulation itself, in Art. 2(2)(d), excludes PPE "for exclusive use on seagoing vessels or aircraft that are subject to the relevant international treaties".

How marketing claims bear on this (analysis):
- The PPE definition turns on what the equipment is "designed and manufactured [...] for": protection against a risk.
- A stand-alone tag described as an "awareness tool, not a certified distress device" matches the "warning, no protective function" description.
- Selling the tag integrated into a buoyancy or impact vest or helmet would make it "integral part of the PPE" under the Guidelines.

### 9.5 Marine Equipment Directive 2014/90/EU

Source: <https://eur-lex.europa.eu/eli/dir/2014/90/oj>

- Art. 3(1): "This Directive shall apply to equipment placed or to be placed on board an EU ship and for which the approval of the flag State administration is required by the international instruments".
- "EU ship" means "a ship flying the flag of a Member State and falling within the scope of the international conventions".
- RED Annex I(2) excludes "Marine equipment falling within the scope of Council Directive 96/98/EC" (now 2014/90/EU). CRA Art. 2(4) excludes MED equipment.
- Analysis: a rider-worn tag on a wing-foil or kite board is not equipment for an EU ship under the conventions. MED therefore does not apply, and the RED/CRA exclusions for marine equipment are not available either.

---

## 10. Timeline, 2025–2028 (dates from the texts above)

| Date | Event | Source |
|---|---|---|
| 15 May 2025 | EN 301 489-3 V2.3.2 / -17 V3.3.1 / -19 V2.2.1 cited (with restrictions) | 2025/893 |
| 1 Aug 2025 | 2022/30 applies (RED 3.3(d)(e)(f)) | 2022/30 Art. 3 as amended by 2023/2444 |
| 18 Aug 2025 | Battery separate-collection symbol; battery EPR Chapter VIII | 2023/1542 Art. 13(4), 96(2)(c) |
| 11 Dec 2025 | EN 300 220-2 V3.3.1 cited | 2025/2499 |
| 11 Jun 2026 | CRA Chapter IV (notified bodies) applies | CRA Art. 71(2) |
| 18 Aug 2026 | Battery labels Art. 13(1)–(3), or 18 months after the implementing act, whichever is later | 2023/1542 Art. 13 |
| 7 Sep 2026 | EN 50566 + A2:2025 cited (row 4b) | 2026/2003 |
| 11 Sep 2026 | CRA Art. 14 reporting applies, including to units placed before 11 Dec 2027 | CRA Art. 71(2), 69(3) |
| 15 Nov 2026 | 2025/893 point (2) deletions apply (rows not relevant here) | 2025/893 Art. 2 |
| 18 Feb 2027 | Batteries Art. 11 removability; battery QR code | 2023/1542 Art. 96(2)(a), 13(6) |
| 11 Jun 2027 | EN 300 220-2 V3.1.1 reference withdrawn (row 10 deleted) | 2025/2499 Art. 2 |
| 18 Aug 2027 | Battery due diligence (only operators ≥ EUR 40 M turnover) | 2023/1542 Art. 48 as amended by 2025/1561 |
| 11 Dec 2027 | CRA applies in full; 2022/30 repealed | CRA Art. 71(2); 2026/339 Art. 1 |
| 7 Mar 2028 | EN 50566 row 4a (without A2) withdrawn | 2026/2003 Art. 3 |
| 11 Jun 2028 | End of validity of other-legislation cybersecurity EU-type certificates | CRA Art. 69(1) |
| pending | Art. 11(2)(c) wearable battery derogation (C(2026) 5031) | Council ST 12056/26 |

---

## 11. Items marked UNVERIFIED (summary)

1. Whether RAK test report RSZ200716006-22B contains band-O measurements at powers above 13.26 dBm. Only the certificate and appendix were available.
2. Which individual EN 300 220-2 test results a lab or notified body would accept as re-usable after a power change (EG 203 367 Note 2).
3. Whether standards cited only under the LVD (EN 62368-1:2014, EN 62479:2010, EN 62311:2008) confer a presumption for RED Art. 3(1)(a).
4. EN 62479 time-averaging for the ~20 mW low-power exclusion; the content of EN 50566, EN 18031-2 and EN 62368-1 (paywalled, not read).
5. Any official Commission FAQ on 2022/30. Only the ADCO RED guidance v01.02.2026 and industry FAQs were found.
6. Whether "portable navigation systems" in RED Annex Ia could cover a GNSS tag.
7. The Art. 13(10) battery-labelling implementing act and the resulting label date; the content of COM(2025) 981; OJ publication of C(2026) 5031.
8. Who is the battery "manufacturer" or "importer" for an incorporated LiPo pack sourced outside the EU (Commission battery FAQ not checked).
9. PI 967 Section II details; ADR and IMDG.
10. National procedures in Italy and Switzerland: spectrum test permits, WEEE and battery registers, and Swiss equivalents of the RED Delegated Act and the CRA.

## 12. Source index (primary)

**EU legal acts**
- RED 2014/53/EU: <https://eur-lex.europa.eu/eli/dir/2014/53/oj>; consolidated 30.05.2026: <https://eur-lex.europa.eu/eli/dir/2014/53/2026-05-30/eng>
- Implementing Decision (EU) 2022/2191: <https://eur-lex.europa.eu/eli/dec_impl/2022/2191/oj>; consolidated CELEX 02022D2191-20261115
- Amendments to 2022/2191:
  - 2025/138: <https://eur-lex.europa.eu/eli/dec_impl/2025/138/oj>
  - 2025/893: <https://eur-lex.europa.eu/eli/dec_impl/2025/893/oj>
  - 2025/2499: <https://eur-lex.europa.eu/eli/dec_impl/2025/2499/oj>
  - 2026/2003: <https://eur-lex.europa.eu/eli/dec_impl/2026/2003/oj>
- LVD standards decision 2023/2723: <https://eur-lex.europa.eu/eli/dec_impl/2023/2723/oj>; consolidated CELEX 02023D2723-20260430
- EMCD standards decision 2019/1326: <https://eur-lex.europa.eu/eli/dec_impl/2019/1326/oj>
- Delegated Regulations on RED cybersecurity:
  - 2022/30: <https://eur-lex.europa.eu/eli/reg_del/2022/30/oj>
  - 2023/2444: <https://eur-lex.europa.eu/eli/reg_del/2023/2444/oj>
  - 2026/339: <https://eur-lex.europa.eu/eli/reg_del/2026/339/oj>
- CRA 2024/2847: <https://eur-lex.europa.eu/eli/reg/2024/2847/oj>; Implementing Regulation 2025/2392: <https://eur-lex.europa.eu/eli/reg_impl/2025/2392/oj>
- Batteries Regulation 2023/1542: <https://eur-lex.europa.eu/eli/reg/2023/1542/oj>; amending Regulation 2025/1561: <https://eur-lex.europa.eu/eli/reg/2025/1561/oj>
- Other acts:
  - GDPR 2016/679: <https://eur-lex.europa.eu/eli/reg/2016/679/oj>
  - ePrivacy 2002/58/EC: <https://eur-lex.europa.eu/eli/dir/2002/58/oj>
  - RoHS: <https://eur-lex.europa.eu/eli/dir/2011/65/oj>
  - WEEE: <https://eur-lex.europa.eu/eli/dir/2012/19/oj>
  - GPSR: <https://eur-lex.europa.eu/eli/reg/2023/988/oj>
  - PPE: <https://eur-lex.europa.eu/eli/reg/2016/425/oj>
  - MED: <https://eur-lex.europa.eu/eli/dir/2014/90/oj>
  - SRD Decision 2006/771/EC: <https://eur-lex.europa.eu/eli/dec/2006/771/oj>

**Commission and ADCO guidance**
- Blue Guide 2022: <https://eur-lex.europa.eu/legal-content/EN/TXT/?uri=CELEX:52022XC0629(04)>
- RED Guide 19.12.2018: <https://single-market-economy.ec.europa.eu/document/download/a0c7e4c5-27db-4c59-9c43-a380ed21563f_en?filename=20181219%20RED%20guide.pdf>
- Supplementary Guidance LVD/EMCD/RED: <https://ec.europa.eu/docsroom/documents/29121>
- RED page: <https://single-market-economy.ec.europa.eu/sectors/electrical-and-electronic-engineering-industries-eei/radio-equipment-directive-red_en>
- ADCO RED "internet-connected" guidance v01.02.2026: <https://digital.gob.es/content/dam/portal-mtdfp/avance-digital/telecomunicacion-e-infraestructuras-digitales/areas_interes/equipos-telecomunicacion/documents/Guia-interpretacion-Equipo-conectado-Internet.pdf>
- Battery Art. 11 guidelines C(2026) 5032: <https://environment.ec.europa.eu/publications/guidelines-facilitate-harmonised-application-provisions-removability-and-replaceability-portable-and_en>
- Draft Delegated Regulation C(2026) 5031: <https://data.consilium.europa.eu/doc/document/ST-12056-2026-INIT/en/pdf>
- PPE Guidelines, 5th edition: (URL in §9.4)

**ETSI deliverables**
- EN 300 220-1 V3.1.1 and V2.4.1; EN 300 220-2 V3.1.1, V3.2.1 and V3.3.1; EN 300 440 V2.2.1; EN 301 489-3 V2.3.2; EG 203 367 V1.1.1. All URLs are given in §3, §2 and §4.

**Industry and other sources**
- RAK certificate package: <https://downloads.rakwireless.com/LoRa/RAK4630/Certification/RAK4630_RAK4631_CE_Certification.zip>
- IATA lithium battery guidance 2026: <https://www.iata.org/contentassets/05e6d8742b0047259bf3a700bc9d42b9/lithium-battery-guidance-document.pdf>
- UL FAQ (secondary): <https://www.ul.com/resources/red-cybersecurity-requirements-faqs>

## 22. Conformity: CE, RED, CRA and related rules

This section sets out how the tag reaches the market: a self-declared CE marking under the Radio Equipment Directive, with harmonised standards applied in full so that no notified body is needed. ADR 0058 records the strategy; it stays Proposed until the questions in 22.9 are answered. The sources are in `hw/research/2026-10-06-conformity-eu.md` and `-ch-it.md`; every legal quote there has its URL. This is engineering analysis, not legal advice. A test lab, and for 22.6 a lawyer, should confirm it.

### 22.1 Bottom line

- **Conformity is required as soon as a tag is made available in a business context.** Selling, renting, and even lending free of charge all count as making a product available (RED Art. 2(1)(9); Blue Guide §2.2; Swiss FAV Art. 2(1)(f)). There is no small-volume exemption.
- **The target route is self-declaration: no notified body, and as few lab tests as the standards allow.** RED lets the manufacturer self-declare (Module A, Annex II) for every requirement where harmonised standards cited in the Official Journal are applied in full (Art. 17).
- **The certified module covers part of the work.**
  - The RAK4630's EU certificate (B2011135, notified body 1313) is RAK's own type examination, and it cannot carry our product's LoRa compliance:
    - it was assessed at 13.26 dBm with a 3.0 dBi rod antenna, while the tag runs 22 dBm with its own antenna. ETSI EG 203 367 §6.1 names output power and antenna as conditions that require re-assessment;
    - it was assessed against EN 300 220-2 V3.2.1, a version never cited in the Official Journal.

    So the tag needs its own LoRa radio test to EN 300 220-2 V3.3.1 **at any power**.
  - What the module does save:
    - RF design: no matching, PA or TCXO on our board, and a radio already proven at this frequency;
    - possibly the BLE radio test, if BLE stays inside the module's assessed conditions (22.3);
    - supporting evidence for EMC and safety.

  A discrete nRF52840 + SX1262 design would add RF layout risk and a full BLE test for a few euros per board. Keep the module.
- **The rough one-off budget** for a self-declared CE on the product version that is sold is €10–30k at an accredited lab, pending two or three quotes against the exact test list, plus the time to write the technical file (22.7).
- **Four items decide most of the cost and the risk:**
  - riders under 14 (22.5);
  - the "no password" option in the firmware (22.4);
  - where the manufacturer is established (22.6);
  - how the school pilot is set up (22.6).

### 22.2 What applies to the tag

| Requirement | Rule | Harmonised standard (OJ-cited, Oct 2026) | Route for the tag |
| --- | --- | --- | --- |
| LoRa spectrum use | RED Art. 3(2) | EN 300 220-2 **V3.3.1**: transmitter and receiver, band O, no receiver categories. V3.1.1 drops out on 11 June 2027 | Lab test on the final product with its antenna, at the maximum power the firmware can set |
| BLE spectrum use | RED Art. 3(2) | EN 300 328 V2.2.2 | Reuse the module's results only under equivalent conditions (22.3); otherwise test |
| GNSS receiver | RED Art. 3(2) | EN 303 413 V1.2.1 | Test. The u-blox MAX-M10S has its own DoC; the lab decides how much carries over |
| LoRa and BLE transmitting at once | EG 203 367 §6.2 | Within the radio tests | Avoided by design: the firmware never transmits BLE during a LoRa transmission (22.8; BLE is shore-only, ADR 0052) |
| EMC | RED Art. 3(1)(b) | EN 301 489-1 through -3 V2.3.2, -17 V3.3.1 and -19 V2.2.1 | Lab test, with performance criteria defined by the manufacturer (OJ notice 2). Always self-declarable |
| Electrical and battery safety | RED Art. 3(1)(a) | EN 62368-1 (LVD list) | Mostly documentation: cell certificates (IEC 62133-2, UN 38.3), charger limits, enclosure. Always self-declarable |
| RF exposure | RED Art. 3(1)(a) | EN 50566 (+A1, +A2) for body-worn devices; EN 62479 low-power exclusion | The exclusion applies at ≤ 20 mW average. At 22 dBm (158 mW) that needs ≤ 12 % airtime over the averaging window (commonly 6 minutes). The tag averages about 0.7 % (M2 batch). Firmware adds a 6-minute cap (22.8). EN 62479 is only LVD-cited and EN 50566 is the RED standard, so a calculation instead of a SAR test is likely but needs the lab's confirmation |
| Personal data and privacy | RED Art. 3(3)(e), Delegated Regulation 2022/30 | EN 18031-2:2024 | **Applies.** The tag is wearable (helmet, vest) and processes rider-linked positions, with or without internet (Art. 1(2)(d), recital 12). Self-declarable only without a "no password" option (OJ notice 2). From 1 Aug 2025 to 10 Dec 2027 |
| Network protection | RED Art. 3(3)(d) | EN 18031-1:2024 | Probably not applicable. The tag's proprietary LoRa link to an offline station matches "not internet-connected" in the market-surveillance group's guidance (ADCO, 01.02.2026, case 4). The risk assessment must say so |
| Cybersecurity from 11 Dec 2027 | Cyber Resilience Act (EU) 2024/2847 | None cited yet | Default class: self-assessment (Annex VIII), unless the tag is intended for children under 14 (22.5). Vulnerability reporting (Art. 14) applies from 11 Sep 2026 to every unit on the market |
| Removable battery | Batteries Regulation Art. 11, from 18 Feb 2027 | — | Exemption for appliances regularly immersed in water (Commission guidelines: five cumulative indicators; immersion ≈ IPX7). Document it. A wearable derogation is pending |
| Battery and electronics take-back | Batteries Regulation EPR, WEEE, Swiss VREG/VVEA | — | Producer registration: Italy Registro AEE (about €214) and battery register; Switzerland SENS (CHF 0.19 per unit) and INOBAT (CHF 1.60/kg). Small, but needs the manufacturer's entity settled |
| Hazardous substances | RoHS 2011/65/EU | — | JLCPCB parts are RoHS; keep supplier declarations in the technical file |
| Common charger | RED Art. 3(4), Annex Ia | — | Probably not applicable: the listed categories include "portable navigation systems", and a position tag without a display is not obviously one. If it were in scope, a USB-C receptacle would be required and the magnetic dock alone would not comply. Confirm with the lab (unverified) |

**Not applicable, provided the marketing stays as it is:**
- **PPE.** The tag is not personal protective equipment.
- **Marine Equipment Directive.** The tag is not ship equipment.
- **Medical devices.**

Calling the tag "an awareness tool, not a certified distress device" (spec 2) keeps it outside these.

**The station is a separate product** if it is sold. It is a Raspberry Pi with a Wi-Fi access point plus the LoRa modem, and once it syncs to the internet it is internet-connected (Art. 3(3)(d), EN 18031-1).
- The modem transmits SEEN at 14 dBm, close to the RAK4631's assessed 13.26 dBm. With an antenna of 3 dBi or less, it may stay inside the module's conditions.
- The station's own assessment comes later and is not covered here.

### 22.3 Making the most of the module

- **LoRa.** One EN 300 220-2 V3.3.1 test of the final product, at the highest power the firmware allows. The tag keeps **22 dBm**: dropping to 14 dBm would not avoid that test, and it costs coverage. On the placeholder upper-Como scenario, 60 batch runs each (2026-10-06):
- station delivery: 72 % → 70 %;
- alert detection p95: 10.3 s → 14.8 s;
- false lost-contact watches: 2.6× as many.
- **BLE.** Stay inside the module's assessment:
  - TX power ≤ 6 dBm (assessed 6.26 dBm);
  - an antenna of ≤ 2.23 dBi gain, of the same type as RAK's;
  - the firmware never transmits BLE during a LoRa transmission.

  Then the lab may be able to rely on the module's EN 300 328 results, which would save roughly €5–10k. The certificate lists BLE with an *internal* 2.23 dBi antenna, while the -I module used here feeds BLE through an IPEX connector, and which build RAK tested is unverified. The bench BLE antenna (spec 18) must be chosen to match.
- **Ask RAK for the test reports** behind B2011135 (RSZ200716006-22B):
  - Which build was tested, -I (IPEX) or -NI (pads), and with which BLE antenna?
  - Do the reports contain measurements above 13.26 dBm, or receiver data, that would reduce the LoRa test?
  - Has RAK re-tested to V3.3.1?

### 22.4 Cybersecurity is mostly firmware, and cheap now

EN 18031-2 (until December 2027) and the CRA (after) set requirements the firmware must meet anyway before units leave the lab (20.8).
- **No password-less access.**
  - The USB provisioning console (10.1) has no authentication today.
  - BLE provisioning must not offer a "no password" mode.

  Either case removes the presumption of conformity, so a notified body would be needed (OJ notice 2). Provisioning will be authenticated, for example by a per-device secret printed on the label, or by the dock's host proving possession of the deployment key.
- **Protected keys.** Per-device keys (ADR 0051) and nRF52840 access-port protection (20.8).
- **Signed updates** with rollback (ADR 0053). The CRA expects security updates for at least five years.
- **Data minimisation.** The tag broadcasts an ID and a position. A risk assessment documents why each field is needed, and the encryption (6).
- **Vulnerability handling.** A security contact, a software bill of materials (the `Cargo.lock` and `mix.lock` files already pin everything) and the CRA Art. 14 reporting process.

Self-assessing EN 18031-2 costs time, not lab fees. A lab assessment is €15–40k, which the self-declaration route avoids.

### 22.5 Riders under 14

The CRA makes "personal wearable products that are intended for the use by and for children" (under 14, Implementing Regulation 2025/2392) **important products, Class I**. From December 2027 such a product needs a notified body unless harmonised CRA standards exist and are applied in full; none are cited yet.

If junior lessons at schools are an intended use, the tag stays self-declarable only until 10 Dec 2027. After that it needs a notified body or must exclude under-14s in its intended purpose. This is Giorgio's decision (22.9).

### 22.6 Before CE: field days and the school pilot

- **Bench and own field tests (M6–M8)** are not placing on the market: own use, and pre-production units still in manufacture (Blue Guide §2.3).
- **Using the 869.40–869.65 MHz band is licence-free** in both countries:
  - Switzerland: RIR1008-09, 500 mW e.r.p., duty cycle ≤ 10 %;
  - Italy: PNRF note 110B, "libero uso".

  The tag meets the band's technical limits.
- **No source settles whether non-CE prototypes may use the band freely.** The M8 field days and the pilot both happen on Lake Como, in Italy, so the recommendation is:
  - **Italy, recommended:** a sperimentazione (Codice art. 123). It is granted by declaration, lasts up to 180 days, and is renewable. Fees are about €250–600 plus €150–350 for supervision; current amounts are unverified. It covers putting non-CE prototypes into use for both phases.
  - **Switzerland, only if trials happen there:** a radio-trial licence (VNF Art. 31). About CHF 500 a year, pro-rated for short trials. It needs a technical lead with an ETH/FH/HTL electrical-engineering diploma, and the equipment must not be made available on the market.
- **The school pilot (May–June 2027) has no settled answer.**
  - Lending tags to the school's riders counts as making them available, and the R&D evaluation-kit exclusion does not fit, since it requires professionals at R&D facilities.
  - The closest carve-out is "pre-production units transferred for testing or validating". A pilot run that way would look like:
    - units owned and supervised by Giorgio;
    - a written test agreement;
    - no fee;
    - a limited period;
    - units returned afterwards;
    - plus the Italian sperimentazione for the spot on Lake Como.

    That is defensible but not certain.
  - The only certain route is CE before the pilot, which is not realistic: rev C comes after the April float test. Giorgio's decision (22.9).
- **A Swiss manufacturer selling in Italy** needs an EU-established economic operator under Regulation (EU) 2019/1020 Art. 4: an importer, an authorised representative or a fulfilment provider. The EU–CH mutual recognition agreement does not clearly cover this. It also needs an EPR authorised representative for batteries in Italy (Art. 56(3), mandatory). An Italian manufacturer avoids both. Where the manufacturer is established is Giorgio's decision (22.9).

### 22.7 Cost and timeline

| Item | Estimate (EUR, 2026) | Note |
| --- | --- | --- |
| Pre-compliance kit: tinySA Ultra and a near-field probe set | ~350 | Own scans on rev B: harmonics, spurious emissions, buzzer and LDO noise near GNSS |
| One pre-scan chamber day on rev B | ~1,800–4,000 | Optional. Baudisch (DE) lists €1,760 per day; finds EMC problems before rev C |
| EN 300 220-2 V3.3.1, LoRa | 3,000–15,000 | Baudisch's €1,000 flat fee covers only four transmitter tests. V3.3.1 also needs the receiver suite, duty cycle and bandwidth. Get two or three quotes against the exact test list |
| EN 300 328, BLE | 0–10,000 | 0 if the module's results carry over (22.3; possible, not certain) |
| EN 303 413, GNSS | ~1,000–3,000 | Unverified; ask the lab |
| EN 301 489, EMC | 1,500–12,000 | Partly in the chamber day |
| EN 62368-1 safety review | 800–15,000 | Mostly documentation with certified cells |
| RF exposure | ~350, or 3,000–10,000 | A calculation (Baudisch lists an EMF assessment at €350) if the lab accepts the low-power exclusion; a SAR test to EN 50566 if not |
| EN 18031-2 | 0 (self-assessed) | €15–40k at a lab; avoided |
| Notified body | 0 | Avoided by applying harmonised standards in full |
| Producer registrations | a few hundred per year | Italy and Switzerland (22.2) |

- **Realistic total:** about €10–30k one-off for the version that is sold, pending quotes. No Swiss or Italian lab publishes prices; German labs do. A hardware change that affects radio or EMC needs a partial re-test. A firmware change does not, unless it changes radio parameters beyond the assessed envelope.
- **Timeline:**
  - rev B pre-scans in M6–M8;
  - rev C designed for compliance after the float test (21.1);
  - lab tests on rev C, a few weeks;
  - DoC and technical file;
  - then sale and rental.

  Units placed after 11 Dec 2027 follow the CRA instead of 2022/30. The technical file should be written so it serves both.

### 22.8 Design consequences, now

- **Hardware.** Rev C is the certified version. Keep the antennas inside the assessed gains: LoRa ≤ 3 dBi in the tested configuration, and BLE as in 22.3. Keep ESD protection on every exposed contact (done since rev A). Target IPX7 for the battery-removability exemption. Use cells with IEC 62133-2 and UN 38.3 reports.
- **Firmware:**
  - cap airtime at 10 % over any 6-minute window as well as the rolling hour, for the RF-exposure exclusion;
  - make the maximum TX power a build-time ceiling the lab tests at;
  - authenticate provisioning (22.4);
  - keep BLE inside the module's envelope and never transmit it during LoRa TX.
- **Documentation from M6 on:** a running technical file (`docs/conformity/`, Annex V), the risk assessment, and the firmware versions that affect compliance.

### 22.9 Open questions

1. Which legal entity is the manufacturer: Swiss, Italian, or both? (22.6)
2. First market: Italy, Switzerland, or both from the start?
3. School pilot: run it as Giorgio's supervised pre-production validation with a written agreement and an Italian sperimentazione, or move it after CE? (22.6)
4. Riders under 14: in the intended use or not? (22.5)
5. Will any field trial happen in Switzerland? Only then is a Swiss trial licence needed, with a technical lead holding an ETH/FH/HTL electrical-engineering diploma. (22.6)
6. Lab budget: is €10–30k for the sold version acceptable, pending quotes, with a pre-scan day on rev B?

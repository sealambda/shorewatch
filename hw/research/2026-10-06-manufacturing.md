# PCB fabrication and assembly options: rescue-beacon tag board

*Research date: 2026-10-06. All fee figures carry the source date shown. Labels used:*
**[F]** *published fact with source*, **[E]** *estimate (my arithmetic or an assumption)*, **[I]** *indicative only (formula superseded or no published formula)*.

Board under study: about 40 × 60 mm, 4 layers, 50 Ω RF traces, ENIG preferred, about 60–90 SMD placements, 25–35 unique parts, one-sided assembly. Key parts are the RAK4630 stamp module and a u-blox MAX-M10S GNSS module.

---

## 0. TL;DR

- **JLCPCB Economic PCBA fits the board.** It allows 4 layers, 1.6 mm green ENIG, quantities 2–50, single PCBs from 10 × 10 mm, and JLC's standard impedance stack-up. Standard PCBA costs about twice as much in fixed fees. It also requires a single PCB of at least 70 × 70 mm, so this board would have to be panelized. **[F]**
- **The fixed assembly fees are small and fully published:** setup $8.18, stencil $1.53, and $3.07 per unique *extended* part. That comes to **$46.55 for variant A** (12 extended parts) and **$34.27 for variant B** (8 extended parts). **[F]/[E]**
- **Estimated cost per board ex-import:**

  | | 5 | 10 | 20 | 50 |
  |---|---|---|---|---|
  | A (full) | $66 | $59 | $53 | $50 |
  | B (lean) | $55 | $49 | $44 | $42 |

  Adding Swiss VAT and clearance adds about 8–15 %. Adding Italian VAT and clearance adds about 23–28 %. **[E]**
- **The RAK4630 variant matters more than any fee.** The RF pad is connected only on the *no-IPEX* (-NI) variant, and that variant shows **0 stock** at JLC. The IPEX variant has 448 in stock at $16.93. **[F]**
- **The EU €150 duty exemption ended on 1 Jul 2026.** It doesn't matter here: every quantity in this study is above €150 and CHF 62, so normal import rules apply. Switzerland charges 0 % duty, 8.1 % VAT and a carrier fee. Italy charges 0 % duty (3.7 % if declared under 8543.70), 22 % VAT and a carrier fee. **[F]**

---

## 1. JLCPCB (fee structure current as of Sep 2026)

### 1.1 PCBA fee table

Source: [JLCPCB, *PCB Assembly Cost: What Does the Price Include?*](https://jlcpcb.com/help/article/pcb-assembly-price), last updated Sep 09, 2026. **[F]**

| Fee item | Economic PCBA | Standard PCBA |
|---|---|---|
| Setup fee | **$8.18** | $25.56 single-side / $51.12 double-side |
| Stencil | **$1.53** | $8.21 single-side / $16.42 double-side |
| SMT assembly | **$0.0016 / joint** (1–100k joints) | $0.0016 / joint (1–50k), then $0.0013, $0.0012 |
| Pre-reflow soldering | $0.016 / joint | $0.016 / joint |
| Manual assembly (THT) | $0.0164 / joint, plus **$3.58 hand-soldering labour per order** | same |
| Feeder loading | **$3.07 per unique *extended* part** | $1.53 per unique part, *basic and extended* |
| X-ray inspection (by component quantity) | 1–10 pcs $1.64/pc; 11–50 pcs $0.82; 51–200 pcs $0.49; 201–500 pcs $0.33; 501–1000 pcs $0.25; … | same |
| Packing | free | $0.50 + $0.00003 × area (cm²) |
| Fixture (rigid PCB) | — | $16.42 for 1–29 pcs (2 fixtures); $24.63 for 30–99 pcs |
| Handling fee | — | When both Economic and Standard are available, Standard must cost at least $14.93 more. Any shortfall is charged as a handling fee. |
| Single-board surcharge | — | Assembly fee of at least $0.48 per board |
| Confirm parts placement (optional) | $0.45 | $0.45 |
| Panel with more than one design | $8.21 | $8.21 |

- **The older FAQ figures are out of date.** The [PCB Assembly FAQs](https://jlcpcb.com/help/article/pcb-assembly-faqs) page still lists "$8.00 setup / $1.50 stencil / $0.0017 per joint / $3 per extended component". The price table above has the same "last updated" stamp but more precise figures, so I use the price table.
- **Preferred Extended parts are exempt from the Economic feeder-loading fee.** The same FAQ says they were formerly Basic parts. **[F]**
- **Neither key module is a Preferred Extended part.** The RAK4630 variants and the MAX-M10S (C4153167) are all `componentLibraryType: expand` with no preferred flag on their JLC part pages. Each therefore costs $3.07 to load. **[F]**

### 1.2 Economic vs Standard: which one fits this board

Source: [JLCPCB PCB Assembly Capabilities](https://jlcpcb.com/capabilities/pcb-assembly-capabilities). **[F]**

| | Economic | Standard |
|---|---|---|
| Sides | single-sided placement only | single and double |
| Layers | 2, 4, 6 | 1–32 |
| Order volume | **2–50 pcs** | 2–80,000 pcs |
| Single PCB size | **10 × 10 to 470 × 500 mm** | **70 × 70** to 460 × 500 mm |
| Panel size | up to 250 × 250 mm | 70 × 70 to 250 × 250 mm |
| Stack-up | "Standard stack-up only, special stack-up is not supported" | all |
| Castellated holes, gold fingers, edge plating | not supported | supported |
| Minimum package / IC pitch | 0402 / 0.4 mm | 0201 / 0.35 mm |
| Solder paste inspection (SPI) | no | yes |
| Build time | 1–3 days | 4 days or more |
| PCB finish allowed | 1.6 mm green: HASL or **ENIG**, 2–50 pcs. Other colours and thicknesses are HASL only, and some are limited to 30 pcs. | no limit |

What this means for the board:

- **Economic is the right service.** A 4-layer, 1.6 mm, green, ENIG board on JLC's *standard* impedance stack-up (the JLC04161H-7628 family) qualifies.
  - The capability page's layer column is rendered client-side. I infer that the 1.0, 1.2 and 1.6 mm rows of the second group are 4-layer, and that the 1.6 mm ENIG row allows 2–50 pcs.
  - A *custom* stack-up would force Standard.
  - The older FAQ says more than 30 pcs needs a panel. The capability table now says 2–50 pcs, so qty 50 should not need a panel. Confirm this at quote time.
- **Standard is a fallback only.** It requires single PCBs of at least 70 × 70 mm, so this board would need panelizing. Its estimated fixed fees are about **$97 (A) / $90 (B)** at qty 5, against $46.55 / $34.27 for Economic **[E]**:
  - setup, stencil and packing
  - $1.53 × *every* unique part
  - a $16.42 fixture
- **Check module reflow limits.** Economic reflows at a fixed **255 ± 5 °C**; Standard reflows at 240 ± 5 °C ([capabilities](https://jlcpcb.com/capabilities/pcb-assembly-capabilities)). If the RAK4630 or MAX-M10S datasheet caps peak reflow below that, Standard is forced. JLC lists both modules as Economic-assemblable, so this is probably fine. Confirm at quote time. **[F]/[E]**
- **A panelized PCB loses the flat sample price.** Its PCB price becomes "Engineering fee + board fee" ([extra charges, item 7](https://jlcpcb.com/help/article/in-what-cases-will-there-be-charged-extra)). **[F]**

### 1.3 Bare 4-layer PCB price (40 × 60 mm): **ESTIMATE, replace with a live quote**

I could not obtain an instant quote. The JLC cart pricing API (`/shoppingCart/calculationGoodsCostsNew`) refuses requests without a browser session. Published anchors:

- **$2 promo size limit.** The JLC homepage says "FR-4 PCBs 1–32 layers … From $2.00 / 5 pcs". Third-party guides say the $2 price covers **4–8-layer boards only up to 50 × 50 mm** ([Hack Club guide](https://highway.hackclub.com/guides/JLC-cost-optimizing)). A 60 mm side most likely falls outside that. **Shrinking the board to 50 × 50 mm or less would likely unlock the $2 / 5 pcs price.** **[F]/[E]**
- **Area rate.** The small-batch 4-layer board charge is $70.6/m² ([JLC, Mar 2024](https://jlcpcb.com/blog/special-discount-on-quality-4-layers-pcbs)). The board is 24 cm², or 0.0024 m², so that is about **$0.17 per board** plus an engineering fee. **[F]/[E]**
- **ENIG is now a paid upgrade.** From [Jul 30, 2026](https://jlcpcb.com/news/jlcpcb-pcb-osp-finish), OSP is the free default from 2 layers up. "ENIG is no longer offered as a free surface finish option". ENIG costs "approximately $20 per square meter" more. ENIG over 30 % of the board area is charged extra ([extra charges, item 5](https://jlcpcb.com/help/article/in-what-cases-will-there-be-charged-extra)). **OSP is a free alternative.** It is flat (good for LGA and stamp pads), but its shelf life is about 3 months, which is fine because JLC reflows the boards immediately. **[F]**
- **Impedance control** to ±10 % is offered on multilayer boards ([PCB campaign page](https://jlcpcb.com/pcb-campaign)) on JLC's standard stack-ups. **[F]**
- **Lead time.** 4-layer boards up to 100 × 100 mm take 2–5 days for 50 pcs or fewer, and 8 days above 50 pcs ([production time](https://jlcpcb.com/help/article/pcb-fabrication-services-and-production-time)). **[F]**

**PCB estimate used below [E]:** $15 (5 pcs), $20 (10), $27 (20), $40 (50). This includes an assumed engineering fee, ENIG and the standard impedance stack-up. Expect a range of roughly ±50 %. At these quantities the PCB is under 10 % of the total, so the error doesn't change the decision.

### 1.4 Key parts in JLC's library (snapshot 2026-10-06)

Source: the JLC part pages' embedded data. "Stock" is JLC's overseas stock count.

| Part | JLC # | Type | Stock | Unit price |
|---|---|---|---|---|
| RAK4630-**8**-SM-**I** (EU868, IPEX) | [C32315253](https://jlcpcb.com/partdetail/C32315253) | extended | **448** | $16.93 (1–9), $16.50 (10+) |
| RAK4630-**8**-SM-**NI** (EU868, no IPEX, RF pad) | [C41433974](https://jlcpcb.com/partdetail/C41433974) | extended | **0** | $18.80 (1–9), $18.32 (10+) |
| RAK4630-9-SM-I (US915, IPEX) | [C33033533](https://jlcpcb.com/partdetail/C33033533) | extended | 120 | $18.80 |
| RAK4630 US915 SKU 106010 (this matches the "~$21" in the brief) | [C7419180](https://jlcpcb.com/partdetail/C7419180) | extended | 0 | $22.06 (1–9), $21.50 (10+) |
| u-blox MAX-M10S-00B (LCC-18) | [C4153167](https://jlcpcb.com/partdetail/MAX-M10S-00B/C4153167) | extended | 589 | $10.77 (1–9), $10.51 (10+) |

- **RAK's own price is lower.** The [RAK store](https://store.rakwireless.com/products/rak4630-wisduo-lpwan-module) lists every RAK4630 variant at **$15.00**. Part codes: "8" = 800 MHz band (EU868/IN865/RU864), "9" = 900 MHz band. The assumed $21 is therefore conservative. JLC's EU868 IPEX part would save about $4 per board. **[F]**
- **The IPEX and no-IPEX variants are not interchangeable.** On *IPEX variants the LoRa RF pad is disconnected*. Only the -NI variant routes RF to the pad, where it needs a 50 Ω trace ([RAK forum](https://forum.rakwireless.com/t/rak4630-without-ipex/11997); [pin-37 stub thread](https://forum.rakwireless.com/t/rak4630-9-sm-i-lfxo-availability-pin-37-stub-with-ipex-variant-shield-can-material/17495)). **[F]**
  - **Board antenna:** needs the **-NI** variant. It shows 0 stock at JLC and at [LCSC](https://www.lcsc.com/product-detail/C41433974.html), so it has to be pre-ordered, globally sourced or consigned (§1.5).
  - **u.FL pigtail antenna:** the **-I** variant can be bought from JLC stock today.

### 1.5 Pre-order, global sourcing and consignment (relevant to RAK4630-8-SM-NI)

**Pre-order through JLC's supply chain** ([terms](https://jlcpcb.com/help/article/pre-ordering-parts-terms-conditions)) **[F]**
- Parts are stored free and are only usable once they arrive in JLC's warehouse.
- No cancellation after the quotation, and no refund for leftovers.
- If the supplier's lead time is 18 days or less, JLC buys without asking. Over 18 days, it asks by email first.

**Global sourcing** ([guide](https://jlcpcb.com/help/article/how-to-use-jlcpcb-global-sourcing-parts-service), [T&C](https://jlcpcb.com/help/article/global-sourcing-parts-order-terms-conditions)) **[F]**
- Review takes 1–3 business days, then **purchasing takes 9–20 business days**. The [parts sourcing page](https://jlcpcb.com/help/article/pcba-parts-sourcing-instruction) says 9–15 days.
- **"Modules … may require an additional 3%–30% fees for customs duty."**
- Moisture-sensitive modules may need baking at $8 per 48 h.
- No shipping charge into JLC. Unused parts can't be shipped to you.

**Consigning your own parts from Europe** ([user guide](https://jlcpcb.com/help/article/how-to-consign-parts-to-jlcpcb), [important note](https://jlcpcb.com/help/article/important-note-before-you-consign-the-part-to-jlcpcb)) **[F]**
- You ship to JLC's Hong Kong warehouse and the parts are legally *sold to JLC* at market price.
- **Fees:**

  | Fee | Amount | Refundable? |
  |---|---|---|
  | Handling | 2 % of declared value, **minimum $10** | no |
  | Import duty and 13 % CN VAT | deposit | yes, once the parts are used |
  | Clearance agent | **about $45** (parcel under 5,000 CNY), $85 above; $70 per 50 part numbers | no |
  | Retrieval | 30 % of value, minimum $30 | no |

- Free storage lasts 3 years, after which parts are forfeited. Only parts that already have a JLC number can be consigned.
- **[E]** Allowing for your own courier to Hong Kong (about $30–60), consigning one part type costs **about $85–115 in fixed fees**. That makes no sense at qty 5–20 unless you already hold the modules.

### 1.6 Lead time and shipping

- **Lead time.** Assembly starts right after the PCB is made: "90 % … finished within 24 hours, 48 hours at most" ([FAQ](https://jlcpcb.com/help/article/pcb-assembly-faqs)). Economic build time is 1–3 days, and 4-layer PCBs take 2–5 days. Expect **about 5–8 working days to ship, plus DHL Express (about 3–5 days)**. Pre-order or global sourcing adds 9–20 business days *before* the order can be placed. **[F]/[E]**
- **Shipping cost.** Calculated at checkout by weight, destination and method ([shipping cost](https://jlcpcb.com/help/article/how-much-does-shipping-cost)). No published table. **Estimate: $22 (5 boards), $24 (10), $27 (20), $35 (50) by DHL Express. Verify at checkout.** **[E]**
- **Global Standard Direct Line.** Every shipment on this method is treated as B2C ([EU customs FAQ, Q9](https://jlcpcb.com/help/article/eu-customs-reform-faq)). **[F]**

### 1.7 Who pays VAT and duty

- **Default: the buyer pays at import.** "All duties and taxes for international shipments are the responsibility of the customer" ([Customs, Duties and Taxes](https://jlcpcb.com/help/article/customs,-duties-and-taxes)). The same page lists the Swiss threshold as **CHF 5** (of tax). **[F]**
- **EU, via IOSS.** JLC registered for IOSS on 9 Jul 2021. It collects VAT at checkout for *individual* customers' orders of **$170 or less** ([EU VAT rules](https://jlcpcb.com/help/article/eu-vat-e-commerce-rules-&-adjustments)). All orders in this study are larger, so VAT is collected at import. **[F]**
- **EU, via DDP.** If you choose a DDP method, JLC "will automatically calculate, collect, and pay" VAT, duty *and the carrier's duty and tax disbursement fee* at checkout. It claims partner-discounted disbursement fees ([EU customs FAQ, Q7–Q8](https://jlcpcb.com/help/article/eu-customs-reform-faq)). **[F]**
- **Switzerland** isn't covered by IOSS. The recipient pays at import.

---

## 2. PCBWay and Seeed Fusion

**PCBWay** **[F]**
- **Pricing is quote-based.** The instant quote "include[s] the tooling, laser cut steel stencil, and labor"; turnkey adds the parts cost ([Assembly FAQ](https://www.pcbway.com/assembly-faq.html)).
- **No fee formula is published,** and there is no per-unique-part fee schedule.
- **Headline offer:** "Only $29 for 20pcs PCBA & Component sourcing … 24h delivery" ([PCB assembly page](https://www.pcbway.com/pcb-assembly.html)). The conditions behind it are **not verified**: it probably covers labour only for simple boards.
- **Sourcing by MPN** from global distributors (turnkey or partial turnkey). There is no fixed library, so a RAK4630-8-SM-NI could be bought from RAK or a distributor.
- **Consigned-part overage rules:**
  - 0603 and larger passives: at least 50 pcs, plus 30 over the build quantity.
  - 0402 and smaller: at least 100 pcs, plus 50.
  - Expensive ICs: 1–5 spare.
- Turnaround starts only once all parts and the PCB are ready.
- A human review takes about 1–2 business days ([third-party summary](https://skills.sh/aklofas/kicad-happy/pcbway)).
- **No minimum quantity** is stated.

**Seeed Fusion** **[F]**
- No minimum order. Free shipping on all PCBA orders. No operation fee on orders over 100 pcs ([Seeed PCBA page](https://www.seeedstudio.com/pcb-assembly.html)).
- "Fast turnkey from 7 working days" using the Open Parts Library, which has over 150,000 parts. OPL parts may carry supplier minimum order quantities, for example buying 50 to use 1 ([Seeed OPL post](https://www.seeed.cc/post/the-biggest-ever-open-parts-library-over-150000-parts-for-seeed-fusion-pcba)).
- Older articles quote "from $25 set-up fee and $0.01–0.3 soldering fee per component" ([embedded-lab](https://embedded-lab.com/blog/?p=14125)). That is **dated, so treat it as [I].**
- Pricing is otherwise quote-based.
- **No evidence of a Seeed–RAKwireless sourcing partnership.** RAK parts *are* in JLC's library (§1.4), and a JLCPCB news item references a JLC × RAK collaboration on the RAK2270. I saw that only in a search snippet and did not verify it.

---

## 3. EU options (all **[I]**)

### Aisler (DE/NL), "Amazing Assembly"

Source: the [pricing post](https://community.aisler.net/t/our-simple-pricing), current revision 2026-02-06.

**Bare boards [F]:** 4-layer 1.6 mm ENIG Budget = **€14.00 job fee + €0.13/cm² × quantity**, sold in sets of 3. Prototype stencil = €5.00 + €0.095/cm².

**Assembly:**
- From late January 2026, assembly is priced as task-based "Sum of (Task Quantity × Task Unit Price)", and the **unit prices are not published**.
- Customer-supplied parts cost **€15 per part number**. Minimum 3 boards, shipping is free, and lead time is about 6–9 business days or more for 4-layer ([assembly page](https://aisler.net/en/products/assembly)).
- **Superseded formula (post revisions up to 2026-01-26), used for an indicative price:** €90 setup and handling, plus **€0.38 × placements × quantity**.

**Indicative price** (75 placements, BOM at the same ≈€38.5 per board as variant A; real EU distributor prices at these quantities are likely higher) **[I]**:

| Item | 5 boards | 10 boards |
|---|---|---|
| PCB | 6 boards (sets of 3) ≈ €32.7 | 12 boards ≈ €51.4 |
| Stencil | €7.3 | €7.3 |
| Assembly | €90 + €142.5 | €90 + €285 |
| Parts | €192.5 | €385 |
| **Total** | **≈ €465, about €93 per board** | **≈ €819, about €82 per board** |

- Both totals are ex VAT. No customs applies for Italy.
- Switzerland is still an import from DE/NL, so 8.1 % VAT and a clearance fee apply.
- Aisler publishes its 4-layer stack-up, but you need to check whether impedance tolerance is guaranteed.

### Eurocircuits (BE), "PCB Proto"

Source: the [PCB Proto page](https://www.eurocircuits.com/pcb-assembly-proto/).

- 1–5 boards, 2 or 4 layers. Bare boards ship in 3 working days, assembled boards in 6. No tooling charge and no minimum order charge. Stencil included. All parts are sourced by Eurocircuits, or you can supply your own. **[F]**
- **The proto service "ignore[s] the options typically needed for series production", and Eurocircuits chooses the finish ("our choice of ENIG or HAL").** Controlled impedance is not part of the proto spec, so **it fails the 50 Ω requirement as offered**. **[F]**
- Their full pooling service, with impedance control, needs the online calculator. No price formula is published.
- **Indicative only, low confidence:** about **€700–1,100 for 5 assembled boards including parts**. Get a calculator quote before relying on this. **[I]**

---

## 4. Import

### Switzerland

- **Customs duty: 0 %.** Industrial tariffs were abolished on 1 Jan 2024 for HS chapters 25–97, whatever the origin ([SECO](https://www.seco.admin.ch/en/industrial-tariffs-abolition)). **[F]**
- **VAT: 8.1 %.** It applies to goods plus transport, plus clearance fees. **Tax amounts up to CHF 5 aren't collected**, which corresponds to goods worth up to about **CHF 62** at 8.1 % ([BAZG](https://www.bazg.admin.ch/en/courier-by-post-online-shopping-mail-order-importation-companies)). DHL quotes the limit as CHF 61. **[F]**
- **DHL Express Worldwide:** clearance is included in the freight, but there is a **disbursement fee of CHF 19.00** if you have no ZAZ (central customs) account. On DHL Economy Select, informal clearance (VAT value under CHF 1,000) costs CHF 19.00, and formal clearance costs CHF 39.50 ([DHL CH](https://mydhl.express.dhl/ch/en/help-and-support/customs-clearance-advice/duties-and-taxes/customs-information-for-private-customers.html)). **[F]**
- **Swiss Post (postal or GLS channel):** **CHF 16.00** basic fee for non-EU origin (CHF 1.50 less when paid online), **plus 3 % of the value**, **capped at CHF 70** ([Swiss Post](https://www.post.ch/en/receiving-mail/import-customs-clearance)). **[F]**
- A VAT-registered Swiss business can reclaim import VAT as input tax.

### Italy

- **VAT: 22 %** on goods plus transport plus duty.
- **Duty depends on the HS code JLC declares for the PCBA** (third-country rates, [TheTradeHub TARIC mirror](https://www.thetradehub.eu/en/customs/taric/8543709099)) **[F]**:
  - **0 %** for 8534.00 (bare PCBs), 8517.62 / 8517.79 (data transmission apparatus and parts), 8526.91.20 (radio-navigation receivers) and 8473.30.20.
  - **3.7 %** for 8543.70.90.
  - JLC's own example lists HS 853400 for PCBs ([EU customs FAQ](https://jlcpcb.com/help/article/eu-customs-reform-faq)).
- **Carrier fee for advancing duty and VAT, for Italy** ([EU customs FAQ, Q4](https://jlcpcb.com/help/article/eu-customs-reform-faq)) **[F]**:
  - **DHL:** 2.5 % of the amount advanced, **minimum €16**, or €5 when the duty and tax is under €5.
  - **UPS:** 3 %, minimum €18.45.
  - **FedEx:** 2.5 %, minimum €15.
- **EU low-value reform** (context only: every order in this study is above €150, so standard tariffs apply) **[F]**:
  - Council Regulation (EU) 2026/382 abolished the €150 duty exemption from **1 July 2026**.
  - For **B2C consignments of €150 or less**, a **temporary flat duty of €3 per HS code / item line** applies from 1 Jul 2026 until 1 Jul 2028 ([Andersen](https://be.andersen.com/en/news/the-end-of-the-eur-150-customs-duty-exemption-the-european-union-introduces-a-flat-rate-eur-3-duty-on-small-parcels); [JLC FAQ](https://jlcpcb.com/help/article/eu-customs-reform-faq)).
  - IOSS still only handles VAT, so the €3 is paid at import unless you ship DDP.
  - B2B consignments always go through formal clearance at the normal tariff.
  - An **EU-wide handling fee** (about €2) is expected **by 1 Nov 2026**, with details still to come ([KPMG](https://kpmg.com/us/en/taxnewsflash/news/2026/03/agreement-reform-eu-customs-code.html); JLC FAQ).
  - **Italy's own €2 contribution** on non-EU shipments of €150 or less was moved from 1 Jul to **1 Oct 2026** by DL 107/2026. It can stack with the €3 EU duty ([fisco7](https://www.fisco7.it/2026/08/partenza-rinviata-al-1-ottobre-per-il-contributo-spedizioni-extra-ue/), [edotto](https://edotto.com/articolo/tassa-sui-piccoli-pacchi-dal-1-ottobre-possibile-cumulo-tra-contributo-italiano-e-dazio-ue)).
- A VAT-registered Italian business (B2B, with a VAT number at checkout) reclaims import VAT.

---

## 5. Estimated cost per board at JLCPCB (Economic PCBA)

**Assumptions [E]:**

- **Variant A (full):** about 30 unique parts, 12 of them extended. BOM $45 per board (includes the RAK4630). About 300 solder joints. **5 X-ray-class leadless parts per board:** the RAK4630 stamp, the MAX-M10S LCC, an LGA IMU, an LGA barometer, and one QFN/DFN.
- **Variant B (lean):** the IMU, barometer, vibration driver and one other extended part are not fitted. That leaves about 26 unique parts, 8 of them extended. BOM $38 per board, about 255 joints, and 3 X-ray-class parts per board.
- **X-ray:** charged on the *total count* of leadless parts in the order, at the bracket price. If JLC counts boards instead of parts, X-ray drops to about $0.8–1.6 per board.
- **PCB:** estimates from §1.3. **Shipping:** DHL estimates from §1.6.
- **FX:** 1 CHF = $1.25, 1 EUR = $1.17.
- **No THT parts**, so there is no $3.58 hand-solder fee.
- **Not included:** purchase minimums and attrition on extended parts, which could add about $5–20 per order at qty 5.

### 5.1 Fixed fees vs per-board costs

| Var | Qty | Assembly fixed (setup + stencil + ext. loading) | PCB (est.) | DHL ship (est.) | **Fixed total** | Fixed / board | Variable / board (BOM + joints + X-ray) | **Per board ex-import** | Per board CH (+CHF 19 disb. + 8.1 % VAT) | Per board IT (+DHL disb. + 22 % VAT, 0 % duty) |
|---|---|---|---|---|---|---|---|---|---|---|
| A | 5 | $46.55 | $15 | $22 | $83.55 | $16.71 | $49.58 (X-ray $4.10) | **$66.29** | $76.41 | $84.62 |
| A | 10 | $46.55 | $20 | $24 | $90.55 | $9.05 | $49.58 (X-ray $4.10) | **$58.63** | $65.76 | $73.41 |
| A | 20 | $46.55 | $27 | $27 | $100.55 | $5.03 | $47.93 (X-ray $2.45) | **$52.96** | $58.43 | $65.54 |
| A | 50 | $46.55 | $40 | $35 | $121.55 | $2.43 | $47.13 (X-ray $1.65) | **$49.56** | $54.05 | $60.84 |
| B | 5 | $34.27 | $15 | $22 | $71.27 | $14.25 | $40.87 (X-ray $2.46) | **$55.12** | $64.34 | $70.99 |
| B | 10 | $34.27 | $20 | $24 | $78.27 | $7.83 | $40.87 (X-ray $2.46) | **$48.70** | $55.01 | $61.28 |
| B | 20 | $34.27 | $27 | $27 | $88.27 | $4.41 | $39.88 (X-ray $1.47) | **$44.29** | $49.07 | $54.97 |
| B | 50 | $34.27 | $40 | $35 | $109.27 | $2.19 | $39.88 (X-ray $1.47) | **$42.06** | $45.95 | $51.69 |

*Assembly fixed fees: A = 8.18 + 1.53 + 12 × 3.07 = $46.55. B = 8.18 + 1.53 + 8 × 3.07 = $34.27. The joint fee is about $0.41–0.48 per board.*

**Order totals ex-import [E]:**

| | 5 | 10 | 20 | 50 |
|---|---|---|---|---|
| A | $331 | $586 | $1,059 | $2,478 |
| B | $276 | $487 | $886 | $2,103 |

### 5.2 Break-even

- **Fixed fees fall from about $15–17 per board at qty 5 to about $2.2–2.4 at qty 50.** Above qty 20, the per-board cost is about 90 % BOM.
- **Marginal saving per board (variant A):**
  - 5 → 10: −$7.7
  - 10 → 20: −$5.7
  - 20 → 50: −$3.4
- **Lean vs full:** B is $11.2 per board cheaper at qty 5 and $7.5 at qty 50. That is $12.28 less in extended-loading fees per order, plus $7 less in BOM and fewer X-ray parts per board.

### 5.3 Sensitivities [E]

- **RAK4630-8-SM-I bought from JLC stock at $16.93** instead of the assumed $21: about −$4 per board. It cannot be used if LoRa RF is routed on the PCB (§1.4).
- **RAK4630-8-SM-NI:** pre-order or global sourcing adds 9–20 business days. Global sourcing may add 3–30 % "customs duty" on modules, which is +$0.6 to +$6 per board. Consigning adds about $85–115 per shipment.
- **X-ray counted per board** instead of per leadless part: −$2.5 (A, qty 5) to −$0.8 (A, qty 50) per board.
- **OSP instead of ENIG:** saves the ENIG upgrade (likely a few dollars per order).
- **Board at 50 × 50 mm or less:** may unlock the $2 / 5 pcs PCB price, a saving of about $10 or more at qty 5.
- **DDP:** prepays Italian or EU VAT, duty and disbursement at JLC checkout, possibly at a discounted disbursement fee.
- **Customs classification:** if JLC declares 8543.70.90, Italian duty is 3.7 %, about +$2–3 per board.

### 5.4 Fees that dominate at small quantities (qty 5, variant A)

1. **Extended-part feeder loading:** $36.84 (12 × $3.07). This is about 80 % of the assembly fixed fees. Each extended part you remove or swap for a Basic or Preferred part saves $3.07 per order.
2. **Shipping plus clearance or disbursement:** about $22 DHL plus CHF 19 (≈ $24) in Switzerland, or about €16–20 in Italy. Together about $41–46 per order.
3. **X-ray on leadless parts:** about $20.50 at 5 boards (25 parts × $0.82) if charged per component. The bracket price falls with volume.
4. **The 4-layer PCB base or engineering fee:** about $15 (est.), and possibly higher with ENIG.

Italian VAT (22 %) is the largest add-on in absolute terms, but it is proportional to the order rather than fixed, and a VAT-registered business can reclaim it.

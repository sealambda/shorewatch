# Q4: JLCPCB reflow vs. MAX-M10S (245 °C) and U.FL-R-SMT-1 (250 °C)

Researched 2026-10-15. Each claim carries a URL and a quote. **UNVERIFIED** marks anything without a source.

## TL;DR

- JLCPCB publishes one fixed "reflow temperature" for each service: Economic **255 ± 5 °C (not adjustable)**, Standard **240 ± 5 °C**. It does not publish a profile (TAL, ramps), and it does not say whether the number is the oven setpoint or the peak on the board.
- JLCPCB does flag heat-limited parts. Each part carries a `PCBA Type` of "Economic and Standard" or "Standard Only", and one Standard-Only part forces the whole order onto Standard. **Both of our parts are marked "Economic and Standard"**, so the order page will **not** warn us. JLC's flag does not appear to be driven by the datasheet. For the MAX-M10S one could argue JLC missed the limit because the data sheet only cites J-STD-020 and the 245 °C figure appears only in the integration manual. That explanation fails for the U.FL: Hirose's data sheet states "250°C max", and the part is still listed as Economic-eligible. The RAK4630 (C32315253) is also "Economic and Standard".
- u-blox treats 245 °C as the peak of its *recommended* profile, and its warning is strong: "Exceeding the peak temperature of the recommended soldering profile may permanently damage the device." Under J-STD-020 (Pb-free), the MAX-M10S body (≈10.1 × 9.7 × 2.5 mm, ≈245 mm³) falls in the **250 °C** class (thickness > 2.5 mm) or the **260 °C** class (1.6–2.5 mm). So 245 °C sits below the standard's classification temperature for this package size. It is u-blox's own margin, not the J-STD-020 Tc.
- I found no public report of a MAX-M10S (or a U.FL) failing after JLC Economic, and no report of one surviving it. The only field data point is a MAX-M10 tracker with 50 units assembled by **Aisler**, which reported no failures.
- **Recommendation:** order **Standard PCBA**, chosen for margin rather than routing, because nothing on the BOM forces Standard (240 ± 5 °C covers both parts' limits at nominal). Let JLC add the edge rails, or panelize 1×2 with rails, to meet the 70 × 70 mm minimum. Add a PCBA remark that asks for peak ≤ 245 °C at the module per UBX-20053088 Table 46. Check the live quote for the extra cost (see §4).

---

## 1. JLCPCB published profiles and options

| Item | Economic | Standard | Source |
|---|---|---|---|
| Reflow temperature | "255+/-5 °C （not adjustable)" | "240+/-5 °C" | https://jlcpcb.com/capabilities/pcb-assembly-capabilities |
| Single PCB size | "10 × 10 mm to 470 × 500 mm" | "70 × 70 mm to 460 × 500 mm" | same |
| Panel size | "10 × 10 mm to 250 × 250 mm" | "70 × 70 mm to 250 × 250 mm" | same |
| Qty | 2–50 pcs | 2–80,000 pcs | same |
| SPI | none | included | same |
| Edge rails / fiducials | not required | required | same |
| Build time | 1–3 days | ≥ 4 days | same |

- **Profile shape:** JLC publishes none (no TAL, ramp or soak) for either service. The T&C says only "The 10-zone reflow oven is used in the SMT line." https://jlcpcb.com/help/article/61-Terms-and-Conditions-of-JLCPCB-Assembly-Service
- **Fixed or per board:** Economic is explicitly "not adjustable". For Standard, JLC says neither whether it profiles per board nor whether it accepts a customer profile (**UNVERIFIED**).
- **Setpoint or measured peak:** **UNVERIFIED.** JLC's own explainer gives paste-to-oven examples that read like setpoints ("high (~217 °C) at about 245 °C … The oven is generally set slightly above the melting point"): https://jlcpcb.com/help/article/reflow-soldering-principles-and-precautions. In a convection oven the board peak usually sits below the zone setpoint, but JLC publishes no thermocouple data, and I found none from anyone else.
- **Low/medium-temperature paste (Standard only):** medium "210 ± 5°C" (≈ USD 32), low "180 ± 5°C" (≈ USD 80). The service is for "temperature-sensitive components", but the joints "may have lower mechanical strength". Medium is selected under Advanced Options; low is requested in the PCBA remark. https://jlcpcb.com/help/article/medium-low-temperature-solder-paste-service. Not needed here: SAC at 240 °C already meets both limits, and weaker joints are a poor trade for a wearable that must survive shock.
- **Flagging at order time:** each part page shows `PCBA Type`.
  - MAX-M10S-00B, C4153167: "PCBA Type: Economic and Standard", "MSL 4", Extended. https://jlcpcb.com/partdetail/C4153167
  - MAX-M10S-00B-01, C24834155: "Economic and Standard". https://jlcpcb.com/partdetail/C24834155
  - U.FL-R-SMT-1(80), C88374 (the one our BOM uses, per `hw/parts/ufl.toml` / `hw/parts/jlc_cpl.toml`): "Economic and Standard", "MSL 1". https://jlcpcb.com/partdetail/C88374
  - Counter-example showing the flag exists: ESP32-S3-WROOM-1-N16R8, C2913202, is "Standard Only". https://jlcpcb.com/partdetail/3198300-ESP32_S3_WROOM_1N16R8/C2913202
  - Effect: "If your design includes any parts marked as 'Standard Only', the design will not be eligible for the Economic PCBA service". https://techoverflow.net/2024/04/10/jlcpcb-pcb-assembly-list-of-known-standard-only-parts/ (that list says "Some U-BLOX Bluetooth modules (but not all U-BLOX modules)" and gives no reason).
  - **Why parts get flagged:** no official JLC article. The esp32.com thread (bot-blocked; quoted from the search-engine snippet) says: "when someone reached out to their support they indicated that the datasheet states 250C, which is above their 255+-5C standard for economic assembly." https://www.esp32.com/viewtopic.php?t=37921. A V1E forum user (2022-10-11): "That service lists the reflow temperature as 255 … WS2812B datasheet reflow peak is 240 … Fortunately jlcpcb assembly have a 'Standard PCBA' that you can optionally select with reflow temp of 240." https://forum.v1e.com/t/pcb-design-good-or-bad-idea-to-use-multilayer-gnd-pads-to-stitch-plane-and-connect-led/34635/7
  - Strongest evidence that the flag is not datasheet-driven: U.FL-R-SMT-1(80) is rated "250°C max" in Hirose's data sheet, yet it is "Economic and Standard". The esp32.com claim says 250 °C parts get pushed to Standard.
- Inconsistency: ESP32-S3-MINI-1 (C9900015247) shows "Economic and Standard" (https://jlcpcb.com/partdetail/C9900015247), although the thread above says it used to be Standard-only. JLC's flag is a per-part judgment and does not appear to be applied consistently. **Do not rely on it.**
- **Heat-sensitive or manual-solder options:** neither the capabilities page nor the T&C covers heat-sensitive components. The only manual services mentioned are wire soldering and stacked parts ("a small additional charge for this manual soldering service"). The T&C discourages rework: "Secondary processing is not recommended … since the secondary processing is all carried out manually." I found no service for hand-soldering one specific SMD part (**UNVERIFIED**; ask support).
- **Liability:** "we will compensate based on the soldering fee we charge"; "the compensation would not cover the cost of the entire board." (T&C, URL above). A cooked GNSS module is effectively our own risk.

## 2. Real-world evidence and u-blox's wording

**u-blox, integration manual UBX-20053088 R05** (local PDF, pp. 85–87):
- p. 85: "Reflow soldering procedures are described in the IPC/JEDEC J-STD-020 standard [7]."
- p. 85: "CAUTION. Risk of device damage. Exceeding the peak temperature of the recommended soldering profile may permanently damage the device."
- p. 85: "The final soldering temperature chosen at the factory depends on additional external factors such as the choice of soldering paste, size, thickness and properties of the base board, etc."
- Table 46, p. 86–87: preheat max 3 °C/s, 60–120 s, end 150–200 °C; "Time limit above 217 °C liquidus temperature 40 – 60 s"; "Peak reflow temperature 245 °C"; cooling max 4 °C/s. The table gives no tolerance band.
- p. 87: "The module can also tolerate an additional reflow cycle for rework purposes."
- p. 87: "Using a hot air gun is an uncontrolled process. It can lead to overheating and severely damage the module."

**u-blox, data sheet UBX-20035208 R08** (local `max-m10s.pdf`):
- §8.2 p. 19: "Reflow soldering is described in the IPC/JEDEC J-STD-020 standard [5]."
- §7 p. 18: "Moisture sensitivity level (MSL) … 4", with footnote "For MSL standard see IPC/JEDEC J-STD-020 and J-STD-033".
- The data sheet itself gives no peak number. That probably explains JLC's "Economic and Standard" listing (**UNVERIFIED** inference).

**Reading:** u-blox writes 245 °C as the peak of its *recommended* profile, not as an absolute maximum. But it pairs that profile with a "may permanently damage" caution, gives no headroom figure, and publishes no Tc for the MSL 4 classification (**UNVERIFIED** what peak u-blox qualified at). Treat it as a limit we must not exceed.

**Hirose U.FL-R-SMT-1** (local `u.fl-r-smt-1.pdf`, 2016 rev.): "Reflow soldering should be performed at a printed circuit surface temperature of 250°C max." Its figure shows "250 ç max. for 10 seconds", with 230 °C / 220 °C markers at "50 seconds max." / "60 seconds max.", and "Reflow cycles 2 times". Hirose measures at the PCB surface at the terminals. At 255 ± 5 °C the profile can exceed that; at 240 ± 5 °C it cannot.

**Field reports:**
- MAX-M10 tracker UT-GPS: "The first revision uses the u-blox MAX-M10 GPS module … 10 hand-assembled prototypes … 50 assembled units were ordered from Aisler … 35 of which have been deployed in Central African Republic." https://github.com/MSF-Telecom/UT-GPS. This is evidence that Aisler assembles the module successfully. It reports nothing about reflow failures either way.
- I found **no** public report (Reddit, EEVblog, GitHub, Meshtastic forum) of a MAX-M10S or U.FL being assembled at JLC *Economic*, successfully or not. GitHub code search for `C4153167` needs a login (the agent hook also blocks the `gh` CLI), so I could not enumerate BOMs. **UNVERIFIED** both ways.
- I found no JLC-support statement about the actual board peak on Economic beyond "255 ± 5" (**UNVERIFIED**).
- Other u-blox modules with a 245 °C peak (NEO-M9N, etc.): I could not confirm their manuals' numbers (**UNVERIFIED**).

## 3. J-STD-020 classification temperature for the MAX-M10S package

J-STD-020 Pb-free Tc table, as reproduced in TI SNOA549D ("These specifications meet IPC/JEDEC J-STD-020"), https://ti.com/lit/pdf/snoa549:

| Thickness | < 350 mm³ | 350–2000 mm³ | > 2000 mm³ |
|---|---|---|---|
| < 1.6 mm | 260 | 260 | 260 |
| 1.6–2.5 mm | 260 | 250 | 245 |
| > 2.5 mm | 250 | 245 | 245 |

"Package volume excludes external terminals … Dwell time max within 5°C of peak temperature: 30 sec."

The MAX-M10S data sheet's Table 21 gives A = 10.1 (10.0–10.7), B = 9.7 (9.6–9.8) and height C = 2.5 mm (2.2–2.7). That is a volume of about 10.1 × 9.7 × 2.5 ≈ 245 mm³, which is < 350 mm³. So:
- If the module counts as ≤ 2.5 mm thick: **Tc = 260 °C**.
- If it counts as > 2.5 mm thick (max 2.7 mm): **Tc = 250 °C**.
- **245 °C is not the J-STD-020 Tc for this package class.** 245 °C appears in the table only for ≥ 350 mm³ volumes. u-blox's 245 °C is therefore a recommended assembly peak with built-in margin. It is not a value read off J-STD-020. Under J-STD-020 the user's peak must stay ≤ Tc, and Tc carries a +5/−0 °C supplier tolerance (Infineon KBA, page 403 to WebFetch, quoted from the search snippet: "Peak Temperature tolerance is +5/-0 °C of Classification Temp (Tc)": https://community.infineon.com/t5/Knowledge-Base-Articles/Recommended-Reflow-for-Cypress-Parts-Information/ta-p/248767).
- Caveat: the module is a laminate with a metal shield, not a moulded IC. Which "thickness" applies, and whether u-blox classified it at 250 or 260 °C, is **UNVERIFIED**. u-blox's own caution outranks the generic table.

## 4. Options for a 42 × 43 mm, 4-layer, 5-piece order

Fee figures (July 2025, third-party): Economic "8 USD setup fee", "1.50 USD stencil fee", "3 USD feeder loading fee per Extended Parts component"; Standard "25 USD setup fee for single-sided assembly", "8.66 USD stencil fee", "1.50 USD feeder loading fee for all parts". https://blog.poly.nomial.co.uk/2025-07-05-tips-for-getting-pcbs-made-with-jlcpcb.html (check the live quote).

| Option | Peak seen by module | Cost / effort | Risk / notes |
|---|---|---|---|
| **A. JLC Standard PCBA, JLC adds rails** | 240 ± 5 °C (≤ 245 at worst) | Setup + stencil ≈ USD +24. Feeder fees differ: Standard is $1.50 × every BOM line, Economic is $3 × Extended lines only. Net depends on the BOM, so check the live quote. Also add rail area (board becomes ≥ 70 × 70 mm), plus ≥ 4 days build | Meets u-blox and Hirose at nominal, adds SPI. The 240 ± 5 tolerance only just touches 245. Add a remark asking for peak ≤ 245 °C (whether JLC honours it is **UNVERIFIED**). The T&C says that for boards "smaller than 70mmx 70mm or missed edge rail on standard PCBA service, JLCPCB will select a suitable production method for edge rail" (T&C URL above). |
| A'. Standard with our own 1×2 or 2×2 panel plus rails and fiducials | same | Same fees; we control the rails; fewer panels to order | Panel min 70 × 70 mm. A 2 × 1 panel (≈ 86 × 43) still needs rails to reach 70 mm on the short side. |
| B. Economic, MAX-M10S and U.FL left DNP, hand-soldered | Iron only: Hirose allows "350˚C for 5 seconds"; u-blox warns against hot air | Cheapest at JLC; plus about 30 min/board, a bake for the MSL 4 parts (J-STD-033), and a GNSS-placement jig | LCC pads are side-accessible, but hand joints under the module can't be inspected. u-blox discourages hot air. Adds variability on a safety device. JLC can't place parts it doesn't solder, so we would need to buy the modules separately. |
| C. Economic as-is (trust JLC's "Economic and Standard" flag) | 255 ± 5 °C setpoint (true board peak **UNVERIFIED**) | Cheapest | Exceeds the u-blox recommended peak by 5–15 °C on paper and can exceed Hirose's 250 °C. No field data. Contradicts the spec's "datasheet validation" gate. Not recommended. |
| D. Aisler (DE) | Per job; staff: "We can accommodate all of these requirements … contact our support staff prior to placing the order" (2023-10-06) https://community.aisler.net/t/mems-microphone-soldering/3177 | Higher unit cost (**UNVERIFIED** quote); EU, fast | Proven on 50 MAX-M10 units (UT-GPS, above). Stencils are only 100 µm (per the search summary of https://aisler.net/products/assembly; not fetched). |
| E. Eurocircuits (BE) | Per job: "Solder profiles need to be optimised for each individual assembly job … The component that has the lowest maximum temperature allowance will define the maximum temperature." https://www.eurocircuits.com/technical-guidelines/assembly-manufacturing-technology/reflow-soldering/ | Highest prototype pricing (**UNVERIFIED** quote) | Explicitly profiles to the weakest part. |
| F. PCBWay | Its assembly-capabilities page gives a generic "peak of 210°C-230°C" (looks like a SnPb template), https://www.pcbway.com/pcb_prototype/SMT_Assembly_Capabilities.html | Similar to JLC Standard | No published Pb-free production profile and no stated policy on customer profiles (**UNVERIFIED**); would need to ask. |

## Recommendation

1. Order **JLC Standard PCBA** (option A or A'). It is the only JLC route whose published temperature (240 ± 5 °C) stays within both u-blox's 245 °C and Hirose's 250 °C. On a 5-board order it costs tens of dollars more, and it brings SPI with it.
2. In the PCBA remark: "MAX-M10S (U?) MSL 4: bake per J-STD-033 if floor life exceeded; reflow peak ≤ 245 °C, TAL(217 °C) 40–60 s per u-blox UBX-20053088 Table 46; single reflow, top side." Ask support to confirm the actual measured board peak on the Standard line. That answer closes the setpoint-vs-board-peak **UNVERIFIED** item.
3. Do **not** treat JLC's "Economic and Standard" flag as validation. Write the 245/250 °C limits into the review and the BOM notes so that a future switch to Economic gets caught.
4. Open item: the **RAK4630** (C32315253) is listed "Economic and Standard" (https://jlcpcb.com/partdetail/C32315253), so it does not force Standard. I could not find RAK's own reflow limit (**UNVERIFIED**). If it is ≤ 250 °C, it is a further reason for Standard.

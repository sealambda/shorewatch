# 09 — Ordering rev B at JLCPCB

Spec 21.6, 21.9, ADRs 0067 and 0124. Claude prepared the files; **Giorgio reviews and places the order.** Nothing is ordered automatically. Replaces procedure 08 for the order: rev B is the same circuit as rev A on a smaller board (spec 21.9).

## Before ordering

0. **Gate** (spec 21.10, ADR 0123). The firmware is tested on the WisBlock reference kit, and `hw/validation/REPORT.md` says "ready to order" for the schematic and the PCB, or Giorgio has accepted every open finding.
1. **Settle the open items** (spec 19), unchanged from procedure 08:
   - **Reflow.** Economic reflows at 255 ± 5 °C. U4, J3 and BZ1 are too weak for that and are soldered by hand, with J2 (procedure 18). Two parts JLC places have no published limit: **FL1** (the GNSS SAW filter) and **U3** (the RAK4630). Send the questions at the end of this procedure, and **do not order on Economic until both allow 260 °C**. If FL1 does not, choose between another filter and Standard PCBA (ADR 0124, Open questions) and tell Claude: the files change either way.
     `just hw-fab` also names eight small semiconductors whose makers publish no peak. J-STD-020 classes packages that small (under 2.5 mm thick and 350 mm³) at 260 °C, so they do not hold the order.
   - **Tooling holes.** Economic needs two or three unplated 1.152 mm holes in opposite corners, and JLCPCB drills its own where the design has none. It does not say where, or whether it shows them first. Our free-looking corner holds the charger (U1) and C1. Send the third question below and **do not pay before the answer**. If JLCPCB cannot use our M2 holes, tell Claude: we place the holes ourselves, which changes the board.
   - **Parts to solder by hand.** Order U4, J3, BZ1 and J2 from LCSC (part numbers and quantities in spec 18), with spares of the cheap three.
   - **Charger thermal vias (informational).** U1's exposed pad has four 0.3 mm vias inside the paste opening, tented on the bottom (ADR 0059). If JLCPCB asks for them plugged, or for the paste aperture split, tell Claude: the footprint changes, not the order.
   - **Reference kit.** One RAK4631 and one RAK19007, ordered separately (spec 18), if not already done.
   - **USB-C (ADR 0080, amended).** No change to rev B: the CC pull-downs sit on a separate USB-C port board, ordered later with the enclosure prototypes (spec 23.6, 23.10).
2. **Save the board in KiCad** if it is open: the export reads `hw/tag/tag-rev-b.kicad_pcb` from disk, so unsaved edits are not in the Gerbers.
3. **Generate the files:**
   ```sh
   just hw-fab     # empties and rewrites hw/out/fab/
   ```
   It refuses to write anything unless rev B has no DRC errors or warnings, full netlist parity, a landing JLC offset and no reflow limit below 260 °C for every part JLC places, and none of them on the bottom. `hw/out/fab/` should then contain exactly:
   - `tag-rev-b-gerbers.zip`: 10 layers (F/In1/In2/B.Cu, F.Paste, F/B.Silkscreen, F/B.Mask, Edge.Cuts), the drill file `tag-rev-b.drl`, its drill map and the job file;
   - `tag-rev-b-bom.csv`: a header and 29 part lines, without U4, J3, BZ1 and J2;
   - `tag-rev-b-cpl.csv`: a header and 52 placements, all `Top`.
4. **Open the zip in KiCad's Gerber viewer** (GerbView). Check that the layers line up, the outline is closed, holes sit on their pads, and the bottom silkscreen (test-pad and jumper labels, revision, the Sealambda mark) reads mirrored, as seen from below. In F.Paste, the pads of U4, J3, BZ1 and J2 have **no openings**: paste there would leave bumps under a part soldered by hand.

## Order options (JLCPCB)

| Setting | Value |
| --- | --- |
| Layers | 4 |
| Dimensions | As JLC reads them from the Gerbers; they must match `hw/tag/review.md` (Board) |
| Thickness | 1.6 mm |
| Impedance control | Yes, stack-up **JLC04161H-7628** (the 0.36 mm RF feed is 50 Ω on it; also set in the board's Board Setup). If the form does not let you pick it with Economic assembly, stop and tell Claude (validation F-081) |
| Via covering | **Tented**, as in the Gerbers: U1's thermal vias rely on the bottom tenting (spec 19) |
| Surface finish | **OSP** (free), if the form offers it with Economic assembly: JLC's capability table lists only HASL and ENIG there, its newsroom says OSP is used (2026-10-26). If not, **ENIG** (paid), never HASL: it is not flat enough for U1 and U6. For ENIG, first set the copper finish in KiCad's Board Setup and tell Claude, because the job file and `layout.FINISH` both say OSP; then export again |
| Solder mask colour | **Green** for Economic with ENIG (JLC's table). Otherwise the board stack-up's (Board Setup), green while it names none. `just hw-colours` renders JLC's seven side by side; set the chosen one in the stack-up so the README renders follow it. Every colour fits: black and white need a 0.13 mm mask web, and DRC enforces 0.13 mm (spec 21.8). J3's mask opening spans its three pads on purpose |
| Quantity | 5 |
| PCB assembly | Yes: **Economic**, top side only |
| Tooling holes | As JLCPCB answered in step 1 (F-081). Repeat the answer in the PCBA remark |
| Stock | JLCPCB's own, shown on the order's BOM page, not LCSC's: the two differ, and a part at 0 on LCSC may be plentiful at JLCPCB. The scarce one is U3 (199 on 2026-12-17) |
| Edge rails | **None** with Economic. Only if the order goes to Standard PCBA, which needs them and a panel frame (the board is under 70 × 70 mm; F-080): ask for the rails on the **top and bottom edges** (the 42 mm ones: J1's dock pads at the top, J5's motor pads at the bottom). Breaking a rail off flexes the board beside it: no ceramic capacitor is within 3.2 mm of those edges (nearest parts, pad edge to board edge: D4 1.15 mm, D5 1.3 mm, R17 1.4 mm, Q4 2.0 mm). **Not left and right:** C5, a 10 µF 0603 on the LDO output lying across the break line, is 1.0 mm from the right edge, and J2, BZ1 and J3 are 0.5–0.7 mm from theirs |
| Confirm parts placement | **Yes** |

Upload `tag-rev-b-bom.csv` and `tag-rev-b-cpl.csv` when asked.

## Placement preview: check these by eye before paying

JLCPCB shows each part on the board. The CPL corrections (`hw/parts/jlc_cpl.toml`) are computed from footprints and are the same as rev A's. They cannot prove polarity where JLC's footprint numbers pads differently. U4, J3, BZ1 and J2 must **not** appear. Check:

| Ref | Part | What must be true |
| --- | --- | --- |
| D1 | SMF5.0A TVS | Cathode band towards VBUS: the dock pad J1.1 side |
| D2, D6 | H5VU13U ESD arrays | The wide pad (pin 3, GND) of the part on the footprint's wide pad |
| D3, D4 | 1N4148W | Cathode band towards VSYS or 3V3 (the supply side), not the MOSFET drain |
| D5 | Red LED | Cathode on pad 1, the end where the silkscreen outline is closed (it goes to the module pad P1.03) |
| U1 | BQ24073 QFN | Pin-1 dot matches the footprint's pin-1 marker |
| U2 | RT9080 LDO | Pin 1 (VIN) as in the footprint |
| U3 | RAK4630 | Pin 1 where the silkscreen dot is |
| U6 | LSM6DSVETR | Pin-1 marker matches. There is no U5 or U7: both were removed (ADR 0139) |
| U8 | P25Q32SH flash | Pin-1 dot matches |
| Q1–Q4 | AO3401A / AO3400A | Three legs on the three pads, gate on pad 1 |

If a part is wrong, correct the rotation in JLCPCB's tool, and tell Claude the part and the correction so `hw/parts/jlc_cpl.toml` can be fixed.

## Paste back

- What GerbView showed (step 4), and anything that looked wrong.
- Qualcomm's and RAK's answers on reflow, and JLCPCB's on the tooling holes and U1's thermal vias.
- The JLCPCB order number and the options chosen, especially Economic or Standard, the finish and the quantity.
- Any parts you rotated in the preview, with the angle.
- The quoted total, to update spec 21.6's estimates.

## Questions to send first

**To Qualcomm** (RF360 product support; the part was EPCOS's):

> We plan to use the SAW filter B39162B4300F210 (B4300, 1575.42 MHz). Its data sheet (version 2.1, August 25, 2011, p. 6) cites the soldering profile "S_6001" but does not include it. Could you send us that profile, or tell us the maximum peak temperature at the solder pads and the time allowed above 245 °C? Our assembler reflows at 255 ± 5 °C, so up to 260 °C. Is that allowed for this part, and how many times? Is the part still in production?

**To RAKwireless** (support):

> We plan to have the RAK4630-8-SM-I placed by an assembler whose lead-free reflow peaks at 255 ± 5 °C, so up to 260 °C. The data sheet gives no reflow profile. What is the maximum peak temperature for the module, the time allowed above 217 °C and above 245 °C, the number of reflow passes, and its moisture sensitivity level?

**To JLCPCB** (support):

> We plan an Economic PCBA order for a 4-layer board of 42 × 38 mm. It already has three unplated 2.2 mm holes, centred 2.75 mm from the edges in three of its corners (two of them diagonally opposite). Can those serve as the tooling holes? If not, where exactly would you add your 1.152 mm holes, and will you show us the positions before production? The fourth corner is full of parts and tracks. Also: can Economic PCBA be combined with the stack-up JLC04161H-7628 and with the OSP finish?

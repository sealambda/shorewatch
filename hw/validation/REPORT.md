# Rev B validation report

Plan: `PCB_VALIDATION_PLAN.md`, adapted by spec 21.10 (ADR 0123). Board: `hw/tag/tag-rev-b.kicad_pcb`. Schematic: the generated `hw/tag/tag-rev-b.kicad_sch`. Run 2026-10-14 on branch `review/validation`. No design file was changed.

## 0. Status after ADR 0124 (2026-10-15)

Giorgio's decisions and the fixes made since the run, in the netlist and spec (`docs/decisions/0124-rev-b-validation-fixes.md`):
- **F-002 fixed:** the LED's CPL rotation comes from a JLC pad map (`led_red.toml` `jlc_pads`), with a test.
- **F-003 fixed:** R6 is 2.2 Ω.
- **F-004 in the netlist:** EPCOS B4300 SAW (FL1) behind a 47 pF DC block (C21). Layout pending.
- **F-005 in the netlist:** CE on P0.09 with a 100 kΩ pull-down (R19). The firmware policy is ADR 0125 (proposed).
- **F-006 revised:** the 3.0 V rail Giorgio accepted would make the nRF's outputs overdrive the SX1262 and GNSS inputs. The 3.3 V rail stays, measured at bring-up (procedure 07 step 4). Proposed, to confirm.
- **F-008 fixed:** bias-T topology per Fig. 28, on the antenna side of the SAW.
- **F-015 accepted:** with the firmware mitigations in spec 21.7.
- **F-025, F-027, F-035 fixed.**
- **F-001:** Standard PCBA proposed.

**Layout session (2026-10-15)**, through Konnect while KiCad was open and KiCad's Python once it was closed:
- the netlist was imported, matching by reference;
- FL1, C21 and R19 were placed and routed, and J3 turned to 270° at (2.4, 33.38), clear of the enclosure's lower-left boss;
- the bias-T taps the antenna node directly, and VCC_RF runs on B.Cu;
- CHG_CE runs from U1.4 to U3.13, mostly on B.Cu, with R19 at the module end;
- the fabrication attributes cleared by the import were restored, and FL1's library mismatch was fixed;
- the `rf` class covers GNSS_ANT, GNSS_SAW and GNSS_RF.

Results: `just hw-check` is green (DRC 0 errors and 0 warnings, netlist parity, JLC offsets), and the tests pass, the enclosure collision test included. In `out/`: ERC 0; `lcsc.md` 34 of 34; `footprints.md` 79 footprints, 0 problems; `layout.md` 0 plane gaps. GNSS chain: 48.5–50.7 Ω as grounded CPW, 50.8–51.3 Ω as microstrip, from the EMerge field solver with 35 µm copper (`sim/gnss_feed_z0.md`).

Still open before the order:
- F-014 (OSP in Board Setup), F-009, F-044 (see 0.1 for their state after ADR 0139);
- the order gate of ADR 0123: the firmware tested on the WisBlock reference kit (Giorgio);
- Standard PCBA with JLC's measured reflow profile (F-001, ADR 0124);
- the human checks of section 8 (battery polarity, the 1:1 print `out/top_1to1.pdf`, the impedance calculator, JLC's DFM upload).

## 0.1 Status after the removal of U5 and U7 (ADR 0139, 2026-11-10)

The LIS2DH12 (U5), the SPA06-003 (U7), C16, C19 and R13 are off the board, with the nets `ACC_INT1`, `ACC_INT2` and `BARO_SDO`. Their references are retired, so every other reference in this report still names the same part. The board was edited with KiCad's Python while closed: the five footprints, 28 tracks and vias of the three nets, 27 stubs KiCad's DRC reported as dangling and two 3V3 vias left with nothing to feed were removed; R12's pull-up got a 1 mm link to R11's 3V3 via (it had reached 3V3 through U7's pad), and SDA lost the dip it made to U5's pad.

Re-run on the edited board:
- `just hw-check`: DRC 0 errors and 0 warnings, netlist parity, schematic parity and ERC, 71 footprints, 55 placed parts, 30 BOM lines; the tests pass.
- `just hw-fab`: BOM 30 lines, CPL 55 placements, 218 paste apertures (unchanged: the removed lands already had none).
- `just fw-build`: both boards.
- `scripts/layout_checks.py`: every track still has its plane underneath (0 gaps); the GNSS feed is unchanged.
- DRC on a copy with JLC's limits (F-045): hole clearance 0.28 mm, text 1.0 / 0.15 mm, silkscreen clearance 0.15 mm. No via or plated hole is closer than 0.28 mm to other copper and no text fails. What it reports: the bare holes (H1–H3, J6's legs) sit 0.25 mm from the pours, which a refill at the new value moves, and four pairs of 0402 outlines are 0.12–0.14 mm apart on the silkscreen.

Findings this changes: F-009 (the `ACC_INT2` track is gone), F-014 (the board says OSP, and `just hw-check` now fails if it does not), F-030 to F-033 and F-057 (moot), F-056 (U6 only).

New from this pass:
- **Rails on the top and bottom edges** (spec 21.6, procedure 09). Pad edge to board edge: C5, a 10 µF 0603 lying across the break line, is 1.0 mm from the right edge, J2 0.65 mm and BZ1 0.7 mm; C21 is 1.7 mm and J3 0.5 mm from the left. No capacitor is within 3.2 mm of the top or bottom edge. Procedure 09's list of edge distances was stale.
- **C8** (100 nF on VSYS for the module's VBAT_NRF pad) is 3.2 mm from U3.44, pad edge to pad edge; it was 0.67 mm when this report was written. It decouples a module pad, with the module's own capacitors behind it (unverified, section 4), and the VSYS feed arrives between the two. Accepted, like C6 and C12 (F-046).
- **C6 and C7** (3V3 at U3.20 and U3.21) reach ground through the top pour only: the nearest GND via is 3.9 mm and 3.2 mm from their ground pads. A via beside each is a small layout improvement, not made.

Still open before the order: F-044, F-045 (two Board Setup fields), the order gate of ADR 0123, Standard PCBA (F-001) and the human checks of section 8. (F-044 and F-045: see 0.3.)

## 0.2 Status after the 42 × 38 mm re-layout (2026-11-15)

The outline shrank from 42 × 43 to 42 × 38 mm, with rounded corners. The holes, J3, U1, C1 and the buzzer moved; the charger takes the fourth corner. The board now sits at (130, 84.4) on KiCad's page. Its measurements are generated into `hw/tag/review.md` (Board) and the specs cite that sheet instead of restating them.

Fixed in this pass:
- **The board frame.** `board3d` measured from KiCad's page origin. After the move, the enclosure model wrapped a 200 mm shell around parts 130 mm apart, and its collision tests passed without testing anything. It now measures from the outline's top-left corner, reads the rounded rectangle's corner radius, and the README renders export the GLB from the same corner. A test pins both.
- **The enclosure.** On the shorter board J2's plug came under the button column, and the button's well came down onto the LoRa strip. The column moves to y = 0 in `hw/parts/enclosure.toml`: 0.9 mm above the plug, its well 4.3 mm above the strip. The float check is unchanged: floats, reserve 0.33, lid tilt 7.5°, 95.8 × 57.5 × 33 mm.
- **A new rule, `layout.edges`** (spec 21.6, 21.9), with planted-fault tests: no ceramic part (capacitor, NTC) within 3.2 mm of the rail edges, no battery-fed capacitor within 2.5 mm of any edge. C1 and R1 are accepted (F-064). Every accepted entry, here and for decoupling, now carries its worst accepted value: drifting past it fails, and so does an entry no longer needed (how C12's went stale).
- **Decoupling exceptions.** C12 dropped (now 0.59 mm from U4.8); C1 added (1.56 mm from U1.13, F-064); C6's reason corrected (C7 serves pad 21).
- **The GNSS field solver** reads the feed's gaps from the board instead of constants: 0.20–0.38 mm now, with 9 GND vias within 1 mm stitching the pour (there were none). Z0 is 47.1–50.3 Ω as grounded CPW and 50.8–51.3 Ω as microstrip at 35 µm; the assumed mask lowers both by about 3 Ω, to 44.4 Ω at worst. That is a return loss of about 24 dB on a feed under 5 % of a wavelength long: no action (`sim/gnss_feed_z0.md`).

Re-run on this board:
- `just hw-check`: DRC 0 errors and 0 warnings, netlist parity, schematic parity and ERC, decoupling and edges; the tests pass.
- `just hw-fab`: the CPL's 55 placements sit inside the Gerber outline, in the same page frame.
- `scripts/footprints.py`: 74 footprints, 0 problems. `scripts/layout_checks.py`: every track has its plane underneath.
- DRC on a copy at JLC's limits (F-045): no hole or text problem; seven pairs of 0402 outlines 0.11–0.14 mm apart on the silkscreen, which JLC clips.
- `just hw-images` with Blender 5.3.0.

Noted, not changed:
- R2 sits 1.1 mm from the top edge, D1 1.7 mm and U6 (the IMU's LGA) 2.5 mm. Thick-film resistors and moulded diodes crack less readily than ceramic chips; board flex near U6 can shift a MEMS sensor's offset. R1, the NTC beside R2, is ceramic and now under the rule (F-064). Keep the top rail's tabs away from that corner (procedure 09).
- C2's nearest GND via is now 2.2 mm from its ground pad (1.1 mm before), after C1 moved.

## 0.3 DRC at JLC's limits (ADR 0140, 2026-11-15)

DRC now enforces JLCPCB's multilayer capabilities (read 2026-11-15) and is never looser than them. Spec 21.8 lists each limit and where it is set: Board Setup in the `.kicad_pro`, the 0.13 mm mask web in the board, and pad hole to hole, NPTH size, inner-layer PTH hole to copper and silkscreen to pad in the new `tag-rev-b.kicad_dru`. kicad-cli drops a rule without units, or a malformed file, silently; every custom rule has a planted-fault test, and a unitless value was shown to fail them. `layout.drc` refuses a board without either rules file.

Changed on the board (KiCad closed, zones refilled by kicad-cli):
- **Zones refilled** at 0.28 mm hole clearance and 0.4 mm edge clearance.
- **D2, D6 (H5VU13U):** outline redrawn at 0.15 mm, 0.10 mm clear of the pads; the pin-1 dot, which sat on pad 1 (JLC would have trimmed it away), now sits outside the outline beside pad 1 (F-044).
- **FL1:** a project copy of KiCad's `Filter_1411-5`, outline 0.10 mm clear of the pads (it was 0.065 mm); the pin-1 triangle now points at pin 1 from the left.
- **J3:** a project copy of KiCad's U.FL that allows its mask bridge. The footprint opens the mask between its pads on purpose, the GND pour is cut away under that opening, and its 0.01–0.035 mm dams are below every colour's minimum. They are now merged in the Gerbers, as JLC would do.
- **R1** moved 0.06 mm left: its outline was 0.05 mm from U1's pin-1 triangle. The CHG_TS track still ends inside its pad; its edge distance is unchanged.

Re-run: `just hw-check` (DRC 0 errors and 0 warnings, parity, ERC, 93 tests); `just hw-fab` (the mask layers differ from HEAD only at R1 and J3's dams, checked by rasterising both); `scripts/footprints.py` (74 footprints, 0 problems); `scripts/layout_checks.py`.

Still not DRC checks: silkscreen line width (stock 0.12 mm, accepted under F-044) and the 0.25 mm minimum SMD pad (a test; D2, D6 and FL1 sit at it). Silkscreen to pad is 0.10 mm, not JLC's 0.15 mm, by decision: 38 stock 0402 outlines sit at 0.10 mm, and JLC trims the difference.

## 0.4 Review of 2026-11-22 (board as committed in `31b0952`)

A second pass over the netlist and the board after the layout commits of 2026-11-19 and 2026-11-20 (`8617de8`, `31b0952`). No design file was changed. Positions are in `hw/tag/review.md`'s frame: mm from the outline's top-left corner.

Re-run on this board:
- `just hw-check`: DRC 0 errors and 0 warnings, ERC, netlist and schematic parity, decoupling, edges, stitching; the tests pass.
- `scripts/footprints.py` and `scripts/layout_checks.py`, written to a scratch directory: 74 footprints, 0 problems; the GNSS feed is unchanged; C2's nearest GND via is now 2.76 mm from its ground pad (2.23 mm in 0.2).
- By eye, from plots of the four copper layers, the silkscreen and the courtyards: In1 is unbroken, the wire-pad labels match the netlist (J1 reads GND, D+, D−, 5V left to right; J5 M+ on 3V3; J2 "+" on pin 1).
- From the B4300 data sheet: pins 1 in, 4 out, 2, 3 and 5 ground; source power 20 dBm at 824–915 MHz; "Electrostatic Sensitive Device".

No wrong connection and no new blocker. New findings F-065 to F-072 are in section 6. What changed on the board since 0.3, and what it means:
- **R1, the NTC, moved** from the top-right corner to (2.7 left, 6.4 top), beside J6. It is out of the rail rule, so its `EDGE_ACCEPTED` entry went. The texts did not follow (F-065), and the placement is not recorded as a decision (F-068).
- **The keepouts under U3 and U4 now forbid tracks only.** Both outer layers pour ground under the RAK4630, tied by 44 GND vias; six sit under the MAX-M10S. The two B.Cu no-pour rule areas and TP6's track are gone. This is better than before: the integration manual recommends grounding the area below the MAX on the top and second layer, the RAK4630 has no bottom pads (`hw/research/2026-10-06-rak4630.md`), and vias are tented on both sides. The texts did not follow (F-066).

Updates to earlier findings:
- **F-064:** covers C1 only now; R1 left the corner.
- **F-054:** the NTC is now about 35 mm from the charger and on the far side of the board from the cell (F-068).
- **F-051:** the existing bias-T footprints give a DC ground at the antenna node without a layout change: fit L1 and a 0 Ω link in C15, leave R10 unfitted. 27 nH is j267 Ω at 1575 MHz, about 0.04 dB of mismatch; 56–68 nH is better.

Before the order, besides the fixes:
- rerun `just hw-fab`: `hw/out/fab/` is from 2026-11-19, the board from 2026-11-20;
- F-019, F-020 (BOM only), F-010 and F-011 are still open and cheap to close now.

Not checked in this pass: the pin-by-pin datasheet review (done in October; only the SAW was re-read), the enclosure fit, the firmware beyond its pin pulls. The path-resistance script did not resolve VSYS to U2, C4 and TP1; DRC reports them connected.

## 0.5 Datasheet review and fixes of 2026-12-01

A third pass, before the schematic goes to an independent review. Four reviewers read the netlist (`tag.py`), the part tables and the drawn schematic against the datasheets in `datasheets/`, each without reading this report or `review/`: power; the RAK4630 with SWD and USB; GNSS; sensors, flash and the rider interface. Each finding acted on was then checked against the page it cites.

Result: no wrong pin and no part over its limits on the schematic. Every pin of every part matches its datasheet again (U3's 44 pads against RAK's table and schematic, U1 against the '073 column, U4 against Table 10). One firmware blocker was found and fixed (F-073). The reviewers found these again on their own, and they stand as written: F-006, F-015, F-024, F-038, F-041, F-049, F-051 and F-071.

Fixed in this pass:
- **F-073, new: the GNSS UART ran at 38400 baud; the MAX-M10S powers up at 9600** (data sheet Table 20, p. 16; integration manual p. 12: "configured to 9600 baud which is different to the firmware default"). The rev B firmware would never have heard the receiver. The reference kit runs the L76K, so no test showed it. `M10::BAUD` is 9600; spec 10, ADR 0036 and procedure 07 follow.
- **F-067:** the two GND vias are out of their pads. U3.35's moved to (23.9, 23.0), clear of the QSPI_CS track on B.Cu; U4.12's moved 1 mm under the module, to (7.75, 26.25). Zones refilled. `just hw-check` now fails on a via's hole in a solder pad (`layout.vias_in_pads`, U1's exposed pad accepted by name), with a planted-fault test.
- **F-034:** the flash self-test compares RDID with 85 60 16 (P25Q32SH Datasheet p. 80), as spec 21.7 already said it did; the part table cites the full data sheet and its absolute maximum ratings (p. 8).
- **F-065, F-066:** spec 21.4, 21.6 and 21.8, procedures 07 and 09 and ADR 0142 describe the board as it is: R1 in the top-left corner, ground poured and stitched under both modules.
- **The schematic's power sheet** said "NTC on the cell"; it is on the board.
- **Notes from the GNSS review** in `tag.py` and the spec: a GNSS power cycle keeps the backup RAM (21.7); P0.05 is never driven (21.7); the bias-T must not be fitted as drawn (21.4, F-074); the soft-start model's limit (21.3, F-078). `max_m10s.toml` cites Table 10 for the pins, not Table 4.

Re-run on this board: `just hw-check` (DRC 0 errors and 0 warnings, ERC, netlist and schematic parity, decoupling, edges, stitching, vias in pads; 104 tests), `just fw-build` and `just fw-test`, `just hw-fab`, `scripts/footprints.py` (74 footprints, 0 problems) and `scripts/layout_checks.py` (`out/layout.md`: every track has its plane underneath; the GNSS feed is unchanged; C6's and C7's nearest GND vias are now 0.93 and 0.72 mm away, so section 0.1's note on them is closed).

Checked and left alone:
- **F-019 (C2, C3).** TI gives 4.7–47 µF as part values, and its own application circuit fits 4.7 µF (SLUS810N p. 8, p. 33). A 10 µF 0603 keeps more at 4.4 V than that part does. The 22 µF 0603 in `passives.toml` is rated 6.3 V, and no DC-bias data for it could be found. No change recommended.
- **A hardware charge limit nearer 45 °C** (power review 1): Murata's NCP15XV103 (B 3900 K) in R1's place would move the window from about −0.6…51 °C to +2.9…47.5 °C (NCP15 table p. 17). It narrows the cold end too, and the firmware limit of ADR 0125 is the planned answer. Giorgio's call; not changed.
- **J1's pin order** (VBUS beside D−) is USB's own.

Still open before the order: Standard PCBA (F-001), the order gate of ADR 0123 (procedures 05, 06, 11 and 12 on the reference kit), the independent review, and the human checks of section 8. New bench items for procedure 07: F-075, F-076 and F-078.

Not checked in this pass: the land patterns (October's check stands; `scripts/footprints.py` shows the board's footprints unchanged), the enclosure fit, and no document on file covers the LSM6DSVETR itself (F-063).

## 0.6 Changes of 2026-12-05, before the public review

A re-read of the branch against `main`, then these changes to the board.

- **F-079, new: the GNSS footprint takes an L76K (ADR 0143).** R20, a 0 Ω 0402, joins U4 pin 7 to GNSS_3V3 on the site C13 had; C13 is gone. Fitted, the board is as before for a MAX-M10S. Left out, pin 7 floats as the L76K requires. The supply reaches pin 8 and C12 first, then R20 through a 0.2 mm neck between the pads (0.19 mm to C12's GND pad and to R20's other pad; the rule is 0.15 mm). The decoupling rule in `checks.py` treats a 0 Ω link as a wire, so C12 counts for both pins; a test plants the fault. What else an L76K needs is in spec 21.5: FL1 passes GPS L1 only, so it would run GPS and QZSS alone.
- **F-023 fixed:** R4 is 200 kΩ (C25764, basic). EN1 reads 0.59 × VBUS, 0.41 at the input-current limit, and about 5.4 V at the TVS's 9.2 V clamp. ADR 0059 is amended. F-075's time constant grows with it (about 485 kΩ into 7 µF, with C1 at 2.2 µF).
- **F-020 fixed:** C1 is 2.2 µF, still an 0402 rated 25 V (CL05A225KA5NUNC, C307418, extended). Its data sheet's DC-bias curve gives about −58 % at 5 V: 0.9 µF, against 0.39 µF before. The 0603 this report recommended would keep more, but C1 is the one ceramic on a rail edge (F-064, spec 21.6): a larger chip cracks sooner, sits nearer the edge and does not clear U1's pads where C1 is. No layout change.
- **F-011 fixed:** TP7 on RESET_N (U4.9) and TP8 on SAFEBOOT_N (U4.18), placed and routed by Giorgio in the bottom row of test pads, labelled "GNSS RST" and "GNSS BOOT". SAFEBOOT_N's track runs 13 mm on B.Cu under the receiver, with both planes between it and the RF feed. The netlist import cleared the fabrication attributes of the board-only and unfitted parts (C15, L1 and R10 lost "do not populate"); they are restored, and spec 21.9 now says so.
- **F-059, in part: C22, 100 nF from 3V3 to GND at the motor pads.** The motor's brush noise meets a capacitor at J5 before it reaches the rail the SX1262 and the GNSS share; the same part as the other 100 nF capacitors, so the BOM keeps its 33 lines. It sits above J5, between the `M+` and `M-` labels, which moved 0.4 mm apart: 3.3 mm from the bottom edge, outside the 3.2 mm rail rule, and 0.75 mm from J5.1, inside the 1 mm rule, with no accepted exception for either. Its 3V3 pad has a 0.25 mm track into J5.1; its ground pad sits in the top pour. Added on the closed board with KiCad's Python, as a copy of C20 carrying C22's netlist identity, and the zones refilled; every other footprint, track, via and drawing was compared before and after and is unchanged. The motor's start surge is not a 100 nF matter and stays open with F-059. `scripts/layout_checks.py` measures C22 to the nearest IC supply pin (U4.6, 9 mm), since it knows no connector pins; `hw/tag/review.md` measures it to J5.1.
- **Fab-layer text:** the value text of C8, C21, FL1 and R19 is hidden like every other part's.
- **Images:** the README shows the two inner planes beside the outer copper.

Re-run on this board: `just hw-check` (DRC 0 errors and 0 warnings, ERC, netlist and schematic parity, decoupling, edges, stitching, vias in pads; 71 footprints, 55 placed parts, 32 BOM lines, 12 extended; 104 tests; with C1's part the BOM is 33 lines, 13 extended), `just hw-fab`, `scripts/footprints.py` (74 footprints, 0 problems) and `scripts/layout_checks.py`. Against the board before the edit, `out/layout.md` differs only in C13's row, GNSS_3V3's narrowest width (0.2 mm, good for 745 mA against a 110 mA peak) and one track fewer over the plane.

Left as they are:
- **Re-run with TP7 and TP8 on the board:** `just hw-images`, `just hw-fab`, `just hw-check` (73 footprints, 33 BOM lines, 13 extended; DRC 0 and 0; 104 tests), `scripts/footprints.py` (76 footprints, 0 problems) and `scripts/layout_checks.py`.
- **Re-run with C22 on the board:** `just hw-images`, `just hw-fab` (BOM 33 lines, CPL 56 placements), `just hw-check` (74 footprints, 56 placed parts, 33 BOM lines, 13 extended; DRC 0 and 0; 104 tests), `scripts/footprints.py` (77 footprints, 0 problems) and `scripts/layout_checks.py`.
- **An L76K has not been fitted to a rev B board.** Its firmware build is linted (`board-rev-b,gnss-l76k`), no more.

## 0.7 Independent review of 2026-12-08, before the order

A fourth pass, on the board as it would be ordered: `2d92e27` plus one uncommitted edit to `tag-rev-b.kicad_pcb` (a 0.5 mm 3V3 stub deleted inside pad J5.1, teardrops regenerated; a structural diff against HEAD shows no other change). Five reviewers worked without reading this report or `review/`: power states and sequencing; land patterns and pad numbering; the GNSS RF chain and coexistence; the manufacturing data; the firmware against the board. No design file was changed.

**Result: no wrong connection, no mirrored footprint and no new blocker on the board.** The order is still not ready: the Standard PCBA panel cannot be built as procedure 09 describes it (F-080), and the earlier gates stand. New findings F-080 to F-096 are in section 6.

How far each was checked:
- **Read again against its source** (JLC's pages as saved on 2026-12-08, the board file, the firmware, the datasheet page): F-080, F-081, F-082, F-084, F-087, F-088, F-089, F-090, F-093, and JLC's listing for F-063.
- **One reviewer's reading, not checked a second time:** F-083, F-085, F-086, F-091, F-092, F-094, F-095, F-096.

### Next actions

Before the order, in this order:

1. **Superseded by section 0.10 unless the order falls back to Standard. Choose the panel (F-080, with F-001; Giorgio).** Standard PCBA needs 70 × 70 mm, and rails on the top and bottom edges give 42 × 48 mm. Either draw or specify a panel frame (tabs on the top and bottom edges only, routed slots along the left and right edges, fiducials on the frame), or get JLC's written reflow profile for Economic.
2. **Economic since 2026-12-17, three questions open (section 0.10). Procedure 09: one assembly type (F-081).** Standard with OSP. If Economic stays an option it needs ENIG, a check that JLC04161H-7628 can be selected, and a look at where JLC puts its tooling holes.
3. **U6: fit LSM6DSVTR, C5267399, instead of LSM6DSVETR (F-063; Giorgio decides).** It is the order code ST's datasheet names. BOM only: spec 21.4 and 21.6 first, ADR 0139 amended, then `hw/parts/lsm6dsv.toml` and `just hw-jlc` for the new number's fit.
4. **Done 2026-12-17 (section 0.8):** the vias are off R7.2, C11.2 and D2.3 (F-084).
5. **Commit the board, then `just hw-check` and `just hw-fab`.** `hw/out/fab/` is from 2026-12-05 17:20. Against an export of the board of 2026-12-17, all four copper layers, the drill, F.Mask, F.Paste, F.Silkscreen and D2's CPL row differ, and the BOM too since section 0.9; only the bottom mask and silkscreen and the outline are identical. Do not upload the zip of 5 December, nor mix its files with new ones.
6. **Fix procedure 07 before the boards arrive (F-088, F-093):** the bootloader step, the NTC check, the two-domain pass limit, the watchdog time.
7. **At the order:**
   - J2 is no longer in the JLC order (section 0.10);
   - in JLC's Gerber viewer, the three J6 holes and the three M2 holes must show unplated (F-082);
   - the placement preview stays the guard on rotation: every polarized part was fitted against EasyEDA's footprint as fetched on 2026-12-08, and U1 and BZ1 are four-fold symmetric, so their fit rests on JLC's pad numbering.
8. **Still open from the earlier passes:** F-001's choice, the order gate of ADR 0123 (procedures 06, 11 and 12), F-010, F-026, F-052, F-060 and the human checks of section 8.

Firmware, before bring-up:
- **F-089:** after a VBUS wake, go back to soft off when VBUS is no longer there.
- **F-090:** the power-fail comparator at 2.7 V or above on VDDH, so the nRF stops writing flash below its minimum. A battery soft off on top of it is Giorgio's call.
- **F-071:** release GNSS_EN_N once the gate has settled. This now matters on every unit (F-006 below).
- **F-091, F-092, F-095:** soft off entered with the UART stopped and the latch cleared; the bootloader refusing an image for another board; a button already held at wake.

Bench, added to bring-up (procedure 07) and M6:
- **F-006:** sweep the bench supply from 3.0 to 3.7 V, idle and transmitting, and log TP 3V3 − TP VDD at each step.
- **F-089:** `off`, undock, twenty times: the tag must stay off.
- **F-076:** docked without a cell, run TX, buzzer and motor together and watch VSYS.
- **F-086, with F-004:** C/N0 with LoRa transmitting and idle, BLE on, the flash busy, the motor and the buzzer running; S21 from the LoRa port to the GNSS cable end in the closed shell.
- **F-068:** judge the NTC and the transmit test by the charge current on a USB meter, not by `charging`.
- **F-096:** harness polarity with a meter before the first dock.

### Improvements

Rev B, without touching the board:
- **Pigtail route (F-085):** fix it in the assembly notes and tape the cable clear of the LoRa connector.
- **First power (F-049):** hold nRESET low from the probe (TC2030 pin 3) while the board powers up, so the factory RUI3 never runs; or open JP2 until after the erase.
- **Wire pads:** J5.1 to C22 is 0.72 mm, J4 to Q4 0.82 mm, J1 to its neighbours 0.88–0.94 mm, pad edge to pad edge. A fine tip; no tall part is in the way.

Rev C candidates:
- **One 3.3 V domain** (F-006, already a candidate in ADR 0124): the dropout band below makes it the first one to take.
- **The motor off the radio's rail** (F-094, F-059): a series resistor, its own switch, or VSYS.
- **J3 on the patch's side of the board** (F-085), or the patch moved.
- **An outline JLC's stock rails fit** (F-080, F-064): parts clear of two opposite edges, fiducials on the board.
- **A bias-T that survives a shorted antenna** (F-074): a resistor that holds the short to 50 mA is 66 Ω or more in an 0805, and drops 0.7–1.3 V at 10–20 mA. The active-patch fallback of spec 23.4 is therefore a rework, not a part change.
- **D2 and D6 renumbered** (F-083), and a label on TP3 that matches procedure 07 (F-093).

### Updates to earlier findings

- **F-006: the low-battery half applies to every unit, not to tolerance corners.** Nordic requires REGOUT0 ≤ VDDH − 0.3 V (PS 5.3.1.1, p. 82; V_VDDH-VDD, p. 155), so with 3.3 V set, REG0 is out of regulation whenever VSYS is under 3.6 V: the lower part of every discharge, and each TX or buzzer dip. The RT9080 still regulates there (about 10 mV of dropout at 20 mA). 3V3 then sits above VDD_NRF by REG0's dropout: unpublished, at most 0.3 V, so at the VDD + 0.3 V limit, not beyond it, and above the pins' VIH maximum of VDD. Two reviewers reached this on their own.
- **F-012:** measured closer than recorded: U4's body 1.5 mm from the module, J3 2.0 mm, the RF_IN pad 2.85 mm, FL1 about 4.5 mm.
- **F-028:** spec 23.5 still says 4–5 h.
- **F-059:** J5 is 2.6 mm from U4 and VIB_NEG passes 1.4 mm from it on F.Cu; the motor's leads leave from the RF corner, likely beside the pigtail.
- **F-063:** JLC lists LSM6DSVTR as C5267399: extended, 4,729 in stock on 2026-12-08, ST's datasheet attached, against 1,378 for C41785564. No ST document found names the E code. ADR 0139 weighed the E part against the 32X only.
- **F-068:** `charging` cannot show a temperature dropout (F-093).
- **F-071:** in F-006's dropout band VGS is about −0.27 V on any unit.
- **F-074:** the limit that binds is VCC_RF's 50 mA operating maximum (data sheet Table 13), not the 250 mA absolute one. With an active antenna the internal LNA also goes to bypass (CFG-HW-RF_LNA_MODE, integration manual 4.3.1).
- **F-076:** without a cell the budget's 470 mA peak (TX, GNSS inrush, motor, buzzer) also exceeds USB500's 450 mA minimum, with nothing to supplement it.
- **Section 7, RF feed:** closed forms give 53.5 Ω as microstrip and 51.4 Ω as grounded coplanar at the measured 0.205 mm gap, which agrees with the solver's set-up. Copper thickness and mask bring the coplanar value to about 43–48 Ω, the low edge of the 44–56 Ω band; over 8 mm that costs under 0.05 dB. JLC's calculator stays the authority.

### Checked and sound

- **`just hw-check`:** 74 footprints, 56 placed parts, 33 BOM lines; 0 DRC, ERC, parity and layout findings; 104 tests. It exits 1 only for the stale README renders. Zone fills are current: a refill changes nothing.
- **Pad numbering, from each datasheet's top view** (or its bottom view mirrored): U1, U2, U3, U4, U6, U8, FL1, J2, J3, J6, BZ1, D1, D3, D4, D5, Q1–Q4. All 44 RAK4630 pads sit within 0.01 mm of RAK's drawing. The diodes' cathodes, the buzzer's "+" and J2's "+" are on the nets they should be.
- **GNSS chain.** FL1 is justified: 6–20 dB of antenna isolation puts +2 to +16 dBm at J3, against RF_IN's 0 dBm absolute maximum and an LNA ahead of the module's own SAW. FL1 rejects 40 dB or more there and is rated +20 dBm. It costs 1.0–2 dB of C/N0. In1 is solid under the corner, the pour is 0.205 mm from the track, and 12 GND vias lie within 1.15 mm of it. No clock harmonic lands within 2 MHz of L1 except the flash's (F-086).
- **Manufacturing data.** All 33 BOM lines resolve to their MPN, value, package, rating and JLC class. The CPL was rebuilt independently and matches in all 56 rows. C15, L1 and R10 carry no paste and are out of the BOM and CPL. All 260 vias are 0.6/0.3 mm and tented on both sides, apart from U1's four (F-026). The stack-up matches JLC04161H-7628; the outline is closed, 42.00 × 38.00 mm (the job file's 42.2 × 38.2 mm counts the 0.2 mm outline line).
- **Power.** Charger strapping against SLUS810N: 450–500 mA input, 362–443 mA fast charge, termination at 10 %, timers 0.4–0.6 h and 4–6 h, TS window hot 47.5–55.6 °C and cold −2 to 1.4 °C. Hot-plug peaks 6.4–8.1 V (an estimate; cable 0.5–2 µH). A reversed cell is blocked undocked. Soft off: nothing back-feeds an unpowered part, about 5.5 µA.
- **Firmware against the board.** Every rev B pin matches the netlist, with direction, polarity and pull. REGOUT0 is checked before 3V3; P1.02 goes high 5 ms before P0.20; every 3V3-domain driver is built after the rail. GNSS at 9600 baud with BeiDou and GLONASS off. The buzzer PWM ends low. DIO2 is the RF switch, DIO3 the TCXO at 1.8 V, the SX1262 on its DC-DC. P0.09 is never driven.

### Not checked

- The enclosure fit, JLC's placement preview and DFM, and everything that needs a bench: REG0's real dropout, undock bounce, LoRa-to-GNSS isolation in the closed shell, the charge temperature in the sealed case, the cell's protection thresholds.
- Documents not on file: ST TN0018, TI's RGT0016B drawing, a land pattern for the MLT-8540H, the AOS package outlines, the M10 interface description (the CFG key IDs), a RAK document for the "-I" suffix and the module's MSL.
- The firmware was read, not rebuilt; the disassembly on hand was the rev B, M10 build.
- The Konnect KiCad tools were not available: the checks ran on `kicad-cli`, the repo's scripts and read-only parsing of the board.

## 0.8 Via clearance, 2026-12-17

Giorgio's edit in KiCad, on top of the stub edit of 0.7; committed as `db3502c` (SHA-256 `ea512e34779e3ed1…`). It fixes F-084. A structural diff against `19e3f1f` shows:
- **One 3V3 via at (22.6, 32.95) replaces the two beside R7.2 and C11.2.** It is now the only one feeding Q2's source, R7 and C11, so the whole GNSS supply (110 mA peak) goes through it: well within a 0.3 mm via.
- **D2 moved 0.2 mm up**, to (24.4, 4.95), with its two GND vias and the USB D+ and D− tracks. Its CPL row changes.
- **Two VBUS vias moved**, and CHG_TS, CHG_CE and EN_3V3 were re-routed beside them on B.Cu.

Every via was measured against every pad with KiCad's own shapes. Apart from U1's four (F-026), no hole or ring touches a pad:

| Pad | Hole to pad before | Hole to pad now | Ring to pad now |
| --- | --- | --- | --- |
| R7.2 | 0.07 mm | 0.26 mm | 0.11 mm |
| C11.2 | 0.09 mm | 0.32 mm | 0.17 mm |
| D2.3 | 0.13 mm | 0.28 mm | 0.13 mm |

The closest left is the GND via at J3.2: its hole is 0.16 mm from the pad, above the 0.13 mm mask web, and its ring 0.01 mm. The board has 259 vias, one fewer than in 0.7.

Re-run on this board: `just hw-check` (exit 0: DRC 0 errors and 0 warnings, ERC, parity and layout rules; 74 footprints, 56 placed parts, 33 BOM lines; the tests pass; the README renders are current), `scripts/footprints.py` (77 footprints, 0 problems) and `scripts/layout_checks.py` (every track has its plane underneath). The two scripts wrote to a scratch directory; `out/layout.md` is still the run before this edit.

The other open findings of 0.7 were not re-reviewed, except that F-063, F-081, F-088, F-089, F-090, F-091 and F-093 were looked up in the repo and still stand.

## 0.9 Two capacitors changed, 2026-12-17

Both old parts were out of stock at LCSC. A BOM-only change: same footprints, values and X5R dielectric.

| Refs | Before | Now | JLC class |
| --- | --- | --- | --- |
| C2, C3, C5, C6 (10 µF 0603) | CL10A106KP8NNNC, C19702, 10 V ±10 % | CL10A106MA8NRNC, C96446, 25 V ±20 % | basic, as before |
| C12 (4.7 µF 0402) | CL05A475MP5NRNC, C23733, 10 V ±20 % | CL05A475KP5NRNC, C368809, 10 V ±10 % | extended, was basic |

Capacitance kept under DC bias, from Samsung's product pages of 2026-12-17, read as in `review/power.md`:

| Part | 3.3 V | 4.2 V | 4.4 V |
| --- | --- | --- | --- |
| CL10A106KP8NNN (before) | 4.4 µF | 3.5 µF | 3.3 µF |
| CL10A106MA8NRN (now) | 6.6 µF | 5.5 µF | 5.3 µF |
| CL05A475MP5NRN and CL05A475KP5NRN (one curve) | 1.7 µF | 1.3 µF | 1.2 µF |

- **F-019 is reduced:** C2 and C3 are above TI's 4.7 µF at nominal, and under it only at the low end of the tolerance.
- **C12 keeps less than this report assumed, with either part.** Samsung changed the curve of CL05A475MP5NRN: −63 % at 3.3 V now, −48 % on the page of 2026-10-14 (`c7a4cb87…`) behind the table in `review/power.md`. So about 1.7 µF at the MAX-M10S's VCC, not 2.4 µF. No u-blox minimum for it is on file; watch GNSS_3V3 at bring-up.
- **The BOM** is still 33 lines, now 14 extended: one more loading fee ($3.07) at JLC. C23733 can go back in for a JLC order if JLC has it; the two are electrically alike.
- **The board file** changed in the BOM fields of these five footprints only. J2 (C295747) was also out of stock at LCSC and is unchanged.

`out/lcsc.md` and `out/netlist.xml` are older snapshots and still name the old parts.

## 0.10 Economic assembly with four parts by hand, 2026-12-17

Proposed in ADR 0124 and spec 21.6, replacing Standard PCBA. JLC leaves off U4, J3, BZ1 and J2 (`hand=True` in `tag.py`); they are soldered with an iron (procedure 18).

- **F-001:** the parts known to be too weak for 255 ± 5 °C are no longer in JLC's oven. The buzzer is one of them, at 250 °C, and was not in this report before (MLT-8540H specification 5.1, p. 4). **Still open: FL1 and U3,** which have no published limit. FL1's maker allows 250 °C on the B4327, so FL1 is probably too weak too. No order on Economic before both are answered.
- **F-080** (the Standard panel) applies only if the order falls back to Standard. **F-081 stays open:** Economic requires tooling holes and JLC adds its own, so procedure 09 asks JLC about their place, the finish and the stack-up before paying.
- **J2** is XUNPU's WAFER-PH2.0-2PWB, C3029440, on the same land: C295747 was at 0 at JLC and LCSC. Its pads and tabs land on J2's. Mating with JST's plug is untested.
- **C12** is back to CL05A475MP5NRNC, C23733 (basic): section 0.9 replaced it for LCSC's stock, and JLC, which has its own, held 2.6 million.
- **A gap in the order check is closed.** `fab.lands` skipped JLC pads whose number ours lacks, so a connector with pins 1 and 2 swapped (C22461285) passed with its tabs on bare board. It now fails, with a test, and every part JLC places still lands.
- **The order files:** 29 BOM lines, 9 extended, 52 placements, no paste on the four. `just hw-check` passes. They replace those of 0.7 and 0.9.
- **The board file is unchanged.** Its hidden MPN and LCSC fields still name C12's and J2's old parts; the order files come from the netlist and do not read them. *Import Netlist* in KiCad brings them up to date (spec 21.9).

## 1. Verdict: **not ready to order**

The circuit is sound. Every pin of every part was checked against its datasheet (263 pins), and every land pattern against its package drawing; none is wrong. What stops the order:

- the reflow temperature (a manufacturing choice, not the board);
- five MAJOR findings, each a small change to the board or its order files (or an accepted risk);
- the order gate of ADR 0123: the firmware is partly tested on the WisBlock reference kit (track A, Giorgio). Since 2026-10-18 the kit has been flashed, provisioned and run through the button, impact and reset checks (procedures 01, 02, 05 and 14, `docs/procedures/findings.md`). The radio link and GNSS are tested too: a tag on the move sends its positions to a modem (Giorgio, reported 2026-11-24). Current, bootloader updates and timing (procedures 06, 11 and 12) are still to run.

Validated board file: `hw/tag/tag-rev-b.kicad_pcb` as saved 2026-10-14 23:01 (SHA-256 `f2d318db9c993ea3…`), with Giorgio's edits of that evening, not yet committed. Every board check was re-run on it after KiCad was closed (2026-10-15): DRC 0, parity unchanged, layout measurements identical. Any later edit needs `scripts/footprints.py`, `scripts/layout_checks.py` and `just hw-check` again.

## 2. Findings by severity

| Severity | Count |
| --- | --- |
| BLOCKER | 2 (F-073, in the firmware, found and fixed on 2026-12-01) |
| MAJOR | 6 (F-080 added with the review of 2026-12-08) |
| MINOR | 66 (one already fixed: F-048; F-063 added with ADR 0139; F-065 to F-067 and F-069 to F-071 with the review of 2026-11-22; F-074, F-077 and F-078 with the review of 2026-12-01; F-079 on 2026-12-05; F-081, F-083 to F-085, F-087, F-088 and F-090 to F-096 with the review of 2026-12-08) |
| QUESTION | 22 (F-068 and F-072 added with the review of 2026-11-22; F-075 and F-076 with the review of 2026-12-01; F-082, F-086 and F-089 with the review of 2026-12-08) |

## 3. Top issues: the blocker and the six majors

1. **F-001 BLOCKER: reflow peak.** JLC Economic reflows at 255 ± 5 °C. The MAX-M10S allows a 245 °C peak (integration manual Table 46, p. 86) and the U.FL 250 °C (Hirose p. 7). Choose Standard PCBA at 240 °C (panel needed under 70 × 70 mm) or get JLC's written profile.
2. **F-002 MAJOR: the status LED is assembled backwards.** JLC's footprint for C2286 has pin 1 = anode (`kt-0603r.pdf` p. 2: ① "+"); ours has pad 1 = cathode, and the CPL fit matches pads by number (`jlc_cpl.toml` rot 180). Fix the fit (rot 0), in `fab.py` so `just hw-jlc` does not undo it, with a planted-fault test.
3. **F-003 MAJOR: 10 Ω in series with the nRF's VBUS.** The nRF52840 allows at most 6 Ω source resistance on VBUS, cable included (PS v1.11 R_SOURCE,VBUS, PDF p. 157). USB carries DFU and the console. Use 2.2 Ω (Nordic's reference value) and re-check the hot-plug filter (ADR 0059).
4. **F-004 MAJOR: no filter between the GNSS input and the tag's own 22 dBm 869 MHz transmitter.** u-blox: immunity is reduced in the 800 MHz range and an external SAW filter protects the LNA (integration manual §4.3.2, p. 78; Table 43). Add a SAW footprint in the RF line (fitted, or bridged with 0 Ω), or prove coexistence on the bench before relying on it.
5. **F-005 MAJOR: charging continues up to 47–56 °C, the cell is rated to 45 °C, and the firmware cannot stop it** (CE tied to GND). TI: resistors only widen the TS window (SLUS810N p. 30). No GPIO pad is free: the only unconnected ones are P0.09/P0.10, the NFC pins spec 21.4 keeps unused. Either take one (UICR.NFCPINS change, as the WisBlock build already does with `nfc-pins-as-gpio`) or move a net unused in v0 (ACC_INT2 or IMU_INT2). Either way add a 100 kΩ pull-down on CE so charging still works while the nRF is in reset, erased or in soft off on the dock.
6. **F-006 MAJOR: two 3.3 V domains.** The nRF's I/O runs from REG0 (−10/+5 %, PS PDF p. 155); the SX1262 I/O, I2C pull-ups, sensors, flash and GNSS run from the RT9080 (±2 %). At the tolerance corner, 3.37 V reaches pins rated VDD + 0.3 = 3.27 V (PS p. 972); at low battery REG0 needs VDDH ≥ VDD + 0.3 V and VDD sags first. No option is free:
   - **measure and accept:** nominal values are inside the limit; measure TP VDD_NRF against TP 3V3 at bring-up;
   - **RAK's own note** (datasheet p. 10): tie VBAT_IO_SX (pad 21) to VDD_NRF. Fixes the SX1262's lines only, and costs REG0 external-current budget (PS p. 155);
   - **RT9080-30 (3.0 V rail):** fixes this direction but not the other: the nRF's outputs (VDD up to 3.47 V) then exceed the SX1262's and GNSS's inputs (rail + 0.3 = 3.24–3.36 V), at nominal values already. It would also cost about 0.5 dB of TX power (`sx1262.pdf` Table 3-9, p. 21; PA summary, p. 31).
   Correction (2026-10-15): RAK's tie breaks Semtech's VBAT_IO ≤ VBAT rule whenever 3V3 is off (SX1262 data sheet §5.2), and a 3.0 V rail lets the nRF's outputs (up to 3.47 V) overdrive the 3.0 V inputs. Recommended: keep 3.3 V and measure (ADR 0124).
   Addition (2026-12-08): below VSYS 3.6 V this applies to every unit, not to tolerance corners; measure it as a sweep (section 0.7).
7. **F-080 MAJOR: the Standard PCBA panel.** JLC's Standard assembly needs 70 × 70 mm; rails on the top and bottom edges give 42 × 48 mm, and the left and right edges cannot take a rail. A panel frame with tabs on the top and bottom edges only, or JLC's written profile for Economic (section 0.7).

## 4. UNVERIFIED (what closes each)

| Item | Needed |
| --- | --- |
| Battery polarity on J2 against the real cell | Giorgio, with a meter (procedure 07) |
| 1:1 print with the real parts placed (`out/top_1to1.pdf`, to export on the final board) | Giorgio |
| RF feed impedance on JLC04161H-7628 (EMerge, from the board's gaps: `sim/gnss_feed_z0.md`, ADR 0132; section 0.2) | JLC's impedance calculator |
| JLC's online DFM check, part stock, reflow profile, stencil thickness | Giorgio at order time |
| Enclosure fit | M8 fit print (spec 23) |
| LoRa-to-GNSS coexistence, antenna feed and GNSS sensitivity on the real ground plane | Bench, M6 |
| BQ24073 package RGT0016B land pattern (datasheet only shows RGT0016C) | TI's RGT0016B drawing |
| MLT-8540H land pattern (datasheet has none; ours copies EasyEDA) | A measured sample or Huaneng's land pattern |
| ST TN0018 (vias under LGA packages) | st.com, which timed out |
| RAK4630 internal C42/C39, L10 fitted, factory REGOUT0, TCXO current | RAK, or the bench |
| The Raspberry Pi Debug Probe's SWD level, VTref behaviour and TC2030 adapter | Its documentation (F-024) |
| Soft-start ramp on real hardware, 3V3 rise and fall times, GNSS_3V3 when off | Scope at bring-up (procedure 07) |
| AO3400A, AO3401A, H5VU13U pin numbers (drawings carry none; inferred from the pin-1 mark, EasyEDA agrees) | Accepted as inferred |
| LSM6DSVETR (C41785564) matches DS13476: ST's LSM6DSV datasheet lists only LSM6DSVTR, and LCSC attaches none (F-063) | ST or LCSC; `selftest imu … id 70` at bring-up (procedure 07) |
| Nordic Online Power Profiler and Semtech LoRa calculator | Giorgio, parameters in `POWER_BUDGET.md` |

## 5. Questions for Giorgio

- **Q1 (F-006):** keep the 3.3 V rail and measure at bring-up (revised recommendation, ADR 0124; the 3.0 V rail and RAK's tie each break another limit).
- **Q2 (F-004):** add a GNSS SAW footprint now, or rely on a bench coexistence test?
- **Q3 (F-005):** CE to a GPIO with a pull-down: on an NFC pin (P0.09/P0.10, UICR change) or by moving ACC_INT2 or IMU_INT2? The firmware then stops charging above 45 °C.
- **Q4 (F-001):** Standard PCBA with a panel, or JLC's written reflow profile for Economic?
- **Q5 (F-015):** QSPI on Nordic's low-frequency pins: accept with a slow clock and standard drive (RAK's own module does the same with the SX1262 SPI), or remap?
- **Q-R1:** which vibration motor (REQUIREMENTS.md; the LCM1027A in the enclosure notes was assumed)?
- The QUESTION rows below.

## 6. All findings

Evidence: the review file and finding cited, which give the datasheet file, page and table.

| ID | Severity | Phase | Location | Finding | Evidence | Recommendation | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| F-001 | BLOCKER | 8 | Order: U4, J3 | Economic reflow 255 ± 5 °C exceeds MAX-M10S 245 °C and U.FL 250 °C | review/u4-gnss.md F1 | Standard PCBA at 240 °C, or JLC's profile in writing; add the U.FL to spec 21.6 | ECONOMIC PROPOSED, WEAK PARTS BY HAND; FL1 AND U3 OPEN (0.10) |
| F-002 | MAJOR | 8 | D5, `jlc_cpl.toml` [C2286] | LED assembled reversed (JLC pin 1 = A, ours = K) | review/io-connectors.md F1; checked: `kt-0603r.pdf` p. 2 drawing | Rot 0 via a per-part override or a fit by pin name in `fab.py`; planted-fault test | FIXED (CPL rot 0, checked in hw-fab) |
| F-003 | MAJOR | 3 | R6, U3.1 | 10 Ω exceeds R_SOURCE,VBUS 6 Ω | review/u3-rak4630.md F1; checked: PS PDF p. 157 | 2.2 Ω; re-check hot-plug filter | FIXED |
| F-004 | MAJOR | 3/5 | U4.11 RF_IN | No GNSS band-pass against the on-board 22 dBm 869 MHz TX | review/u4-gnss.md F2; checked: integration manual §4.3.2 p. 78 | SAW footprint (fit or 0 Ω), or a bench coexistence test | FIXED (FL1, C21 placed and routed) |
| F-005 | MAJOR | 3 | U1 TS, CE | Charge window to 47–56 °C vs cell 45 °C; CE tied low | review/power.md F1 | CE to P0.09/P0.10 (NFC, UICR) or a moved v0-unused net, with a 100 kΩ pull-down; firmware stops charge above 45 °C | FIXED IN HARDWARE; firmware with ADR 0125 |
| F-006 | MAJOR | 3 | 3V3 vs VDD_NRF | I/O above VDD + 0.3 V at tolerance corners and low battery | review/u3-rak4630.md F2, u4-gnss.md F8, power.md F13; checked: PS PDF p. 155 (REG0 −10/+5 %) | Keep 3.3 V and measure (procedure 07 step 4); RAK's tie and a 3.0 V rail each break another limit (ADR 0124); one domain is a rev C candidate. Measure as a sweep from 3.0 to 3.7 V: below VSYS 3.6 V REG0 is in dropout on every unit (section 0.7) | ACCEPTED (PROPOSED): MEASURE |
| F-007 | MINOR | 5 | GNSS_RF | 3.3 mm open stub (0.2 mm wide) to the unfitted L1 | review/u4-gnss.md F4; `out/layout.md` | Put L1's pad on the RF line | FIXED (no stub: L1 taps C21's pad) |
| F-008 | MINOR | 3 | Bias-T R10, L1, C15 (DNP) | Topology and ratings differ from u-blox Fig. 28; short-circuit current too high | review/u4-gnss.md F3 | Redraw per Fig. 28 before fitting | FIXED |
| F-009 | MINOR | 5 | Under U4 | Signal track and five vias under the module edge; top not grounded under it | review/u4-gnss.md F5 | Re-check on the final board; move ACC_INT2 | FIXED for the track: ACC_INT2 removed (ADR 0139); only VDD_NRF, a DC net, still runs along U4's top edge |
| F-010 | MINOR | 8 | U4, J3 paste | Paste 1:1, not u-blox's pattern; stencil 150 µm vs Hirose 0.10–0.12 mm | review/u4-gnss.md F7 | Paste per Table 45; choose 0.12 mm | OPEN |
| F-011 | MINOR | 3 | U4.9, U4.18 | No access to RESET_N, SAFEBOOT_N | review/u4-gnss.md F9 | Two bottom test pads | FIXED (2026-12-05): TP7, TP8 in the bottom row |
| F-012 | MINOR | 5 | U4, J3 vs U3 | RF parts 2.5–3.3 mm from the RAK4630 (manual: ≥ 5 mm) | review/u4-gnss.md F10 | Accept with the bench check, or move on rev C | OPEN |
| F-013 | MINOR | 7 | JP3, procedures 06/07 | Cutting JP3 breaks the 0.2 Ω VCC limit; re-bridging bypasses the soft start | review/u4-gnss.md F11 | "GNSS off first" step in 06/07 | OPEN |
| F-014 | MINOR | 8 | Board setup | Copper finish "HAL lead-free" vs procedure 09 OSP | review/u4-gnss.md F14 | Set OSP in Board Setup | FIXED: the stack-up says OSP, and `just hw-check` fails if it does not |
| F-015 | MINOR | 3 | QSPI P0.02, P0.03, P0.28–P0.30 | Nordic limits these to standard drive, ≤ 10 kHz (PS Table 61, footnote 322); embassy-nrf QSPI uses high drive at 8 MHz | review/u3-rak4630.md F3 (proposed MAJOR; downgraded: the RAK4630 itself runs SX1262 SPI at 8 MHz on the same class of pins, P1.10–P1.15) | Slow clock and standard drive; test BLE during flash traffic | ACCEPTED |
| F-016 | MINOR | 3 | R6, D1 | TVS does not protect the VBUS pad; only the RC filter does | review/u3-rak4630.md F4, power.md F5 | Correct spec 21.4; accept the risk | OPEN |
| F-017 | MINOR | docs | `footprints.py`, spec 21.2, ADR 0061 | "EasyEDA RAK4630 pads overlap" is false (only without rotation); the 0.13 mm offset is real | review/u3-rak4630.md F5 | Correct the three texts | OPEN |
| F-018 | MINOR | docs | RAK datasheet | "Supply 2.0–3.6 V" conflicts with VBAT_NRF 2.5–5.5 V | review/u3-rak4630.md F8 | Cite p. 9 | OPEN |
| F-019 | MINOR | 3 | C2, C3 | 10 µF 0603 keep ~3.4 µF at 4.2–4.4 V, under TI's 4.7 µF; ADR 0059's reasoning wrong | review/power.md F2 | 22 µF or 0805 | REDUCED (2026-12-17, section 0.9): the 25 V part keeps 5.3 µF at 4.4 V and 5.5 µF at 4.2 V; under 4.7 µF only at its −20 % tolerance (4.2–4.4 µF), before the loss at high temperature |
| F-020 | MINOR | 3 | C1 | IN capacitor ~0.39 µF effective at 5 V | review/power.md F3 | 2.2 µF 0603 25 V | FIXED (2026-12-05) with a 2.2 µF 0402 25 V: about 0.9 µF at 5 V, no larger chip on the rail edge (section 0.6) |
| F-021 | MINOR | 3/5 | C4 | LDO input capacitor small, bulk 14.5 mm away | review/power.md F4 | Larger C4 at U2 | OPEN |
| F-022 | MINOR | 3 | D1 | Standoff 5.0 V below USB 5.25–5.5 V | review/power.md F6 | Accept; measure leakage | OPEN |
| F-023 | MINOR | 3 | R4, EN1 | EN1 near its 7 V abs max at clamp | review/power.md F7 | R4 200 kΩ (BOM only) | FIXED (2026-12-05): 200 kΩ, about 5.4 V on EN1 at the 9.2 V clamp |
| F-024 | QUESTION | 7 | Procedure 07, J6 | Probe may drive SWD at 3.3 V while VDD is 1.8 V after an erase | review/u3-rak4630.md F7, io-connectors.md F3 | Confirm the probe senses VTref | OPEN |
| F-025 | MINOR | docs | Spec 21.4 | Docked-with-reversed-cell text wrong (BAT short check 4–11 mA, cell force-discharged) | review/power.md F8; `sim/reverse_polarity.md` | Rewrite the paragraph | FIXED |
| F-026 | MINOR | 8 | U1 EP | Four open vias under the EP paste; paste ~65 % vs TI 85 % | review/power.md F11 | Plug or tent from below; split aperture | OPEN |
| F-027 | MINOR | 3 | `tag.py` NET_VMAX | VSYS 4.4 → 4.5 V, VBAT 4.2 → 4.23 V, flyback peaks ignored | review/power.md F12, io-connectors.md F4 | Correct the limits | FIXED |
| F-028 | MINOR | docs | ADR 0081 | Timer is 4–6 h, not 4–5 h; 1100 mAh near the minimum | review/power.md F15 | Correct; measure in M6 | OPEN |
| F-029 | MINOR | 3 | U8 | Ships with QE = 0; a 1-byte WRSR clears QE | review/sensors-flash.md F2 | Driver note | OPEN |
| F-030 | MINOR | 3 | C16 (U5) | LIS2DH12 decoupling below ST's recommendation | review/sensors-flash.md F3 | Add 10 µF + 100 nF Vdd_IO | MOOT: U5 and U7 removed (ADR 0139) |
| F-031 | MINOR | 3 | C19 (U7) | One 100 nF for SPA06 VDD and VDDIO | review/sensors-flash.md F4 | Second 100 nF at pin 6 | MOOT: U5 and U7 removed (ADR 0139) |
| F-032 | MINOR | 3 | R11, R12 | 4.7 kΩ under SPA06's 5 kΩ minimum | review/sensors-flash.md F5b | 5.1 kΩ | MOOT: U5 and U7 removed (ADR 0139) |
| F-033 | MINOR | 8 | U7 | Vent hole must stay open | review/sensors-flash.md F7 | Assembly note | MOOT: U5 and U7 removed (ADR 0139) |
| F-034 | MINOR | docs | `p25q32sh.toml`, `rev_b.rs`, research | Built on the wrong document; RDID is 85 60 16 | review/sensors-flash.md F8 | Correct; self-test checks RDID | FIXED (2026-12-01: `rev_b::FLASH_ID`, the part table) |
| F-035 | MINOR | docs | Spec 21.4 | Flash DPD 0.3 µA typ, 5 µA max | review/sensors-flash.md F9 | State the maximum | FIXED |
| F-036 | MINOR | 3 | U8 IO2/IO3 | No board pull-ups | review/sensors-flash.md F10 | Optional 100 kΩ | OPEN |
| F-037 | MINOR | 3 | BZ1 | Polarity rests on JLC's library | review/io-connectors.md F2 | Reword the procedure 09 check | OPEN |
| F-038 | MINOR | 3/fw | Q3, BZ1 | Gate stuck high: 158–346 mA DC vs 100 mA rated | review/io-connectors.md F5 | Firmware disconnects before System OFF (spec 21.7); fix procedure 07 figures | OPEN |
| F-039 | MINOR | 4 | BZ1 silkscreen | Polarity dot hidden under the body | review/io-connectors.md F8 | "+" outside the body | OPEN |
| F-040 | MINOR | 5 | J6 | Tracks inside the Tag-Connect keep-out | review/io-connectors.md F9 | Rule area on J6; re-route | ACCEPTED: tracks under solder mask, 0.15 mm clearance kept |
| F-041 | MINOR | 3 | J5 | Motor rated 2.7–3.3 V, 3V3 is 3.23–3.37 V | review/io-connectors.md F10 | Accept, or PWM | OPEN |
| F-042 | MINOR | 5 | D2 | ESD 6.6/8.7 mm of trace from the dock pads | review/io-connectors.md F11 | Within 2–3 mm | ACCEPTED: ESD at the receptacle belongs on the USB-C port board (ADR 0080) |
| F-043 | MINOR | 4 | D2, D6 footprint | Pads larger than vendor layout; J4 GND unlabelled | review/io-connectors.md F12 | Vendor pads; label | OPEN |
| F-044 | MINOR | 4 | All footprints | Silkscreen lines 0.12 mm (KiCad default) under JLC 0.15 mm; pin-1 marks on D2, D6, U7 are 0.06 mm | `out/footprints.md`; JLC capabilities | Accept 0.12; thicken the 0.06 marks | FIXED for D2, D6 (ADR 0140, section 0.3); the stock footprints' 0.12 mm lines ACCEPTED (DRC cannot check line width) |
| F-045 | MINOR | 1 | `.kicad_pro` rules | Minimums laxer than JLC: silk text 0.8 / 0.08 mm, silk clearance 0, hole clearance 0.25 vs PTH-to-track 0.28 mm | JLC capabilities page (2026-10-14) | Set JLC's values so DRC enforces them | FIXED (ADR 0140, section 0.3): Board Setup plus `tag-rev-b.kicad_dru`, silkscreen to pad at 0.10 mm by decision |
| F-046 | MINOR | 5 | C6, C8 | Decoupling 2.0 mm and 3.2 mm from their pins (spec 21.9: 1 mm) | `hw/tag/review.md` (Board) | Move, or accept | ACCEPTED: C6 is bulk beside C7 (0.67 mm); C8 decouples a module pad with the module's own capacitors behind it. C12 meets 1 mm since the re-layout (section 0.2) |
| F-047 | MINOR | 6.2 | `fw-tag` main.rs | Pins are literals, not tied to the generated `tag_rev_b.rs` (all match today) | review/firmware-pins.md | A check in `fw-tag` or `hw-check` | OPEN |
| F-048 | MINOR | 0 | `scripts/fetch_datasheets.sh` | Fetched "similar product" datasheets for four parts | review/sensors-flash.md F1, power.md F10 | Fixed: pdfUrl from LCSC's API; all re-checked | FIXED |
| F-049 | QUESTION | 7 | Procedure 07 | Factory RUI3 drives EN_3V3 at first power with REGOUT0 unknown | review/u3-rak4630.md F6 | Keep the exposure short, or open JP2 | OPEN |
| F-050 | QUESTION | 3 | GNSS_3V3 | Level when switched off (no bleed) | review/u4-gnss.md F12 | Measure TP4 | OPEN |
| F-051 | QUESTION | 3 | J3 | No ESD on RF_IN | review/u4-gnss.md F15 | Decide by enclosure | OPEN |
| F-052 | QUESTION | 4 | U1 | Package RGT0016B land pattern unconfirmed | review/power.md F9 | TI drawing | OPEN |
| F-053 | QUESTION | 3 | EN1/EN2 | USB500 hard-wired before enumeration | review/power.md F14 | Accept for chargers | OPEN |
| F-054 | QUESTION | 5 | R1 NTC | Measures board heat, not the cell | review/power.md F16 | Move near J2 / cell | OPEN |
| F-055 | QUESTION | 3 | U2 | VOUT may exceed VIN + 0.3 V at unplug with no cell | review/power.md F17 | Scope; optional Schottky | OPEN |
| F-056 | QUESTION | 5 | U5, U6 | Vias under the LGA centres | review/sensors-flash.md F5 | Tent; check TN0018 | OPEN for U6, now the only motion sensor: a GND via and the top pour sit under its body. U5 is removed (ADR 0139). Accepted for rev B, whose rule needs 6–8 g; a keep-out under the IMU is a rev C candidate |
| F-057 | QUESTION | 3 | R13, U7 SDO | Address may move if the interrupt asserts; interrupt unusable anyway | review/sensors-flash.md F6 | Poll; 47 kΩ | MOOT: U5 and U7 removed (ADR 0139) |
| F-058 | QUESTION | 7 | 3V3 | Ramp and power-cycle timing for flash POR (the SPA06 is not fitted, ADR 0139) | review/sensors-flash.md F11 | Scope at bring-up | OPEN |
| F-059 | QUESTION | 3 | J5, 3V3 | Motor surge and noise on the SX1262's rail; no bulk cap | review/io-connectors.md F6 | Series R or VSYS feed | OPEN for the surge; brush noise has C22, 100 nF at J5 (2026-12-05, section 0.6) |
| F-060 | QUESTION | 4 | BZ1 | Land pattern unverified (copy of EasyEDA) | review/io-connectors.md F7 | Measure a sample | OPEN |
| F-061 | QUESTION | 3 | — | No reset button, no spare UART | review/io-connectors.md F13 | Accept | OPEN |
| F-062 | QUESTION | 3 | BZ1 | No continuous-duty rating for a long alarm | review/io-connectors.md F14 | Ask Huaneng; bench | OPEN |
| F-063 | MINOR | 3 | U6 | LSM6DSVETR (ADR 0139) has no datasheet of its own: DS13476 (LSM6DSV) lists only the order code LSM6DSVTR; pins, registers and limits are taken from it | `hw/parts/lsm6dsv.toml`; LCSC C41785564 has no pdfUrl; `lsm6dsv-lcsc-C5267399.pdf` is DS13476 Rev 5 | Fit LSM6DSVTR (C5267399, the order code DS13476 names; in stock at JLC on 2026-12-08, section 0.7), a BOM change. Otherwise ask ST or LCSC what the E suffix changes; check `WHO_AM_I` and the impact taps at bring-up (procedure 07, R4, R6) | OPEN |
| F-064 | MINOR | 5 | C1, R1 | Ceramic parts inside the 3.2 mm rail rule at the top edge (spec 21.6): C1, the charger's input capacitor, also 1.6 mm from U1.13 (21.9: 1 mm); R1, the charger's NTC | `hw/tag/review.md` (Board); BQ24073 SLUS810N 9.4.1 p. 31, 8.5 p. 13 | Accept with the rail's tabs kept away (procedure 09). C1's resistive short while docked is the one hazardous outcome; a soft-termination part or a current-limited dock removes it (spec 21.6) | ACCEPTED (`layout.EDGE_ACCEPTED`, `DECOUPLING_ACCEPTED`); soft-termination C1 OPEN. R1 left the corner on 2026-11-20 (section 0.4) |
| F-065 | MINOR | docs | Procedure 07 step 2; spec 21.4, 21.6; procedure 09 step 1 | Texts still place R1 where it was before 2026-11-20. Procedure 07 has the tester warm a spot "10 mm below J2 and 3 mm to its left": the NTC is not there, so the charge-stop test would fail on a good board. Spec 21.4 says "mid-board below the battery connector"; spec 21.6 and procedure 09 list R1 with C1 in the top-right rail exception | `hw/tag/review.md` (Board): R1 at 2.72 left, 6.43 top; `git show 31b0952 -- hw/tag/review.md` | Correct the four texts: R1 is at the top-left, beside J6 | FIXED (2026-12-01) |
| F-066 | MINOR | docs | Spec 21.8 "Layers"; ADR 0142 "Consequences" | Texts say no copper under the RAK4630 and MAX-M10S on F.Cu, no B.Cu pour under the RAK4630, and a track from TP6 to the pour. The board now pours ground under both modules on both outer layers, with 44 GND vias under U3 and 6 under U4; the keepouts forbid tracks only; the B.Cu rule areas and TP6's track are gone | Board file: the two F.Cu rule areas read `copperpour allowed`, `vias allowed`; no B.Cu-only rule area; MAX-M10S integration manual, layout section ("ground the area below the module, on the top and second layer") | Rewrite the three bullets of 21.8 to the board; update ADR 0142's status line and decision (amend, same number) | FIXED (2026-12-01) |
| F-067 | MINOR | 5/8 | U4.12, U3.35 | A GND via's drill sits inside each solder pad: U4.12 (the MAX-M10S ground beside RF_IN) at (6.75, 26.25), U3.35 (a RAK4630 ground) at (23.55, 22.35). 0.3 mm holes, not filled; tenting does not cover a via inside a pad's mask opening. Solder wicks into the hole and can starve the joint; on U4.12 that is the RF ground of an MSL 4 module | Board file, via centre against pad outline, rotation included; the other bottom-row vias of U3 sit 0.48 mm beyond their pads | Move each via about 0.5 mm off its pad and refill. U1's four exposed-pad vias stay under F-026 | FIXED (2026-12-01), and a rule in `just hw-check` |
| F-068 | QUESTION | 5 | R1, CHG_TS | The NTC now sits at the corner farthest from the cell (which lies beyond the right edge, spec 23) and about 35 mm from the charger. U1's ~0.8 W no longer biases it, but it follows the cell even less than before (F-054). CHG_TS is 38 mm long, 0.15 mm wide, 33 mm of it on B.Cu, with no capacitor at U1.1: fine at DC (75 µA source, 50 ms deglitch, 0.12 Ω of track), unproven beside a 22 dBm transmitter | Board file: CHG_TS path U1.1 to R1.1; SLUS810N TS thresholds and deglitch (power.md) | Record the placement as a decision (spec 21.4, with F-065). Bring-up: charge on the dock while transmitting continuously and watch `charging` for dropouts; if it drops, 10 nF across R1 | OPEN |
| F-069 | MINOR | 5 | D1 | The TVS hangs on a 16.1 mm, 0.25 mm stub with two vias (27 mΩ, roughly 8–10 nH) from J1.1, on the opposite side from U1, which is 7.6 mm the other way. It still clamps hot-plug ringing (hundreds of kHz); for nanosecond ESD edges the stub adds hundreds of volts, and C1 at U1 does that work instead | Board file: VBUS path J1.1 to D1.1 16.1 mm, J1.1 to U1.13 7.6 mm | When that area is next routed, put D1 between J1.1 and U1.13, in the current's path. No change needed for rev B | OPEN |
| F-070 | MINOR | 5 | VBAT: U1.2/3 to Q1.2 | The battery's only path is 28.9 mm of 0.25 mm track with two vias: about 52 mΩ, as much as Q1's on-resistance. 31 mV and 19 mW at 0.6 A: no heating, a little less headroom at low battery and a slightly earlier constant-voltage phase. VSYS to BZ1 is 25 mm, 45 mΩ; VSYS to U3.44 14.5 mm, 24 mΩ | Board file, shortest path per net at 35 µm copper | Widen to 0.5 mm, or move Q1 nearer U1, when that area is next routed. No change needed for rev B | OPEN |
| F-071 | MINOR | 3/fw | Q2, R7, R8, GNSS_EN_N | Driven high, GNSS_EN_N puts Q2's gate near VDD_NRF, not 3V3. At F-006's corner (REG0 −10 %, RT9080 +2 %) VGS is about −0.3 V: under the AO3401A's −0.5 V minimum threshold, but near enough for a few µA into GNSS_3V3 on a low-threshold part when warm. Left floating, R7 holds VGS at 0 | `tag.py` gnss block: gate = VDD_NRF + (3V3 − VDD_NRF) × 100 kΩ / 1.1 MΩ | Firmware: to switch GNSS off, drive the pin high, wait for the gate to settle, then release it to high impedance. Measure TP4 with GNSS off (with F-050) | OPEN |
| F-072 | QUESTION | 3 | SOS_WIRE, D6, R18 | The SOS line has no capacitance to speak of: D6 is 0.4 pF, and only R18's 1 kΩ and the pin stand between a 28 mm trace plus its wire and the nRF input, next to a 22 dBm 869 MHz antenna cable. Rectified RF on that input could read as a press | `hw/parts/h5vu13u.toml`; board file: SOS_WIRE 27.6 mm | Bench: transmit continuously with the button wire fitted and watch for phantom presses and SENSE wakes. Rev C candidate: 1 nF from SOS_BTN to GND at U3.39 | OPEN |
| F-073 | BLOCKER | 6.2 | `ubx::m10::UART1_DEFAULT_BAUD`, U4.2, U4.3 | The firmware opened the GNSS UART at 38400 baud, the M10 firmware default from the interface description; the MAX-M10S module powers up at 9600. No CFG-VALSET would have been received | `datasheets/max-m10s.pdf` p. 16, Table 20; integration manual p. 12 | 9600 baud; NAV-PVT at 1 Hz is 100 bytes a second | FIXED (2026-12-01) |
| F-074 | MINOR | 3 | R10, L1, C15 (not fitted), U4.14 | If the bias-T is fitted, a shorted antenna draws 3.3 V / 10 Ω = 0.33 A: about 1 W in an 0402, above VCC_RF's 250 mA maximum. u-blox's 10 Ω circuit has a supervisor that cuts the supply; this board has none. F-008 fixed the topology, not this | `max-m10s.pdf` p. 11, Table 12 (ICC_RF 250 mA); integration manual p. 79 ("sufficient current and power rating to withstand the short-circuit current"), p. 96 Fig. 37, p. 98 Table 53 (10 Ω, 0.25 W) | Do not fit on rev B (stated in spec 21.4 and `tag.py`). Rev C: a resistor sized for the short in a larger case, or the supervisor | OPEN for rev C; documented |
| F-075 | QUESTION | 7 | VBUS, J1, U3.1 | After undocking nothing discharges VBUS but R4 into EN1's pull-down (about 485 kΩ with 7 µF: seconds) and leakage. The dock pads may hold a few volts, and the nRF's USB detect may lag; PGOOD releases at once | `bq24073.pdf` p. 31, 9.4.1; p. 13 tDGL(NO-IN) | Scope VBUS on undock (procedure 07). If slow, 47–100 kΩ from VBUS to GND; the firmware reads PGOOD_N for "docked" | OPEN |
| F-076 | QUESTION | 7 | U2 EN, VSYS | Enabling the LDO while docked with no cell (or a cell under 3 V) steps about 20 µF onto 3V3 with no soft start, from an input limited to 450–500 mA and no battery to supplement it. VSYS may dip towards the nRF's 2.5 V minimum for about 100 µs. An estimate from the power review, not a datasheet figure, and its pages were not re-read | `rt9080.pdf` p. 9 (power on from EN), p. 5 (current limit); `bq24073.pdf` p. 12 | Scope VSYS at the first enable without a cell (procedure 07). If the nRF resets, a second 10 µF on VSYS | OPEN |
| F-077 | MINOR | 3/fw | U8, EN_3V3 | The flash's power-cycle timing on the switched rail is written nowhere: VCC under 1 V for at least 300 µs before it comes back, and 150 µs from VCC minimum to the first CS low. The hardware meets it (R14 holds CS at VCC; the RT9080 discharges the rail through 80 Ω in about 2 ms) | P25Q32SH Datasheet p. 15, table under Fig. 5-10 (tPWD, tVSL, tVR) | A rule in spec 21.7 once the firmware switches 3V3 off and on in one run: at least 10 ms off, a few ms before the first command | OPEN |
| F-078 | MINOR | 6.1 | Q2, C10, C11, `sim.py` | With GNSS_EN_N floating while 3V3 ramps, the capacitor divider leaves VGS at about −0.3 V (−0.25 to −0.36 V) for some 100 ms: 0.14–0.25 V short of the AO3401A's −0.5 V minimum threshold, which is defined at 250 µA. The simulation uses a level-1 MOSFET, which conducts nothing below threshold, so its "under 10 mV" cannot show that leakage | `ao3401a.pdf` p. 2; `hw/beacon_hw/sim.py` | The firmware drives the pin high before enabling 3V3, which covers it. Measure TP4 at power-up with the pin floating (procedure 07 section 2, with F-050 and F-071). To harden, C11 220 nF | OPEN; the model's limit is stated in spec 21.3 |
| F-079 | MINOR | 3 | U4.7, U4.8, C13 | V_IO was tied straight to VCC. A Quectel L76K fits the same land pattern, but its pin 7 is RESERVED and "must be left floating", so the second-source receiver could not be fitted without a cut | Quectel L76K Hardware Design V1.0, pin table and section 8.3; `max-m10s.pdf` Table 10 | A 0 Ω link from pin 7 to GNSS_3V3: fitted for a MAX, open for an L76K (ADR 0143) | FIXED (2026-12-05): R20 in C13's place; C12 decouples both pins |
| F-080 | MAJOR | 8 | Order: panel | Standard PCBA takes a board or a panel of at least 70 × 70 mm, with rails and fiducials. Procedure 09 and spec 21.6 ask for rails on the top and bottom edges only: with 5 mm rails that is 42 × 48 mm, under 70 mm both ways. Reaching 70 mm in X means joining a rail or a second board to the left or right edge, which the procedure forbids for good reason (J2, BZ1 and J3 0.5–0.7 mm from those edges, C5 1.0 mm). The board has no fiducials of its own | JLCPCB "PCB Assembly Capabilities" (Standard: 70 × 70 mm, single or panelized; rails and fiducials "Necessary") and its edge-rail help page (rails at least 5 mm), read 2026-12-08; procedure 09, "Edge rails" | A panel frame, drawn or specified in the order: tabs on the top and bottom edges only, routed slots along the left and right edges, fiducials on the frame. Or JLC's written profile for Economic (F-001), which then meets F-081 | OPEN |
| F-081 | MINOR | 8 | Order: Economic PCBA | Economic PCBA does not offer what procedure 09 pairs with it. Its board table lists HASL, or ENIG on green 1.6 mm boards, and "standard stack-up only"; OSP is for Standard. The job file says OSP (F-014). Economic also requires tooling holes, which JLC adds itself in opposite corners (1.152 mm, unplated): H1–H3 take three corners, C1 and U1 the fourth | The same JLC page, "PCB Specs for Economic PCB Assembly"; JLC's tooling-hole help page | Procedure 09: Standard with OSP. If Economic stays: ENIG (HASL does not suit the LGA-14, the QFN and the 0.25 mm pads), a check that JLC04161H-7628 can be selected, and the tooling holes in the order preview | OPEN |
| F-082 | QUESTION | 8 | `tag-rev-b.drl` | One Excellon file carries the plated and the unplated holes (`MixedPlating`): 260 vias and 8 plated 0.7 mm holes, with 3 × 0.991 mm (J6) and 3 × 2.2 mm (H1–H3) unplated, told apart only by comment lines. That is kicad-cli's default; JLC's KiCad guide shows separate files | `hw/out/fab/gerbers/tag-rev-b.drl`, header; `fab.py`, the drill call | In JLC's Gerber viewer the six holes must show unplated (procedure 09 step 4); or export with `--excellon-separate-th` | OPEN |
| F-083 | MINOR | 4 | D2, D6 | Pads 1 and 2 are a left-right mirror of the datasheet's drawing, not a rotation of it. Harmless: the two diodes are identical, D6 ties both pads to SOS_WIRE, and on D2 it only swaps which diode sits on D+ and which on D−. The large pad lands on the large terminal, and JLC's fit is fixed by it. The silkscreen dot sits beside the part's pin 2. The drawing does not name its view (taken as a top view from its marking), so medium confidence; section 4 already lists these pin numbers as inferred | `h5vu13u.pdf` p. 1, function diagram | Renumber when the footprint is next touched. No change for rev B | OPEN |
| F-084 | MINOR | 5 | R7.2, C11.2, D2.3 | A via's ring (3V3; GND at D2.3) overlaps the pad it serves: 0.08 mm at R7.2 (via at 22.0, 32.95), 0.06 mm at C11.2 (23.25, 32.95), 0.02 mm at D2.3. The drill is 0.07–0.09 mm from the pad's copper, under the board's own 0.13 mm mask web. `layout.vias_in_pads` passes, since the hole is outside the pad. If the pad's mask opening reaches the hole, solder wicks off an 0402 or DFN1006 joint | Board file: R7.2's pad ends at y 33.17, the via's ring reaches 33.25 and its drill 33.10 | Move each via about 0.15 mm from its pad (Giorgio, in KiCad). A margin in `layout.vias_in_pads` would hold it | FIXED (2026-12-17, section 0.8); no rule in `just hw-check` holds it yet |
| F-085 | MINOR | 5 | J3, GNSS patch | J3 is on the left edge (2.5, 23.25) and the patch lies over the cell, beyond the right edge: about 62 mm to its near edge in a straight line, 71 mm to its centre, 80–95 mm routed, with a 100 mm cable. The cable must cross the RAK4630 and passes a few mm from the LoRa IPEX, or over the BLE one; it carries the signal before any gain, in a single-braid 1.13 mm coax. U4 (2.5 mm tall) is 0.85 mm from J3's lands, so the plug's cable leaves left or up and the extraction tool is tight | `hw/beacon_hw/enclosure.py` (patch and strip positions); `hw/research/2026-10-08-enclosure-parts.md` (cable 100 ± 2.5 mm); RAK's mechanical drawing (IPEX positions, inferred from pads 15 and 37) | Rev B: fix the route in the assembly notes and tape the cable clear of the LoRa connector. Rev C: J3 near the right edge, or the patch moved | OPEN |
| F-086 | QUESTION | 5 | LoRa and BLE vs GNSS | Noise inside the GPS band, which FL1 cannot remove. The SX1262's broadband noise and spurs at 1575 MHz, with the patch 0.5 mm beside the LoRa strip. The difference of BLE at 2444–2446 MHz and LoRa at 869.525 MHz, which lands at 1574.5–1576.5 MHz if BLE ever transmits during a LoRa TX. The flash clock at 4 MHz, whose 394th harmonic is 1576.0 MHz, 0.58 MHz from L1 | Arithmetic; `enclosure.py` (`gy0 = ly0 + lo.w + c`) | Bench, with F-004's coexistence check: C/N0, MON-RF and MON-SPAN with LoRa transmitting and idle, BLE on, the flash busy, the motor and the buzzer running; S21 from the LoRa port to the GNSS cable end in the closed shell | OPEN |
| F-087 | MINOR | docs | Spec 21.5, 21.8; `POWER_BUDGET.md` | Texts behind the board. Spec 21.5 says B1I falls outside FL1: 1572–1578 MHz is the guaranteed window, and the typical curve stays within about 2 dB from 1553 to 1597 MHz, so B1I passes and GLONASS is 3–9 dB down; the patch is the real limit. Spec 21.8 says the feed is "about 5.5 mm in all" and the bias-T tap has "no stub": the three nets total 8.0 mm, and GNSS_ANT runs on past C21.1 to L1's pad (about 0.15 pF, negligible). `POWER_BUDGET.md` lists R13, retired by ADR 0139, and puts U2's dropout at 346 mA at "VSYS ≥ about 3.5 V" from the typical figure; from the maximum it is 3.61 V | B4300 data sheet p. 3–5; `out/layout.md` (4.27 + 1.46 + 2.31 mm); `rt9080.pdf` p. 4 (0.31 V typ, 0.53 V max at 600 mA) | Correct the three texts | OPEN |
| F-088 | MINOR | 7 | Procedure 07 step 3 | The procedure erases the whole chip and flashes only `fw-tag`, which links at 0x16000 behind the bootloader (procedure 01: the firmwares "do not start on a board without it"). Followed as written the board gives no log; nothing is damaged. `just fw-flash-boot` defaults to `tag-wisblock`, so the missing step must name the target. With the bootloader writing UICR and resetting before `fw-tag` runs, "the first line appears twice" no longer holds either | `docs/procedures/07-rev-b-bring-up.md` lines 45–58; `justfile:183`; `docs/procedures/01-flashing.md` line 56 | Add `just fw-flash-boot tag-rev-b` between the erase and the flash, and take the expected log from a real run | OPEN |
| F-089 | QUESTION | 3/fw | VBUS wake, soft off | `off` works only on the dock, so every soft off is followed by an undock. A VBUS wake is not checked for VBUS still being there: `StartReason::start` maps it to `Start::Docked` and the tag runs on. If contact bounce on the dock pads wakes the nRF as VBUS falls (reported on Nordic's DevZone for cable removal), a tag put away "off" runs GNSS and radio until the cell is flat, against ADR 0057. Unproven on this dock; F-075's slow VBUS decay bears on it | `rust/fw-tag/src/board.rs:178`, `board/rev_b.rs:45-61`; nRF52840 PS 5.3.2; DevZone threads 61645 and 49525 | Firmware: after a VBUS wake, read `boot::vbus()` once the supply has settled and return to soft off if it is gone. Bench: `off`, undock, twenty times (procedure 07 step 9.4) | OPEN |
| F-090 | MINOR | 3/fw | VSYS, the cell | Nothing stops the discharge before the cell's own protection. With no input the BQ24073 only watches OUT for a short; the RT9080 runs from 1.2 V; the nRF resets at 1.57–1.63 V on VDD; the firmware has no battery cutoff and no power-fail comparator (`rust/` holds no POFCON). On the way down 3V3 drops out during TX near 3.45–3.6 V (an estimate), the GNSS V_IO passes its 2.7 V minimum near VSYS 2.75 V, and the nRF keeps writing flash below its 2.5 V VDDH minimum ("persist before transmit", spec 10) | SLUS810N 9.3.4.2 p. 24; `rt9080.pdf` p. 4; nRF52840 PS p. 155–156, and p. 86: "the power-fail comparator will prevent the NVMC from performing write operations"; `max-m10s.pdf` Table 13 | POFCON with THRESHOLDVDDH at 2.7 V or above; QSPI writes and GNSS gated on its warning. Whether the tag also switches itself off at a low voltage is Giorgio's call: a tag in an emergency should transmit as long as it can | OPEN |
| F-091 | MINOR | 3/fw | `power::system_off` | Soft off can be entered with the UART still receiving. embassy's BufferedUarte chains ENDRX to STARTRX over PPI, and its interrupt restarts reception; the fixed 1 ms wait is shorter than the four-byte tail after STOPRX at 9600 baud (about 4.2 ms). The PS forbids entering System OFF with EasyDMA active. Separately, a System OFF wake does not reset GPIO and embassy's gpiote sets LDETECT, so a stale LATCH bit wakes the chip at once (it recovers through the short-press path) | `rust/fw-tag/src/board/rev_b/power.rs:56-113`; embassy-nrf `buffered_uarte/v1.rs:127-165`, `gpiote.rs:84-90`; nRF52840 PS 5.3.3 | In a critical section: disable the two PPI channels, poll RXTO and TXSTOPPED with a bound, write LATCH = 0xFFFF_FFFF before arming P0.31. Then the off current (procedure 07 step 9.4) | OPEN |
| F-092 | MINOR | 3/fw | `fw-boot`, SWD flashing | The bootloader jumps to any image flashed over SWD after checking only its vector table. `just fw-flash-tag` (the WisBlock default) on a rev B board then drives NSS, NRESET, P1.05 and the SPI lines with 3V3 off, back-powering the rail through the SX1262's clamps into the RT9080's 80 Ω discharge; it also drives P0.16 into an unpowered MAX RXD and puts the buzzer PWM on CHG_CE | `rust/fw-boot/src/main.rs:177-195` | Refuse the jump when the image carries no info for this target (`installed()` is None); until then a warning in procedures 01 and 07 | OPEN |
| F-093 | MINOR | 7 | Procedure 07 steps 4, 9.2, 9.4 | Checks that cannot pass as written. Step 9.2 expects `charging no` with the NTC at 60 °C, but the BQ24073 holds CHG low during a pack-temperature fault; F-068's "watch `charging` for dropouts" fails the same way. Step 4 passes at TP 3V3 − TP VDD ≤ 0.2 V with 3.4 V in, inside F-006's dropout band, so it may fail by design. Step 9.4 says a 10 s watchdog; it is 5 s. The procedure says "TP 3V3"; the label nearest TP3 reads "I 3V3". Docked, the battery reading is VSYS (4.4 V, 100 %), and its 4-sample, 60 s average carries docked samples for about 3 minutes after an undock | SLUS810N 9.3.6: "the CHG pin remains low and continues to indicate charging"; `rust/fw-board/src/rak4631.rs` (`WDT_TIMEOUT_TICKS`); board B.SilkS text 1.77 mm from TP3; `rust/fw-tag/src/io.rs:52-67` | Step 9.2 by the charge current on a USB meter; step 4 as a sweep from 3.0 to 3.7 V with the limit taken from the measurement (section 0.7); 5 s; the label's name | OPEN |
| F-094 | MINOR | 3 | J5.1, 3V3, U2 | The motor's + lead is the radio's rail on an off-board wire. A shorted or wet lead collapses 3V3: the SX1262 and GNSS stop while the nRF runs on. U2 then sits in current limit (610 mA or more, 1.1 A typical), about 4 W until its thermal shutdown cycles. The BQ24073's short check needs VBAT − VOUT above 200 mV, over 2 A through its battery FET, so it never trips and the cell runs flat at 0.5–1 A. A stalled motor is harmless (120 mA at start) | `rt9080.pdf` p. 5 (current limit; θJA 230.6 °C/W); SLUS810N p. 12 (VO(SC2)) | With F-059: a series resistor, the motor's own switch, or a VSYS feed. Rev C | OPEN |
| F-095 | MINOR | 3/fw | J4, SOS_WIRE | The button wire held low (salt water at the button, a pinched wire) wakes the tag from soft off and passes the 3 s hold check as a long press: the tag turns on, and a button still held may then read as an SOS press (the button task was not traced). The pull-up draws 0.25–0.32 mA meanwhile (11–16 kΩ). Fresh-water leakage (tens of kΩ, an estimate) can hold the pin between VIL and VIH | nRF52840 PS p. 370; `rust/fw-tag/src/board/rev_b.rs:49-54` | Firmware: a press already held at the wake and never released is a fault, not an SOS. The rule is Giorgio's call | OPEN |
| F-096 | MINOR | 7 | J1, D1, U1 IN | USB-C cannot reverse VBUS, but a harness soldered to J1 the wrong way round can, and the port board of spec 23.6 is not designed yet, so the first units are hand-wired. Reversed, D1 conducts forward and pulls U1 IN and, through R6, the nRF's VBUS pad below their −0.3 V minimum | SLUS810N p. 10; nRF52840 PS, absolute maximum ratings | A polarity check with a meter at harness assembly, before the first dock (procedure 07 section 1) | OPEN |

## 7. Status per phase

| Phase | Check | Status | Evidence |
| --- | --- | --- | --- |
| 0.1 | Tools | PASS | kicad-cli 10.0.6, ngspice 47, Java 25.0.4.1, uv 0.12.22; no nRF Connect SDK (Embassy) |
| 0.2 | Project files and schematic | PASS | `hw/tag/`: one `.kicad_pro`, four `.kicad_sch`, the `.kicad_pcb`; no `.kicad_dru` (F-045) |
| 0.3 | Parts list and datasheets | PASS after F-048 | `datasheets.sha256`, `scripts/fetch_datasheets.sh`; MPNs in `out/lcsc.md` |
| 0.4 | Requirements | PASS, one question | `REQUIREMENTS.md` |
| 1 | ERC / DRC / unconnected | PASS | `out/erc.json` 0, `out/drc.json` 0 violations, 0 unconnected |
| 1 | Schematic parity | PASS | 117 warnings, all naming (sheet paths, `Net-(…)`, `unconnected-…`), DNP BOM flags, mounting holes; hw-check's own parity is exact |
| 1 | Fab rules | PASS | F-045 fixed (ADR 0140) |
| 1 | Footprint and symbol provenance | PASS | `out/footprints.md`: every board footprint equals its library copy; generated: RAK4630, MLT-8540H; EasyEDA: SPA06, H5VU13U; symbols generated from part tables (ADR 0065) |
| 1 | LCSC numbers resolve | PASS | `out/lcsc.md`: 31 of 31 match MPN, value and package |
| 2 | Architecture | PASS | `ARCHITECTURE.md` |
| 2 | Power budget | PASS | `POWER_BUDGET.md`: peak 3V3 ≈ 346 mA of 600, session ≈ 19 mA vs 46, soft off ≈ 5.4 µA |
| 3 | Pin map, every pin | PASS | `out/pinmap.md`, review/*.md (263 pins) |
| 3 | Power, charging, regulators | FAIL | F-003, F-005, F-006, F-019–F-023 |
| 3 | MCU, GNSS, LoRa, sensors, rider I/O | PASS with findings | review/*.md |
| 3.6 | USB-C CC | N/A | Port board (ADR 0080) |
| 3.7 | Battery divider | N/A | VDDH/5 |
| 4 | Footprints vs land patterns | PASS, two UNVERIFIED | F-052, F-060 |
| 4 | Assembly orientation | FAIL | F-002 |
| 4 | 1:1 paper test | UNVERIFIED | `out/top_1to1.pdf` (A4, scale 1, F.Cu, paste, silkscreen, courtyard, fab with pad numbers, outline): print at 100 % and place the parts (Giorgio) |
| 5.1 | Stack-up, ground, return paths | PASS | 4 layers; `out/layout.md`: every track has its plane underneath (0 gaps) |
| 5.2 | RF | PASS with findings | 44–51 Ω across GCPW, microstrip and mask, from the EMerge field solver (`sim/gnss_feed_z0.md`; UNVERIFIED with JLC); F-004, F-007, F-009, F-012 |
| 5.3 | Decoupling, track widths | PASS with findings | `out/layout.md`; F-046 |
| 5.4 | USB, SPI, UART, net classes | PASS | USB pair short (spec 21.8); net classes power and rf set |
| 5.5 | Mechanical, silkscreen, DFM | PASS with findings | F-014, F-040, F-044 |
| 6.1 | Reverse polarity | PASS | `sim/reverse_polarity.md`: 25–39 mV at 600 mA; blocks undocked |
| 6.1 | GNSS soft start | PASS | `just hw-check` (spec 21.3), re-run in review/u4-gnss.md |
| 6.1 | Buzzer driver | PASS (analytical) | review/io-connectors.md 2.2–2.6; coil inductance unpublished, so no SPICE model |
| 6.1 | Battery divider, CC | N/A | |
| 6.2 | Firmware pins | PASS | review/firmware-pins.md; F-047 |
| 7 | Test points, isolation jumpers, SWD | PASS with findings | TP1–TP6, JP1–JP3, J6; F-011, F-013 |
| 5 | Visual inspection of renders | PASS | Top and bottom renders (`kicad-cli pcb render`): no silkscreen over pads; bottom labels read correctly from below; J2's "+" sits by pad 1 (BATT_CONN) |
| 8 | Fab outputs | PASS with findings | `just hw-fab` on the validated board: 10 Gerber layers, drill and map, job file; BOM 30 lines, all with LCSC numbers; CPL 55 placements, all Top. The job file carries "HAL lead-free" (F-014) and the CPL carries D5 at 180° (F-002); regenerate after the fixes |
| 8 | Gerber viewer inspection, fab DFM upload | UNVERIFIED | Giorgio (procedure 09 step 4) |

## 8. Human-only checks

Before ordering:
- battery polarity against the real cell;
- the 1:1 print with the real parts;
- RF geometry in JLC's impedance calculator;
- JLC's DFM upload and stock;
- enclosure fit;
- the Nordic and Semtech calculators (`POWER_BUDGET.md`);
- an independent review (for example r/PrintedCircuitBoard).

At bring-up: VNA where there is matching (none on rev B: both radios leave the module on IPEX); the scope checks in sections 4–5.

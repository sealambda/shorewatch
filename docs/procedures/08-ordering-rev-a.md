# 08 — Ordering rev A at JLCPCB

Spec 21.6 and 21.8. Claude prepared the files; **Giorgio reviews and places the order.** Nothing is ordered automatically.

## Before ordering

1. **Settle the open items** (spec 19):
   - **Reflow.** JLCPCB Economic reflows at 255 ± 5 °C; u-blox recommends a 245 °C peak for the MAX-M10S. Ask JLCPCB support, or choose Standard PCBA at 240 °C.
   - **Charger thermal vias.** U1's exposed pad has four open 0.3 mm vias inside the paste opening, so solder may wick into them. Ask JLCPCB whether Economic PCBA accepts that, or whether the vias should be plugged or filled (via-in-pad, a paid option). If they suggest splitting the paste aperture instead, tell Claude: the footprint changes, not the order.
   - **Reference kit.** Order one RAK4631 and one RAK19007 separately (spec 18).
2. **Generate and check the files:**
   ```sh
   just hw-check   # rules, DRC, netlist parity, CPL offsets: all must pass
   just hw-fab     # writes hw/out/fab/
   ```
   `hw/out/fab/` should contain:
   - `tag-rev-a-gerbers.zip`;
   - `tag-rev-a-bom.csv` (29 lines);
   - `tag-rev-a-cpl.csv` (50 placements).
3. **Review the board in KiCad 10.** Open `hw/tag/tag-rev-a.kicad_pcb`. Look at:
   - the GNSS corner (RF feed, U.FL, the 3V3 switch);
   - the charger and dock area;
   - the USB D+/D− routes.

   Note anything that looks wrong; don't fix it in KiCad, because `just hw-layout` overwrites hand edits (ADR 0062).

## Order options (JLCPCB)

| Setting | Value |
| --- | --- |
| Layers | 4 |
| Dimensions | 46 × 64 mm (read from the Gerbers) |
| Thickness | 1.6 mm |
| Impedance control | Yes, stack-up **JLC04161H-7628** (the 0.36 mm RF feed is 50 Ω on it) |
| Surface finish | OSP (free) or ENIG (paid) |
| Quantity | 5 |
| PCB assembly | Yes: **Economic** (or Standard, depending on step 1), top side only |
| Tooling holes | Added by JLCPCB |
| Confirm parts placement | **Yes** |

Upload `tag-rev-a-bom.csv` and `tag-rev-a-cpl.csv` when asked.

## Placement preview: check these by eye before paying

JLCPCB shows each part on the board. The CPL corrections (`hw/parts/jlc_cpl.toml`) are computed from footprints. They cannot prove polarity where JLC's footprint numbers pads differently. Check:

| Ref | Part | What must be true |
| --- | --- | --- |
| BZ1 | MLT-8540H buzzer | The **+** mark on the part sits on pad 1, the pad nearest the silkscreen dot: bottom left of the footprint, towards J5 |
| D1 | SMF5.0A TVS | Cathode band towards VBUS: the dock pad J1.1 side |
| D3, D4 | 1N4148W | Cathode band towards VSYS or 3V3 (the supply side), not the MOSFET drain |
| D5 | Red LED | Cathode towards the module pad P1.03 |
| U1 | BQ24073 QFN | Pin-1 dot matches the footprint's pin-1 marker |
| U2 | RT9080 LDO | Pin 1 (VIN) as in the footprint |
| U3 | RAK4630 | Pin 1 at the top right of the module, as the silkscreen dot shows |
| U4 | MAX-M10S | Pin-1 marker matches |
| U5, U6, U7 | LIS2DH12, LSM6DSV32X, SPA06-003 | Pin-1 marker matches |
| U8 | P25Q32SH flash | Pin-1 dot matches |
| Q1–Q4 | AO3401A / AO3400A | Three legs on the three pads, gate on pad 1 |
| J3 | U.FL | Centre contact on the pad facing U4 |
| J2 | JST-PH battery | Opening facing the board edge |

If a part is wrong, correct the rotation in JLCPCB's tool, and tell Claude the part and the correction so `hw/parts/jlc_cpl.toml` can be fixed.

## Paste back

- JLCPCB's answers on reflow and on U1's thermal vias.
- The JLCPCB order number and the options chosen, especially Economic or Standard, the finish and the quantity.
- Any parts you rotated in the preview, with the angle.
- The quoted total, to update spec 21.6's estimates.

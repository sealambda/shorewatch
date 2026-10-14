# Review: sensors and flash (U5 LIS2DH12, U6 LSM6DSV32X, U7 SPA06-003, U8 P25Q32SH)

Adversarial review of tag rev B, 2026-10-14. Scope: U5–U8, I2C pull-ups R11/R12 (4.7 kΩ), SPA06 SDO strap R13 (100 kΩ), flash CS pull-up R14 (100 kΩ), decoupling C16–C20.
Design inputs read (not evidence): `hw/beacon_hw/tag.py` lines 296–350, `hw/parts/{lis2dh12,lsm6dsv32x,spa06,p25q32sh}.toml`, spec 21.4, ADR 0059.
Board data: `hw/validation/out/pinmap.csv`, `pads.csv`, `positions.csv`, plus absolute pad and via positions read from `hw/tag/tag-rev-b.kicad_pcb` (read-only S-expression parse, script in the session scratchpad).

## 0. Evidence: which datasheet is which

Three of the four files that `hw/validation/scripts/fetch_datasheets.sh` put in `hw/validation/datasheets/` are **not the parts they are named after**. The script greps the *first* `datasheet.lcsc.com` link on the LCSC product page. That link belongs to a "similar products" entry, not the product.

| File (existing) | What it actually is | Usable? |
| --- | --- | --- |
| `lis2dh12.pdf` | MSKSEMI **BMA253-MS** (a Bosch BMA253 clone), LCSC C50385410, a "similar product" on the C110926 page | **No.** Different part |
| `lsm6dsv32x.pdf` | ST **LSM6DSO32** datasheet (LCSC C1864162) | **No.** Different part. Pinout happens to match |
| `p25q32sh.pdf` | PUYA **P25D32H** datasheet, dual I/O only (LCSC C5263842) | **No.** Different part, no quad |
| `spa06-003.pdf` | Goertek SPA06-003 Ver2.0 (the page's only link) | Yes |

Correct documents, fetched for this review into `hw/validation/datasheets/` (new files; nothing overwritten; not yet in `datasheets.sha256`):

| New file | Source URL | Identity | SHA-256 |
| --- | --- | --- | --- |
| `lis2dh12-lcsc-C110926.pdf` | https://datasheet.lcsc.com/datasheet/pdf/80fd3cb5c04ce9b30e9bec7b53c4a455.pdf (the C110926 page's own "Datasheet" entry) | ST LIS2DH12, DocID025056 Rev 6, May 2017, 53 pp. | 4d81b964…3332a |
| `lsm6dsv32x-lcsc-C22461202.pdf` | https://datasheet.lcsc.com/datasheet/pdf/c704d4d51b9a36458872fe39fbc72ca6.pdf | ST LSM6DSV32X, DS13511 Rev 2, Feb 2024, 198 pp. | aaa818ca…bb330 |
| `p25q32sh-lcsc-C2833294.pdf` | https://datasheet.lcsc.com/datasheet/pdf/71b3b3cf284638d7d35adda2539e2067.pdf (the C2833294 page's own entry) | **PUYA app note ANSA-0022** "Migration from P25Q32H to P25Q32SH", 12 pp. LCSC attaches no datasheet to C2833294 | 6fbdc816…552fd |
| `p25q32sh-suh-lcsc-C2925186.pdf` | https://datasheet.lcsc.com/datasheet/pdf/402d9c530f72c861b75fafda04390607.pdf (attached to P25Q32SH-SUH-IT) | **PUYA P25Q32SH datasheet**, Aug 10 2021, 106 pp. Covers every package code, SSH included (p. 98–99) | 1d0b794e…20f1b |
| `p25q16sh-lcsc-C2977257.pdf` | URL cited in `hw/research/2026-10-06-parts.md` for P25Q16SH | P25Q16SH datasheet (family reference only, not used) | d102a906…d2f9c |

ST direct download (`curl --http1.1 https://www.st.com/resource/en/datasheet/lis2dh12.pdf`) timed out twice (120 s and 400 s, zero bytes). The LCSC-hosted LIS2DH12 file is ST's own document (DocID025056, ST logo and footer), so this review uses it.

**Is LCSC C110926 a genuine ST LIS2DH12TR?** The LCSC product record (saved page, JSON-LD) gives `productModel` LIS2DH12TR, `brandNameEn` "ST", package LGA-12(2x2), 1.71–3.6 V, ±16 g. Its own datasheet is ST DocID025056. The MSKSEMI PDF belongs to a different listing (C50385410, BMA253-MS). So C110926 is listed as ST, not as a clone or second source. Whether the reel itself is genuine cannot be checked from documents (UNVERIFIED; WHO_AM_I = 0x33 in the self-test is a weak check).

Citations below are to the correct files: **[LIS]** `lis2dh12-lcsc-C110926.pdf`, **[LSM]** `lsm6dsv32x-lcsc-C22461202.pdf`, **[SPA]** `spa06-003.pdf`, **[P25]** `p25q32sh-suh-lcsc-C2925186.pdf`, **[NRF]** `nrf52840-ps.pdf` (v1.11).

## 1. Per-part pin tables

### U5 LIS2DH12TR (Package_LGA:LGA-12_2x2mm_P0.5mm)

| Pin | Datasheet name | Requirement | Our net | Status | Evidence |
| --- | --- | --- | --- | --- | --- |
| 1 | SCL/SPC | I2C clock, pull-up to Vdd_IO | I2C_SCL (R12 4.7 k to 3V3) | PASS | [LIS] Table 2 p.9; §6.1 p.24 |
| 2 | CS | "When using the I2C, CS must be tied high" (to Vdd_IO) | 3V3 | PASS | [LIS] §4 p.20; §6 p.24 |
| 3 | SDO/SA0 | Address LSB; internal pull-up 20.4 kΩ at 3.6 V | 3V3 (tied) | PASS. Tied high, so no current in the pull-up | [LIS] Table 2 note 1, Table 3 p.9; Table 13 p.21 |
| 4 | SDA/SDI/SDO | I2C data, pull-up to Vdd_IO | I2C_SDA (R11 4.7 k) | PASS | [LIS] Table 2 p.9 |
| 5 | RES | "Connect to GND" | GND | PASS | [LIS] Table 2 p.9 |
| 6, 7, 8 | GND | 0 V | GND | PASS | [LIS] Table 2 p.9 |
| 9 | Vdd | 1.71–3.6 V | 3V3 | PASS | [LIS] Table 6 p.12 |
| 10 | Vdd_IO | 1.71 V to Vdd+0.1 V | 3V3 (same rail as Vdd) | PASS | [LIS] Table 6 p.12 |
| 11 | INT2 | Default push-pull output, forced to GND | ACC_INT2 → nRF P1.01 (pad 25) | PASS | [LIS] Table 13 p.21; pinmap.md |
| 12 | INT1 | Default push-pull output, forced to GND | ACC_INT1 → nRF P0.17 (pad 8) | PASS | [LIS] Table 13 p.21; pinmap.md |

### U6 LSM6DSV32XTR (Package_LGA:LGA-14_3x2.5mm_P0.5mm_LayoutBorder3x4y)

| Pin | Datasheet name | Requirement (mode 1, I2C) | Our net | Status | Evidence |
| --- | --- | --- | --- | --- | --- |
| 1 | SDO/SA0 | Address LSB. Default input without pull-up (SDO_PU_EN = 0) | GND | PASS. 0x6A, no current | [LSM] Table 2 p.11; Table 23 p.50; §5.1.2 p.22 |
| 2 | SDx/AH1/Qvar1 | "Connect to Vdd_IO or GND if the analog hub and Qvar are disabled" | GND | PASS | [LSM] Table 2 p.11; Fig. 28 p.47 |
| 3 | SCx/AH2/Qvar2 | Same as pin 2 | GND | PASS | [LSM] Table 2 p.11; Fig. 28 p.47 |
| 4 | INT1 | Default: output forced to ground. PP_OD = 0 (push-pull), H_LACTIVE = 0 (active high) | IMU_INT1 → nRF P0.21 (pad 11) | PASS | [LSM] Table 23 p.50; Table 30 (IF_CFG) p.58 |
| 5 | Vdd_IO | 1.08–3.6 V; 100 nF recommended | 3V3 | PASS | [LSM] Table 4 p.14; Table 2 note 2 p.11 |
| 6, 7 | GND | 0 V | GND | PASS | [LSM] Table 2 p.11 |
| 8 | Vdd | 1.71–3.6 V; 100 nF recommended | 3V3 | PASS | [LSM] Table 4 p.14 |
| 9 | INT2/DEN | Default: output forced to ground | IMU_INT2 → nRF P0.19 (pad 9) | PASS | [LSM] Table 23 p.50 |
| 10 | OCS_Aux | "Connect to Vdd_IO or leave unconnected"; internal pull-up on by default | NC | PASS | [LSM] Table 2 note 3 p.11; Table 23 p.50 |
| 11 | SDO_Aux | Same as pin 10 | NC | PASS | [LSM] Table 2 p.11; Table 23 p.50 |
| 12 | CS | Tie high for I2C; internal pull-up | 3V3 | PASS | [LSM] §5.1 p.21; Table 23 p.50 |
| 13 | SCL | Pull-up to Vdd_IO | I2C_SCL | PASS | [LSM] §5.1.1 p.21 |
| 14 | SDA | Pull-up to Vdd_IO | I2C_SDA | PASS | [LSM] §5.1.1 p.21 |

### U7 SPA06-003 (beacon:SPA06-003, EasyEDA import)

| Pin | Datasheet name | Requirement (I2C, interrupt unused) | Our net | Status | Evidence |
| --- | --- | --- | --- | --- | --- |
| 1 | GND | Ground | GND | PASS | [SPA] Table 11 p.34 |
| 2 | CSB | "Not used (open) or tie to VDDIO"; internal pull-up | 3V3 | PASS | [SPA] Table 11 p.34; §4.3.2 p.10 |
| 3 | SDA | I2C data | I2C_SDA | PASS | [SPA] Table 11 p.34 |
| 4 | SCK | I2C clock | I2C_SCL | PASS | [SPA] Table 11 p.34 |
| 5 | SDO | Address LSB and interrupt output; pull-up R3 5–100 kΩ | BARO_SDO: R13 100 kΩ to 3V3. **Not routed to the nRF** | PASS, at the 100 kΩ limit; see F6 | [SPA] Table 11 p.34; §4.4 p.12; Table 6 p.19 |
| 6 | VDDIO | 1.08–3.6 V; C1 100 nF | 3V3 | PASS for voltage. Decoupling: see F4 | [SPA] Table 2 p.6; Table 6 p.19 |
| 7 | GND | Ground | GND | PASS | [SPA] Table 11 p.34 |
| 8 | VDD | 1.7–3.6 V; C2 100 nF | 3V3 | PASS | [SPA] Table 2 p.6; Table 6 p.19 |

### U8 P25Q32SH-SSH-IT (Package_SO:SOIC-8_3.9x4.9mm_P1.27mm)

| Pin | Datasheet name | Requirement | Our net (nRF pin) | Status | Evidence |
| --- | --- | --- | --- | --- | --- |
| 1 | CS# | Chip select. "During power-up and power-down, CS# needs to follow the voltage applied on VCC" | QSPI_CS (P0.26) with R14 100 kΩ to 3V3 | PASS | [P25] §3.2 p.6; §5 power-up p.14 |
| 2 | SO / SIO1 | IO1 | QSPI_IO1 (P0.29) | PASS | [P25] §3.2 p.6 |
| 3 | WP# / SIO2 | IO2. WP# only while QE = 0 | QSPI_IO2 (P0.28), no pull-up | PASS (see F2, F10) | [P25] §3.2 p.6, note 2 |
| 4 | GND | Ground | GND | PASS | [P25] §3.2 p.6 |
| 5 | SI / SIO0 | IO0 | QSPI_IO0 (P0.30) | PASS | [P25] §3.2 p.6 |
| 6 | SCLK | Clock | QSPI_SCK (P0.03) | PASS | [P25] §3.2 p.6 |
| 7 | HOLD#/RESET# / SIO3 | IO3. HOLD# (factory default HOLD/RST = 0) only while QE = 0 | QSPI_IO3 (P0.02), no pull-up | PASS (see F2, F10) | [P25] §3.2 p.6; Configure Register p.35 |
| 8 | VCC | 2.3–3.6 V | 3V3 | PASS | [P25] Table 5-2 p.9 |

## 2. Checks

| # | Check | Status | Evidence / note |
| --- | --- | --- | --- |
| 1a | Every pin of U5–U8 vs datasheet and net | PASS | Tables above; nets from `out/pinmap.csv` and the board file |
| 1b | Datasheets in `hw/validation/datasheets/` are the right parts | **FAIL** | Section 0 (F1) |
| 2 | I2C addresses: LIS2DH12 0x19, LSM6DSV32X 0x6A, SPA06 0x77, no collision | PASS | [LIS] §6.1.1 p.25 "SA0 … connected to the voltage supply, LSb is '1' (0011001b)" = 0x19. [LSM] §5.1.2 p.22 "SDO/SA0 … ground … 1101010b" = 0x6A. [SPA] §4.3.1 p.9 "0x77 (default) or 0x76 (if SDO is pulled down)". The bus (`pinmap.md`) carries only U3, U5, U6, U7 and R11/R12. Three distinct addresses. Matches `rust/fw-board/src/tag_rev_b.rs` lines 59–63 |
| 2b | WHO_AM_I / ID constants in firmware | PASS | LIS2DH12 0x0F = 0x33 ([LIS] register map p.31). LSM6DSV32X 0x0F fixed at 0x70 ([LSM] §9.13). SPA06 0x0D reset 0x11 ([SPA] register map p.21). P25Q32SH RDID = **85 60 16** ([P25] Table ID Definitions p.80), which `rev_b.rs` says is unknown (F8) |
| 3a | Supply ranges at 3.3 V | PASS | LIS2DH12 1.71–3.6 V, Vdd_IO ≤ Vdd+0.1 ([LIS] Table 6 p.12); abs max 4.8 V (Table 9 p.15). LSM6DSV32X 1.71–3.6 / 1.08–3.6 ([LSM] Table 4 p.14); abs max 4.8 V (Table 9 p.19). SPA06 1.7–3.6 / 1.08–3.6 ([SPA] Table 2 p.6); abs max +4 V (Table 1 p.6). P25Q32SH 2.3–3.6 V (Table 5-2 p.9); abs max −0.6 to +4.1 V on any pin, 4.0 V operating maximum (§5.1 p.8) |
| 3b | Power sequencing | PASS | Every part's VDD and VDD_IO sit on one rail, 3V3. LIS2DH12: "all the voltage and ground supplies must be present at the same time" ([LIS] §4 p.20), met. P25Q32SH: CS# follows VCC (R14 to the same rail) ✓; VCC must fall below 1 V for ≥ 300 µs to re-initialize ([P25] p.15). The RT9080 discharges its output through 80 Ω when EN = 0 (RT9080 DS, Electrical Characteristics), so a rail power cycle needs a few ms off (F11) |
| 3c | SPA06 supply ramp 0.001–5 ms to 90 % | UNVERIFIED | [SPA] Table 2 p.7 (t_vddup). The RT9080 DS gives no start-up time. Measure the 3V3 ramp in procedure 07 (F11) |
| 3d | Decoupling vs datasheet asks | **FAIL (minor)** | LIS2DH12 asks 100 nF + 10 µF at pin 9, Fig. 5 also 100 nF on Vdd_IO; fitted: one 100 nF (C16) (F3). LSM6DSV32X asks 2 × 100 nF; fitted: 2 (C17, C18) ✓. SPA06 asks C1 + C2 = 2 × 100 nF; fitted: 1 (C19) (F4). P25Q32SH: no ask; 100 nF fitted (C20) ✓ |
| 4 | Interrupt outputs: drive, polarity, routing, no fight with a strap | PASS / see F6 | LIS2DH12 INT1/2 push-pull, forced low at reset ([LIS] Table 13 p.21), to nRF inputs. LSM6DSV32X INT1/2 push-pull active high by default ([LSM] IF_CFG Table 30 p.58; Table 23 p.50). SPA06: SDO is address strap **and** interrupt; INT_HL resets to 0 = active low ([SPA] CFG_REG p.29), which is what §4.4 p.12 asks with SDO pulled high. SDO is not wired to the nRF, so the interrupt is unusable as built. None of the sensor INT lines carries a strap on the nRF side |
| 5a | QSPI mapping IO0–IO3 | PASS | Pin 5 SI/IO0 ↔ QSPI_IO0, pin 2 SO/IO1 ↔ IO1, pin 3 WP#/IO2 ↔ IO2, pin 7 HOLD#/IO3 ↔ IO3 ([P25] §3.2 p.6). Firmware pins match: `tag_rev_b.rs` lines 41–52, `fw-tag/src/power.rs` lines 153–162 |
| 5b | QE default | **Contradictory datasheet; treat as QE = 0** | [P25] p.33: "When the QE bit is set to 1 (Default)". But ordering information p.98 defines plating code "Q: … with QE=1" vs "H" (ours, -SS**H**-IT). p.99 lists separate -SSQ-IT/-SSQ-IR parts, and "Initial Delivery State … Status Register contains 00h (all Status Register bits are 0)" (p.15). Firmware must set QE before any quad transfer, with a 2-byte WRSR (01h + S7..S0 + S15..S8) or 31h. A 1-byte WRSR **clears QE, CMP and SRP1** (p.36). [NRF] §6.19.1 p.579–580: the flash must be put in quad mode by custom instruction if IFCONFIG0 selects quad (F2) |
| 5c | Deep power-down current | PASS (typ) | IDPD 0.3 µA typ, **5.0 µA max** ([P25] Table 5-2 p.9). Spec 21.4 quotes only the typical (F9) |
| 5d | Package code SSH = SOP-8 150 mil vs footprint SOIC-8 3.9 × 4.9 | PASS | [P25] p.98: "SS = SOP8 150mil", "SU = SOP8 208mil". p.99: P25Q32SH-SSH-IT = SOP8 150mil, tube; SU/TS/UX/NX/WX are "no mass production". Package p.100: D 4.8–5.0, E1 3.8–4.0, E 5.8–6.2, e 1.27, b 0.28–0.48, L 0.40–1.27. KiCad pads 1.95 × 0.6 at x = ±2.475, which spans 1.5–3.45 mm from centre. That covers the lead toe at E/2 ≤ 3.1 and the heel at ≥ 1.73 ✓. LCSC record: SOP-8. One caveat: PUYA's "SOP8" is JEDEC MS-012 style, as KiCad's footprint is |
| 6a | LGA-12 (U5) footprint vs [LIS] Fig. 2 p.8 / Fig. 12 p.49 | PASS | Bottom view: pin 1 top right, 1–4 down the right side, 5–6 bottom (5 at right), 7–10 up the left, 11–12 top. Mirrored to top view, that is KiCad's order: 1–4 at x = −0.7625 (y −0.75 → +0.75), 5 (−0.25, +0.76), 6 (+0.25, +0.76), 7–10 at x = +0.7625 upwards, 11 (+0.25, −0.76), 12 (−0.25, −0.76) (`pads.csv`). Package lands 0.275 long with 0.1 to the edge, so the land centre is 1 − 0.1 − 0.1375 = 0.7625 ✓ exactly. Footprint pads 0.375 × 0.35, slightly larger than the 0.275 × ~0.25 lands. Fine, but the TN0018 recommendation is UNVERIFIED |
| 6b | LGA-14 (U6) footprint vs [LSM] Fig. 5 p.9 / Fig. 33 p.175 | PASS | Fig. 33: W = 3.00 horizontal, L = 2.50 vertical. The 4-pin columns (1.5 mm span) are on the 2.5 mm sides; the 3-pin rows (1.0 mm span) are on the 3.0 mm sides. KiCad "3x2.5" = 3 mm in X, 2.5 mm in Y, 4-pin columns at x = ±1.1625. Orientation matches. Bottom view (Fig. 5): pin 1 top right, 1–4 down the right, 5–7 bottom right-to-left, 8–11 up the left, 12–14 top left-to-right. Mirrored: 1–4 down the left (x −1.1625), 5 (−0.5, +0.9125), 6 (0), 7 (+0.5), 8–11 up the right, 12 (+0.5, −0.9125), 13 (0), 14 (−0.5). Matches `pads.csv` ✓. Land centres: 1.5 − 0.1 − 0.475/2 = 1.1625 ✓ and 1.25 − 0.1 − 0.2375 = 0.9125 ✓. Footprint pads 0.625 × 0.35 vs lands 0.475 × 0.25 (KiCad's description cites the LSM6DS3TR-C, same LGA-14L outline) |
| 6c | LGA-8 (U7) EasyEDA footprint vs [SPA] Fig. 5 p.34 / Fig. 6–7 p.35 | PASS | Fig. 5 is labelled bottom view: pin 1 top left, 1–4 down the left, 5–8 up the right. The "+" mark next to pin 1 in Fig. 5 is drawn dashed (hidden) in the top view Fig. 6, so it is on the underside, which confirms Fig. 5 is a true bottom view. Mirrored to top view: pin 1 top right, 1–4 down the right, 5 bottom left, 8 top left. Footprint: pad 1 (+0.72, −0.98) … 4 (+0.72, +0.98), 5 (−0.72, +0.98) … 8 (−0.72, −0.98) ✓. Silk pin-1 dot at (+1.0, −1.25) beside pad 1 ✓. Columns 1.44 mm apart vs 1.45 (Fig. 7); rows at ±0.98/±0.32, so pitch 0.66/0.64/0.66 vs 0.65. That is 5 µm of rounding, harmless. Pads 0.6 × 0.4 vs 0.35 × 0.35 lands; the outer edge at x = ±1.02 is 0.02 mm past the 2.0 mm body ✓ |
| 6d | SOIC-8 (U8) | PASS | See 5d. Pin 1 at (−2.475, −1.905), anticlockwise, standard |
| 7 | SPA06 vent / port and layout rules | PASS for the PCB; note for assembly | The port is a Φ0.3 mm hole **in the metal lid** (top view Fig. 6 p.35), 0.825 mm from two edges. In the footprint frame it sits near (−0.18, +0.43) mm. The EasyEDA silk circle at (0, +1.02) is **not** the vent. The datasheet has no PCB layout rules: no keep-out, no via rule, and it does not mention a board hole. No vias under U7 (nearest at 1.5 mm, outside the body). The lid hole must stay uncovered: no conformal coat, potting, label or foam over U7 (F7). The enclosure vent is a Gore membrane in the lid (`hw/parts/enclosure.toml` [parts.vent]), so U7 senses the sealed-volume air, and its board position does not matter for that |
| 7b | Vias under the LGA MEMS bodies | UNVERIFIED | A via sits **under the centre** of U5 (ACC_INT2, offset (−0.10, −0.05) mm from the origin) and of U6 (IMU_INT2, (+0.02, +0.15) mm). Electrically harmless: no centre pad on either part, solder mask between. ST refers layout to TN0018 ([LIS] §4.1 p.21; [LSM] §18 p.174), which I could not fetch (st.com timed out). See F5 |
| 8 | I2C pull-up value | FAIL (minor) / see F5b | 4.7 kΩ. SPA06 Table 6 p.19 gives R1, R2 (SDA/SCL pull-ups) **5–100 kΩ**, so 4.7 k is below its minimum. LSM6DSV32X Fig. 28 p.47 shows 10 kΩ. LIS2DH12 sets no value. 400 kHz rise time (0.8473·R·C, ~50 pF assumed): 4.7 k → 0.20 µs, 5.1 k → 0.22 µs, 10 k → 0.42 µs (above the 0.3 µs fast-mode limit) |
| 9 | Decoupling placement (spec 21.9: within 1 mm) | PASS (loose) | 3V3 pad of each capacitor to the nearest supply pin, centre to centre: C16 → U5.10 1.24 mm; C17 → U6.5 1.59 mm; C18 → U6.8 1.30 mm; C19 → U7.8 1.30 mm (U7.6 VDDIO 2.6 mm); C20 → U8.8 1.76 mm. Edge to edge (C19 to U7.8) is 0.76 mm. Routing between them not checked |
| 10 | Flash CS pull-up R14 | PASS | 100 kΩ to 3V3, matches "CS# needs to follow VCC" ([P25] p.14). Keeps the flash deselected while P0.26 floats |

## 3. Findings

**F1 — BLOCKER (validation evidence, not the board).** `hw/validation/scripts/fetch_datasheets.sh` lines 14–16 take the *first* datasheet link on each LCSC page, which is a "similar products" entry.
- **What's wrong:** `lis2dh12.pdf` is the MSKSEMI BMA253-MS, `lsm6dsv32x.pdf` is the ST LSM6DSO32, and `p25q32sh.pdf` is the PUYA P25D32H, a dual-I/O part with no quad mode. The LCSC page for C2833294 attaches ANSA-0022 (a migration note), not a datasheet.
- **Consequence:** any review step that cited these three files cited the wrong part. The same script fetched every other `LCSC:` row (1n4148w, ao3400a/ao3401a, h5vu13u, jst, kt-0603r, max-m10s-lcsc, mlt-8540h, ncp15xh103, nrf52840-ps, rak4630-lcsc, rt9080, smf5v0a, u.fl). **Re-check the identity of each one.**
- **Evidence:** `pdfinfo`/page 1 of each file (Section 0). The LCSC page JSON lists the product's own `subjectOf.Datasheet` URL separately from the similar-product `pdfUrl`s.
- **Recommendation:**
  1. Fix the script to take the product's own `"subjectOf":{…"name":"Datasheet","url":…}` entry, or pin explicit URLs.
  2. Add a title or first-page MPN assertion per file.
  3. Use the five corrected files above and update `datasheets.sha256`.
  4. Point `hw/parts/p25q32sh.toml`'s `datasheet` at the P25Q32SH datasheet (the current URL is ANSA-0022). The P25Q32SH datasheet is attached on LCSC to C2925186 (SUH), not to C2833294 (SSH).

**F2 — MINOR (firmware, future driver; no board change). The P25Q32SH-SSH ships with QE = 0. Quad needs an explicit QE write, and a 1-byte WRSR silently clears QE.**
- **Location:** `fw-tag` flash driver (not yet written). Today `power.rs` uses only single-line custom instructions (RDID, DP), so v0 is unaffected.
- **Evidence:**
  - [P25] p.33 says QE "1 (Default)".
  - Against that: p.98 has the plating code "Q … with QE=1", sold as separate -SSQ parts (p.99), and "Initial Delivery State … Status Register contains 00h" (p.15).
  - p.36: WRSR with one data byte clears CMP, QE and SRP1.
  - [NRF] §6.19.1 p.580: the flash must be put in quad mode by custom instruction.
  - Note: embassy-nrf's `qspi::Config::default()` may select quad read/write opcodes (UNVERIFIED, crate source not read).
- **Recommendation:**
  1. Before any quad transfer, read SR1/SR2 (05h/35h), then write QE with 01h + 2 bytes or with 31h, and verify.
  2. Or configure the nRF QSPI for single/dual opcodes.
  3. Add the RDID expectation 85 60 16 (F8).

**F3 — MINOR. LIS2DH12 decoupling below ST's recommendation.**
- **Location:** U5, C16 (one 100 nF shared by Vdd pin 9 and Vdd_IO pin 10).
- **Evidence:** [LIS] §4 p.20: "Power supply decoupling capacitors (100 nF ceramic, 10 µF aluminum) should be placed as near as possible to pin 9". Fig. 5 p.20 also shows 100 nF on Vdd_IO.
- **Recommendation:** add 100 nF at pin 10 and a 10 µF (0402/0603 X5R) near pin 9. Alternatively, accept and record why the rail's bulk capacitance (C6 10 µF at the LDO, some mm away) is adequate. Low impact for a 11 µA part, but it deviates from the datasheet.

**F4 — MINOR. SPA06 has one 100 nF for two supply pins.**
- **Location:** U7, C19 (≈1.3 mm from VDD pin 8, ≈2.6 mm from VDDIO pin 6).
- **Evidence:** [SPA] Table 6 p.19: C1 and C2, 100 nF each, "as close to the package pins as possible". Figs. 1–3 p.18–19 show one capacitor per supply pin.
- **Recommendation:** add a second 100 nF 0402 at pin 6 (VDDIO).

**F5 — QUESTION. Vias directly under the LGA MEMS packages.**
- **Location:** U5 centre (ACC_INT2 via) and U6 centre (IMU_INT2 via) in `hw/tag/tag-rev-b.kicad_pcb`.
- **Evidence:** both datasheets defer land pattern and soldering to ST TN0018 ([LIS] §4.1 p.21; [LSM] §18 p.174). TN0018 was not available (st.com unreachable), so whether it forbids or discourages vias or traces under the body is UNVERIFIED.
- **Recommendation:** fetch TN0018 and check its PCB-design section. If it advises against it, move both vias outside the courtyard. Either way the vias must be tented (masked) under the LGA, so no solder wicks or bridges to the 0.2 mm-gap pads.

**F5b — MINOR. I2C pull-ups of 4.7 kΩ are below the SPA06's stated 5 kΩ minimum.**
- **Location:** R11, R12.
- **Evidence:** [SPA] Table 6 p.19, R1/R2 5–100 kΩ.
- **Recommendation:** 5.1 kΩ meets every datasheet and keeps the fast-mode rise time ≈0.22 µs at ~50 pF. Alternatively, keep 4.7 kΩ with a recorded justification: about 0.7 mA sink, well under the 3 mA I2C limit.

**F6 — QUESTION. SPA06 SDO strap and interrupt.**
- **Location:** R13 (100 kΩ), net BARO_SDO.
- **Evidence:**
  - [SPA] Table 6 p.19: R3 range 5–100 kΩ, so 100 kΩ is at the limit.
  - §4.4 p.12: interrupt polarity must be the opposite of the strap level, which is active low with SDO high. INT_HL resets to 0, active low (CFG_REG p.29).
  - The datasheet does not say whether the address bit is latched at power-on or sampled on each transfer. If it is sampled, an asserted (low) interrupt would move the part to 0x76 until it clears.
  - BARO_SDO goes nowhere but R13, so the interrupt cannot reach the nRF anyway.
- **Recommendation:**
  1. Record in spec 21.4 that the SPA06 is polled and its interrupt stays disabled (CFG_REG bits 4–6 = 0).
  2. Consider 47 kΩ for margin against the 100 kΩ maximum.
  3. ADR 0059's reasoning still holds: an enabled push-pull interrupt would fight a hard tie.

**F7 — MINOR (assembly note). SPA06 lid vent must stay open.**
- **Location:** U7.
- **Evidence:** [SPA] Fig. 6 p.35: Φ0.3 mm port in the lid; Table 1 p.6 overpressure 10000 hPa.
- **Recommendation:**
  1. Add a fab/assembly note: no conformal coating, potting, label or tape over U7.
  2. Optionally move the footprint's silk circle to the real vent position, about (−0.18, +0.43) mm in the footprint frame. The current circle at (0, +1.02) is misleading.
  3. Check that the enclosure's internal foam or pads leave it open.

**F8 — MINOR (documentation and firmware constants built on the wrong document).**
- **What's wrong, with evidence:**
  - `hw/parts/p25q32sh.toml` says "It gives no absolute maximum ratings … 3.6 V operating maximum is used". The real datasheet gives −0.6 to +4.1 V on any pin and 4.0 V maximum operation ([P25] §5.1 p.8).
  - The same file cites "Table 2-1-1", which does not exist in the P25Q32SH datasheet (pins are §3.2 p.6).
  - `rust/fw-board/src/rev_b.rs` (`FLASH_RDID` comment) says the expected ID bytes are not available. They are 85 60 16 ([P25] p.80).
  - `hw/research/2026-10-06-parts.md` row for P25Q32SH links the ANSA-0022 URL.
- **Recommendation:**
  1. Fix the citations (spec first, per CLAUDE.md).
  2. Make the self-test check 85 60 16 exactly, so that a P25D32H or another substitute is caught.

**F9 — MINOR. The flash deep power-down figure is typical only.**
- **Location:** spec 21.4 "Deep power-down 0.3 µA" and the soft-off budget.
- **Evidence:** [P25] Table 5-2 p.9: IDPD 0.3 µA typ, 5.0 µA max. Moot in soft off, where 3V3 is off. It matters for any state with 3V3 on and the flash parked.
- **Recommendation:** use the maximum, or say "typ", in power budgets.

**F10 — MINOR / QUESTION. WP#/IO2 and HOLD#/IO3 have no board pull-ups.**
- **Location:** QSPI_IO2, QSPI_IO3.
- **Evidence:** with QE = 0 (F2), pin 7 is HOLD# and pin 3 is WP# ([P25] §3.2 note 2 p.6; Configure Register p.35). During nRF reset/boot, or after the QSPI driver is dropped, both float. While CS# is high (R14) that is harmless. The nRF QSPI drives IO2/IO3 high during custom instructions (CINSTRCONF LIO2/LIO3, [NRF] §6.19.6), and firmware parks them with internal pull-ups (`power.rs`). Spec 21.7 relies on firmware for the parked state.
- **Recommendation:** acceptable as is. 100 kΩ pull-ups on IO2/IO3 would make the parked state and the DPD current independent of firmware, at the cost of two 0402s. Giorgio's call.

**F11 — QUESTION (bench). 3V3 ramp and power-cycle timing for SPA06 and flash POR.**
- **Evidence:** [SPA] Table 2 p.7: t_vddup 0.001–5 ms (to 90 %). [P25] p.15: VCC below 1 V (VPWD) for ≥ 300 µs to re-initialize; tVR 1–500000 µs/V. RT9080: 80 Ω output discharge at EN = 0; its datasheet gives no start-up time.
- **Recommendation:** in procedure 07, scope 3V3 rise (must reach 90 % in ≤ 5 ms) and fall. Any firmware 3V3 power cycle (recovery, soft off and wake) must keep the rail off for ≥ ~5 ms. `RAIL_3V3_SETTLE_MS` = 5 covers the flash's tVSL of 150 µs ([P25] p.15).

## 4. UNVERIFIED (what is needed)

- **TN0018 (ST LGA land pattern and vias under the package):** affects F5 and the pad-size margins in 6a/6b. Fetch https://www.st.com/resource/en/technical_note/tn0018-surface-mounting-guidelines-for-mems-sensors-in-an-lga-package-stmicroelectronics.pdf (st.com timed out from this machine).
- **Genuineness of the C110926 reel:** LCSC lists it as ST LIS2DH12TR, but a counterfeit cannot be ruled out from documents. Check the top marking against ST's marking spec at incoming inspection.
- **SPA06 address latching:** whether SDO is sampled at power-on only or on every transfer (F6). Not in the datasheet. Ask Goertek, or test on the bench by forcing SDO low after power-up.
- **embassy-nrf `qspi::Config::default()` opcodes:** whether they are quad (F2). Read the crate source at the pinned version.
- **3V3 ramp time** against the SPA06's ≤ 5 ms (F11): bench measurement.
- **P25Q32SH QE default on the actual -SSH-IT parts:** read SR2 (35h) on the first board. Bit S9 is expected to be 0.

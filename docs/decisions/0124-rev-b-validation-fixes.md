# 0124 — Rev B fixes from the pre-order validation: a GNSS SAW filter, CE on a GPIO, 2.2 Ω on the nRF's VBUS, the LED's placement, and Economic PCBA with four parts by hand

Date: 2026-10-15 · Status: Accepted 2026-10-15 by Giorgio (the SAW filter, the QSPI pins with firmware mitigations, CE on a GPIO), except the two items marked **proposed** · 2026-10-29: the U.FL is placed by the same pad map, with the fit matching shared pad numbers as a set (spec 21.8) · 2026-12-17: reflow changed from Standard to Economic with four parts soldered by hand (see History) · Follows the validation of [0123](0123-hardware-stack-review-and-pre-order-validation.md) (`hw/validation/REPORT.md`)

## Context

The pre-order validation (spec 21.10) found one blocker and five major findings on rev B (`hw/validation/REPORT.md`):

- **F-001:** the reflow peak.
- **F-002:** the status LED placed backwards.
- **F-003:** 10 Ω on the nRF's VBUS.
- **F-004:** no filter between the GNSS input and the tag's own LoRa transmitter.
- **F-005:** a charge window that the firmware cannot close.
- **F-006:** two 3.3 V domains.

Research behind the choices: `hw/research/2026-10-15-gnss-saw-and-ldo.md` and `hw/research/2026-10-15-jlc-reflow.md`.

## Decision

**GNSS SAW filter (F-004).**
- The RF path becomes: U.FL J3 → bias-T tap (not fitted) → 47 pF C0G DC block → EPCOS B39162B4300F210 SAW → MAX-M10S RF_IN. This is the SAW–LNA–SAW front end of the integration manual's Fig. 37.
- The SAW takes no DC (B4300 data sheet p. 4: VDC 0 V), hence the block. RF_IN is DC-blocked inside the module.
- The SAW rejects 40–45 dB at 810–1453 MHz, is rated +20 dBm at 824–915 MHz, and specifies Galileo E1.
- Murata's SAFFB1G56AC0F0A performs as well, but its terms say it "shall not be used" in disaster-prevention equipment and add an indemnity (see Open questions). EPCOS's terms instead ask the designer of a life-saving system to make sure a component failure cannot cause harm, which a safety case can meet.
- Footprint: KiCad `Filter_1411-5`, checked against the data sheet's drawing.
- The bias-T moves to the antenna side and follows u-blox's Fig. 28: VCC_RF → R → node → L → antenna, with the capacitor from the node to GND.

**CE on a GPIO (F-005).**
- The charger's CE goes to P0.09 (NFC1, pad 13), with a 100 kΩ pull-down. Charging stays enabled whenever the nRF is in reset, erased, unprogrammed or off.
- The firmware drives CE high to stop charging above the cell's 45 °C. That is narrower than the charger's own TS window, which runs to 51 °C nominal (SLUS810N p. 30: resistors only widen it).
- P0.10 stays unused and undriven: NFC pads driven to different levels leak 1–10 µA (PS `INFC_LEAK`).
- Until the firmware drives CE, UICR.NFCPINS can stay at its default. The pin is then an NFC pad and the pull-down holds CE low.
- **Proposed** in [0125](0125-docked-tags-stay-awake.md): when the tag charges, and with what temperature source.

**The nRF's VBUS resistor (F-003).** 2.2 Ω, Nordic's reference value. The nRF allows at most 6 Ω on VBUS, cable included (PS v1.11 R_SOURCE,VBUS, p. 157). The hot-plug filter of ADR 0059 keeps its capacitors, and its time constant shortens to about 11 µs.

**The LED's placement (F-002).**
- JLC's footprint for C2286 numbers the pads like the data sheet (pin 1 = anode); ours has pin 1 = cathode.
- A part table can now map JLC's pad numbers onto ours (`jlc_pads`), which `just hw-jlc` applies before the fit. `led_red.toml` declares the swap, and a test fails if the fit ignores it.
- Matching by pad number still cannot prove polarity where JLC numbers pads differently and nobody noticed, so JLC's placement preview stays in procedure 09.

**QSPI on Nordic's low-frequency pins (F-015).** Accepted. P0.02, P0.03 and P0.28–P0.30 stay, because the dedicated QSPI pins (P0.22, P0.23, P1.00) are not on the RAK4630's pads and P0.18 is reset. Nordic's limit (≤ 10 kHz, standard drive; PS Table 61, footnote 322) protects the nRF's 2.4 GHz radio, which carries no safety traffic (ADR 0052). RAK's module itself runs the SX1262's SPI at 8 MHz on the same class of pins. The firmware, when the flash driver lands:
- sets the QSPI pins to standard drive after embassy-nrf's init, which selects high drive;
- runs the QSPI clock at 4 MHz or less, ample for session logs;
- does not write the flash during a BLE connection;
- is tested for BLE throughput and sensitivity while the flash is busy.

**Voltage limits in `tag.py` (F-027).** VSYS 4.5 V and VBAT 4.23 V, the BQ24073's maxima.

**Parts added after the layout are created last in `tag.py`.** SKiDL numbers parts in creation order, and the board takes netlist changes by reference. Parts created anywhere else would renumber every later part.

**The 3.3 V rail stays 3.3 V (F-006): proposed, revising the 3.0 V rail Giorgio accepted on 2026-10-15.**
- The nRF's I/O runs from REG0 (3.3 V −10/+5 %, PS p. 155). With an RT9080 rail at ±2 %, no fixed rail keeps both directions inside the other side's supply + 0.3 V at every corner:
  - **3.3 V** fails only at REG0's −10 % corner: 3.37 V into pins rated 3.27 V.
  - **3.0 V** fixes that direction, but the nRF's outputs (3.47 V at REG0 +5 %) then overdrive the SX1262's and the GNSS inputs, whose limit is 3.24–3.36 V. Those inputs would be at the limit even at nominal values.
- So 3.3 V is kept, with a bring-up measurement of TP VDD_NRF against TP 3V3 (procedure 07).
- One supply domain fixes it, as RAK's "single 3.3 V" configuration does: VBAT_NRF, VDD_NRF, VBAT_SX and VBAT_IO_SX together, with the nRF in normal-voltage mode. That is a rev C candidate, with its costs:
  - the LDO is on in soft off;
  - VDDH/5 can no longer read the battery;
  - RAK says L10 must not be fitted.
- RAK's own tie for a Li-ion cell (VBAT_IO_SX to VDD_NRF) breaks Semtech's "VBAT_IO must be lower than or equal to VBAT" (SX1262 data sheet §5.2) whenever 3V3 is switched off, so it is not used.

**Reflow (F-001): proposed. Economic PCBA, with four parts soldered by hand.**
- JLC's Economic reflow is a fixed 255 ± 5 °C. The MAX-M10S's recommended peak is 245 °C (integration manual Table 46, with a damage warning on p. 85), the U.FL's and the buzzer's limit is 250 °C. JLC leaves these three off, and the battery connector too, because it is easy and saves a loading fee. They are soldered with an iron (procedure 18).
- It costs about $37 in fixed fees per order against about $101 on Standard (spec 21.6), and needs no panel: Standard's 70 × 70 mm minimum fits this outline badly (validation F-080).
- JLC's order page will not warn about a part that is too weak: it lists all of them "Economic and Standard". So each part table records the peak its maker allows (`reflow_c`), and `just hw-check` fails if JLC would place a part rated below 260 °C.
- **Condition:** FL1 and the RAK4630 have no published limit and JLC places both. No order on Economic until Qualcomm and RAK answer, nor until JLC says where its tooling holes go (spec 21.6). The fallback is Standard PCBA (240 ± 5 °C) in a drawn panel frame, every part placed by JLC.

## Open questions

- **Murata's high-reliability clause.** Murata's data sheets say their parts "shall not be used" in disaster-prevention equipment, and ask for an indemnity. Rev B already carries two Murata parts: the NTC (R1) and the bias-T inductor (L1, not fitted). Giorgio decides whether that clause excludes Murata parts from the tag.

- **FL1 on Economic.** The B4300's data sheet cites a profile "S_6001" without giving it. The same maker's B4327 allows a 250 °C peak and nothing at 255 °C (its data sheet, p. 16), so 260 °C is probably too hot for FL1 as well. If Qualcomm confirms that, Giorgio chooses:
  - **TST TA0757A (C498204)**, rated for a 245–260 °C peak (its data sheet, p. 8). Its pinout and its terminals (0.25 × 0.325 mm, 0.5 mm pitch, p. 3) match FL1's pads one to one, so the board need not change, though TST recommends a larger land (p. 4). The cost is in the filter: at least 35 dB of rejection at 869 MHz instead of 40, +15 dBm input instead of +20, and a passband specified for ±1 MHz, where the B4300 also specifies Galileo's ±3 MHz.
  - **Standard PCBA**, with the B4300.

## Alternatives

- **A 3.0 V rail.** Accepted, then withdrawn: see F-006 above.
- **CE on a moved interrupt line (ACC_INT2 or IMU_INT2).** It would keep the NFC pins at their defaults, but it takes an interrupt the spec 24 detectors are likely to need. Rejected.
- **Remapping QSPI to ordinary pins.** It cannot reach Nordic's dedicated pins on this module, and it moves six nets around the module for a non-safety radio. Rejected.
- **Standard PCBA for every part.** Within every reflow limit, and nothing to solder by hand. It was the proposal until 2026-12-17; it costs about $64 more per order and needs a panel frame. Now the fallback.
- **Hot air for the four parts.** Rejected: u-blox calls a hot air gun "an uncontrolled process" that can "severely damage the module" (integration manual p. 87), and there is none on the bench.

## Consequences

- The netlist gains FL1 (SAW), C21 (47 pF) and R19 (CE pull-down), and the nets GNSS_ANT, GNSS_SAW and CHG_CE. `tag_rev_b.rs` gains `CHG_CE` (P0.09). The BOM grows to 32 lines, 14 of them extended.
- Rev B's board needs a layout session: *Import Netlist*, then place and route the three parts, the new RF chain and CE. That session also takes the layout findings: the finish set to OSP, the Tag-Connect keep-out, D2 next to the dock pads, C6, and the silkscreen widths. Until then `just hw-check` and three layout tests fail on parity.
- The spec 21.4 text on a reversed cell is corrected: the charger's battery short check limits the current, and the cell is force-discharged, not charged.
- Firmware: the QSPI mitigations above, and CE once 0125 is decided.

## History

- 2026-12-17: Economic PCBA with four parts soldered by hand, in place of Standard PCBA for all. Hand-soldering the MAX-M10S had been rejected for hot air and for joints hidden under the module. Neither applies: its 18 pads are all on the edge, with none underneath (data sheet, mechanical drawing), and an iron reaches them. u-blox allows a 350 °C iron on the sibling CAM-M8; the MAX-M10S's manual says nothing about irons.

# 07 — Tag bring-up, rev B board [HW]

Spec 21.4, 21.7 and 21.9, hardware facts R1–R9 (`00-hardware-facts.md`). Rev B is rev A's circuit on a new layout (ADR 0066); the firmware is the `board-rev-b` build (ADR 0105). Designators are on the fab layer only: find a part by its reference in KiCad (`hw/tag/tag-rev-b.kicad_pcb`). Run it on one board first; repeat steps 1–4 on the others before using them. **Nothing here is marked passed until Giorgio has pasted the output back.**

## What you need

- A rev B board from JLCPCB (procedure 09), with U4, J3, BZ1 and J2 soldered by hand (procedure 18).
- A bench supply with a current limit, and a multimeter.
- A Raspberry Pi Debug Probe with a Tag-Connect TC2030 cable, or wires soldered to the TC2030 pads (pin 1 VDD_NRF, 2 SWDIO, 3 nRESET, 4 SWCLK, 5 GND).
- A USB cable soldered to the dock pads (labelled `5V`, `D-`, `D+`, `GND`; `5V` is VBUS), or the magnetic connector's pigtail.
- An 868 MHz antenna on the module's LoRa IPEX connector. **Never power the board without it**: RAK warns the RF stage can be damaged.
- Optional: an oscilloscope (step 5), a Nordic PPK2 (step 9), a GNSS patch antenna on U.FL J3 (step 6).

## 1. Before power

1. **Inspect.** Every part is fitted except L1, R10 and C15 (the bias-T); check the polarized parts against the list in procedure 09. The battery connector J2's pin 1 is **+** (silkscreen).
2. **Measure the resistance to GND** (the board unpowered), on the test pads on the bottom. Each should read well above 100 Ω; a short here means stop:

   | Test pad | Net |
   | --- | --- |
   | VSYS | VSYS |
   | VBAT | VBAT |
   | 3V3 | 3V3 |
   | GNSS | GNSS_3V3 |
   | VDD | VDD_NRF |

## 2. First power (bench supply, factory firmware): keep it short

1. Set the supply to **3.7 V, 100 mA limit**. Connect it to J2: **+ on pin 1**, check twice. The reverse FET blocks a swapped supply while the board is undocked, but don't test that.
2. The module runs RAK's factory RUI3 firmware, which knows nothing about this board.
   - Pad 10 (P0.20) is RUI3's AT-command UART TX and idles high. On this board it is the 3V3 LDO enable, so **under RUI3 the 3V3 rail may come up**, and RUI3 may drive other pins into parts that are not meant to be driven.
   - Measure only:

     | Point | Expected |
     | --- | --- |
     | Supply current | a few mA, steady, far from the limit |
     | TP VSYS | ≈ 3.7 V |
     | TP VBAT | ≈ 3.7 V |
     | TP VDD | 1.8 V or 3.3 V (whatever RUI3 left in UICR.REGOUT0) |

   - **If TP VDD reads 1.8 V while TP 3V3 is up, go straight to step 3**: the nRF's pins are then overvolted.
   - TP GNSS reads 0 V, or 3.3 V if RUI3 drives P1.02 low. It must not sit in between: the GNSS switch's gate-source capacitor (ADR 0059) holds it off while 3V3 comes up.
   - Then erase without delay (step 3).

## 3. Flash the board firmware

1. Connect the probe (procedure 01, steps 1–2).
2. Erase the whole chip, which also clears RUI3 and UICR:
   ```sh
   probe-rs erase --chip nRF52840_xxAA --allow-erase-all
   ```
   **Check the default-off rails now.** With the chip erased, every pin floats, so TP 3V3 and TP GNSS must read ≈ 0 V: the LDO enable's pull-down and the GNSS switch's gate pull-up hold them off.
3. Flash and stream the log:
   ```sh
   just fw-flash-tag-rev-b
   ```
   If the log stops at `VDD is not 3.3 V (UICR.REGOUT0)`, UICR was not erased: repeat step 2, then flash again. The firmware keeps 3V3 off until VDD is 3.3 V.
4. **Expected log.** The tasks run concurrently, so the order may vary slightly. The first line appears twice, because the first boot writes REGOUT0 and resets (ADR 0035).
   ```
   fw-tag 100 board rev-b
   start reason StartReason { button: false, vbus: false, raw: ... }
   selftest imu LSM6DSV @6a id 70 ok
   selftest flash RDID 85 60 16 ok
   selftest pass
   charger input none charging no
   SX1262 ready
   accelerometer impact interrupt at ... g
   gnss at 9600 baud
   gnss cfg port and rate acked
   gnss cfg signals acked
   gnss receiver MAX-M10S
   gnss receiving
   battery ... mV ...%
   ```
   `gnss receiver` names the receiver the firmware found (spec 10.1). On a board fitted with an L76K (R20 open, spec 21.5) the two `acked` lines are replaced by `gnss: no answer to UBX` and two `sent` lines, about 4.5 s later, and it reads `gnss receiver L76K`. `gnss receiver L76K` on a board with a MAX-M10S means the receiver did not answer. The firmware asks it again about 3 s later (`still arriving: asking the receiver again`): paste the log, whatever the second answer is.
   No `selftest pass` or `selftest FAIL` line within a few seconds means an I²C transaction hung: the watchdog does not reset for it (spec 10.6). Note which `selftest` lines did appear, power-cycle, and report it. `accelerometer stalled` means the same for the impact sensor.
   - The flash must answer RDID with 85 60 16 (P25Q32SH Datasheet p. 80). `expected 85 60 16` with other bytes means another part was fitted, or the bus is wrong (00 00 00 or ff ff ff): stop and report the bytes.
   - `selftest imu … id 70` also checks R4: the LSM6DSVETR answers as DS13476's LSM6DSV does. Another ID means the E variant differs; stop and report it.
   - "not provisioned" is expected until step 7.

## 4. Rails (R2)

With the firmware running, measure:

| Point | Expected |
| --- | --- |
| TP VDD | 3.3 V ± 0.1 V (REGOUT0 set) |
| TP 3V3 | 3.3 V ± 0.1 V (the firmware enabled the LDO; 0 V after the erase in step 3) |
| TP GNSS | 3.3 V ± 0.1 V (GNSS switched on) |

**Two domains (ADR 0124).** The nRF's pins take at most VDD + 0.3 V, and everything on 3V3 drives them. Read TP 3V3 and TP VDD with the bench supply at 4.2 V, then at 3.4 V. Pass if TP 3V3 − TP VDD ≤ 0.2 V at both (0.1 V of margin to the limit). Paste both pairs; a fail is a finding against the board, not this procedure.

## 5. GNSS soft start (R3), oscilloscope

1. Probe TP GNSS against TP GND, triggering on a rising edge at 1.5 V. If you have a second channel, put it on TP 3V3.
2. Reset the board (probe-rs `reset`, or power cycle). The firmware:
   - holds the switch off (GNSS_EN_N high) for 5 ms before it enables the 3V3 rail;
   - switches GNSS on after the rail has settled;
   - builds the GNSS UART a second later, so nothing drives the receiver beforehand.

   TP 3V3 rises first, and TP GNSS stays at 0 V until its own ramp, at least 5 ms later. **A step on TP GNSS while TP 3V3 rises means the switch turned itself on during the rail ramp (spec 21.7).** Stop and report it: the gate-source capacitor C next to Q2 should prevent it.
3. Measure the 10 %–90 % rise time (0.33 V to 2.97 V).
   - Expected about 1.1–2.3 ms (ngspice, spec 21.3).
   - **It must not be faster than 66 µs**: u-blox's 25 µs/V limit.

## 6. GNSS fix (R9)

1. Fit a GPS L1 patch antenna on U.FL J3 and put the board outdoors with a clear sky.
2. As in procedure 04: note the time to the first fix (log `Fix`), the satellite count and the reported accuracy.
3. Note the antenna model and its stated band.

## 7. Provision and radio link

1. Provision the tag over the dock USB (procedure 02).
2. Run procedure 03 with the **WisBlock reference kit as the modem**.
3. Check the impact interrupt (R6, the IMU's wake-up function since ADR 0139): five firm taps give one `impact N g` line each, and gentle handling gives none.

## 8. Buzzer and button (R5)

1. Hold the SOS button 3 s: the SOS pattern plays. Note whether it is clearly audible at arm's length, and the buzzer's orientation against its silkscreen dot.
2. Hold 10 s more: the cancel pattern plays.
3. After each pattern, the supply current falls back to its level before the sound. A buzzer gate left high would draw 190–275 mA: VSYS across the buzzer's 16 Ω coil, which is rated 100 mA (ADR 0037).

## 9. Charger and soft off (R7, R8)

1. **Charge.** Replace the bench supply with a protected LiPo (pin 1 **+**), then plug USB into the dock pads through a USB power meter.
   - The log shows `charger input ok charging yes`.
   - Note the current: about 400 mA into a partly charged cell (R_ISET 2.2 kΩ), plus a few mA for the board. Most bench supplies cannot sink current, so they cannot stand in for the cell here.
2. **NTC.** Warm the NTC (R1: an 0402 on the top, in the top-left corner beside the Tag-Connect footprint J6, about 3 mm from the left edge and 6 mm from the top, seen from the top as KiCad shows it) to about 60 °C with a hot-air tool on low: charging should stop (`charging no`). The charger's own trip is 47–56 °C (ADR 0124); the firmware's 45 °C limit comes with ADR 0125. Let it cool: charging resumes.
3. **Fit the meter in the battery lead first.** The tag must be off when you read it, and cutting JP1 later would cut its power, so the next power-up would start it on.
   1. Unplug USB and J2.
   2. Solder a short wire to each pad of solder jumper **I BAT** (JP1, on the bottom), then cut the bridge between the pads.
   3. Connect the PPK2 in ampere-meter mode across the two wires.

      A µA meter's high-resistance range cannot carry the running current (mA), nor the charging current when docked (about 400 mA). If you use one, clip a lead across the wires as a bypass. Remove the bypass only to read off current (step 4), and put it back before any wake (steps 5–7).

   The meter stays in place through step 7 and for section 10.
4. **Off, with the probe detached, then the off current.** While a debugger is connected, the nRF52840 only emulates System OFF: it keeps drawing mA, and the 10 s watchdog restarts the tag.
   1. Unplug the Tag-Connect cable.
   2. Plug J2 back in. This power-up takes the chip out of debug mode, and the tag starts on.
   3. Dock USB and type `off` on the console. The reply is `ok off`.
   4. Unplug USB.
   5. Read the current, with the µA meter's bypass removed. Expected about 5–10 µA (hardware fact R8).
5. **Short press while off.** A press under 3 s: the current blips, and the board goes back to off within about 3 s.
6. **Wake.** Hold the button 3 s.
   - The current rises to the running level.
   - **No SOS is raised by that wake press:** the SOS pattern does not play.
   - Re-attach the probe to read the log so far:
     ```sh
     probe-rs attach --chip nRF52840_xxAA rust/fw-tag/target/thumbv7em-none-eabihf/release/fw-tag
     ```
     It shows `start reason StartReason { button: true, ... }`, and no `Hold3s` until you press again.
7. **Wake by docking.**
   1. Detach the probe.
   2. Power cycle: unplug USB and J2, then plug J2 back in.
   3. Dock, type `off`, and unplug USB.
   4. Plug USB back in: the tag wakes.
   5. Re-attach the probe: the log shows `vbus: true`.

## 10. Session current

Run procedure 06 with the meter across JP1 (step 9.3) instead of in the battery lead. Then remove the meter and its wires, and re-bridge JP1 with a blob of solder.

## Paste back

- The RTT log from step 3, including the RDID bytes.
- The table readings from steps 2 and 4.
- The rise time from step 5, with a scope screenshot, and whether TP GNSS stayed at 0 V while TP 3V3 rose.
- Whether the current fell back after each buzzer pattern (step 8).
- The first-fix time, the satellite count and the antenna model (step 6).
- Charge current, NTC behaviour, off current, and both wake logs (step 9).
- For R1–R9 in `00-hardware-facts.md`: **confirmed**, **different (what you found)** or **not checked**.

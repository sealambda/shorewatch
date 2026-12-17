# 0059 — Rev A pre-order fixes: charger EN1, module VBUS, charger capacitors, barometer strap, SOS button ESD, GNSS switch at power-up

Date: 2026-10-06 · Status: Accepted 2026-10-12 by Giorgio (Claude's pre-order review, done at Giorgio's request to fix what needs fixing; his KiCad review in procedure 08 accepts it). Amended 2026-12-05: EN1's resistor is 200 kΩ (F-023)

## Context

Before the order, every part of rev A was checked against its primary data sheet. All pinouts matched the part tables. The review found these problems, which the design rules cannot see:

- **The charger's EN1 bled the cell.**
  - EN1 was tied to OUT for the USB500 input limit.
  - EN1 and EN2 have internal pull-downs of about 285 kΩ (BQ2407x data sheet SLUS810N, Table 7-1; IIH up to 10 µA at 1.4 V).
  - So whenever the cell powered OUT, about 15 µA flowed into EN1, up to 30 µA at the IIH limit, soft off included. The charger's own sleep current is 4.3 µA (IBAT(PDWN)).
- **The module's VBUS pad had no margin.**
  - The RAK4630's VBUS pad is the nRF52840's VBUS, rated 5.8 V absolute maximum (RAK4630 datasheet).
  - The SMF5.0A only starts to conduct at 6.4 V (VBR minimum at 10 mA).
  - The magnetic dock is hot-plugged daily, and the cable's inductance rings against the module's 4.7 µF (C42).
- **The charger's capacitors derated below TI's minimum.** TI asks for 4.7–47 µF on OUT and BAT. A 4.7 µF 0402 X5R keeps about half its capacitance at 4.2 V.
- **The barometer's address strap is also its interrupt output.** SPA06-003 SDO sets the I2C address and is the interrupt pin, whose polarity follows the strap (SPA06-003 data sheet, 4.4). Tied straight to 3V3, an interrupt enabled by a later driver would drive against the rail.
- **The SOS button had no ESD protection.** It is the one input wired off the board, to a button in the enclosure wall, and it went straight to nRF P0.31. The dock lines already had the TVS and the ESD array; the safety-critical input did not.
- **The GNSS switch turned itself half on whenever 3V3 came up** (found in the firmware review, ADR 0037).
  - The 1 MΩ gate pull-up holds the soft-start P-FET off only once 3V3 is steady.
  - While the rail ramps, the 10 nF gate-drain capacitor pulls the gate towards the discharged GNSS_SW node, and the pull-up needs about 10 ms to lift it.
  - With GNSS_EN_N floating, as under the factory firmware in bring-up step 2, GNSS_3V3 rose to 1.8–2.8 V across the AO3401A threshold spread.
  - The MAX-M10S has no reset line on rev A.

## Decision

- **EN1 from VBUS through 200 kΩ.** The internal pull-down completes a divider of about 0.59 × VBUS (0.41 at the IIH limit): 1.8–3.2 V on USB, above the 1.4 V VIH. At the TVS's 9.2 V clamp EN1 stays near 5.4 V, under its 7 V rating, and the 200 kΩ limits any current into the pin to tens of microamps. EN1 is low, and draws nothing, whenever the tag is undocked. EN2 stays at GND, so docked is still USB500.
- **The module's VBUS pad behind 10 Ω, with 100 nF at the pad.**
  - With the module's 4.7 µF this is a 48 µs low-pass, far slower than the cable's ringing (a few microseconds per cycle).
  - The nRF52840 draws a few milliamps from VBUS, which drops tens of millivolts.
  - VBUS detection and USB are unchanged.
- **10 µF 0603, rated 25 V, on the charger's OUT and BAT:** the same part as the LDO output and the SX1262 bulk capacitor. It keeps about 5.3 µF at 4.4 V (spec 21.4).
- **SPA06-003 SDO to 3V3 through 100 kΩ.** The address stays 0x77.
- **The NTC moves away from the charger,** to mid-board below the battery connector. Next to the charger it measured mostly the charger's own heat.
- **The SOS button gets an H5VU13U ESD array at its pad and 1 kΩ in series to the nRF pin.**
  - Both of the array's lines go on the button wire, so a solder bridge between them is harmless.
  - Pressed, the pin reads 3.3 V × 1 kΩ / (1 kΩ + 13 kΩ pull-up) = 0.24 V: a solid low, and a valid SENSE wake from System OFF.
  - The firmware pin map is unchanged, since the nRF side keeps the net name SOS_BTN.
- **A 100 nF gate-source capacitor on the GNSS switch** (C between GNSS_GATE and 3V3, ten times the gate-drain one). While the rail ramps, the gate follows the source, so the switch stays off whatever GNSS_EN_N does.
  - `just hw-check` simulates the 3V3 power-up, with the pin driven high or floating, over 50 µs–1 ms rail ramps. GNSS_3V3 now stays under 10 mV.
  - The soft start slows a little but stays far inside u-blox's limit:
    - 420–860 µs/V, against the 25 µs/V limit (was 380–630 µs/V);
    - 1.1–2.3 ms from 10 to 90 %;
    - 2–6 ms delay after the switch-on command.
  - The firmware still drives GNSS_EN_N high before it enables the LDO (ADR 0037), as a second guard.

## Consequences

- BOM: 30 lines (one new basic part, the 10 Ω resistor), still 12 extended; 57 placements. Loading fees are unchanged: the button's ESD array and resistor, and the GNSS switch's 100 nF, reuse parts already on the BOM.
- The soft-off estimate drops to about 5–10 µA: the charger's sleep current, the nRF52840 in System OFF and the LDO's 0.1 µA. ADR 0057's 10–20 µA had no EN1 term; hardware fact R8 is updated and measured in procedure 07.
- The board is re-laid out (`just hw-layout`). Placement elsewhere is unchanged.
- The open question about U1's thermal vias (spec 19) is answered by the board as built. The vias are tented on the bottom, and TI's land pattern accepts tented vias under paste (RGT0016C, note 5).

## History

- 2026-12-17: the 10 µF 0603 is rated 25 V (CL10A106MA8NRNC), a BOM-only change. The 10 V part (CL10A106KP8NNNC) kept 3.3 µF at 4.4 V, under TI's 4.7 µF (validation F-019), and was out of stock at LCSC.
- 2026-12-05: EN1's resistor (R4) 200 kΩ, a BOM-only change (validation F-023). Before, 100 kΩ gave 0.74 × VBUS (0.58 at the IIH limit), which put EN1 at 6.8 V during a 9.2 V clamp, 0.2 V under its rating.

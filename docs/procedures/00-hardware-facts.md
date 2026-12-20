# 00 — Hardware facts to verify

Every pin and electrical fact used by the firmware is in `rust/fw-board/src/rak4631.rs`, each with a source URL. Most come straight from RAK documentation, RAK's own BSP or Meshtastic's proven RAK4631 variant. The items below could **not** be fully sourced, or are board-level choices. Please check them on the assembled hardware.

| # | Fact | What the firmware assumes | Why it needs checking | How to check |
| --- | --- | --- | --- | --- |
| H1 | SOS button pin | J11 `AIN1` = P0.31, button to GND, internal pull-up | A board-level choice (ADR 0032); no RAK default exists for an external button | Procedure 05, step 2 |
| H2 | Slot plan (ADR 0038) | RAK12501 in slot A (UART P0.15/P0.16, PPS on P0.17 unused), RAK15001 in slot B (idle, H9), RAK1904 in slot C (INT1 → P0.21), RAK18001 in slot D (P0.09) | Taken from the module datasheets' slot tables; the tag must be assembled this way | Photo of the assembled base board; procedure 05 |
| H3 | Battery divider factor | ×1.73 (RAK example's "compensation factor, depend on the board") on AIN3 with a 3.0 V range | The factor is empirical | Procedure 05, step 5: compare the `battery … mV` log with a multimeter |
| H4 | RAK12501 reset / enable | Power and RESET both on WB_IO2 = P1.02: 3V3_S low 1 s, then high, then 1 s before the UART, as in RAK's example. RESET is taken to be active low, so 3V3_S on also releases it | RAK's pin table names connector pins 10 and 15 RESET without a polarity; in slot A pin 10 is IO2 (RAK19007 datasheet) | Procedure 04 step 2: `gnss receiving`. A receiver held in reset sends nothing: `gnss silent` |
| H5 | RAK12501 configuration over UART | 9600 baud; `$PCAS04,3` and `$PCAS03` (RMC and GGA only) are applied. PCAS commands are not acknowledged | Proves the nRF TX → module RXD direction, which no ACK can show | Procedure 04 step 2: no `still arriving` line within 30 s of boot |
| H6 | DC-DC (REG1) on the nRF52840 | Off (LDO) | Turning it on without the inductor fitted browns the chip out. RAK's RAK4630 module schematic shows L7 10 µH + L8 15 nH on DCC (read from an image; RAK4630 datasheet). The RAK4631 is that module on a carrier | Procedure 06, case 1 (IDLE): measure, enable `dcdc.reg1` in `fw-tag/src/main.rs`, measure again. Lower current confirms it |
| H7 | SWD pads | SWDIO, SWCLK, GND and 3V3 pads on the RAK4631 core (RAKDAP1 quick start) | Exact pad positions are shown only in RAK's images | Procedure 01, step 1 |
| H8 | Antenna gain and cable loss | Tag at 22 dBm conducted. ERP = 22 + G_ant − L_cable − 2.15 must stay ≤ 27 dBm (spec 5) | Depends on the antenna actually bought | Read the antenna datasheet and fill in the ERP line in procedure 03 |
| H9 | RAK15001 flash in slot B (ADR 0054) | Fitted but never driven in v0. Its SPI pins stay unconfigured: CS P0.26, SCK P0.03, MISO P0.29, MOSI P0.30. None of them is used by v0 firmware | Sourced: it runs from the always-on 3V3 and uses the same SPI pins in every slot (RAK15001 datasheet), and those pins come from the RAK BSP `variant.h`. Not sourced: how the flash behaves with CS left floating | Procedure 06, H9 step: case 1 (IDLE) with the module fitted and removed. If fitted current is measurably higher, driving CS (P0.26) high in `fw-tag` is a one-line fix |

Sources (also in the code):

- RAK nRF52 BSP `variant.h`: <https://github.com/RAKWireless/RAK-nRF52-Arduino/blob/master/variants/WisCore_RAK4631_Board/variant.h>
- Meshtastic RAK4631 `variant.h`: <https://github.com/meshtastic/firmware/blob/master/variants/nrf52840/rak4631/variant.h>
- RAK4631 datasheet: <https://docs.rakwireless.com/product-categories/wisblock/rak4631/datasheet/>
- RAK19007 datasheet: <https://docs.rakwireless.com/product-categories/wisblock/rak19007/datasheet/>
- RAK12501 datasheet: <https://docs.rakwireless.com/product-categories/wisblock/rak12501/datasheet/>
- RAK12501 example: <https://github.com/RAKWireless/WisBlock/blob/master/examples/common/sensors/RAK12501_GPS_L76K/RAK12501_GPS_L76K.ino>
- Quectel L76K&L26K GNSS protocol specification v1.2 (PCAS commands, NMEA sentences, defaults)
- RAK1904 datasheet: <https://docs.rakwireless.com/product-categories/wisblock/rak1904/datasheet/>
- RAK18001 datasheet: <https://docs.rakwireless.com/product-categories/wisblock/rak18001/datasheet/>
- RAK15001 datasheet: <https://docs.rakwireless.com/product-categories/wisblock/rak15001/datasheet/>
- RAK4630 battery example: <https://github.com/RAKWireless/WisBlock/blob/master/examples/RAK4630/power/RAK4630_Battery_Level_Detect/Read_Battery_Level/Read_Battery_Level.ino>

## Paste back

For each of H1–H9: **confirmed**, **different (what you found)** or **not checked**. For H2, include a photo of the assembled tag. For H8, include the antenna model and gain. For H9, include both current readings.

## Rev B board facts (spec 21)

H1–H9 apply to the WisBlock reference kit. Rev B pins are generated from the netlist into `rust/fw-board/src/tag_rev_b.rs`, and every connection is checked by `just hw-check`. These facts could not be settled before the boards exist. Each needs a procedure that is still to be written, alongside the rev B firmware (spec 21.7).

| # | Fact | What the design assumes | Why it needs checking | How to check |
| --- | --- | --- | --- | --- |
| R1 | Reflow | JLCPCB Economic's 255 ± 5 °C peak is acceptable for the parts JLC places (the MAX-M10S, U.FL and buzzer are soldered by hand, procedure 18) | No published limit for FL1 (the GNSS SAW) or the RAK4630 | Giorgio asks Qualcomm and RAK before ordering (spec 19, procedure 09). On arrival: GNSS and radio work on all five boards |
| R2 | VDD after first boot | VDD_NRF = 3.3 V once the firmware has written REGOUT0 (ADR 0035); 3V3 stays off until the firmware enables it | Firmware and board together | Meter on TP VDD_NRF and TP 3V3, before and after the first boot |
| R3 | GNSS soft start | GNSS_3V3 rises from 10 % to 90 % in about 1.1–2.3 ms (ngspice: 420–860 µs/V); u-blox's limit is no faster than 66 µs over that span (25 µs/V). It stays at 0 V while 3V3 itself comes up | Real FET threshold and parasitics | Scope on TP GNSS_3V3 while the firmware switches GNSS on |
| R4 | IMU part and address | LSM6DSVETR at 0x6A (SA0 low), WHO_AM_I 0x70, as DS13476 gives for the LSM6DSV; no datasheet names the E variant (ADR 0139) | Strap and part | `selftest imu` line (procedure 07); I2C scan from the console: only 0x6A |
| R5 | Buzzer | Pad 1 is plus (MLT-8540H bottom view, mirrored); loudest near 2.7 kHz | The polarity comes from a drawing | Polarity mark against the footprint's pad 1; sweep 2–4 kHz by ear or with a phone SPL meter at 10 cm |
| R6 | Impact interrupt | The LSM6DSV's wake-up function on INT1, gravity included, fires at ≥ `G_impact` on any axis (ADR 0139) | Register plan from the datasheet, not tried | Procedure 07: firm taps give one `impact N g` line each; gentle handling gives none |
| R7 | Charger | About 405 mA fast charge; CHG low while charging; charging stops outside 0–50 °C at the on-board NTC | Real ISET tolerance and NTC placement | USB power meter on the dock; heat-gun test near the NTC |
| R8 | Soft-off current | About 5–10 µA: charger sleep current 4.3 µA, nRF52840 System OFF, LDO 0.1 µA (ADR 0057, 0059) | Estimate | Cut JP1, meter in series, tag in soft off |
| R9 | GNSS antenna band | The patch covers GPS L1 and Galileo E1 (1575.42 MHz); the receiver is set to GPS, Galileo and QZSS | Patch bandwidth | The antenna's datasheet; satellites in view per constellation (UBX-NAV-SAT) |

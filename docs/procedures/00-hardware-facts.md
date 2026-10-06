# 00 — Hardware facts to verify

Every pin and electrical fact used by the firmware is in `rust/fw-board/src/rak4631.rs`, each with a source URL. Most come straight from RAK documentation, RAK's own BSP or Meshtastic's proven RAK4631 variant. The items below could **not** be fully sourced, or are board-level choices. Please check them on the assembled hardware.

| # | Fact | What the firmware assumes | Why it needs checking | How to check |
| --- | --- | --- | --- | --- |
| H1 | SOS button pin | J11 `AIN1` = P0.31, button to GND, internal pull-up | A board-level choice (ADR 0032); no RAK default exists for an external button | Procedure 05, step 2 |
| H2 | Slot plan | RAK1904 in slot A (INT1 → P0.17), RAK15001 in slot B (idle, H9), RAK12500 in slot C, RAK18001 in slot D (P0.09) | Taken from the module datasheets' slot tables; the tag must be assembled this way | Photo of the assembled base board; procedure 05 |
| H3 | Battery divider factor | ×1.73 (RAK example's "compensation factor, depend on the board") on AIN3 with a 3.0 V range | The factor is empirical | Procedure 05, step 5: compare the `battery … mV` log with a multimeter |
| H4 | RAK12500 reset / enable | No dedicated reset; power-cycled through 3V3_S (WB_IO2 = P1.02), as in RAK's example | The RAK12500 pin table lists an `IO6` signal (connector pin 10) with no documented use | Procedure 04: the GNSS must ACK its configuration after boot |
| H5 | RAK12500 on I2C at 0x42 | UBX over DDC (I2C) in slot C | From the u-blox default and RAK's example | Procedure 04: log shows `gnss cfg 06/00 acked` |
| H6 | DC-DC (REG1) on the nRF52840 | Off (LDO) | Turning it on without the inductor fitted browns the chip out. RAK's RAK4630 module schematic shows L7 10 µH + L8 15 nH on DCC (read from an image; RAK4630 datasheet). The RAK4631 is that module on a carrier | Procedure 06, case 1 (IDLE): measure, enable `dcdc.reg1` in `fw-tag/src/main.rs`, measure again. Lower current confirms it |
| H7 | SWD pads | SWDIO, SWCLK, GND and 3V3 pads on the RAK4631 core (RAKDAP1 quick start) | Exact pad positions are shown only in RAK's images | Procedure 01, step 1 |
| H8 | Antenna gain and cable loss | Tag at 22 dBm conducted. ERP = 22 + G_ant − L_cable − 2.15 must stay ≤ 27 dBm (spec 5) | Depends on the antenna actually bought | Read the antenna datasheet and fill in the ERP line in procedure 03 |
| H9 | RAK15001 flash in slot B (ADR 0054) | Fitted but never driven in v0. Its SPI pins stay unconfigured: CS P0.26, SCK P0.03, MISO P0.29, MOSI P0.30. None of them is used by v0 firmware | Sourced: it runs from the always-on 3V3 and uses the same SPI pins in every slot (RAK15001 datasheet), and those pins come from the RAK BSP `variant.h`. Not sourced: how the flash behaves with CS left floating | Procedure 06, H9 step: case 1 (IDLE) with the module fitted and removed. If fitted current is measurably higher, driving CS (P0.26) high in `fw-tag` is a one-line fix |

Sources (also in the code):

- RAK nRF52 BSP `variant.h`: <https://github.com/RAKWireless/RAK-nRF52-Arduino/blob/master/variants/WisCore_RAK4631_Board/variant.h>
- Meshtastic RAK4631 `variant.h`: <https://github.com/meshtastic/firmware/blob/master/variants/nrf52840/rak4631/variant.h>
- RAK4631 datasheet: <https://docs.rakwireless.com/product-categories/wisblock/rak4631/datasheet/>
- RAK19007 datasheet: <https://docs.rakwireless.com/product-categories/wisblock/rak19007/datasheet/>
- RAK12500 datasheet: <https://docs.rakwireless.com/product-categories/wisblock/rak12500/datasheet/>
- RAK1904 datasheet: <https://docs.rakwireless.com/product-categories/wisblock/rak1904/datasheet/>
- RAK18001 datasheet: <https://docs.rakwireless.com/product-categories/wisblock/rak18001/datasheet/>
- RAK15001 datasheet: <https://docs.rakwireless.com/product-categories/wisblock/rak15001/datasheet/>
- RAK4630 battery example: <https://github.com/RAKWireless/WisBlock/blob/master/examples/RAK4630/power/RAK4630_Battery_Level_Detect/Read_Battery_Level/Read_Battery_Level.ino>

## Paste back

For each of H1–H9: **confirmed**, **different (what you found)** or **not checked**. For H2, include a photo of the assembled tag. For H8, include the antenna model and gain. For H9, include both current readings.

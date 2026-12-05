"""How rev B's schematic is drawn (spec 21.2, ADR 0141): data only, read by `schematic.py`.

Each sheet places every part of its blocks and says which connections are wires,
the way a person lays out a schematic: signal flow left to right, supplies up,
ground down, each decoupling capacitor beside the pin it serves. `tag.py` decides
what connects; this file only decides how it looks, and netlist parity checks
that the drawing still says what `tag.py` says.

Coordinates are millimetres on A4 landscape, on the 1.27 mm grid; y grows down.
A point is (x, y), "tag.pin" (that pin's end; a pin by number or, on an IC, by
name) or ("tag.pin", dx, dy). A part is placed absolutely with `at`, or with one
of its pins on a point with `on`, so it follows its IC when a symbol changes.

- `wires`: paths through points; between two points not in line the wire runs
  across first, then up or down. A path may end on another wire (a T joint).
- `power`: GND or a rail symbol on a point, pointing down (GND) or up.
- `labels`: a net name on a wire point, with the direction its text runs.
- `flags`: PWR_FLAGs (`schematic.POWER_FLAGS`).
Any connected pin left without a wire, label or power symbol gets one
automatically, and an open pin gets a no-connect flag.
"""

from beacon_hw import tag


def at(x: float, y: float, rot: int = 0, mirror: bool = False, text: str = "", value: str = "") -> dict:
    return {"x": x, "y": y, "rot": rot, "mirror": mirror, "text": text, "value": value}


def on(point, pin, rot: int = 0, mirror: bool = False, text: str = "", value: str = "") -> dict:
    """The part placed so that its pin `pin` ends on `point`."""
    return {"on": point, "pin": pin, "rot": rot, "mirror": mirror, "text": text, "value": value}


JUMPER = "bridged"  # a solder jumper's value: what it is on the board


HEAD = 2.0  # block headings
NOTE = 1.27

# BQ24073 fast-charge current, K_ISET / R_ISET (SLUS810N eq. 2), from the resistor tag.py fits.
_K_ISET = 890  # A x Ohm
ICHG_MA = round(_K_ISET / float(tag.PARAMS["charge_iset"].removesuffix("k")))

# --- Power: dock, charger, battery and LDO ---------------------------------------------------

POWER = {
    "title": "Power: charger, battery and 3.3 V",
    "parts": {
        "j_dock": at(30.48, 50.8, mirror=True, value="Dock, wire pads"),
        "d_vbus_tvs": on((58.42, 38.1), 1, rot=270),
        "d_usb_esd": at(68.58, 66.04, mirror=True, text="right"),
        "u_charger": on((114.3, 48.26), "IN"),
        "c_chg_in": on((96.52, 38.1), 1, text="left"),
        "r_chg_en1": on((106.68, 38.1), 1, text="left"),
        "r_chg_ce": on(("u_charger.CE", -7.62, 0), 1, text="left"),
        "rt_charger": on(("u_charger.TS", 0, 2.54), 1, text="left"),
        "r_iset": on(("u_charger.ISET", 0, 2.54), 1),
        "r_ilim": on(("u_charger.ILIM", 0, 2.54), 1),
        "c_chg_bat": on(("u_charger.BAT", 10.16, 0), 1),
        "c_chg_out": on(("u_charger.OUT", 20.32, 0), 1),
        "j_battery": at(30.48, 127.0, mirror=True, text="left", value="LiPo, JST PH"),
        "jp_battery": on(("j_battery.1", 10.16, 0), 1, value=JUMPER),
        "q_battery_reverse": on(("jp_battery.2", 10.16, 0), 3, rot=90, text="above"),
        "u_ldo": on((119.38, 127.0), "VIN"),
        "c_ldo_in": on((109.22, 127.0), 1, text="left"),
        "r_ldo_en": on(("u_ldo.EN", -10.16, 0), 1),
        "c_ldo_out": on(("u_ldo.VOUT", 7.62, 0), 1),
        "jp_3v3": on(("u_ldo.VOUT", 15.24, 0), 1, value=JUMPER),
    },
    "wires": [
        # VBUS from the dock, over the USB lines, to the charger input
        ["j_dock.1", (40.64, 48.26), (40.64, 38.1), "d_vbus_tvs.1", "c_chg_in.1", "r_chg_en1.1", (111.76, 38.1)],
        [(111.76, 38.1), (111.76, 48.26), "u_charger.IN"],
        ["r_chg_en1.2", ("r_chg_en1.2", 0, 10.16), "u_charger.EN1"],
        ["j_dock.4", (40.64, 55.88), (40.64, 60.96)],
        ["j_dock.2", (71.12, 50.8), "d_usb_esd.1"],
        [(71.12, 50.8), (81.28, 50.8)],
        ["j_dock.3", (66.04, 53.34), "d_usb_esd.2"],
        [(66.04, 53.34), (81.28, 53.34)],
        ["u_charger.EN2", ("u_charger.EN2", -5.08, 0), ("u_charger.TD", -5.08, 0), "u_charger.TD"],
        ["u_charger.CE", "r_chg_ce.1", ("u_charger.CE", -17.78, 0)],
        ["u_charger.VSS", ("u_charger.VSS", 0, 2.54), ("u_charger.EP", 0, 2.54), "u_charger.EP"],
        ["u_charger.TS", "rt_charger.1"],
        ["u_charger.ISET", "r_iset.1"],
        ["u_charger.ILIM", "r_ilim.1"],
        ["u_charger.OUT", "c_chg_out.1"],
        ["u_charger.BAT", "c_chg_bat.1"],
        # the charger's two OUT and two BAT pads, each pair joined beside its pins
        [("u_charger.10", 2.54, 0), ("u_charger.11", 2.54, 0), "u_charger.11"],
        [("u_charger.2", 2.54, 0), ("u_charger.3", 2.54, 0), "u_charger.3"],
        # battery: connector, current jumper, reverse-polarity FET
        ["j_battery.1", "jp_battery.1"],
        ["j_battery.2", ("j_battery.2", 5.08, 0), ("j_battery.2", 5.08, 5.08)],
        ["jp_battery.2", "q_battery_reverse.3"],
        ["q_battery_reverse.2", ("q_battery_reverse.2", 7.62, 0)],
        # LDO
        [(99.06, 127.0), "c_ldo_in.1", "u_ldo.VIN"],
        ["u_ldo.EN", "r_ldo_en.1", ("u_ldo.EN", -20.32, 0)],
        ["u_ldo.VOUT", "c_ldo_out.1", "jp_3v3.1"],
        ["jp_3v3.2", ("jp_3v3.2", 10.16, 0)],
    ],
    "power": [
        ("VBUS", (45.72, 38.1)),
        ("GND", (40.64, 60.96)),
        ("GND", ("u_charger.TD", -5.08, 0)),
        ("GND", ("u_charger.VSS", 0, 2.54)),
        ("VSYS", "c_chg_out.1"),
        ("VBAT", "c_chg_bat.1"),
        ("VBAT", ("q_battery_reverse.2", 7.62, 0)),
        ("GND", ("j_battery.2", 5.08, 5.08)),
        ("VSYS", (99.06, 127.0)),
        ("3V3", ("jp_3v3.2", 10.16, 0)),
    ],
    "labels": [
        ("USB_DN", (81.28, 50.8), 0),
        ("USB_DP", (81.28, 53.34), 0),
        ("CHG_CE", ("u_charger.CE", -17.78, 0), 180),
        ("EN_3V3", ("u_ldo.EN", -20.32, 0), 180),
    ],
    "flags": [
        ("VBUS", (53.34, 38.1)),
        ("GND", (40.64, 58.42), 0),  # to the right, clear of J1's value
        ("3V3", ("jp_3v3.2", 5.08, 0)),
    ],
    "texts": [
        ("Dock, ESD and charger", (22.86, 25.4), HEAD),
        ("Battery and 3.3 V LDO", (22.86, 109.22), HEAD),
        (
            "USB500 input limit: EN2 low; EN1 high through R4\n"
            "only while docked (no drain from the cell).\n"
            f"I(CHG) = {_K_ISET} AΩ / R2 = {ICHG_MA} mA.\n"
            "R1: 10 kΩ NTC on the board. The nRF drives CE high\n"
            "above 45 °C; R19 keeps charging on while it cannot.\n"
            "TMR open: the default safety timers.\n"
            "PGOOD and CHG are open drain, pulled up inside the nRF.",
            (190.5, 63.5),
            NOTE,
        ),
        (
            "JP1-JP3: bridged solder jumpers, cut to measure\n"
            "a rail's current.\n"
            "Q1: reverse-polarity P-FET, gate to GND.\n"
            "R5 keeps 3V3 off until the firmware enables it.",
            (190.5, 116.84),
            NOTE,
        ),
    ],
}

# --- MCU: RAK4630, GNSS, flash and debug -----------------------------------------------------

MCU = {
    "title": "RAK4630, GNSS, flash and debug",
    "parts": {
        "u_mcu": at(101.6, 109.22),
        "j_swd": on(("u_mcu.NRF_RESET", -27.94, 0), 3),
        "r_vbus_nrf": on((68.58, 41.91), 2, rot=90),
        "c_vbus_nrf": on((73.66, 41.91), 1, text="left"),
        # each supply pad's rail runs up from the pin, and its capacitors hang from it, text clear of the next drop
        "c_vddh": on(("u_mcu.VBAT_NRF", 5.08, -16.51), 1),
        "c_sx": on(("u_mcu.VBAT_IO_SX", 7.62, -16.51), 1),
        "c_sx_bulk": on(("u_mcu.VBAT_IO_SX", 17.78, -16.51), 1),
        "tp_vsys": at(22.86, 134.62, rot=180),
        "tp_vbat": at(33.02, 134.62, rot=180),
        "tp_3v3": at(43.18, 134.62, rot=180),
        "tp_gnss_3v3": at(53.34, 134.62, rot=180),
        "tp_vdd_nrf": at(63.5, 134.62, rot=180),
        "tp_gnd": at(73.66, 134.62),
        "u_flash": on(("u_mcu.P0.26", 25.4, 0), "CS"),
        "r_flash_cs": on(("u_mcu.P0.26", 20.32, 0), 1, rot=180),
        "c_flash": on(("u_flash.VCC", 7.62, 0), 1),
        "u_gnss": on((198.12, 91.44), "TXD"),
        "r_gnss_rxd": on((162.56, 96.52), 1, rot=90, text="split"),
        "c_gnss_bckp": on(("u_gnss.V_BCKP", -7.62, -13.97), 1, text="left"),
        "c_gnss_bulk": on(("u_gnss.VCC", 7.62, -13.97), 1),
        "r_gnss_vio": on(("u_gnss.V_IO", 1.27, -5.08), 1, rot=90, text="split"),
        # staggered: clear of each other and of the flash's reference
        "tp_gnss_reset_n": on(("u_gnss.RESET_N", -7.62, 0), 1, rot=90),
        "tp_gnss_safeboot_n": on(("u_gnss.SAFEBOOT_N", -10.16, 0), 1, rot=90),
        "fl_gnss_saw": on(("u_gnss.RF_IN", 5.08, 0), 4, mirror=True),
        "c_gnss_dc_block": on(("fl_gnss_saw.1", 5.08, 0), 2, rot=270),
        "l_gnss_bias": on(("c_gnss_dc_block.1", 5.08, 0), 2, rot=180),
        "j_gnss_antenna": on(("c_gnss_dc_block.1", 10.16, 0), 1, text="above", value="u.FL"),
        "r_gnss_bias": on(("u_gnss.VCC_RF", 20.32, 0), 1, rot=90, text="below"),  # FL1's GND sits above
        "c_gnss_bias": on(("l_gnss_bias.1", 0, 5.08), 1),
        "r_gnss_g": on((205.74, 40.64), 2, rot=90),
        "r_gnss_pu": on((213.36, 40.64), 1, text="left"),
        "c_gnss_cgs": on((218.44, 40.64), 1),
        "q_gnss_switch": on((231.14, 40.64), 1, rot=270, text="below"),
        "c_gnss_cgd": on((241.3, 40.64), 1),
        "jp_gnss": on(("q_gnss_switch.3", 12.7, 0), 1, value=JUMPER),
    },
    "wires": [
        # SWD straight across from the Tag-Connect
        ["j_swd.3", "u_mcu.NRF_RESET"],
        ["j_swd.4", "u_mcu.SWDCLK"],
        ["j_swd.2", "u_mcu.SWDIO"],
        # VBUS filter into the module's USB detect
        ["r_vbus_nrf.2", "c_vbus_nrf.1", ("u_mcu.VBUS", 0, -16.51), "u_mcu.VBUS"],
        # VSYS into VBAT_NRF, with its capacitor
        ["c_vddh.1", ("u_mcu.VBAT_NRF", 0, -16.51), "u_mcu.VBAT_NRF"],
        # UART to the GNSS, 1 kOhm in the nRF's TX line
        ["u_mcu.P0.15", "u_gnss.TXD"],
        ["u_mcu.P0.16", "r_gnss_rxd.1"],
        ["r_gnss_rxd.2", "u_gnss.RXD"],
        ["u_mcu.P0.05", "u_gnss.EXTINT"],
        ["u_gnss.RESET_N", "tp_gnss_reset_n.1"],
        ["u_gnss.SAFEBOOT_N", "tp_gnss_safeboot_n.1"],
        # the GNSS enable up to its soft-start, clear of the labels beside the module
        ["u_mcu.P1.02", ("u_mcu.P1.02", 17.78, 0), ("u_mcu.P1.02", 17.78, -48.26), "r_gnss_g.1"],
        # QSPI to the flash
        ["u_mcu.P0.26", "r_flash_cs.1", "u_flash.CS"],
        ["u_mcu.P0.03", "u_flash.SCLK"],
        ["u_mcu.P0.30", "u_flash.IO0"],
        ["u_mcu.P0.29", "u_flash.IO1"],
        ["u_mcu.P0.28", "u_flash.IO2"],
        ["u_mcu.P0.02", "u_flash.IO3"],
        ["u_flash.VCC", "c_flash.1", ("u_flash.VCC", 12.7, 0)],
        # the module's two SX1262 supply pads on one rail with their capacitors; the GNSS VCC on its rail, and
        # V_IO joined to it by the 0 Ohm link
        ["u_mcu.VBAT_SX", ("u_mcu.VBAT_SX", 0, -5.08), ("u_mcu.VBAT_IO_SX", 0, -5.08), "u_mcu.VBAT_IO_SX"],
        [("u_mcu.VBAT_IO_SX", 0, -5.08), ("u_mcu.VBAT_IO_SX", 2.54, -5.08), ("u_mcu.VBAT_IO_SX", 2.54, -16.51)],
        [("u_mcu.VBAT_IO_SX", 2.54, -16.51), "c_sx.1", "c_sx_bulk.1"],
        ["u_gnss.V_IO", ("u_gnss.V_IO", 0, -5.08), "r_gnss_vio.1"],
        ["r_gnss_vio.2", ("u_gnss.VCC", 0, -5.08)],
        ["u_gnss.VCC", ("u_gnss.VCC", 0, -13.97), "c_gnss_bulk.1"],
        ["c_gnss_bckp.1", ("u_gnss.V_BCKP", 0, -13.97), "u_gnss.V_BCKP"],
        # antenna chain, flowing in from the u.FL on the right
        ["u_gnss.RF_IN", "fl_gnss_saw.4"],
        ["fl_gnss_saw.1", "c_gnss_dc_block.2"],
        ["c_gnss_dc_block.1", "l_gnss_bias.2", "j_gnss_antenna.1"],
        ["u_gnss.VCC_RF", "r_gnss_bias.1"],
        ["r_gnss_bias.2", ("l_gnss_bias.1", 0, 5.08), "l_gnss_bias.1"],
        # GNSS soft-start: high-side P-FET, gate network above it
        ["r_gnss_g.2", "r_gnss_pu.1", "c_gnss_cgs.1", "q_gnss_switch.1", "c_gnss_cgd.1"],
        [(200.66, 48.26), "r_gnss_pu.2", "c_gnss_cgs.2", "q_gnss_switch.2"],
        ["q_gnss_switch.3", "c_gnss_cgd.2", "jp_gnss.1"],
        ["jp_gnss.2", ("jp_gnss.2", 10.16, 0)],
        # every ground pad of the module and the GNSS on a comb, one ground symbol under it
        ["u_mcu.14", ("u_mcu.14", 0, 2.54), ("u_mcu.42", 0, 2.54), "u_mcu.42"],
        *[[f"u_mcu.{n}", (f"u_mcu.{n}", 0, 2.54)] for n in (16, 22, 35, 36, 38)],
        ["u_gnss.1", ("u_gnss.1", 0, 2.54), ("u_gnss.12", 0, 2.54), "u_gnss.12"],
        ["u_gnss.10", ("u_gnss.10", 0, 2.54)],
    ],
    "power": [
        ("VBUS_NRF", ("u_mcu.VBUS", 0, -16.51)),
        ("VSYS", ("u_mcu.VBAT_NRF", 0, -16.51)),
        ("3V3", ("u_flash.VCC", 12.7, 0)),
        ("3V3", ("u_mcu.VBAT_IO_SX", 2.54, -16.51)),
        ("GNSS_3V3", ("u_gnss.VCC", 0, -13.97)),
        ("3V3", ("u_gnss.V_BCKP", 0, -13.97)),
        ("3V3", (200.66, 48.26)),
        ("GNSS_3V3", ("jp_gnss.2", 10.16, 0)),
        ("GND", ("u_mcu.35", 0, 2.54)),
        ("GND", ("u_gnss.10", 0, 2.54)),
    ],
    "labels": [
        ("NRF_RESET", ("u_mcu.NRF_RESET", -12.7, 0), 0),
        ("SWCLK", ("u_mcu.SWDCLK", -12.7, 0), 0),
        ("SWDIO", ("u_mcu.SWDIO", -12.7, 0), 0),
        ("GNSS_TXD", ("u_mcu.P0.15", 20.32, 0), 0),  # clear of the GNSS_EN_N wire above
        ("GNSS_RXD_MCU", ("u_mcu.P0.16", 10.16, 0), 0),
        ("GNSS_RXD", ("u_gnss.RXD", -12.7, 0), 0),
        ("GNSS_EXTINT", ("u_mcu.P0.05", 10.16, 0), 0),
        ("GNSS_EN_N", (186.69, 40.64), 0),
        ("QSPI_CS", ("u_mcu.P0.26", 7.62, 0), 0),
        ("QSPI_SCK", ("u_mcu.P0.03", 7.62, 0), 0),
        ("QSPI_IO0", ("u_mcu.P0.30", 7.62, 0), 0),
        ("QSPI_IO1", ("u_mcu.P0.29", 7.62, 0), 0),
        ("QSPI_IO2", ("u_mcu.P0.28", 7.62, 0), 0),
        ("QSPI_IO3", ("u_mcu.P0.02", 7.62, 0), 0),
    ],
    "flags": [
        ("VBUS_NRF", "c_vbus_nrf.1"),
        ("GNSS_3V3", ("jp_gnss.2", 5.08, 0)),
        ("GNSS_VIO", ("u_gnss.V_IO", 0, -5.08), 180),
    ],
    "texts": [
        ("RAK4630 (nRF52840 + SX1262)", (22.86, 25.4), HEAD),
        ("GNSS", (139.7, 25.4), HEAD),
        ("Session-log flash", (157.48, 105.41), HEAD),
        ("Debug and test points", (22.86, 63.5), HEAD),
        (
            "On the board, C6 sits at VBAT_SX and C7 at VBAT_IO_SX.",
            (22.86, 30.48),
            NOTE,
        ),
        ("P0.09 (NFC1) is a GPIO: UICR.NFCPINS cleared.", (22.86, 116.84), NOTE),
        (
            "Soft start: R8 and C10 set the GNSS_3V3 ramp;\n"
            "C11 holds Q2 off while 3V3 rises, R7 while the\n"
            "nRF pin floats.",
            (139.7, 30.48),
            NOTE,
        ),
        (
            "FL1 keeps the tag's 869 MHz transmitter out of\n"
            "the LNA; C21 blocks DC from the SAW.\n"
            "R10, L1, C15: bias-T for an active antenna,\n"
            "not fitted.\n"
            "FL1: do not substitute. A GPS L1 / Galileo E1\n"
            "SAW, 50 Ω in and out with no matching.",
            (233.68, 116.84),
            NOTE,
        ),
        (
            "U4: VIO_SEL open selects 3.3 V I/O; RESET_N has an internal\n"
            "10 kΩ pull-up; SAFEBOOT_N (shared with TIMEPULSE), SDA and SCL\n"
            "stay open.\n"
            "R20: fitted for a MAX-M10S. Left out, the footprint takes a\n"
            "Quectel L76K, whose pin 7 must float; C12 decouples both pins.",
            (200.66, 147.32),
            NOTE,
        ),
    ],
}

# --- I/O: sensors and rider interface --------------------------------------------------------

IO = {
    "title": "Sensors and rider interface",
    "parts": {
        "u_imu": on((76.2, 66.04), "SCL"),
        "r_scl": on((53.34, 66.04), 1, rot=180, text="left"),
        "r_sda": on((60.96, 60.96), 1, rot=180),
        "c_imu_vddio": on(("u_imu.VDD_IO", -7.62, -7.62), 1, text="left"),
        "c_imu_vdd": on(("u_imu.VDD", 10.16, -7.62), 1),
        "d_buzzer": on((160.02, 50.8), 1, rot=270, text="left"),
        "bz_buzzer": on((172.72, 55.88), 1, text="right"),
        "q_buzzer": on((170.18, 68.58), 3, text="right"),
        "r_buzzer_pd": on((154.94, 73.66), 1),
        "d_motor": on((215.9, 50.8), 1, rot=270, text="left"),
        "c_motor": on((223.52, 50.8), 1),
        "j_motor": on((236.22, 55.88), 1, text="right", value="Motor, wire pads"),
        "q_motor": on((226.06, 68.58), 3, text="right"),
        "r_motor_pd": on((210.82, 73.66), 1),
        "r_led": on((157.48, 99.06), 1, rot=90),
        "d_led": on(("r_led.2", 5.08, 0), 2, rot=180),
        "j_button": at(147.32, 124.46, mirror=True, text="left", value="SOS button, wire pads"),
        "d_button_esd": on(("j_button.1", 12.7, 5.08), 1, text="right"),
        "r_button": on(("j_button.1", 25.4, 0), 1, rot=90),
    },
    "wires": [
        [(40.64, 66.04), "r_scl.1", "u_imu.SCL"],
        [(40.64, 68.58), (60.96, 68.58), "u_imu.SDA"],
        [(60.96, 68.58), "r_sda.1"],
        ["u_imu.SA0", ("u_imu.SA0", -5.08, 0), ("u_imu.SCX", -5.08, 2.54)],
        ["u_imu.SDX", ("u_imu.SDX", -5.08, 0)],
        ["u_imu.SCX", ("u_imu.SCX", -5.08, 0)],
        ["u_imu.6", ("u_imu.6", 0, 2.54), ("u_imu.7", 0, 2.54), "u_imu.7"],
        # both supply pins on one 3V3 rail, a capacitor at each end
        ["c_imu_vddio.1", "c_imu_vdd.1"],
        [("u_imu.VDD_IO", 0, -7.62), "u_imu.VDD_IO"],
        [("u_imu.VDD", 0, -7.62), "u_imu.VDD"],
        # buzzer: VSYS, buzzer and flyback diode, low-side N-FET
        [(152.4, 50.8), "d_buzzer.1", (172.72, 50.8), "bz_buzzer.1"],
        ["d_buzzer.2", (160.02, 63.5), (170.18, 63.5), "q_buzzer.3"],
        ["bz_buzzer.2", (172.72, 63.5), (170.18, 63.5)],
        ["q_buzzer.1", "r_buzzer_pd.1", (147.32, 73.66)],
        # vibration motor, the same on 3V3
        [(208.28, 50.8), "d_motor.1", "c_motor.1", (236.22, 50.8), "j_motor.1"],
        ["d_motor.2", (215.9, 63.5), (226.06, 63.5), "q_motor.3"],
        ["j_motor.2", (236.22, 63.5), (226.06, 63.5)],
        ["q_motor.1", "r_motor_pd.1", (203.2, 73.66)],
        # status LED, sunk by the nRF
        [(152.4, 99.06), "r_led.1"],
        ["r_led.2", "d_led.2"],
        # SOS button wire: ESD array at the pad, 1 kOhm into the nRF
        ["j_button.1", ("d_button_esd.1", 0, -5.08), ("d_button_esd.2", 0, -5.08), "r_button.1"],
        ["d_button_esd.1", ("d_button_esd.1", 0, -5.08)],
        ["d_button_esd.2", ("d_button_esd.2", 0, -5.08)],
    ],
    "power": [
        ("GND", ("u_imu.SCX", -5.08, 2.54)),
        ("GND", ("u_imu.6", 0, 2.54)),
        ("3V3", ("u_imu.VDD_IO", 5.08, -7.62)),
        ("VSYS", (152.4, 50.8)),
        ("3V3", (208.28, 50.8)),
        ("3V3", (152.4, 99.06)),
    ],
    "labels": [
        ("I2C_SCL", (40.64, 66.04), 180),
        ("I2C_SDA", (40.64, 68.58), 180),
        ("BUZZER_DRV", (147.32, 73.66), 180),
        ("VIB_DRV", (203.2, 73.66), 180),
    ],
    "texts": [
        ("Sensors on I2C", (22.86, 25.4), HEAD),
        ("Rider interface", (139.7, 25.4), HEAD),
        ("U6: I2C address 0x6A (SA0 low); CS high selects I2C.", (40.64, 109.22), NOTE),
        (
            "Q3, Q4: low-side drivers; D3, D4 clamp the coils' flyback.\n"
            "R15, R16 hold the gates low while the nRF pin floats.\n"
            "C22 keeps the motor's brush noise off 3V3.",
            (205.74, 96.52),
            NOTE,
        ),
        (
            "SOS button on a wire to the enclosure wall: ESD array at\n"
            "the pad, 1 kΩ into the nRF pin. Pressed, the pin reads\n"
            "0.24 V against the nRF's 13 kΩ pull-up. Debounced in\n"
            "firmware, so no RC filter.",
            (205.74, 119.38),
            NOTE,
        ),
    ],
}

SHEETS = {"power": POWER, "mcu": MCU, "io": IO}

# --- Top sheet: the three sheets, and what a reviewer needs before reading them ---------------

TOP = {
    "sheets": {"power": (25.4, 40.64, 63.5, 12.7), "mcu": (25.4, 66.04, 63.5, 12.7), "io": (25.4, 91.44, 63.5, 12.7)},
    "texts": [
        ("Shorewatch tag, rev B", (25.4, 22.86), 3.0),
        (
            "The rider's tag in a low-cost LoRa system that shows a spot's rescuers where every\n"
            "wing-foil and kite rider is, and raises an alarm when one needs help.",
            (25.4, 27.94),
            NOTE,
        ),
        (
            "Power tree\n"
            "  Dock VBUS (5 V) -> BQ24073 linear charger -> VSYS (4.4 V docked, else the cell)\n"
            "  LiPo -> JP1 -> reverse-polarity P-FET -> VBAT (charger BAT)\n"
            "  VSYS -> RAK4630 VBAT_NRF (nRF52840 VDDH; REG0 makes VDD = 3.3 V)\n"
            "  VSYS -> buzzer;  VSYS -> RT9080 LDO (enabled by the nRF) -> JP2 -> 3V3\n"
            "  3V3 -> SX1262, IMU, flash, I2C pull-ups, GNSS backup, motor\n"
            "  3V3 -> soft-start P-FET (nRF, default off) -> JP3 -> GNSS_3V3 (MAX-M10S)",
            (101.6, 40.64),
            NOTE,
        ),
        (
            "Board: 42 × 38 mm, 4 layers (JLC04161H-7628, 1.6 mm), parts on the top only.\n"
            "Radios: LoRa and BLE leave the RAK4630 on its IPEX pigtails; the only RF\n"
            "trace on the board is the GNSS feed, a 50 Ω grounded coplanar line.\n"
            "Not fitted: R10, L1, C15 (bias-T for an active GNSS antenna).\n"
            "JP1-JP3 are bridged solder jumpers; cut one to measure that rail's current.\n"
            "PWR_FLAGs mark nets fed from off the board or through a passive part.",
            (101.6, 63.5),
            NOTE,
        ),
        (
            "Generated from hw/beacon_hw/tag.py (the circuit) and schematic_layout.py\n"
            "(the drawing) by `just hw-schematic`; checked against the netlist and by\n"
            "KiCad's ERC. Edit those files, not this schematic.",
            (101.6, 81.28),
            NOTE,
        ),
    ],
}

"""Tag rev A: board outline, stack-up, design rules and placement (spec 21.8).

Connectivity never lives here: it comes from the netlist (`tag.py`). This file
says where each part goes, what the board is made of and which rules the
layout must meet. `just hw-layout` builds the PCB from it.

Coordinates are millimetres from the board's top-left corner, x right, y down,
rotation in degrees counter-clockwise (KiCad's convention). Parts are keyed by
their stable SKiDL tag, not their reference.
"""

# Outline: provisional for rev A (spec 21.1); rev B follows the mount chosen in M8.
BOARD_W = 46.0
BOARD_H = 64.0

# JLCPCB 4-layer, 1.6 mm, stack-up JLC04161H-7628 (https://jlcpcb.com/impedance):
# L1-L2 prepreg 7628 0.2104 mm, Er 4.4; core 1.1 mm, Er 4.6; outer copper 35 um, inner 15.2 um.
STACKUP = "JLC04161H-7628"
PREPREG_MM = 0.2104
PREPREG_ER = 4.4
OUTER_CU_MM = 0.035

# Design rules. JLCPCB multilayer capability (https://jlcpcb.com/capabilities/pcb-capabilities):
# track/space 0.09/0.09 mm, via hole 0.15 mm / diameter 0.25 mm, annular ring >= 0.15 mm,
# copper to routed edge >= 0.2 mm. The board keeps margins above those minima.
RULES = {
    "track_mm": 0.127,
    # 0.15 rather than 0.127: Freerouting rounds to 10 um and landed 1.5 um under 0.127 mm.
    "clearance_mm": 0.15,
    "via_drill_mm": 0.3,
    "via_diameter_mm": 0.6,
    "edge_clearance_mm": 0.3,
}

# Net classes: supply nets carry the SX1262's 118 mA bursts, the GNSS inrush and charging current.
# 0.25 mm of 1 oz outer copper carries about 0.8 A at a 10 C rise, and still enters 0.5 mm-pitch QFN and LGA pads.
NET_CLASSES = {
    "power": {
        "track_mm": 0.25,
        "clearance_mm": 0.15,
        "nets": ["VBUS", "VBUS_NRF", "VSYS", "VBAT", "BATT_CONN", "BATT_MEAS", "3V3", "3V3_LDO", "GNSS_3V3", "GNSS_SW"],
    },
    # 50 Ohm microstrip on L1 over the L2 ground plane: 0.36 mm on JLC04161H-7628 (layout.microstrip_z0).
    "rf": {"track_mm": 0.36, "clearance_mm": 0.2, "nets": ["GNSS_RF"]},
}
RF_TRACK_MM = 0.36

# Copper layers, the usual 4-layer order: signals, ground, supply, signals. In1 is a solid ground
# plane (the reference under the RF feed and the F.Cu routes); In2 is the 3V3 plane, so the most
# widespread supply needs no routing. The outer layers carry routes and a ground pour.
PLANES = [("In1.Cu", "GND"), ("In2.Cu", "3V3")]

# Placement: tag -> (x, y, rotation). Grouped by the blocks of spec 21.4.
PLACEMENT = {
    # Module, centred; its IPEX connectors take the LoRa and BLE pigtails.
    "u_mcu": (21.0, 22.0, 0),
    # Dock pads along the top edge, then ESD, charger and its programming parts at the top right.
    "j_dock": (27.0, 3.0, 0),
    "d_vbus_tvs": (29.5, 7.2, 0),
    "d_usb_esd": (33.2, 7.0, 0),
    "u_charger": (36.8, 11.0, 0),
    "c_chg_in": (33.3, 9.4, 90),
    "c_chg_bat": (33.3, 12.0, 270),  # VBAT pad up, next to the BAT escape via
    # Under the charger: EN1's resistor right below EN1 (pin 6), PGOOD (pin 7) leaving between it and
    # the OUT capacitor (ADR 0059).
    "r_chg_en1": (36.4, 14.3, 90),
    "c_chg_out": (38.6, 14.4, 0),
    "r_iset": (35.6, 7.6, 0),  # beside ISET (pin 16, top left), clear of the TD fan-out
    "r_ilim": (40.2, 11.8, 90),
    "c_vddh": (34.3, 16.4, 90),
    # The module's VBUS filter, up and right of its VBUS pad (pad 1, top right), so the USB pair to
    # pads 2 and 3 leaves straight up (ADR 0059).
    "r_vbus_nrf": (31.2, 11.2, 0),
    "c_vbus_nrf": (31.2, 12.7, 180),
    # Charger NTC: mid-board by the battery jumper, away from the charger's own heat (ADR 0059).
    "rt_charger": (36.0, 32.6, 0),
    # Battery connector, current jumper and reverse FET on the right edge.
    "j_battery": (40.5, 25.5, 90),
    "jp_battery": (39.5, 33.5, 0),
    "q_battery_reverse": (43.0, 37.5, 90),
    # SOS button pads near the module's P0.31 pad, with the button's ESD array right above the SOS pad
    # and its 1 kOhm beside it, clear of the channel along the module's right pads (ADR 0059).
    "j_button": (37.0, 18.6, 0),
    "d_button_esd": (37.0, 16.4, 270),  # lines down to the SOS pad, GND pad up
    "r_button": (35.5, 16.3, 90),
    # Sensors above the module, next to the I2C and interrupt pads.
    "u_imu": (16.0, 9.0, 0),
    "c_imu_vdd": (16.0, 11.8, 0),
    "c_imu_vddio": (13.4, 9.0, 90),
    # Rotated so INT1/INT2 (pads 12, 11) face the module's pad 8 below and SDA/SCL face the pull-ups;
    # its capacitor sits by VDD and VDD_IO (pads 9, 10), clear of the INT1 path.
    "u_accel": (20.5, 9.0, 180),
    "c_accel": (18.6, 11.0, 270),
    "u_baro": (24.4, 9.0, 0),
    "c_baro": (24.4, 11.6, 0),
    "r_baro_sdo": (22.8, 11.6, 270),  # SDO (pin 5, bottom left) pull-up (ADR 0059)
    "r_sda": (27.6, 9.0, 0),
    "r_scl": (27.6, 10.6, 0),
    # Test points along the top-left edge, 3 mm apart so their labels alternate above and below.
    "tp_vsys": (2.5, 3.0, 0),
    "tp_vbat": (5.5, 3.0, 0),
    "tp_3v3": (8.5, 3.0, 0),
    "tp_gnss_3v3": (11.5, 3.0, 0),
    "tp_vdd_nrf": (14.5, 3.0, 0),
    "tp_gnd": (17.5, 3.0, 0),
    # SWD (Tag-Connect) and the 3.3 V LDO on the left, by the module's SWD and 3V3 pads.
    "j_swd": (4.2, 20.5, 90),
    "c_sx": (7.4, 23.5, 90),
    "c_sx_bulk": (7.4, 26.4, 90),
    # The LDO's input capacitor and EN pull-down sit under it (VIN and EN are its bottom pins at this
    # rotation), 2.5 mm or more in from the edge: an edge rail snapped off flexes the edge, and a
    # cracked MLCC on VSYS would short the battery-fed rail.
    "u_ldo": (4.4, 29.6, 90),
    "c_ldo_in": (3.0, 32.7, 270),
    "r_ldo_en": (5.4, 32.7, 90),
    "c_ldo_out": (8.0, 33.6, 0),
    "jp_3v3": (4.4, 35.0, 0),
    # Below the module: LED, QSPI flash.
    "d_led": (15.0, 32.6, 0),
    "r_led": (18.4, 32.6, 0),
    "u_flash": (23.6, 35.8, 0),
    "c_flash": (28.6, 34.4, 90),
    "r_flash_cs": (28.6, 37.4, 90),
    # GNSS at the bottom left: soft-start switch, module, U.FL and the (unfitted) bias-T.
    "q_gnss_switch": (4.4, 41.4, 0),
    "r_gnss_pu": (3.0, 38.6, 90),
    "r_gnss_g": (8.4, 40.4, 90),
    "c_gnss_cgd": (8.4, 43.2, 90),
    "c_gnss_cgs": (5.0, 38.0, 90),
    "jp_gnss": (4.0, 45.4, 0),
    "r_gnss_rxd": (3.0, 49.4, 90),
    "c_gnss_bckp": (3.0, 51.9, 90),
    "c_gnss": (3.0, 54.4, 90),
    "c_gnss_bulk": (3.0, 56.9, 90),
    "u_gnss": (11.0, 53.0, 0),
    "j_gnss_antenna": (21.6, 56.3, 0),
    "l_gnss_bias": (18.0, 55.2, 270),  # pad 2 (GNSS_RF) just above the feed, joined by a stub
    "r_gnss_bias": (18.0, 53.0, 270),
    "c_gnss_bias": (20.0, 52.5, 90),
    # Buzzer and vibration motor at the bottom right.
    "bz_buzzer": (38.4, 46.0, 0),
    "q_buzzer": (29.8, 43.8, 0),
    "r_buzzer_pd": (29.8, 40.6, 0),
    "d_buzzer": (29.8, 48.4, 0),
    "j_motor": (35.0, 58.8, 0),
    "q_motor": (28.8, 55.0, 0),
    "r_motor_pd": (28.8, 52.0, 0),
    "d_motor": (28.8, 59.4, 0),
}

# Silkscreen labels for bring-up (docs/procedures/07). The build places each one next to its part
# or pad, clear of pads and other silkscreen, as it does the reference designators (ADR 0064).
# What each test point, jumper and part is: tag -> text.
LABELS = {
    "tp_vsys": "VSYS",
    "tp_vbat": "VBAT",
    "tp_3v3": "3V3",
    "tp_gnss_3v3": "GNSS",
    "tp_vdd_nrf": "VDD",
    "tp_gnd": "GND",
    "jp_battery": "I BAT",
    "jp_3v3": "I 3V3",
    "jp_gnss": "I GNSS",
    "rt_charger": "NTC",
}
# What each wire pad carries: (tag, pad) -> text, placed beside that pad.
PAD_LABELS = {
    ("j_dock", "1"): "VBUS",
    ("j_dock", "2"): "D-",
    ("j_dock", "3"): "D+",
    ("j_dock", "4"): "GND",
    ("j_button", "1"): "SOS",
    ("j_button", "2"): "GND",
    ("j_motor", "1"): "M+",
    ("j_motor", "2"): "M-",
    ("j_battery", "1"): "+",
}
# Silkscreen text and clearances: JLCPCB prints legibly from 1.0 mm text with 0.15 mm strokes, and
# clips silkscreen within 0.15 mm of exposed copper.
SILK = {"text_mm": 1.0, "thickness_mm": 0.15, "pad_gap_mm": 0.15, "silk_gap_mm": 0.15, "edge_gap_mm": 0.3}

# Mounting holes (board-only, not in the netlist): M2 at the corners that are free.
MOUNTING_HOLES = [(2.8, 61.2), (43.2, 61.2), (43.2, 6.8)]

# The GNSS antenna feed, laid before autorouting and locked: MAX-M10S pad 11 (RF_IN) to the
# U.FL signal pad. Ends are footprint pads; layout.py resolves them from the placement.
RF_FEED = {"net": "GNSS_RF", "from": ("u_gnss", "11"), "to": ("j_gnss_antenna", "1")}
# Pads on the RF net that join the feed with a short locked stub straight down to it.
RF_STUBS = [("l_gnss_bias", "2")]

# Locked escape vias where the autorouter cannot fit one: the charger's paired BAT pins sit
# between its TS and CE pins, so VBAT leaves through a via just outside them, between the pins.
# (net, via x, y, pads joined to it by a straight track).
ESCAPES = [("VBAT", 34.4, 11.0, [("u_charger", "2"), ("u_charger", "3")])]

# Keepouts on F.Cu under modules with exposed bottoms (no tracks, vias or pour): the
# RAK4630 body (23 x 15 mm) and the MAX-M10S body (9.7 x 10.1 mm), inset from the pad rows.
KEEPOUTS = [("u_mcu", 21.2, 13.0), ("u_gnss", 7.5, 8.2)]

"""Tag board, rev B (spec 21.4; the circuit designed as rev A, ADR 0066).

One board, built block by block. Every connection follows the part tables in
`hw/parts/`; the values marked "initial guess" are parameters (CLAUDE.md) and
live in `PARAMS`. `build()` returns a fresh SKiDL circuit.

Power tree:

    dock VBUS ─ TVS ─┬─ 2.2 Ohm ─ RAK4630 VBUS (USB detect)
                     ├─ 200 kOhm ─ BQ24073 EN1 (USB500 only while docked)
                     └─ BQ24073 IN ── OUT = VSYS (4.4 V on USB, else VBAT)
    LiPo ─ JP1 ─ reverse FET ─ VBAT ── BQ24073 BAT
    VSYS ─┬─ RAK4630 VBAT_NRF (nRF52840 VDDH, high-voltage mode; REG0 makes VDD = 3.3 V)
          ├─ buzzer
          └─ RT9080 LDO (EN from the nRF, default off) ─ JP2 ─ 3V3
    3V3 ─┬─ SX1262 supply and I/O, sensors, flash, I2C pull-ups, GNSS backup
         └─ soft-start P-FET (GPIO, default off) ─ JP3 ─ GNSS_3V3 (MAX VCC; V_IO through 0 Ohm)

The 3V3 rail stays off until the firmware has set UICR.REGOUT0 (ADR 0035) and
enables it, and soft off (ADR 0057) switches it off again.
"""

import builtins
from dataclasses import dataclass

from skidl import Group, Net
from skidl.utilities import get_unique_name

from beacon_hw import parts

# Board parameters. "Initial guess" values change with M6 measurements.
PARAMS = {
    # BQ24073 fast-charge current = K_ISET / R_ISET = 890 AOhm / 2.2 kOhm = 405 mA (SLUS810N, eq. 2).
    # Initial guess for a ~1000 mAh cell (0.4 C).
    "charge_iset": "2.2k",
    # ILIM must be connected even in USB500 mode (SLUS810N, Table 7-1).
    "charge_ilim": "3.3k",
    # GNSS soft start: gate resistor and gate-drain capacitor of the P-FET switch. Sized by
    # `just hw-sim` so the V_IO ramp stays within 25-35000 us/V (MAX-M10S data sheet, Table 12).
    "gnss_rg": "100k",
    "gnss_cgd": "10n",
    "gnss_rpu": "1M",
    # Gate-source capacitor, ten times the gate-drain one: while 3V3 ramps, the gate follows the
    # source and the switch stays off whatever GNSS_EN_N does (spec 21.7). Sized by the power-up
    # simulation in `just hw-check`; it slows the soft start only a little.
    "gnss_cgs": "100n",
    # Buzzer resonance (MLT-8540H specification: 2700 Hz). Firmware PWM frequency.
    "buzzer_hz": 2700,
}

# Highest voltage each power net can reach, for the absolute-maximum check.
NET_VMAX = {
    # USB 2.0 VBUS is 5.25 V; 5.5 V leaves margin for chargers at the top of their range.
    "VBUS": 5.5,
    # Behind the 2.2 Ohm filter; never above VBUS.
    "VBUS_NRF": 5.5,
    # EN1 = VBUS x 285 kOhm / (200 kOhm + 285 kOhm) against its internal pull-down; at most VBUS.
    "CHG_EN1": 5.5,
    # BQ24073 OUT regulates to 4.4 V on USB (4.5 V max, SLUS810N p. 12), else follows the battery.
    "VSYS": 4.5,
    # Charge regulation 4.2 V +/- 0.5 % (SLUS810N VBAT(REG)).
    "VBAT": 4.23,
    "BATT_CONN": 4.23,
    "BATT_MEAS": 4.23,
    "BUZZER_NEG": 4.5,
}
# Every other net is a 3.3 V logic, supply or analog net.
DEFAULT_VMAX = 3.4
RAILS = ("3V3", "GNSS_3V3", "VSYS", "VBUS")

# I2C 7-bit addresses set by the address straps below.
I2C_ADDR = {"lsm6dsv": 0x6A}


@dataclass
class Board:
    circuit: object
    mcu: object


def _reset():
    circuit = builtins.default_circuit
    circuit.reset()
    circuit.no_files = True  # SKiDL would otherwise drop .net, .log and .erc files in the working directory
    return circuit


def build() -> Board:
    circuit = _reset()
    nc = circuit.NC
    n = {name: Net(name) for name in _NET_NAMES}
    gnd = n["GND"]

    def cap(value: str, pkg: str, net: str, tag: str, dnp: bool = False, pin=None):
        """`pin`: the IC pin it decouples, which the board's decoupling check measures to (spec 21.9)."""
        if pin is not None and getattr(pin.net, "name", None) != n[net].name:
            raise ValueError(f"{tag} decouples {pin.part.ref}.{pin.num}, which is not on {net}")
        c = parts.passive("C", value, pkg, tag, dnp=dnp)
        c[1] += n[net]
        c[2] += gnd
        c.serves = pin
        return c

    def res(value: str, a: str, b: str, tag: str, dnp: bool = False):
        r = parts.passive("R", value, "0402", tag, dnp=dnp)
        r[1] += n[a]
        r[2] += n[b]
        return r

    def jumper(a: str, b: str, tag: str):
        jp = parts.board_only("SolderJumper_Bridged", tag)
        jp[1] += n[a]
        jp[2] += n[b]

    def testpoint(net: str, tag: str):
        tp = parts.board_only("TestPoint", tag)
        tp[1] += n[net]

    def retire(*prefixes: str):
        """Burn the next reference of each prefix where a part was removed after the layout: SKiDL
        numbers in creation order, so every later part keeps the reference the board knows (spec 21.9)."""
        for prefix in prefixes:
            get_unique_name(circuit.parts, "ref", prefix)

    # --- Dock connector, ESD and charger (spec 21.4 "Power") -------------------------------
    with Group("usb_charger"):
        dock = parts.board_only("Dock", "j_dock")
        dock[1] += n["VBUS"]
        dock[2] += n["USB_DN"]
        dock[3] += n["USB_DP"]
        dock[4] += gnd

        tvs = parts.make("smf5v0a", "d_vbus_tvs")
        tvs[1] += n["VBUS"]
        tvs[2] += gnd
        esd = parts.make("h5vu13u", "d_usb_esd")
        esd[1] += n["USB_DN"]
        esd[2] += n["USB_DP"]
        esd[3] += gnd

        chg = parts.make("bq24073", "u_charger")
        chg[13] += n["VBUS"]
        chg[2, 3] += n["VBAT"]
        chg[10, 11] += n["VSYS"]
        chg[8, 17] += gnd
        # CE from the nRF (P0.09), pulled low so charging works while the nRF is in reset, erased or
        # off; the firmware drives it high to stop charging above the cell's 45 C (ADR 0124). TS alone
        # lets the charge run to about 51 C, and resistors can only widen that window (SLUS810N p. 30).
        chg[4] += n["CHG_CE"]
        chg[5] += gnd  # EN2 = 0, EN1 = 1: USB500 input limit (Table 7-2)
        chg[6] += n["CHG_EN1"]
        chg[15] += gnd  # TD low: termination enabled
        chg[14] += nc  # TMR open: default safety timers
        chg[7] += n["PGOOD_N"]
        chg[9] += n["CHG_N"]
        chg[1] += n["CHG_TS"]
        chg[16] += n["CHG_ISET"]
        chg[12] += n["CHG_ILIM"]
        ntc = parts.passive("R", "NTC10k", "0402", "rt_charger")
        ntc[1] += n["CHG_TS"]
        ntc[2] += gnd
        res(PARAMS["charge_iset"], "CHG_ISET", "GND", "r_iset")
        res(PARAMS["charge_ilim"], "CHG_ILIM", "GND", "r_ilim")
        # EN1 high only while docked (ADR 0059). EN1 and EN2 have internal pull-downs of about 285 kOhm
        # (SLUS810N Table 7-1), so EN1 tied to OUT would draw OUT / 285 kOhm, about 15 uA, from the cell
        # all the time. From VBUS through 200 kOhm it reads 0.41-0.59 x VBUS: above VIH (1.4 V) on USB,
        # zero undocked, and about 5.4 V at the TVS's 9.2 V clamp, under EN1's 7 V rating (F-023).
        res("200k", "VBUS", "CHG_EN1", "r_chg_en1")
        # 1-10 uF at IN (Table 7-1). 2.2 uF keeps about 0.9 uF at 5 V; it stays an 0402, on the rail edge (F-020, F-064).
        cap("2.2u", "0402", "VBUS", "c_chg_in")
        # 4.7-47 uF on OUT and BAT (Table 7-1); a 4.7 uF 0402 X5R keeps about half of it at 4.2 V.
        cap("10u", "0603", "VSYS", "c_chg_out")
        cap("10u", "0603", "VBAT", "c_chg_bat")

    # --- Battery: connector, current-measurement jumper, reverse-polarity P-FET -------------
    with Group("battery_3v3"):
        bat = parts.make("jst_ph2", "j_battery", hand=True)
        bat[1] += n["BATT_CONN"]
        bat[2] += gnd
        bat["MP"] += nc
        jumper("BATT_CONN", "BATT_MEAS", "jp_battery")
        q_rev = parts.make("ao3401a", "q_battery_reverse")
        q_rev[3] += n["BATT_MEAS"]  # drain to the cell: the body diode conducts with correct polarity
        q_rev[2] += n["VBAT"]
        q_rev[1] += gnd  # VGS = -VBAT: on both ways, so charging works; off if the cell is reversed

        # --- 3.3 V LDO, enabled by the nRF -----------------------------------------------------
        ldo = parts.make("rt9080", "u_ldo")
        ldo[1] += n["VSYS"]
        ldo[2] += gnd
        ldo[3] += n["EN_3V3"]
        ldo[4] += nc
        ldo[5] += n["3V3_LDO"]
        res("1M", "EN_3V3", "GND", "r_ldo_en")  # off until the firmware enables it
        cap("1u", "0402", "VSYS", "c_ldo_in")
        cap("10u", "0603", "3V3_LDO", "c_ldo_out")
        jumper("3V3_LDO", "3V3", "jp_3v3")

    # --- RAK4630 (nRF52840 + SX1262) -------------------------------------------------------
    with Group("mcu"):
        mcu = parts.make("rak4630", "u_mcu")
        mcu_pins = {
            1: "VBUS_NRF",
            2: "USB_DN",
            3: "USB_DP",
            4: "I2C_SDA",
            5: "I2C_SCL",
            6: "GNSS_TXD",  # nRF RX <- GNSS TXD
            7: "GNSS_RXD_MCU",  # nRF TX -> 1 kOhm -> GNSS RXD
            9: "IMU_INT2",
            10: "EN_3V3",
            11: "IMU_INT1",
            13: "CHG_CE",  # P0.09, NFC1: UICR.NFCPINS set to GPIO (ADR 0124)
            17: "NRF_RESET",
            18: "SWCLK",
            19: "SWDIO",
            20: "3V3",
            21: "3V3",
            23: "CHG_N",
            24: "PGOOD_N",
            26: "GNSS_EN_N",
            27: "LED_K",
            28: "VIB_DRV",
            29: "QSPI_SCK",
            30: "QSPI_IO3",
            31: "QSPI_IO2",
            32: "QSPI_IO1",
            33: "QSPI_IO0",
            34: "QSPI_CS",
            39: "SOS_BTN",
            40: "GNSS_EXTINT",
            41: "BUZZER_DRV",
            43: "VDD_NRF",
            44: "VSYS",
        }
        for pad, net in mcu_pins.items():
            mcu[pad] += n[net]
        mcu[14, 16, 22, 35, 36, 38, 42] += gnd
        mcu[12] += nc  # P0.10 (NFC2) unused and undriven: 1-10 uA flow between NFC pads driven apart
        mcu[8, 25] += nc  # P0.17 and P1.01, free since the LIS2DH12 went (ADR 0139)
        mcu[15, 37] += nc  # RF pads disconnected on the IPEX build
        # Bulk on VBAT_SX, the SX1262's VBAT and VDD_IN, so its transmit current; VBAT_IO_SX feeds only its
        # I/O (RAK4630 schematic, page 1). RAK asks for no external decoupling: the 100 nF on the I/O pad is ours.
        cap("10u", "0603", "3V3", "c_sx_bulk", pin=mcu[20])
        cap("100n", "0402", "3V3", "c_sx", pin=mcu[21])
        cap("100n", "0402", "VSYS", "c_vddh")
        # The module's VBUS pad (nRF52840 VBUS) is rated 5.8 V, under the TVS's 6.4 V breakdown. A series
        # resistor into the module's own 4.7 uF (C42) and this 100 nF filters the hot-plugged cable's
        # ringing (ADR 0059). 2.2 Ohm, Nordic's reference value: the nRF allows at most 6 Ohm on VBUS,
        # cable included (PS v1.11 R_SOURCE,VBUS), so 10 Ohm was too much (ADR 0124).
        res("2.2R", "VBUS", "VBUS_NRF", "r_vbus_nrf")
        cap("100n", "0402", "VBUS_NRF", "c_vbus_nrf")

    # --- GNSS: MAX-M10S on UART, soft-start supply, u.FL antenna ----------------------------
    with Group("gnss"):
        q_gnss = parts.make("ao3401a", "q_gnss_switch")
        q_gnss[2] += n["3V3"]
        q_gnss[3] += n["GNSS_SW"]
        q_gnss[1] += n["GNSS_GATE"]
        # Off while the nRF pin floats: the pull-up once 3V3 is steady (reset, soft off), and c_gnss_cgs
        # while 3V3 ramps, against c_gnss_cgd pulling the gate towards the discharged GNSS_SW (spec 21.7).
        res(PARAMS["gnss_rpu"], "GNSS_GATE", "3V3", "r_gnss_pu")
        res(PARAMS["gnss_rg"], "GNSS_EN_N", "GNSS_GATE", "r_gnss_g")
        c_cgd = parts.passive("C", PARAMS["gnss_cgd"], "0402", "c_gnss_cgd")
        c_cgd[1] += n["GNSS_GATE"]
        c_cgd[2] += n["GNSS_SW"]
        c_cgs = parts.passive("C", PARAMS["gnss_cgs"], "0402", "c_gnss_cgs")
        c_cgs[1] += n["GNSS_GATE"]
        c_cgs[2] += n["3V3"]
        jumper("GNSS_SW", "GNSS_3V3", "jp_gnss")

        gnss = parts.make("max_m10s", "u_gnss", hand=True)
        gnss[1, 10, 12] += gnd
        # VCC and V_IO on one rail, 3.3 V design (integration manual Table 42): V_IO through the 0 Ohm link
        # r_gnss_vio, created last (below). Left out, pin 7 floats, as a Quectel L76K needs (ADR 0143).
        gnss[8] += n["GNSS_3V3"]
        gnss[7] += n["GNSS_VIO"]
        gnss[6] += n["3V3"]  # V_BCKP: hot starts while VCC is switched off
        gnss[2] += n["GNSS_TXD"]
        gnss[3] += n["GNSS_RXD"]
        gnss[5] += n["GNSS_EXTINT"]
        # RESET_N: internal pull-up. Cycling GNSS_3V3 restarts the receiver but keeps its backup RAM (the stored
        # configuration, clock and orbits) while V_BCKP is up (integration manual p. 73): a full reset is
        # UBX-CFG-RST, or switching 3V3 off. Nothing drives it: a test pad only, created last (below; F-011).
        gnss[9] += n["GNSS_RESET_N"]
        gnss[11] += n["GNSS_RF"]
        gnss[13] += nc
        gnss[14] += n["GNSS_VCC_RF"]
        gnss[4, 15, 16, 17] += nc
        gnss[18] += n["GNSS_SAFEBOOT_N"]  # internal pull-up; a test pad only (F-011)
        res("1k", "GNSS_RXD_MCU", "GNSS_RXD", "r_gnss_rxd")
        # Bulk on VCC, the core and RF supply with the dynamic current (integration manual 4.1.1); V_IO feeds
        # the I/O and clock through the link. u-blox shows no capacitors (Fig. 35).
        cap("4.7u", "0402", "GNSS_3V3", "c_gnss_bulk", pin=gnss[8])
        retire("C")  # C13: the 100 nF on V_IO, removed for the link (ADR 0143)
        cap("100n", "0402", "3V3", "c_gnss_bckp")
        # Antenna -> bias-T tap -> 47 pF DC block -> SAW -> RF_IN: the SAW-LNA-SAW front end of the
        # integration manual's Fig. 37, against the tag's own 869 MHz transmitter (ADR 0124). The SAW
        # takes no DC (B4300 data sheet: VDC 0 V), hence the block; RF_IN is DC-blocked inside.
        ufl = parts.make("ufl", "j_gnss_antenna", hand=True)
        ufl[1] += n["GNSS_ANT"]
        ufl[2] += gnd
        saw = parts.make("b39162b4300", "fl_gnss_saw")
        saw[1] += n["GNSS_SAW"]
        saw[4] += n["GNSS_RF"]
        saw[2, 3, 5] += gnd
        # Active-antenna bias-T on the antenna side, not fitted: VCC_RF -> R -> node -> L -> antenna, the
        # capacitor from the node to GND (integration manual Fig. 28, p. 80). Do not fit it as it is: into a
        # shorted antenna 10 Ohm passes 0.33 A, about 1 W in an 0402, and VCC_RF sources 250 mA at most (data
        # sheet Table 12). u-blox's 10 Ohm circuit has a supervisor that cuts the supply (Fig. 37); this has none.
        r_bias = parts.passive("R", "10R", "0402", "r_gnss_bias", dnp=True)
        r_bias[1] += n["GNSS_VCC_RF"]
        r_bias[2] += n["GNSS_BIAS"]
        l_bias = parts.passive("L", "27n", "0402", "l_gnss_bias", dnp=True)
        l_bias[1] += n["GNSS_BIAS"]
        l_bias[2] += n["GNSS_ANT"]
        c_bias = parts.passive("C", "10n", "0402", "c_gnss_bias", dnp=True)
        c_bias[1] += n["GNSS_BIAS"]
        c_bias[2] += gnd

    # --- Sensors on I2C ---------------------------------------------------------------------
    with Group("sensors"):
        res("4.7k", "I2C_SDA", "3V3", "r_sda")
        res("4.7k", "I2C_SCL", "3V3", "r_scl")

        retire("U", "C")  # U5 and C16: the LIS2DH12 and its capacitor, removed (ADR 0139)

        imu = parts.make("lsm6dsv", "u_imu")
        imu[5, 8] += n["3V3"]
        imu[6, 7] += gnd
        imu[12] += n["3V3"]  # CS high: I2C
        imu[1] += gnd  # SA0 low: address 0x6A
        imu[2, 3] += gnd  # SDx/SCx: analog hub and Qvar unused
        imu[10, 11] += nc
        imu[13] += n["I2C_SCL"]
        imu[14] += n["I2C_SDA"]
        imu[4] += n["IMU_INT1"]
        imu[9] += n["IMU_INT2"]
        cap("100n", "0402", "3V3", "c_imu_vdd", pin=imu[8])
        cap("100n", "0402", "3V3", "c_imu_vddio", pin=imu[5])

        retire("U", "R", "C")  # U7, R13 and C19: the SPA06-003, its SDO pull-up and its capacitor (ADR 0139)

    # --- Session-log flash on QSPI ----------------------------------------------------------
    with Group("flash"):
        flash = parts.make("p25q32sh", "u_flash")
        flash[8] += n["3V3"]
        flash[4] += gnd
        flash[1] += n["QSPI_CS"]
        flash[6] += n["QSPI_SCK"]
        flash[5] += n["QSPI_IO0"]
        flash[2] += n["QSPI_IO1"]
        flash[3] += n["QSPI_IO2"]
        flash[7] += n["QSPI_IO3"]
        res("100k", "QSPI_CS", "3V3", "r_flash_cs")  # deselected while the nRF pin floats
        cap("100n", "0402", "3V3", "c_flash")

    # --- Rider interface: SOS button, buzzer, vibration motor, LED --------------------------
    with Group("rider"):
        btn = parts.board_only("Button", "j_button")
        btn[1] += n["SOS_WIRE"]  # to the nRF through ESD protection and 1 kOhm, below; active low (spec 10)
        btn[2] += gnd

        buz = parts.make("mlt8540h", "bz_buzzer", hand=True)
        buz[1] += n["VSYS"]  # 2.5-4.5 V operating; VSYS is 3.0-4.4 V
        buz[2] += n["BUZZER_NEG"]
        q_buz = parts.make("ao3400a", "q_buzzer")
        q_buz[3] += n["BUZZER_NEG"]
        q_buz[2] += gnd
        q_buz[1] += n["BUZZER_DRV"]
        res("100k", "BUZZER_DRV", "GND", "r_buzzer_pd")
        d_buz = parts.make("d1n4148w", "d_buzzer")
        d_buz[1] += n["VSYS"]
        d_buz[2] += n["BUZZER_NEG"]

        vib = parts.board_only("Motor", "j_motor")
        vib[1] += n["3V3"]
        vib[2] += n["VIB_NEG"]
        q_vib = parts.make("ao3400a", "q_motor")
        q_vib[3] += n["VIB_NEG"]
        q_vib[2] += gnd
        q_vib[1] += n["VIB_DRV"]
        res("100k", "VIB_DRV", "GND", "r_motor_pd")
        d_vib = parts.make("d1n4148w", "d_motor")
        d_vib[1] += n["3V3"]
        d_vib[2] += n["VIB_NEG"]

        led = parts.make("led_red", "d_led")
        led[1] += n["LED_K"]
        led[2] += n["LED_A"]
        res("1k", "3V3", "LED_A", "r_led")

        # The button is the one input wired off the board, to a button in the enclosure wall: an ESD array
        # at its pad (both lines on the wire, so a bridge between them is harmless) and 1 kOhm into the nRF
        # pin. Pressed, the pin reads 3.3 V x 1 kOhm / (1 kOhm + 13 kOhm pull-up) = 0.24 V, a solid low and
        # a valid SENSE wake from System OFF (ADR 0059).
        esd_btn = parts.make("h5vu13u", "d_button_esd")
        esd_btn[1, 2] += n["SOS_WIRE"]
        esd_btn[3] += gnd
        res("1k", "SOS_WIRE", "SOS_BTN", "r_button")

    # --- Debug: Tag-Connect TC2030 (ARM SWD pinout) and test points --------------------------
    with Group("debug"):
        swd = parts.board_only("TC2030", "j_swd")
        swd[1] += n["VDD_NRF"]  # the probe's reference is the nRF's own VDD
        swd[2] += n["SWDIO"]
        swd[3] += n["NRF_RESET"]
        swd[4] += n["SWCLK"]
        swd[5] += gnd
        swd[6] += nc
        for net in ("VSYS", "VBAT", "3V3", "GNSS_3V3", "VDD_NRF", "GND"):
            testpoint(net, f"tp_{net.lower()}")

    # --- Added after the rev B layout (ADR 0124) ----------------------------------------------
    # SKiDL numbers parts in creation order, and the board takes netlist changes by reference
    # (Import Netlist, spec 21.9). Parts added later are created here, last, so every earlier
    # reference stays put; the schematic draws each beside its block (`schematic_layout.py`).
    with Group("usb_charger"):
        res("100k", "CHG_CE", "GND", "r_chg_ce")  # CE pull-down: charging enabled by default
    with Group("gnss"):
        c_block = parts.passive("C", "47p", "0402", "c_gnss_dc_block")  # DC block ahead of the SAW
        c_block[1] += n["GNSS_ANT"]
        c_block[2] += n["GNSS_SAW"]
        res("0R", "GNSS_VIO", "GNSS_3V3", "r_gnss_vio")  # V_IO link: fitted for a MAX, open for an L76K (ADR 0143)
        # Access for a stuck receiver: pull to GND by hand (F-011). On an L76K pin 18 is SET, also left open.
        testpoint("GNSS_RESET_N", "tp_gnss_reset_n")
        testpoint("GNSS_SAFEBOOT_N", "tp_gnss_safeboot_n")
    with Group("rider"):
        # Brush noise stays at the motor pads, off the rail the SX1262 and the GNSS share (F-059).
        cap("100n", "0402", "3V3", "c_motor", pin=vib[1])

    return Board(circuit=circuit, mcu=mcu)


_NET_NAMES = (
    "GND",
    "VBUS",
    "VBUS_NRF",
    "USB_DN",
    "USB_DP",
    "VSYS",
    "VBAT",
    "BATT_CONN",
    "BATT_MEAS",
    "PGOOD_N",
    "CHG_N",
    "CHG_TS",
    "CHG_ISET",
    "CHG_ILIM",
    "CHG_EN1",
    "CHG_CE",
    "EN_3V3",
    "3V3_LDO",
    "3V3",
    "VDD_NRF",
    "NRF_RESET",
    "SWCLK",
    "SWDIO",
    "I2C_SDA",
    "I2C_SCL",
    "GNSS_TXD",
    "GNSS_RXD",
    "GNSS_RXD_MCU",
    "GNSS_EXTINT",
    "GNSS_EN_N",
    "GNSS_GATE",
    "GNSS_SW",
    "GNSS_3V3",
    "GNSS_VIO",
    "GNSS_RESET_N",
    "GNSS_SAFEBOOT_N",
    "GNSS_RF",
    "GNSS_ANT",
    "GNSS_SAW",
    "GNSS_VCC_RF",
    "GNSS_BIAS",
    "IMU_INT1",
    "IMU_INT2",
    "QSPI_SCK",
    "QSPI_CS",
    "QSPI_IO0",
    "QSPI_IO1",
    "QSPI_IO2",
    "QSPI_IO3",
    "SOS_BTN",
    "SOS_WIRE",
    "BUZZER_DRV",
    "BUZZER_NEG",
    "VIB_DRV",
    "VIB_NEG",
    "LED_K",
    "LED_A",
)

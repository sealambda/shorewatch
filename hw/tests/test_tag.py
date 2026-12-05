"""Tag rev B's circuit: the board passes every rule, and every rule catches a planted fault (spec 21.3)."""

import pytest

from beacon_hw import checks, export, footprints, parts, tag


def run(board: tag.Board) -> list[checks.Finding]:
    return checks.run_all(board.circuit, tag.NET_VMAX, tag.DEFAULT_VMAX, tag.RAILS)


def rules(board: tag.Board) -> set[str]:
    return {f.rule for f in run(board)}


def part(board: tag.Board, tag_name: str):
    return next(p for p in board.circuit.parts if p.tag == tag_name)


def net(board: tag.Board, name: str):
    return next(n for n in board.circuit.get_nets() if n.name == name)


@pytest.fixture
def board() -> tag.Board:
    return tag.build()


def test_board_passes_every_rule(board):
    assert run(board) == []


def test_missing_decoupling_is_caught(board):
    """Without its capacitor VCC fails, and so does V_IO, which C12 serves through the 0 Ohm link (ADR 0143)."""
    for pin in part(board, "c_gnss_bulk").pins:
        pin.disconnect()
    gnss = part(board, "u_gnss")
    assert [f.where for f in run(board) if f.rule == "decoupling"] == [f"{gnss.ref}.7 V_IO", f"{gnss.ref}.8 VCC"]


def test_two_capacitors_on_one_of_two_supply_pins_are_caught(board):
    """The IMU's VDD capacitor named for VDD_IO, as the schematic once drew it: VDD goes unnamed."""
    imu = part(board, "u_imu")
    part(board, "c_imu_vdd").serves = imu[5]
    assert [f.where for f in run(board)] == [f"{imu.ref}.8 VDD"]


def test_missing_i2c_pullup_is_caught(board):
    for pin in part(board, "r_sda").pins:
        pin.disconnect()
    assert "pullups" in rules(board)


def test_pin_above_abs_max_is_caught(board):
    gnss = part(board, "u_gnss")
    gnss[5].disconnect()
    gnss[5] += net(board, "VSYS")
    found = [f for f in run(board) if f.rule == "voltages"]
    assert any("EXTINT" in f.where and "abs max 3.6" in f.message for f in found)


def test_underrated_capacitor_is_caught(board):
    c = parts.passive("C", "22u", "0603", "c_planted")  # rated 6.3 V
    c[1] += net(board, "VBUS")
    c[2] += net(board, "GND")
    assert not any(f.rule == "voltages" for f in run(board))  # VBUS reaches 5.5 V
    found = checks.voltages(board.circuit, {**tag.NET_VMAX, "VBUS": 9.2}, tag.DEFAULT_VMAX)
    assert any(f.where == c.ref and "rated 6.3" in f.message for f in found)


def test_unconnected_pin_is_caught(board):
    part(board, "u_gnss")[1].disconnect()
    assert any(f.rule == "connections" and "unconnected" in f.message for f in run(board))


def test_wired_no_connect_pin_is_caught(board):
    part(board, "u_gnss")[16] += net(board, "I2C_SDA")  # SDA is NC on MAX-M11N, so the table marks it nc
    assert any(f.rule == "connections" and "no-connect pin wired" in f.message for f in run(board))


def test_ground_pin_on_another_net_is_caught(board):
    imu = part(board, "u_imu")
    imu[6].disconnect()
    imu[6] += net(board, "3V3")
    assert any(f.rule == "connections" and "ground pin" in f.message for f in run(board))


def test_two_power_outputs_on_one_net_are_caught(board):
    ldo = part(board, "u_ldo")
    ldo[5].disconnect()
    ldo[5] += net(board, "VSYS")
    assert "power_drivers" in rules(board)


def test_footprint_pin_mismatch_is_caught(board):
    part(board, "u_ldo").footprint = "Package_TO_SOT_SMD:SOT-23"
    assert any(f.rule == "footprint_pads" and "pins without pads" in f.message for f in run(board))


def test_missing_lcsc_number_is_caught(board):
    del part(board, "u_ldo").fields["LCSC"]
    assert any(f.rule == "metadata" and "no LCSC" in f.message for f in run(board))


def test_overlap_check_catches_the_easyeda_rak4630_side_pads():
    # easyeda2kicad 1.0.1 for C32315253: side pads 0.9 x 1.3 mm with the long side along the edge, 1.2 mm pitch.
    pads = [footprints.Pad("14", -11.5, -5.41, 0.9, 1.3), footprints.Pad("15", -11.5, -4.21, 0.9, 1.3)]
    assert footprints.overlaps(pads) == [("14", "15")]


def test_overlap_check_honours_rotation():
    a = footprints.Pad("1", 0.0, 0.0, 0.4, 1.3, rot=90)
    b = footprints.Pad("2", 0.0, 0.6, 0.4, 1.3, rot=90)
    assert footprints.overlaps([a, b]) == []
    assert footprints.overlaps([a, footprints.Pad("2", 0.0, 0.6, 0.4, 1.3)]) == [("1", "2")]


def test_rak4630_footprint_matches_rak_drawing():
    pads = {p.num: p for p in footprints.rak4630_pads()}
    assert len(pads) == 44
    # Pad 13 is 5.30 mm from the left edge, pad 23 2.80 mm, pad 14 2.09 mm from the top,
    # pad 44 2.15 mm from the top; pads reach 0.52 mm past the 23 x 15 mm outline.
    assert pads["13"].x == pytest.approx(-11.5 + 5.30)
    assert pads["23"].x == pytest.approx(-11.5 + 2.80)
    assert pads["14"].y == pytest.approx(-7.5 + 2.09)
    assert pads["44"].y == pytest.approx(-7.5 + 2.15)
    assert pads["1"].y - pads["1"].h / 2 == pytest.approx(-7.5 - 0.52)
    assert pads["16"].y - pads["15"].y == pytest.approx(2.4)
    assert pads["37"].y - pads["38"].y == pytest.approx(2.4)


def test_generated_files_are_current(board):
    assert footprints.write_all(check=True) == []
    assert export.PINMAP_RS.read_text() == export.pinmap_rs(board)
    assert export.REVIEW_MD.read_text() == export.review(board)


def test_pin_map_keeps_the_wisblock_pins_firmware_already_uses(board):
    pins = export.pinmap(board)
    assert pins["I2C_SDA"] == (0, 13) and pins["I2C_SCL"] == (0, 14)
    assert pins["SOS_BTN"] == (0, 31)
    assert pins["IMU_INT1"] == (0, 21)  # the impact interrupt, on the WisBlock's accelerometer pin (ADR 0139)
    # QSPI flash on the WisBlock slot SPI pins (ADR 0054): CS P0.26, SCK P0.03, IO0 P0.30, IO1 P0.29.
    assert pins["QSPI_CS"] == (0, 26) and pins["QSPI_SCK"] == (0, 3)
    assert pins["QSPI_IO0"] == (0, 30) and pins["QSPI_IO1"] == (0, 29)
    # One NFC pin, P0.09, drives the charger's CE (ADR 0124); P0.10 stays unused and undriven, since
    # NFC pads driven to different levels leak 1-10 uA into each other (PS INFC_LEAK).
    assert pins["CHG_CE"] == (0, 9)
    assert (0, 10) not in pins.values()


def test_bom_has_only_assemblable_lines(board):
    rows = export.bom_rows(board)
    assert all(r["LCSC"].startswith("C") for r in rows)
    assert {r["JLC"] for r in rows} <= set(parts.JLC_CLASSES)
    # Not fitted: the active-antenna bias-T.
    assert not any(r["Comment"] == "27n" for r in rows)

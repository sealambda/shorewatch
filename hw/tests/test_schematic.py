"""Generated schematic (spec 21.2, ADRs 0065 and 0103): symbols from the tables, checked against the netlist."""

import shutil

import pytest

from beacon_hw import env, parts, schematic, sexp, symbols, tag

needs_kicad = pytest.mark.skipif(shutil.which("kicad-cli") is None, reason="kicad-cli not installed (spec 4)")


@pytest.fixture(scope="module")
def board() -> tag.Board:
    return tag.build()


@pytest.fixture(scope="module")
def sheets(board) -> dict[str, str]:
    return schematic.render(board)


def _table_keys() -> list[str]:
    return sorted(p.stem for p in parts.table_dir().glob("*.toml") if p.stem not in parts.NOT_PARTS)


def test_every_table_pin_is_on_its_symbol_with_its_end_on_the_grid():
    syms = schematic.Symbols()
    for key in _table_keys():
        spec = parts.load(key)
        sym = syms.get(f"{symbols.LIB_NAME}:{spec.mpn}")
        assert set(sym.pins) == {p.num for p in spec.pins}, key
        for pin in sym.pins.values():
            assert round(pin.x / symbols.GRID, 6).is_integer(), (key, pin)
            assert round(pin.y / symbols.GRID, 6).is_integer(), (key, pin)


def test_only_pins_sharing_a_name_and_role_are_stacked():
    syms = schematic.Symbols()
    for key in _table_keys():
        spec = parts.load(key)
        sym = syms.get(f"{symbols.LIB_NAME}:{spec.mpn}")
        at: dict[tuple[float, float], set] = {}
        for pin in sym.pins.values():
            p = spec.pin(pin.num)
            at.setdefault((pin.x, pin.y), set()).add((p.name, p.role))
        assert all(len(v) == 1 for v in at.values()), key


def test_generated_files_are_current(board):
    assert symbols.write(check=True) == []
    assert schematic.write(board, check=True) == []


def test_render_is_repeatable(board, sheets):
    assert schematic.render(board) == sheets
    assert not any("(date" in text for text in sheets.values())


def test_every_block_has_a_sheet_and_every_part_is_drawn_once(board, sheets):
    refs = []
    for text in sheets.values():
        tree = sexp.parse(text)
        for sym in sexp.find_all(tree, "symbol"):
            ref = next(str(p[2]) for p in sexp.find_all(sym, "property") if p[1] == "Reference")
            if not ref.startswith("#"):
                refs.append(ref)
    assert sorted(refs) == sorted(p.ref for p in board.circuit.parts)
    assert set(sheets) == {f"{schematic.PROJECT}.kicad_sch"} | {
        f"{schematic.PROJECT}_{k}.kicad_sch" for k in schematic.SHEETS
    }


def test_a_lone_resistor_on_a_pin_is_wired_to_it(sheets):
    """R2 (ISET) is the only other member of its net: a wire, no label."""
    text = sheets[f"{schematic.PROJECT}_power.kicad_sch"]
    assert '"CHG_ISET"' not in text


def test_two_pin_parts_sit_on_their_ic(board):
    """Decoupling, pulls, straps and series parts are wired to their IC's pins. Only the LED and its
    resistor stand apart (no IC pin on their nets), and only the charger's output capacitor sits
    beside its IC unwired (the ILIM resistor's text covers the OUT row)."""
    syms = schematic.Symbols()
    hung, apart, beside = {}, set(), set()
    for block in schematic._blocks(board).values():
        for p in schematic._cluster(block, syms):
            hung[p.part.tag] = {s.part.tag for s in p.sats}
            beside |= {s.part.tag for s in p.sats if not s.wired and len(s.part.pins) == 2}
            if len(p.part.pins) == 2:
                apart.add(p.part.tag)
    assert {"c_ldo_in", "c_ldo_out", "r_ldo_en", "jp_3v3"} <= hung["u_ldo"]
    assert {"c_sx_bulk", "c_sx", "c_vddh", "c_vbus_nrf", "r_vbus_nrf"} <= hung["u_mcu"]
    assert {"c_gnss_bulk", "c_gnss", "c_gnss_bckp"} <= hung["u_gnss"]
    assert {"r_gnss_pu", "r_gnss_g", "c_gnss_cgs", "c_gnss_cgd", "jp_gnss"} <= hung["q_gnss_switch"]
    assert {"r_buzzer_pd", "bz_buzzer", "d_buzzer"} <= hung["q_buzzer"]
    assert apart == {"d_led"}
    assert beside == {"c_chg_out"}


def test_a_capacitor_hangs_from_the_pin_it_decouples(board, monkeypatch):
    """Two capacitors on one rail of one IC: each on the pin `tag.py` names (IMU, radio, GNSS)."""
    hung = {}
    chain = schematic._chain

    def spy(root, start, free):
        hung.update({p.tag: f"{start.owner.part.tag}.{start.pin.num}" for p, *_ in start.hangs})
        return chain(root, start, free)

    monkeypatch.setattr(schematic, "_chain", spy)
    syms = schematic.Symbols()
    for block in schematic._blocks(board).values():
        schematic._cluster(block, syms)
    assert hung["c_imu_vdd"] == "u_imu.8"
    assert hung["c_imu_vddio"] == "u_imu.5"
    assert (hung["c_sx_bulk"], hung["c_sx"]) == ("u_mcu.20", "u_mcu.21")
    assert (hung["c_gnss_bulk"], hung["c_gnss"]) == ("u_gnss.8", "u_gnss.7")


def test_no_point_on_a_sheet_belongs_to_two_nets(sheets):
    """Labels, power symbols and no-connect flags never share a point unless they name the same net,
    and nothing lands inside a wire, where KiCad would connect it."""
    for name, text in sheets.items():
        tree = sexp.parse(text)
        owner: dict[tuple[float, float], str] = {}

        def claim(at, net, name=name, owner=owner):
            pt = (round(float(at[1]), 3), round(float(at[2]), 3))
            assert owner.setdefault(pt, net) == net, f"{name}: {pt} is both {owner[pt]} and {net}"

        for kind in ("global_label", "label"):
            for label in sexp.find_all(tree, kind):
                claim(sexp.find(label, "at"), str(label[1]))
        for nc in sexp.find_all(tree, "no_connect"):
            claim(sexp.find(nc, "at"), "<no connect>")
        for sym in sexp.find_all(tree, "symbol"):
            if str(sexp.find(sym, "lib_id")[1]) in ("power:GND", "power:VCC"):
                value = next(str(p[2]) for p in sexp.find_all(sym, "property") if p[1] == "Value")
                claim(sexp.find(sym, "at"), value)

        wires = []
        for wire in sexp.find_all(tree, "wire"):
            (_, x0, y0), (_, x1, y1) = sexp.find_all(sexp.find(wire, "pts"), "xy")
            wires.append((float(x0), float(y0), float(x1), float(y1)))
        ends = {(round(w[i], 3), round(w[i + 1], 3)) for w in wires for i in (0, 2)}
        for j in sexp.find_all(tree, "junction"):
            at = sexp.find(j, "at")
            assert (round(float(at[1]), 3), round(float(at[2]), 3)) in ends, f"{name}: junction off a wire end"
        for x0, y0, x1, y1 in wires:
            steps = round(max(abs(x1 - x0), abs(y1 - y0)) / schematic.GRID)
            for i in range(1, steps):
                pt = (round(x0 + (x1 - x0) * i / steps, 3), round(y0 + (y1 - y0) * i / steps, 3))
                assert pt not in owner and pt not in ends, f"{name}: {pt} lands inside a wire"


def test_every_sheet_is_a4(sheets):
    assert all('(paper "A4")' in text for text in sheets.values())


def test_power_flags_name_real_nets(board):
    nets = {n.name for n in board.circuit.nets}
    assert set(schematic.POWER_FLAGS) <= nets


@needs_kicad
def test_committed_schematic_matches_the_netlist_and_passes_erc(board):
    assert schematic.parity(board) == []
    assert schematic.erc() == []


def _mutated_parity(board, sheets, tmp_path, sheet: str, old: str, new: str) -> list[str]:
    """Parity of the schematic with `old` replaced by `new` once on `sheet`."""
    (tmp_path / "lib").symlink_to(env.LIB_DIR)
    proj = tmp_path / "tag"
    proj.mkdir()
    shutil.copyfile(schematic.SCH_DIR / f"{schematic.PROJECT}.kicad_pro", proj / f"{schematic.PROJECT}.kicad_pro")
    (proj / "sym-lib-table").write_text(schematic.sym_lib_table())
    (proj / "fp-lib-table").write_text(schematic.fp_lib_table())
    for name, text in sheets.items():
        if name.endswith(f"_{sheet}.kicad_sch"):
            assert old in text
            text = text.replace(old, new, 1)
        (proj / name).write_text(text)
    return schematic.parity(board, proj / f"{schematic.PROJECT}.kicad_sch")


@needs_kicad
def test_parity_catches_a_label_on_the_wrong_net(board, sheets, tmp_path):
    problems = _mutated_parity(board, sheets, tmp_path, "mcu", '(label "GNSS_BIAS"', '(label "GNSS_ANT"')
    assert any("GNSS_BIAS" in p for p in problems), problems


@needs_kicad
def test_parity_catches_a_net_split_across_sheets(board, sheets, tmp_path):
    """A cross-sheet net drawn as a local label on one sheet is two nets with one name."""
    old = '(global_label "CHG_N"\n\t\t(shape output)'  # its one label on the sheet; a local label has no shape
    problems = _mutated_parity(board, sheets, tmp_path, "power", old, '(label "CHG_N"')
    assert any("CHG_N is split" in p for p in problems), problems

"""Generated schematic (spec 21.2, ADR 0065): symbols from the tables, labels only, checked against the netlist."""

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
        f"{schematic.PROJECT}_{k}.kicad_sch" for k in tag.SHEETS
    }


def test_no_point_on_a_sheet_belongs_to_two_nets(sheets):
    """Labels, ground symbols and no-connect flags never share a point unless they name the same net."""
    for name, text in sheets.items():
        tree = sexp.parse(text)
        owner: dict[tuple[float, float], str] = {}

        def claim(at, net, name=name, owner=owner):
            pt = (round(float(at[1]), 3), round(float(at[2]), 3))
            assert owner.setdefault(pt, net) == net, f"{name}: {pt} is both {owner[pt]} and {net}"

        for label in sexp.find_all(tree, "global_label"):
            claim(sexp.find(label, "at"), str(label[1]))
        for nc in sexp.find_all(tree, "no_connect"):
            claim(sexp.find(nc, "at"), "<no connect>")
        for sym in sexp.find_all(tree, "symbol"):
            if str(sexp.find(sym, "lib_id")[1]) == "power:GND":
                claim(sexp.find(sym, "at"), "GND")


def test_power_flags_name_real_nets(board):
    nets = {n.name for n in board.circuit.nets}
    assert set(schematic.POWER_FLAGS) <= nets


@needs_kicad
def test_committed_schematic_matches_the_netlist_and_passes_erc(board):
    assert schematic.parity(board) == []
    assert schematic.erc() == []


@needs_kicad
def test_parity_catches_a_label_on_the_wrong_net(board, sheets, tmp_path):
    (tmp_path / "lib").symlink_to(env.LIB_DIR)
    proj = tmp_path / "tag"
    proj.mkdir()
    shutil.copyfile(schematic.SCH_DIR / f"{schematic.PROJECT}.kicad_pro", proj / f"{schematic.PROJECT}.kicad_pro")
    (proj / "sym-lib-table").write_text(schematic.sym_lib_table())
    (proj / "fp-lib-table").write_text(schematic.fp_lib_table())
    for name, text in sheets.items():
        if name.endswith("_gnss.kicad_sch"):
            text = text.replace('(global_label "GNSS_VCC_RF"', '(global_label "GNSS_RF"', 1)
        (proj / name).write_text(text)
    problems = schematic.parity(board, proj / f"{schematic.PROJECT}.kicad_sch")
    assert any("GNSS_VCC_RF" in p for p in problems), problems

"""Generated schematic (spec 21.2, ADRs 0065, 0103 and 0141): drawn from the layout, checked against the netlist."""

import copy
import re
import shutil

import pytest

from beacon_hw import env, parts, schematic, schematic_layout, sexp, symbols, tag

needs_kicad = pytest.mark.skipif(shutil.which("kicad-cli") is None, reason="kicad-cli not installed (spec 4)")


@pytest.fixture(scope="module")
def board() -> tag.Board:
    return tag.build()


@pytest.fixture(scope="module")
def sheets(board) -> dict[str, str]:
    return schematic.render(board)


def _table_keys(stock: bool) -> list[str]:
    """Part tables drawn as our IC boxes, or (`stock`) with KiCad's own symbol."""
    keys = sorted(p.stem for p in parts.table_dir().glob("*.toml") if p.stem not in parts.NOT_PARTS)
    return [k for k in keys if ("symbol" in parts.load(k).extra) == stock]


def test_every_ic_pin_is_on_its_box_with_its_end_on_the_grid():
    syms = schematic.Symbols()
    for key in _table_keys(stock=False):
        spec = parts.load(key)
        sym = syms.get(f"{symbols.LIB_NAME}:{spec.mpn}")
        assert set(sym.pins) == {p.num for p in spec.pins}, key
        for pin in sym.pins.values():
            assert round(pin.x / symbols.GRID, 6).is_integer(), (key, pin)
            assert round(pin.y / symbols.GRID, 6).is_integer(), (key, pin)


def test_every_ic_pin_is_drawn_none_stacked_or_hidden():
    """A reviewer sees every ground and supply pad (ADR 0141): no pin hides under another."""
    syms = schematic.Symbols()
    for key in _table_keys(stock=False):
        spec = parts.load(key)
        sym = syms.get(f"{symbols.LIB_NAME}:{spec.mpn}")
        assert not any(pin.hidden for pin in sym.pins.values()), key
        assert len({(pin.x, pin.y) for pin in sym.pins.values()}) == len(sym.pins), key


def test_a_side_listing_a_name_more_often_than_its_pins_fails():
    spec = parts.load("lsm6dsv")
    sides = {**spec.extra["sides"], "bottom": ["GND", "GND", "GND"]}
    with pytest.raises(ValueError, match="GND is listed more often"):
        symbols.symbol(spec.mpn, spec.prefix, spec.footprint, spec.datasheet, list(spec.pins), sides)


# A stock symbol's pin name -> the table names it may stand for. Pins whose stock name says nothing
# (Pin_1, A1, unnamed) are matched by number only.
_MEANS = {"K": {"K", "IO1", "IO2"}, "A": {"A", "GND"}, "G": {"G"}, "S": {"S"}, "D": {"D"}}
_MEANS |= {"+": {"POS"}, "-": {"NEG"}, "In": {"SIG"}, "Ext": {"GND"}}


def test_stock_symbols_match_their_tables_pad_for_pad():
    """KiCad's symbol stands for our pad table: the same pad numbers, and the same pin where it names one."""
    syms = schematic.Symbols()
    for key in _table_keys(stock=True):
        spec = parts.load(key)
        sym = syms.get(spec.extra["symbol"])
        assert set(sym.pins) == {p.num for p in spec.pins}, key
        for num, pin in sym.pins.items():
            if pin.name in _MEANS:
                assert spec.pin(num).name in _MEANS[pin.name], (key, num, pin.name, spec.pin(num).name)
    for name, b in parts.BOARD_ONLY.items():
        assert set(syms.get(b.symbol).pins) == {str(i + 1) for i in range(len(b.pins))}, name


def test_generated_files_are_current(board):
    assert symbols.write(check=True) == []
    assert schematic.write(board, check=True) == []


def test_render_is_repeatable(board, sheets):
    assert schematic.render(board) == sheets
    assert all(f'(date "{schematic.DATE}")' in text for text in sheets.values())  # the release date, fixed


def test_every_part_is_drawn_once(board, sheets):
    refs = []
    for text in sheets.values():
        tree = sexp.parse(text)
        for sym in sexp.find_all(tree, "symbol"):
            ref = next(str(p[2]) for p in sexp.find_all(sym, "property") if p[1] == "Reference")
            if not ref.startswith("#"):
                refs.append(ref)
    assert sorted(refs) == sorted(p.ref for p in board.circuit.parts)
    assert set(sheets) == {f"{schematic.PROJECT}.kicad_sch"} | {
        f"{schematic.PROJECT}_{k}.kicad_sch" for k in schematic_layout.SHEETS
    }


def test_a_resistor_on_a_pin_is_wired_to_it(sheets):
    """R2 (ISET) hangs from its pin on a wire: the net needs no label."""
    text = sheets[f"{schematic.PROJECT}_power.kicad_sch"]
    assert '"CHG_ISET"' not in text


def test_every_decoupling_capacitor_is_wired_to_its_pin(board, sheets):
    """A capacitor from a supply net to GND reaches by wire the pin it serves (`cap(pin=)`), else a supply pin of
    its net on its sheet: a reader follows the wire, not a rail symbol (spec 21.2)."""
    by_tag = {p.tag: p for p in board.circuit.parts}
    syms = schematic.Symbols()
    checked = []
    for key, layout in schematic_layout.SHEETS.items():
        placed: dict = {}
        schematic._place(layout, by_tag, syms, placed)
        root: dict = {}

        def find(pt, root=root):
            while root.get(pt, pt) != pt:
                pt = root[pt]
            return pt

        def end(pin, placed=placed):
            return tuple(round(v, 3) for v in placed[pin.part.tag].end(pin.num))

        tree = sexp.parse(sheets[f"{schematic.PROJECT}_{key}.kicad_sch"])
        for wire in sexp.find_all(tree, "wire"):  # split at every joint, so wires meet only at their ends
            (_, x0, y0), (_, x1, y1) = sexp.find_all(sexp.find(wire, "pts"), "xy")
            a, b = (round(float(x0), 3), round(float(y0), 3)), (round(float(x1), 3), round(float(y1), 3))
            root[find(a)] = find(b)
        for cap in (p.part for p in placed.values()):
            nets = {p.net.name: p for p in cap.pins if p.is_connected()}
            if cap.ref_prefix != "C" or len(nets) != 2 or "GND" not in nets:
                continue
            rail = nets[next(n for n in nets if n != "GND")]
            serves = getattr(cap, "serves", None)
            targets = [serves] if serves is not None else rail.net.pins
            targets = [
                q
                for q in targets
                if q.part is not cap
                and q.part.tag in placed
                and (spec := parts.spec_of(q.part))
                and spec.pin(q.num).role.startswith("pwr")
            ]
            if targets:
                assert any(find(end(rail)) == find(end(q)) for q in targets), f"{cap.ref} has no wire to its pin"
                checked.append(cap.ref)
    assert {"C6", "C7", "C8", "C9", "C12", "C13", "C14", "C17", "C18", "C20"} <= set(checked)


def _with_layout(monkeypatch, sheet: str, edit) -> None:
    """Render from a copy of the layout with `edit` applied to one sheet."""
    sheets = copy.deepcopy(schematic_layout.SHEETS)
    edit(sheets[sheet])
    monkeypatch.setattr(schematic.schematic_layout, "SHEETS", sheets)


def test_a_part_the_layout_does_not_place_stops_the_build(board, monkeypatch):
    _with_layout(monkeypatch, "power", lambda s: s["parts"].pop("r_iset"))
    with pytest.raises(ValueError, match=r"not placed \['r_iset'\]"):
        schematic.render(board)


def test_a_wire_through_a_pin_stops_the_build(board, monkeypatch):
    """A wire across R2's pin end would connect it in KiCad: the layout must end the wire there instead."""
    _with_layout(monkeypatch, "power", lambda s: s["wires"].append([("r_iset.1", -2.54, 0), ("r_iset.1", 2.54, 0)]))
    with pytest.raises(ValueError, match="runs through the pin end"):
        schematic.render(board)


def test_a_label_stub_landing_on_a_pin_stops_the_build(board, monkeypatch):
    """Without the wire from ISET to R2, each pin's label stub would end on the other: the two need a wire."""
    _with_layout(monkeypatch, "power", lambda s: s["wires"].remove(["u_charger.ISET", "r_iset.1"]))
    with pytest.raises(ValueError, match="draw a wire"):
        schematic.render(board)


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


def test_the_notes_name_only_real_parts(board):
    """A note that names a part the circuit no longer has (or a renumbered one) would mislead a reviewer."""
    refs = {p.ref for p in board.circuit.parts}
    texts = [x[0] for s in schematic_layout.SHEETS.values() for x in s.get("texts", [])]
    named = set(
        re.findall(r"\b(?:BZ|FL|JP|TP|[CDJLQRU])\d+\b", " ".join(texts + [x[0] for x in schematic_layout.TOP["texts"]]))
    )
    assert named and named <= refs, sorted(named - refs)


def test_every_sheet_is_a4(sheets):
    assert all('(paper "A4")' in text for text in sheets.values())


def test_every_power_flag_net_is_real_and_flagged_once(board):
    nets = {n.name for n in board.circuit.nets}
    assert set(schematic.POWER_FLAGS) <= nets
    flagged = [f[0] for s in schematic_layout.SHEETS.values() for f in s.get("flags", [])]
    assert sorted(flagged) == sorted(schematic.POWER_FLAGS)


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
    problems = _mutated_parity(board, sheets, tmp_path, "mcu", '(label "QSPI_CS"', '(label "QSPI_SCK"')
    assert any("QSPI_CS" in p for p in problems), problems


@needs_kicad
def test_parity_catches_a_net_split_across_sheets(board, sheets, tmp_path):
    """A cross-sheet net drawn as a local label on one sheet is two nets with one name."""
    old = '(global_label "CHG_N"\n\t\t(shape output)'  # its one label on the sheet; a local label has no shape
    problems = _mutated_parity(board, sheets, tmp_path, "power", old, '(label "CHG_N"')
    assert any("CHG_N is split" in p for p in problems), problems

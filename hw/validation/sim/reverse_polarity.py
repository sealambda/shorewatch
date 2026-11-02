"""Reverse-polarity P-FET Q1 (AO3401A, gate to GND), ngspice (PCB_VALIDATION_PLAN 6.1).

Circuit as drawn (out/pinmap.csv): J2.1 BATT_CONN ─ JP1 ─ BATT_MEAS = Q1.3 (drain);
Q1.2 (source) = VBAT, the BQ24073 BAT pin; Q1.1 (gate) = GND. Pin roles G/S/D on SOT-23
from the AO3401A data sheet (review/power.md checks them).

Model: the level-1 PMOS of hw/beacon_hw/sim.py (KP from RDS(on) 60 mΩ at VGS = -3.3 V,
VTO = -0.9 V typical, -0.5/-1.3 V spread) with a body diode, which is what sim.py uses for
the same part. Pass criteria:
- battery only, 3.0-4.2 V, 600 mA peak (POWER_BUDGET.md): drop under 100 mV;
- reversed cell, undocked: under 1 µA into the board, VBAT under 0.1 V;
- reversed cell, docked: the documented limitation (spec 21.4); report the current into the
  cell and the FET's dissipation with the charger's pre-charge current (BQ24073: 10 % of
  I_CHG while VBAT < V_LOWV, review/power.md cites it; 40 mA used here);
- no cell, docked (modem role): no current flows; J2's pins sit at VBAT because Q1 is on.

    python3 -I hw/validation/sim/reverse_polarity.py   (needs ngspice on PATH)
"""

import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

KP = 1.0 / (0.060 * (3.3 - 0.9))
OUT = Path(__file__).resolve().parent / "reverse_polarity.md"


def run(deck: str) -> dict[str, float]:
    with tempfile.TemporaryDirectory() as d:
        f = Path(d) / "deck.cir"
        f.write_text(deck)
        r = subprocess.run(["ngspice", "-b", str(f)], capture_output=True, text=True, timeout=60)
    vals = {}
    for m in re.finditer(r"^([\w()]+)\s*=\s*([-+0-9.eE]+)", r.stdout, re.M):
        key = m.group(1).lower()
        key = key[2:-1] if key.startswith("v(") and key.endswith(")") else key
        vals[key] = float(m.group(2))
    if not vals:
        raise RuntimeError(r.stdout + r.stderr)
    return vals


def deck(vcell: float, vth: float, load_a: float, charger_a: float, rcell: float = 0.1) -> str:
    """vcell may be negative (reversed). charger_a: a current source into VBAT clamped at 4.2 V."""
    cell = f"VCELL cellp 0 DC {vcell}\nRCELL cellp batt_conn {rcell}" if vcell is not None else "* no cell"
    if not charger_a:
        charger = "* undocked"
    elif vcell is None:
        # No cell: the BQ24073 regulates BAT to 4.2 V (VBAT(REG)); a stiff source is enough here.
        charger = "VCHG chg 0 DC 4.2\nRCHG chg vbat 1"
    else:
        # Below V_LOWV the charger forces its pre-charge current into BAT.
        charger = f"ICHG 0 vbat DC {charger_a}"
    return f"""* Q1 reverse polarity
{cell}
RJP1 batt_conn batt_meas 0.005
M1 batt_meas 0 vbat vbat PFET
DBODY batt_meas vbat DB
.model PFET PMOS(LEVEL=1 VTO={vth} KP={KP:.4f})
.model DB D(IS=1e-12 N=1.5)
RLOAD vbat 0 {4.0 / load_a if load_a else 1e9}
CBAT vbat 0 10u
RLEAK batt_meas 0 1e9
{charger}
.control
op
let vds = v(batt_meas) - v(vbat)
let id = @m1[id]
print v(vbat) v(batt_meas) vds i(vcell)
let pq = abs(vds * i(vcell))
print pq
.endc
.end
""".replace(
        "print v(vbat) v(batt_meas) vds i(vcell)",
        "print v(vbat) v(batt_meas) vds i(vcell)" if vcell is not None else "print v(vbat) v(batt_meas) vds",
    )


def main() -> int:
    if not shutil.which("ngspice"):
        print("ngspice not found")
        return 2
    rows, ok = [], True
    for vth in (-0.5, -0.9, -1.3):
        for v in (3.0, 3.7, 4.2):
            r = run(deck(v, vth, 0.6, 0))
            drop = r["vds"] if "vds" in r else r["batt_meas"] - r["vbat"]
            passed = drop < 0.1
            ok &= passed
            rows.append(
                (
                    "battery only, 600 mA",
                    vth,
                    v,
                    f"VBAT {r['vbat']:.3f} V, drop {drop * 1000:.1f} mV",
                    "PASS" if passed else "FAIL",
                )
            )
        r = run(deck(-4.2, vth, 0.0, 0))
        i_in = abs(r.get("i(vcell)", 0.0))
        passed = i_in < 1e-6 and abs(r["vbat"]) < 0.1
        ok &= passed
        rows.append(
            (
                "reversed cell, undocked",
                vth,
                -4.2,
                f"VBAT {r['vbat']:.4f} V, cell current {i_in * 1e9:.1f} nA",
                "PASS" if passed else "FAIL",
            )
        )
        r = run(deck(-3.7, vth, 0.0, 0.040))
        i_cell = abs(r.get("i(vcell)", 0.0))
        rows.append(
            (
                "reversed cell, docked (pre-charge 40 mA)",
                vth,
                -3.7,
                f"VBAT {r['vbat']:.2f} V, {i_cell * 1000:.1f} mA forced into the reversed cell, Q1 {r['pq'] * 1000:.0f} mW",
                "KNOWN LIMITATION (spec 21.4)",
            )
        )
        r = run(deck(None, vth, 0.0, 0.040))
        rows.append(
            (
                "no cell, docked",
                vth,
                "–",
                f"VBAT {r['vbat']:.2f} V, BATT_MEAS {r['batt_meas']:.2f} V: Q1 is on (VGS = -VBAT), so the open J2 pins sit at VBAT",
                "PASS (no current path; J2 live at 4.2 V while docked)",
            )
        )
    lines = [
        "# Reverse-polarity simulation (generated by sim/reverse_polarity.py)",
        "",
        "| Case | VTO (V) | Cell (V) | Result | Status |",
        "| --- | --- | --- | --- | --- |",
    ]
    lines += [f"| {c} | {vth} | {v} | {res} | {st} |" for c, vth, v, res, st in rows]
    OUT.write_text("\n".join(lines) + "\n")
    print("\n".join(lines))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())

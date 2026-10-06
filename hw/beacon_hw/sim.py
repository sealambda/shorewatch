"""Circuit simulations with ngspice (spec 21.3).

GNSS soft start: the MAX-M10S limits the V_IO ramp to 25-35000 us/V and warns
that a faster ramp "may permanently damage the device" (data sheet
UBX-20035208 R08, Table 12, note 16). The board switches GNSS_3V3 with a
P-FET whose gate is slowed by a series resistor and a gate-drain capacitor
(Miller integrator). This module simulates that switch across the AO3401A
threshold spread and two GNSS loads, and checks the ramp, the dip on the 3V3
rail that the SX1262 and sensors share, and the drop across the switch.

Device data (AO3401A data sheet, LCSC C15127): VGS(th) -0.5 / -0.9 / -1.3 V,
RDS(on) < 60 mOhm at -4.5 V and < 85 mOhm at -2.5 V, Ciss 645 pF, Coss 80 pF,
Crss 55 pF. A level-1 model with those capacitances is enough for a ramp set
by external RC values two orders of magnitude larger.
"""

import re
import shutil
import subprocess
import tempfile
from dataclasses import dataclass
from pathlib import Path

from beacon_hw import tag

# MAX-M10S data sheet Table 12: voltage ramp on V_IO.
RAMP_MIN_US_PER_V = 25.0
RAMP_MAX_US_PER_V = 35000.0
# Rail dip budget while GNSS switches on (SX1262 and sensor brown-out margin).
RAIL_DIP_MAX_V = 0.10
# u-blox integration manual 4.1.1: no more than 0.2 Ohm series resistance on VCC.
SWITCH_R_MAX_OHM = 0.2

_SUFFIX = {"p": 1e-12, "n": 1e-9, "u": 1e-6, "m": 1e-3, "k": 1e3, "M": 1e6}


def value(text: str) -> float:
    """'100k' -> 1e5, '10n' -> 1e-8, '1M' -> 1e6 (engineering notation, M = mega)."""
    m = re.fullmatch(r"([0-9.]+)([pnumkM]?)", text)
    if not m:
        raise ValueError(f"cannot parse component value {text!r}")
    return float(m.group(1)) * _SUFFIX.get(m.group(2), 1.0)


@dataclass(frozen=True)
class Corner:
    vth: float  # AO3401A VGS(th), volts (negative)
    load_ohm: float  # GNSS load on GNSS_3V3
    rail_load_a: float  # other 3V3 loads at the same time (SX1262 in TX: 118 mA)


@dataclass(frozen=True)
class SoftStart:
    corner: Corner
    ramp_us_per_v: float  # 10-90 % average
    peak_slope_v_per_us: float
    rail_dip_v: float
    switch_drop_v: float
    gate_final_v: float

    @property
    def peak_us_per_v(self) -> float:
        return 1.0 / self.peak_slope_v_per_us if self.peak_slope_v_per_us > 0 else float("inf")


CORNERS = [
    Corner(vth, load, rail)
    for vth in (-0.5, -0.9, -1.3)
    # 100 mA: MAX-M10S inrush ("can go up to 100 mA at startup"); 11.8 mA: tracking at 3 V.
    for load in (33.0, 280.0)
    for rail in (0.0, 0.118)
]


def deck(corner: Corner) -> str:
    rg, cgd, rpu = (value(tag.PARAMS[k]) for k in ("gnss_rg", "gnss_cgd", "gnss_rpu"))
    i_switch = 3.3 / corner.load_ohm
    # KP so RDS(on) = 60 mOhm at VGS = -3.3 V with VTO = -0.9 V; the same KP holds for other VTO.
    kp = 1.0 / (0.060 * (3.3 - 0.9))
    return f"""* GNSS soft start, vth={corner.vth} load={corner.load_ohm} rail={corner.rail_load_a}
.option method=gear reltol=1e-4
* RT9080 output: 3.3 V behind its output resistance, 10 uF at the LDO and 10 uF + 100 nF at the module.
VLDO ldo 0 DC 3.3
RLDO ldo rail 0.3
CLDO rail 0 10u
CSX rail 0 10u
CSX2 rail 0 100n
ILOAD rail 0 PWL(0 0 900u 0 901u {corner.rail_load_a})
* nRF52840 GPIO GNSS_EN_N: high, then low at 1 ms.
VGPIO gpio 0 PWL(0 3.3 1m 3.3 1.00001m 0)
RG gpio gate {rg}
RPU gate rail {rpu}
CGD gate gsw {cgd}
* AO3401A: level-1 PMOS plus its capacitances and body diode.
M1 gsw gate rail rail PFET
CGS1 gate rail 590p
CGD1 gate gsw 55p
CDS1 gsw rail 25p
DBODY gsw rail DB
.model PFET PMOS(LEVEL=1 VTO={corner.vth} KP={kp:.4f})
.model DB D(IS=1e-12 N=1.5)
* MAX-M10S on GNSS_3V3: 4.7 uF + 100 nF and a resistive load.
CG1 gsw 0 4.7u
CG2 gsw 0 100n
RGNSS gsw 0 {corner.load_ohm}
.control
tran 1u 20m
meas tran t10 WHEN v(gsw)=0.33 RISE=1
meas tran t90 WHEN v(gsw)=2.97 RISE=1
let dv = deriv(v(gsw))
meas tran dvmax MAX dv from=1m to=20m
meas tran railmin MIN v(rail) from=1m to=20m
meas tran railbefore FIND v(rail) AT=999u
meas tran vend FIND v(gsw) AT=19.9m
meas tran rend FIND v(rail) AT=19.9m
meas tran gend FIND v(gate) AT=19.9m
.endc
* expected switch current {i_switch:.4f} A
.end
"""


def _ngspice() -> str:
    exe = shutil.which("ngspice")
    if exe is None:
        raise RuntimeError("ngspice not found (spec 4: install it with Homebrew)")
    return exe


def simulate(corner: Corner) -> SoftStart:
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "softstart.cir"
        path.write_text(deck(corner))
        out = subprocess.run([_ngspice(), "-b", str(path)], capture_output=True, text=True, check=False)
    vals = {}
    for m in re.finditer(r"^(\w+)\s*=\s*([-+0-9.eE]+)", out.stdout, re.M):
        vals[m.group(1).lower()] = float(m.group(2))
    missing = {"t10", "t90", "dvmax", "railmin", "railbefore", "vend", "rend", "gend"} - vals.keys()
    if missing:
        raise RuntimeError(f"ngspice did not report {sorted(missing)}:\n{out.stdout}\n{out.stderr}")
    return SoftStart(
        corner=corner,
        ramp_us_per_v=(vals["t90"] - vals["t10"]) / (2.97 - 0.33) * 1e6,
        peak_slope_v_per_us=vals["dvmax"] / 1e6,
        rail_dip_v=vals["railbefore"] - vals["railmin"],
        switch_drop_v=vals["rend"] - vals["vend"],
        gate_final_v=vals["gend"],
    )


def problems(result: SoftStart) -> list[str]:
    c, out = result.corner, []
    if result.peak_us_per_v < RAMP_MIN_US_PER_V:
        out.append(f"{c}: steepest ramp {result.peak_us_per_v:.1f} us/V, faster than {RAMP_MIN_US_PER_V} us/V")
    if result.ramp_us_per_v > RAMP_MAX_US_PER_V:
        out.append(f"{c}: ramp {result.ramp_us_per_v:.0f} us/V, slower than {RAMP_MAX_US_PER_V} us/V")
    if result.rail_dip_v > RAIL_DIP_MAX_V:
        out.append(f"{c}: 3V3 dips {result.rail_dip_v * 1000:.0f} mV")
    switch_r = result.switch_drop_v / (3.3 / c.load_ohm)
    if switch_r > SWITCH_R_MAX_OHM:
        out.append(f"{c}: switch resistance {switch_r * 1000:.0f} mOhm above {SWITCH_R_MAX_OHM * 1000:.0f} mOhm")
    return out


def run_all() -> list[SoftStart]:
    return [simulate(c) for c in CORNERS]

"""Channel calibration from field-survey CSVs (spec 17 M8).

Fits the simulator's `log_distance` channel (spec 11.1) to frames the station
logged during a range run or float test:

    RSSI = P_tx + G_tag + G_station − L_cable
           − (31.2 + 10 n log10(d / 1 m))
           − mount_loss · [riding or submerged] − submerged_loss · [submerged] + X,
    X ~ N(0, σ)

Frames below sensitivity never reach the CSV. A plain least-squares fit on
received frames is therefore biased towards strong links at long range: n
comes out too low and σ too small. The default fit is a censored (Tobit)
maximum-likelihood fit. It counts each frame missed in a `seq_gap` as a draw
below the sensitivity threshold, with the condition and distance of the next
received frame.

Survey CSV columns (one row per received frame; extra columns ignored):

    time_iso, tag_id, lat, lon, distance_m, rssi_dbm, snr_db, seq_gap[, condition]

- `seq_gap`: frames missed from this tag just before this one (0 = none).
- `condition`: one of `reference` (antenna in free air, held up), `riding`
  (mounted, on the water) or `submerged`. Default `riding`.
- Mount loss can only be identified with some `reference` rows. Without them
  it stays at the prior and is reported as not identified.

    uv run python calibrate.py survey1.csv [survey2.csv …] [--config radio_coverage/coverage.toml] [--out out/calibration]
"""

from __future__ import annotations

import argparse
import csv
import json
import sys
from dataclasses import asdict, dataclass
from pathlib import Path

import numpy as np
from scipy import optimize, stats

PL0_DB = 31.2  # free-space loss at 1 m, 868 MHz (spec 11.1)
CONDITIONS = ("reference", "riding", "submerged")


@dataclass(frozen=True)
class Budget:
    tx_dbm: float = 22.0
    tag_gain_dbi: float = 0.0
    station_gain_dbi: float = 3.0
    cable_db: float = 1.5
    sensitivity_dbm: float = -124.5

    @property
    def eirp_minus_cable(self) -> float:
        return self.tx_dbm + self.tag_gain_dbi + self.station_gain_dbi - self.cable_db


@dataclass
class Survey:
    distance_m: np.ndarray
    rssi_dbm: np.ndarray
    condition: np.ndarray  # str
    seq_gap: np.ndarray  # int


@dataclass
class Fit:
    method: str
    n: float
    sigma_db: float
    mount_loss_db: float
    submerged_loss_db: float | None
    mount_identified: bool
    frames: int
    missed: int

    def scenario_toml(self) -> str:
        lines = [
            "[channel]",
            'model = "log_distance"',
            f"n = {self.n:.2f}",
            f"sigma_db = {self.sigma_db:.1f}",
            f"mount_loss_db = {self.mount_loss_db:.1f}",
        ]
        if self.submerged_loss_db is not None:
            lines += ['submerged = "partial"', f"submerged_loss_db = {self.submerged_loss_db:.1f}"]
        return "\n".join(lines) + "\n"


def load_surveys(paths: list[Path]) -> Survey:
    d, r, c, g = [], [], [], []
    for p in paths:
        with Path(p).open(newline="") as f:
            for row in csv.DictReader(f):
                d.append(float(row["distance_m"]))
                r.append(float(row["rssi_dbm"]))
                cond = (row.get("condition") or "riding").strip() or "riding"
                if cond not in CONDITIONS:
                    raise ValueError(f"{p}: unknown condition {cond!r}")
                c.append(cond)
                g.append(int(float(row.get("seq_gap") or 0)))
    return Survey(np.array(d), np.array(r), np.array(c), np.array(g))


def _design(s: Survey):
    x_dist = -10.0 * np.log10(np.maximum(s.distance_m, 1.0))
    mounted = (s.condition != "reference").astype(float)
    sub = (s.condition == "submerged").astype(float)
    return x_dist, mounted, sub


def fit(s: Survey, budget: Budget, censored: bool = True, mount_prior_db: float = 3.0) -> Fit:
    y = s.rssi_dbm - (budget.eirp_minus_cable - PL0_DB)
    x_dist, mounted, sub = _design(s)
    has_ref = bool((s.condition == "reference").any())
    has_sub = bool((s.condition == "submerged").any())

    def mu(theta):
        n, mount, subl = theta[0], theta[1], theta[2]
        return n * x_dist - mount * mounted - subl * sub

    # Columns: n, mount (only if identifiable), submerged (only if present).
    def pack(theta_free):
        n = theta_free[0]
        i = 1
        mount = theta_free[i] if has_ref else mount_prior_db
        i += has_ref
        subl = theta_free[i] if has_sub else 0.0
        return np.array([n, mount, subl])

    # Least squares for the starting point (and the uncensored answer).
    cols = [x_dist]
    if has_ref:
        cols.append(-mounted)
    if has_sub:
        cols.append(-sub)
    a = np.column_stack(cols)
    rhs = y if has_ref else y + mount_prior_db * mounted
    beta, *_ = np.linalg.lstsq(a, rhs, rcond=None)
    theta0 = pack(beta)
    sigma0 = float(np.std(y - mu(theta0)))
    if not censored or s.seq_gap.sum() == 0:
        return Fit(
            "least_squares",
            theta0[0],
            sigma0,
            theta0[1],
            theta0[2] if has_sub else None,
            has_ref,
            int(y.size),
            int(s.seq_gap.sum()),
        )

    y_thr = budget.sensitivity_dbm - (budget.eirp_minus_cable - PL0_DB)
    gaps = s.seq_gap.astype(float)

    def nll(params):
        theta = pack(params[:-1])
        sigma = np.exp(params[-1])
        m = mu(theta)
        ll = stats.norm.logpdf(y, m, sigma).sum()
        ll += (gaps * stats.norm.logcdf((y_thr - m) / sigma)).sum()
        return -ll

    start = np.concatenate([beta, [np.log(max(sigma0, 0.5))]])
    res = optimize.minimize(nll, start, method="Nelder-Mead", options={"maxiter": 20_000, "xatol": 1e-4, "fatol": 1e-6})
    theta = pack(res.x[:-1])
    return Fit(
        "tobit",
        float(theta[0]),
        float(np.exp(res.x[-1])),
        float(theta[1]),
        float(theta[2]) if has_sub else None,
        has_ref,
        int(y.size),
        int(s.seq_gap.sum()),
    )


def synthetic_survey(
    rng: np.random.Generator, n=2.8, sigma=6.0, mount=3.0, sub=15.0, frames=6000, budget: Budget = Budget()
) -> tuple[Survey, dict]:
    """A boat range run: distance wanders 200 m – 7 km, conditions in blocks.
    Only frames above sensitivity are logged; misses become `seq_gap`."""
    steps = rng.normal(0, 60.0, frames)
    dist = np.clip(np.cumsum(steps) + 2500.0, 200.0, 7000.0)
    block = np.repeat(rng.choice(CONDITIONS, size=frames // 100 + 1, p=[0.2, 0.6, 0.2]), 100)[:frames]
    x = -10.0 * np.log10(dist)
    mounted = (block != "reference").astype(float)
    subm = (block == "submerged").astype(float)
    rssi = budget.eirp_minus_cable - PL0_DB + n * x - mount * mounted - sub * subm + rng.normal(0, sigma, frames)
    ok = rssi >= budget.sensitivity_dbm
    gap = 0
    d, r, c, g = [], [], [], []
    for i in range(frames):
        if not ok[i]:
            gap += 1
            continue
        d.append(dist[i]), r.append(rssi[i]), c.append(block[i]), g.append(gap)
        gap = 0
    truth = {"n": n, "sigma_db": sigma, "mount_loss_db": mount, "submerged_loss_db": sub}
    return Survey(np.array(d), np.array(r), np.array(c), np.array(g)), truth


def budget_from_config(path: Path | None) -> Budget:
    if path is None:
        return Budget()
    sys.path.insert(0, str(Path(__file__).parent))
    from radio_coverage.config import load_config

    lk = load_config(path).link
    return Budget(
        lk.tag_tx_power_dbm,
        lk.tag_antenna_gain_dbi,
        lk.station_antenna_gain_dbi,
        lk.station_cable_loss_db,
        lk.sensitivity_dbm,
    )


def main(argv: list[str] | None = None) -> int:
    here = Path(__file__).parent
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("surveys", type=Path, nargs="+")
    ap.add_argument("--config", type=Path, default=here / "radio_coverage" / "coverage.toml")
    ap.add_argument("--out", type=Path, default=here / "out" / "calibration")
    ap.add_argument("--least-squares", action="store_true", help="ignore seq gaps (biased; for comparison)")
    a = ap.parse_args(argv)
    survey = load_surveys(a.surveys)
    result = fit(survey, budget_from_config(a.config), censored=not a.least_squares)
    a.out.mkdir(parents=True, exist_ok=True)
    (a.out / "calibration.json").write_text(json.dumps(asdict(result), indent=2) + "\n")
    (a.out / "channel.toml").write_text(result.scenario_toml())
    print(json.dumps(asdict(result), indent=2))
    if not result.mount_identified:
        print("note: no `reference` rows, so mount loss is not identified (kept at the prior)", file=sys.stderr)
    print(result.scenario_toml())
    return 0


if __name__ == "__main__":
    sys.exit(main())

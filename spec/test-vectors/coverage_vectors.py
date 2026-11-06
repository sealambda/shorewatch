# /// script
# requires-python = ">=3.12"
# dependencies = ["numpy==2.3.5"]
# ///
"""Path-loss vectors for the Rust coverage engine (spec 12.2, ADR 0134).

The expected losses come from the reference, `analysis/radio_coverage/p526.py`,
imported on its own so that no Rust build is needed. Profiles are explicit, so
the vectors check the model, not the DEM sampling.

    uv run spec/test-vectors/coverage_vectors.py           # write coverage-v0.json
    uv run spec/test-vectors/coverage_vectors.py --check   # compare numerically
"""

import json
import math
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).parent
sys.path.insert(0, str(HERE.parents[1] / "analysis"))
from radio_coverage import p526  # noqa: E402

OUT = HERE / "coverage-v0.json"
FRESH, LAND, SEA = (80.0, 0.01), (22.0, 0.003), (70.0, 5.0)
LAKE = 197.0


def case(name, d_km, hi, h1, hn, h_tx, h_rx, omega, *, f_hz=869_525_000.0, k=4 / 3, water=FRESH, vertical=True):
    """A profile with `len(hi)` interior points spread evenly over `d_km`, as the
    raster does, and its loss from the reference."""
    hi = np.round(np.asarray(hi, dtype=float), 3)
    n = hi.size
    di = np.arange(1, n + 1) / (n + 1) * d_km
    hts, hrs = h1 + h_tx, hn + h_rx
    loss = p526.path_loss_db(
        np.array([d_km]),
        di[None, :],
        hi[None, :],
        np.array([h1]),
        np.array([hn]),
        np.array([hts]),
        np.array([hrs]),
        f_hz,
        k_factor=k,
        omega=np.array([omega]),
        water=p526.Medium(*water),
        land=p526.Medium(*LAND),
        vertical=vertical,
    )[0]
    return {
        "name": name,
        "d_km": d_km,
        "di": di.tolist(),
        "hi": hi.tolist(),
        "h1": h1,
        "hn": hn,
        "hts": hts,
        "hrs": hrs,
        "omega": omega,
        "freq_hz": f_hz,
        "k_factor": k,
        "water": list(water),
        "land": list(LAND),
        "vertical": vertical,
        "loss_db": float(loss),
    }


def points(d_km, step_m=30.0):
    return max(1, math.ceil(d_km * 1000.0 / step_m) - 1)


def cases():
    out = []
    for d in (0.05, 1.0, 3.0, 8.0):
        for h_rx in (0.3, 1.8):
            out.append(case(f"flat water {d} km, rider {h_rx} m", d, [LAKE] * points(d), LAKE, LAKE, 12.0, h_rx, 1.0))
    n = points(4.0)
    ridge = [LAKE + 60.0 * math.exp(-(((i - n / 2) / (n / 12)) ** 2)) for i in range(n)]
    out.append(case("ridge mid-path", 4.0, ridge, LAKE, LAKE, 12.0, 0.3, 0.8))
    out.append(case("line of sight between masts", 5.0, [LAKE] * points(5.0), LAKE, LAKE, 80.0, 80.0, 0.0))
    out.append(case("horizontal polarisation", 3.0, [LAKE] * points(3.0), LAKE, LAKE, 12.0, 1.0, 1.0, vertical=False))
    out.append(case("sea water, k = 1", 6.0, [0.0] * points(6.0), 0.0, 0.0, 10.0, 0.3, 1.0, water=SEA, k=1.0))
    out.append(case("one interior point", 0.04, [LAKE], LAKE + 5.0, LAKE, 6.0, 0.3, 1.0))
    out.append(case("no interior point", 0.02, [], LAKE, LAKE, 6.0, 0.3, 1.0))
    rng = np.random.default_rng(134)
    for i in range(8):
        d = float(np.round(rng.uniform(0.3, 9.0), 3))
        n = points(d)
        walk = np.cumsum(rng.normal(0.0, 3.0, n))
        hills = LAKE + np.maximum(walk - walk.min(), 0.0) * rng.uniform(0.0, 1.0)
        h1 = float(np.round(LAKE + rng.uniform(0.0, 120.0), 3))
        out.append(
            case(
                f"random terrain {i}",
                d,
                hills,
                h1,
                LAKE,
                float(rng.choice([3.0, 6.0, 12.0])),
                0.3,
                float(rng.uniform()),
            )
        )
    return out


def render(doc):
    head = {k: v for k, v in doc.items() if k != "cases"}
    lines = [json.dumps(c) for c in doc["cases"]]
    return json.dumps(head, indent=1)[:-2] + ',\n "cases": [\n' + ",\n".join(lines) + "\n ]\n}\n"


def close(a, b):
    if isinstance(a, dict):
        return isinstance(b, dict) and a.keys() == b.keys() and all(close(a[k], b[k]) for k in a)
    if isinstance(a, list):
        return isinstance(b, list) and len(a) == len(b) and all(close(x, y) for x, y in zip(a, b, strict=True))
    if isinstance(a, float) and isinstance(b, (int, float)):
        return math.isclose(a, b, rel_tol=1e-12, abs_tol=1e-12)
    return a == b


def main():
    doc = {
        "version": 0,
        "description": "Median path loss (dB) from analysis/radio_coverage/p526.py, the reference "
        "for the Rust engine (spec 12.2, ADR 0134). Distances km, heights m above sea level.",
        "tolerance_db": 1e-6,
        "cases": cases(),
    }
    if "--check" in sys.argv:
        if not close(doc, json.loads(OUT.read_text())):
            sys.exit(f"{OUT.name} is out of date: run `just vectors`")
        print(f"{OUT.name}: {len(doc['cases'])} cases current")
        return
    OUT.write_text(render(doc))
    print(f"wrote {OUT.name}: {len(doc['cases'])} cases")


if __name__ == "__main__":
    main()

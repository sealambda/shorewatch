# /// script
# requires-python = ">=3.12"
# dependencies = ["plotly==6.3.1", "pandas==2.3.3"]
# ///
"""Capacity curves from `sim sweep` CSV output (spec 11.3, M2).

    uv run analysis/plots.py results/sweep.csv --out results/capacity.html

Writes one self-contained HTML file (plotly.js embedded, no CDN) with:
  1. station delivery ratio (riding tags within 3 km) vs riders, one line per
     beacon interval, one panel per spreading factor;
  2. delivery vs offered load G against the pure-ALOHA bound e^(-2G);
  3. collision rate vs riders.
"""

import argparse
import math
from pathlib import Path

import pandas as pd
import plotly.graph_objects as go
from plotly.subplots import make_subplots


def capacity_figure(df: pd.DataFrame) -> go.Figure:
    sfs = sorted(df["sf"].unique())
    fig = make_subplots(
        rows=1,
        cols=len(sfs),
        shared_yaxes=True,
        subplot_titles=[f"SF{sf}" for sf in sfs],
    )
    for col, sf in enumerate(sfs, start=1):
        d = df[df["sf"] == sf]
        for iv in sorted(d["interval_s"].unique()):
            s = d[d["interval_s"] == iv].sort_values("riders")
            fig.add_trace(
                go.Scatter(
                    x=s["riders"],
                    y=s["station_pdr_riding_3km"],
                    mode="lines+markers",
                    name=f"{iv:g} s",
                    legendgroup=f"{iv:g}",
                    showlegend=col == 1,
                ),
                row=1,
                col=col,
            )
        fig.add_hline(y=0.9, line_dash="dot", annotation_text="spec 16 target", row=1, col=col)
        fig.update_xaxes(title_text="riders", row=1, col=col)
    fig.update_yaxes(title_text="station delivery ratio (riding, ≤ 3 km)", range=[0, 1], row=1, col=1)
    fig.update_layout(title="Capacity: delivery vs riders by beacon interval", legend_title="interval")
    return fig


def aloha_figure(df: pd.DataFrame) -> go.Figure:
    fig = go.Figure()
    for sf in sorted(df["sf"].unique()):
        d = df[df["sf"] == sf]
        fig.add_trace(
            go.Scatter(x=d["offered_load_g"], y=d["station_pdr_riding_3km"], mode="markers", name=f"SF{sf}")
        )
    g = [i / 100 for i in range(1, 401)]
    fig.add_trace(go.Scatter(x=g, y=[math.exp(-2 * x) for x in g], mode="lines", name="pure ALOHA e^(−2G)"))
    fig.update_layout(
        title="Delivery vs offered load (capture lifts the simulator above pure ALOHA)",
        xaxis_title="offered load G (frames per frame time)",
        yaxis_title="delivery ratio",
        yaxis_range=[0, 1],
    )
    return fig


def collision_figure(df: pd.DataFrame) -> go.Figure:
    fig = go.Figure()
    for (sf, iv), s in df.groupby(["sf", "interval_s"]):
        s = s.sort_values("riders")
        fig.add_trace(go.Scatter(x=s["riders"], y=s["collision_rate"], mode="lines", name=f"SF{sf} {iv:g} s"))
    fig.update_layout(title="Collision rate at the station", xaxis_title="riders", yaxis_title="collision rate")
    return fig


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("csv", type=Path, nargs="?", default=Path("results/sweep.csv"))
    ap.add_argument("--out", type=Path, default=Path("results/capacity.html"))
    a = ap.parse_args()
    df = pd.read_csv(a.csv)
    a.out.parent.mkdir(parents=True, exist_ok=True)
    figs = [capacity_figure(df), aloha_figure(df), collision_figure(df)]
    html = ["<html><head><meta charset='utf-8'><title>Beacon capacity</title></head><body>"]
    for i, f in enumerate(figs):
        html.append(f.to_html(full_html=False, include_plotlyjs=(i == 0)))
    html.append("</body></html>")
    a.out.write_text("\n".join(html))
    print(f"wrote {a.out}")


if __name__ == "__main__":
    main()

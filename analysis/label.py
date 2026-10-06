"""Session labelling tool (spec 13).

Plots ground speed and GNSS-derived acceleration for a GPX or FIT session
with Plotly, suggests spans, and maintains a label CSV with the columns
`start_iso,end_iso,label`. Labels: riding, fall, rest, relaunch, incident,
ashore. `sim replay` matches its alerts against these files.

Phone sensor logs (Sensor Logger, phyphox) are not supported yet: their
formats vary by app version, so their importers wait for sample files from
Giorgio (spec 13).

    uv run python label.py plot    session.gpx [--labels session.labels.csv] [--out out/label]
    uv run python label.py suggest session.fit [--out session.suggested.csv]
    uv run python label.py check   session.gpx session.labels.csv
    uv run python label.py add     session.labels.csv 2026-05-01T10:02:00Z 2026-05-01T10:02:40Z fall
"""

from __future__ import annotations

import argparse
import csv
import datetime as dt
import math
import sys
from dataclasses import dataclass
from pathlib import Path
from xml.etree import ElementTree

import numpy as np

LABELS = ("riding", "fall", "rest", "relaunch", "incident", "ashore")
COLOURS = {
    "riding": "#2ca02c",
    "fall": "#ff7f0e",
    "rest": "#1f77b4",
    "relaunch": "#9467bd",
    "incident": "#d62728",
    "ashore": "#7f7f7f",
}
HEADER = ["start_iso", "end_iso", "label"]
FIT_EPOCH = 631_065_600  # 1989-12-31T00:00:00Z in Unix seconds
SEMICIRCLE = 180.0 / 2**31

# Suggestion thresholds: the wing profile defaults (spec 7.3, initial guesses).
V_RIDE = 3.0
V_STOP = 1.0
FALL_MAX_S = 60.0


@dataclass
class Session:
    """A GNSS track: Unix seconds, degrees, m/s (speed NaN where unknown)."""

    name: str
    t: np.ndarray
    lat: np.ndarray
    lon: np.ndarray
    speed: np.ndarray
    source: str

    def __len__(self) -> int:
        return self.t.size


def _haversine_m(lat1, lon1, lat2, lon2):
    p1, p2 = np.radians(lat1), np.radians(lat2)
    h = np.sin((p2 - p1) / 2) ** 2 + np.cos(p1) * np.cos(p2) * np.sin(np.radians(lon2 - lon1) / 2) ** 2
    return 2 * 6_371_008.8 * np.arcsin(np.sqrt(np.clip(h, 0, 1)))


def _fill_speed(t, lat, lon, speed):
    """Derives speed from consecutive positions where the file has none."""
    if t.size < 2:
        return np.nan_to_num(speed)
    dist = _haversine_m(lat[:-1], lon[:-1], lat[1:], lon[1:])
    dt_s = np.maximum(np.diff(t), 1e-3)
    derived = np.concatenate([[0.0], dist / dt_s])
    return np.where(np.isnan(speed), derived, speed)


def parse_iso(s: str) -> float:
    d = dt.datetime.fromisoformat(s.strip().replace("Z", "+00:00"))
    if d.tzinfo is None:
        d = d.replace(tzinfo=dt.UTC)
    return d.timestamp()


def to_iso(t: float) -> str:
    return dt.datetime.fromtimestamp(t, dt.UTC).isoformat(timespec="seconds").replace("+00:00", "Z")


def load_gpx(path: Path) -> Session:
    root = ElementTree.parse(path).getroot()
    pts = [el for el in root.iter() if el.tag.endswith("}trkpt") or el.tag == "trkpt"]
    t, lat, lon, spd = [], [], [], []
    for p in pts:
        time_el = next((c for c in p if c.tag.endswith("time")), None)
        if time_el is None or not time_el.text:
            continue
        speed_el = next((c for c in p.iter() if c.tag.split("}")[-1] == "speed"), None)
        t.append(parse_iso(time_el.text))
        lat.append(float(p.get("lat")))
        lon.append(float(p.get("lon")))
        spd.append(float(speed_el.text) if speed_el is not None and speed_el.text else math.nan)
    return _session(path, "gpx", t, lat, lon, spd)


def load_fit(path: Path) -> Session:
    import fitdecode

    t, lat, lon, spd = [], [], [], []
    with fitdecode.FitReader(str(path)) as fit:
        for frame in fit:
            if not isinstance(frame, fitdecode.FitDataMessage) or frame.name != "record":
                continue
            ts = frame.get_value("timestamp", fallback=None)
            la = frame.get_value("position_lat", fallback=None)
            lo = frame.get_value("position_long", fallback=None)
            if ts is None or la is None or lo is None:
                continue
            sp = frame.get_value("enhanced_speed", fallback=None)
            if sp is None:
                sp = frame.get_value("speed", fallback=None)
            t.append(ts.timestamp() if hasattr(ts, "timestamp") else float(ts) + FIT_EPOCH)
            lat.append(la * SEMICIRCLE)
            lon.append(lo * SEMICIRCLE)
            spd.append(float(sp) if sp is not None else math.nan)
    return _session(path, "fit", t, lat, lon, spd)


def _session(path: Path, source: str, t, lat, lon, spd) -> Session:
    order = np.argsort(t)
    t, lat, lon, spd = (np.asarray(x, dtype=float)[order] for x in (t, lat, lon, spd))
    return Session(Path(path).stem, t, lat, lon, _fill_speed(t, lat, lon, spd), source)


def load_session(path: Path | str) -> Session:
    path = Path(path)
    suffix = path.suffix.lower()
    if suffix == ".gpx":
        return load_gpx(path)
    if suffix == ".fit":
        return load_fit(path)
    raise SystemExit(f"{path}: only GPX and FIT are supported (phone logs wait for sample files, spec 13)")


def resample_1hz(s: Session) -> Session:
    """Linear resampling onto whole seconds, as `sim replay` does."""
    if len(s) < 2:
        return s
    grid = np.arange(math.ceil(s.t[0]), math.floor(s.t[-1]) + 1, 1.0)
    f = lambda v: np.interp(grid, s.t, v)  # noqa: E731
    return Session(s.name, grid, f(s.lat), f(s.lon), f(s.speed), s.source)


def median5(v: np.ndarray) -> np.ndarray:
    """Median of the last five samples, like the tag's speed filter (7.4)."""
    out = np.empty_like(v)
    for i in range(v.size):
        out[i] = np.median(v[max(0, i - 4) : i + 1])
    return out


def acceleration(s: Session) -> np.ndarray:
    """Longitudinal acceleration (m/s²) derived from GNSS speed."""
    if len(s) < 2:
        return np.zeros(len(s))
    return np.gradient(s.speed, s.t)


@dataclass(frozen=True)
class Span:
    start: float
    end: float
    label: str

    def row(self) -> list[str]:
        return [to_iso(self.start), to_iso(self.end), self.label]


def suggest(s: Session) -> list[Span]:
    """Heuristic first draft: moving ≥ v_ride is riding; stops shorter than
    60 s after riding are falls, longer ones rest, and stops at the start or
    end of the session are ashore. Relaunch and incident are left to the
    human labeller."""
    r = resample_1hz(s)
    if len(r) == 0:
        return []
    v = median5(r.speed)
    state = np.where(v >= V_RIDE, 1, np.where(v < V_STOP, 0, -1))
    # Hysteresis: in-between samples keep the previous state.
    for i in range(state.size):
        if state[i] == -1:
            state[i] = state[i - 1] if i else 0
    spans: list[Span] = []
    start = 0
    for i in range(1, state.size + 1):
        if i == state.size or state[i] != state[start]:
            t0, t1 = r.t[start], r.t[i - 1] + 1.0
            if state[start] == 1:
                label = "riding"
            elif start == 0 or i == state.size:
                label = "ashore"
            else:
                label = "fall" if t1 - t0 < FALL_MAX_S else "rest"
            spans.append(Span(t0, t1, label))
            start = i
    return spans


def read_labels(path: Path) -> list[Span]:
    with Path(path).open(newline="") as f:
        rows = list(csv.reader(f))
    if not rows or [c.strip() for c in rows[0]] != HEADER:
        raise ValueError(f"{path}: header must be {','.join(HEADER)}")
    return [Span(parse_iso(a), parse_iso(b), c.strip()) for a, b, c in rows[1:] if a.strip()]


def write_labels(path: Path, spans: list[Span]) -> None:
    with Path(path).open("w", newline="") as f:
        w = csv.writer(f)
        w.writerow(HEADER)
        for sp in sorted(spans, key=lambda x: x.start):
            w.writerow(sp.row())


def validate(spans: list[Span], session: Session | None = None) -> list[str]:
    errors = []
    for sp in spans:
        if sp.label not in LABELS:
            errors.append(f"{to_iso(sp.start)}: unknown label {sp.label!r} (allowed: {', '.join(LABELS)})")
        if sp.end <= sp.start:
            errors.append(f"{to_iso(sp.start)}: end is not after start")
        if session is not None and len(session) and (sp.start < session.t[0] - 1 or sp.end > session.t[-1] + 1):
            errors.append(
                f"{to_iso(sp.start)}–{to_iso(sp.end)}: outside the session {to_iso(session.t[0])}–{to_iso(session.t[-1])}"
            )
    ordered = sorted(spans, key=lambda x: x.start)
    for a, b in zip(ordered, ordered[1:]):
        if b.start < a.end:
            errors.append(f"{to_iso(b.start)}: overlaps the span starting {to_iso(a.start)}")
    return errors


def plot(s: Session, spans: list[Span], out: Path, title_note: str = "") -> Path:
    import plotly.graph_objects as go
    from plotly.subplots import make_subplots

    times = [dt.datetime.fromtimestamp(x, dt.UTC) for x in s.t]
    fig = make_subplots(
        rows=2,
        cols=1,
        shared_xaxes=True,
        vertical_spacing=0.06,
        subplot_titles=("Ground speed (m/s)", "Acceleration from GNSS speed (m/s²)"),
    )
    fig.add_trace(go.Scatter(x=times, y=s.speed, name="speed", line=dict(color="#555", width=1)), 1, 1)
    fig.add_trace(
        go.Scatter(x=times, y=median5(s.speed), name="median of 5 (tag filter)", line=dict(color="#000", width=2)), 1, 1
    )
    fig.add_trace(
        go.Scatter(x=times, y=acceleration(s), name="acceleration", line=dict(color="#d62728", width=1)), 2, 1
    )
    for y, name in ((V_RIDE, "v_ride"), (V_STOP, "v_stop")):
        fig.add_hline(y=y, line=dict(dash="dot", color="#888"), annotation_text=name, row=1, col=1)
    for sp in spans:
        fig.add_vrect(
            x0=dt.datetime.fromtimestamp(sp.start, dt.UTC),
            x1=dt.datetime.fromtimestamp(sp.end, dt.UTC),
            fillcolor=COLOURS.get(sp.label, "#000"),
            opacity=0.18,
            line_width=0,
            annotation_text=sp.label,
            annotation_position="top left",
        )
    fig.update_layout(
        title=f"{s.name} ({s.source}, {len(s)} points){title_note}",
        hovermode="x unified",
        height=720,
        xaxis2=dict(title="UTC", rangeslider=dict(visible=True)),
    )
    out.mkdir(parents=True, exist_ok=True)
    path = out / f"{s.name}.html"
    # Plotly is inlined so the page works offline.
    fig.write_html(path, include_plotlyjs=True, full_html=True)
    return path


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("plot", help="write an interactive HTML plot")
    p.add_argument("session", type=Path)
    p.add_argument("--labels", type=Path)
    p.add_argument("--out", type=Path, default=Path(__file__).parent / "out" / "label")
    p = sub.add_parser("suggest", help="write a draft label CSV")
    p.add_argument("session", type=Path)
    p.add_argument("--out", type=Path)
    p = sub.add_parser("check", help="validate a label CSV against its session")
    p.add_argument("session", type=Path)
    p.add_argument("labels", type=Path)
    p = sub.add_parser("add", help="append one span to a label CSV")
    p.add_argument("labels", type=Path)
    p.add_argument("start_iso")
    p.add_argument("end_iso")
    p.add_argument("label", choices=LABELS)
    a = ap.parse_args(argv)

    if a.cmd == "plot":
        s = load_session(a.session)
        if a.labels:
            spans, note = read_labels(a.labels), " — labels"
        else:
            spans, note = suggest(s), " — SUGGESTED spans (review before use)"
        print(plot(s, spans, a.out, note))
    elif a.cmd == "suggest":
        s = load_session(a.session)
        out = a.out or a.session.with_suffix(".suggested.csv")
        write_labels(out, suggest(s))
        print(out)
    elif a.cmd == "check":
        errors = validate(read_labels(a.labels), load_session(a.session))
        for e in errors:
            print("ERROR", e)
        print("ok" if not errors else f"{len(errors)} problem(s)")
        return 1 if errors else 0
    elif a.cmd == "add":
        spans = read_labels(a.labels) if a.labels.exists() else []
        new = Span(parse_iso(a.start_iso), parse_iso(a.end_iso), a.label)
        errors = validate(spans + [new])
        if errors:
            for e in errors:
                print("ERROR", e)
            return 1
        write_labels(a.labels, spans + [new])
    return 0


if __name__ == "__main__":
    sys.exit(main())

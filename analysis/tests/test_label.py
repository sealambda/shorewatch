"""Labelling tool: GPX/FIT import, suggestions, CSV validation, plot."""

import math
import re

import numpy as np
import pytest

import label
from tests.fitwriter import write_fit

T0 = 1_777_000_000.0  # 2026-04-24


def profile():
    """60 s ashore, 300 s riding, 20 s fall, 200 s riding, 150 s rest, 200 s riding, 60 s ashore."""
    segs = [(60, 0.2), (300, 8.0), (20, 0.3), (200, 8.0), (150, 0.4), (200, 8.0), (60, 0.1)]
    speeds = np.concatenate([np.full(n, v) for n, v in segs])
    t = T0 + np.arange(speeds.size, dtype=float)
    # Move east at the given speed (approx metres → degrees at 46°N).
    lon = 9.30 + np.cumsum(speeds) / (111_195 * math.cos(math.radians(46.15)))
    lat = np.full(speeds.size, 46.15)
    return t, lat, lon, speeds


def write_gpx(path, with_speed=True):
    t, lat, lon, spd = profile()
    pts = []
    for ti, la, lo, sp in zip(t, lat, lon, spd):
        ext = (
            f"<extensions><gpxtpx:TrackPointExtension><gpxtpx:speed>{sp}</gpxtpx:speed></gpxtpx:TrackPointExtension></extensions>"
            if with_speed
            else ""
        )
        pts.append(f'<trkpt lat="{la:.7f}" lon="{lo:.7f}"><time>{label.to_iso(ti)}</time>{ext}</trkpt>')
    path.write_text(
        '<?xml version="1.0"?><gpx version="1.1" xmlns="http://www.topografix.com/GPX/1/1" '
        'xmlns:gpxtpx="http://www.garmin.com/xmlschemas/TrackPointExtension/v2"><trk><trkseg>'
        + "".join(pts)
        + "</trkseg></trk></gpx>"
    )


@pytest.mark.parametrize("with_speed", [True, False])
def test_gpx_import(tmp_path, with_speed):
    p = tmp_path / "s.gpx"
    write_gpx(p, with_speed)
    s = label.load_session(p)
    assert len(s) == 990 and s.source == "gpx"
    assert s.t[0] == pytest.approx(T0)
    # Derived speeds (no extension) match within GNSS-free rounding.
    assert np.median(s.speed[100:300]) == pytest.approx(8.0, abs=0.05)


def test_fit_import(tmp_path):
    p = tmp_path / "s.fit"
    write_fit(p, zip(*profile()))
    s = label.load_session(p)
    assert len(s) == 990 and s.source == "fit"
    assert s.t[0] == pytest.approx(T0)
    assert s.lat[0] == pytest.approx(46.15, abs=1e-6)
    assert s.speed[150] == pytest.approx(8.0, abs=1e-3)


def test_unsupported_format(tmp_path):
    p = tmp_path / "phone.csv"
    p.write_text("time,ax\n")
    with pytest.raises(SystemExit):
        label.load_session(p)


def test_suggestions(tmp_path):
    p = tmp_path / "s.gpx"
    write_gpx(p)
    spans = label.suggest(label.load_session(p))
    labels = [s.label for s in spans]
    assert labels == ["ashore", "riding", "fall", "riding", "rest", "riding", "ashore"]
    assert label.validate(spans) == []
    fall = spans[2]
    assert 15 <= fall.end - fall.start <= 25


def test_csv_round_trip_and_validation(tmp_path):
    spans = [label.Span(T0, T0 + 60, "ashore"), label.Span(T0 + 60, T0 + 360, "riding")]
    f = tmp_path / "s.labels.csv"
    label.write_labels(f, spans)
    assert f.read_text().splitlines()[0] == "start_iso,end_iso,label"
    assert label.read_labels(f) == spans
    bad = spans + [label.Span(T0 + 300, T0 + 400, "fall"), label.Span(T0 + 500, T0 + 400, "crash")]
    errors = label.validate(bad)
    assert any("overlaps" in e for e in errors)
    assert any("unknown label" in e for e in errors)
    assert any("not after start" in e for e in errors)


def test_cli_add_check_and_plot(tmp_path):
    p = tmp_path / "s.gpx"
    write_gpx(p)
    f = tmp_path / "s.labels.csv"
    assert label.main(["add", str(f), label.to_iso(T0 + 360), label.to_iso(T0 + 380), "fall"]) == 0
    assert label.main(["add", str(f), label.to_iso(T0 + 370), label.to_iso(T0 + 390), "rest"]) == 1  # overlap
    assert label.main(["check", str(p), str(f)]) == 0
    assert label.main(["plot", str(p), "--labels", str(f), "--out", str(tmp_path / "html")]) == 0
    html = (tmp_path / "html" / "s.html").read_text()
    # Inlined bundle, no external script tag: the page works offline.
    assert "plotly" in html.lower()
    assert re.search(r"<script[^>]*\bsrc=", html) is None

"""Calibration recovers known channel parameters from synthetic surveys."""

import csv

import numpy as np
import pytest

import calibrate


def test_tobit_recovers_parameters_under_heavy_censoring():
    s, truth = calibrate.synthetic_survey(np.random.default_rng(3))
    assert s.seq_gap.sum() > 500, "precondition: many frames below sensitivity"
    tb = calibrate.fit(s, calibrate.Budget())
    ls = calibrate.fit(s, calibrate.Budget(), censored=False)
    assert tb.method == "tobit" and ls.method == "least_squares"
    assert tb.n == pytest.approx(truth["n"], abs=0.1)
    assert tb.sigma_db == pytest.approx(truth["sigma_db"], abs=0.5)
    assert tb.mount_loss_db == pytest.approx(truth["mount_loss_db"], abs=0.8)
    assert tb.submerged_loss_db == pytest.approx(truth["submerged_loss_db"], abs=1.5)
    # Least squares on received frames only is biased: weaker submerged loss, smaller σ.
    assert abs(ls.submerged_loss_db - truth["submerged_loss_db"]) > 3 * abs(
        tb.submerged_loss_db - truth["submerged_loss_db"]
    )
    assert ls.sigma_db < tb.sigma_db


def test_mount_loss_not_identified_without_reference():
    s, _ = calibrate.synthetic_survey(np.random.default_rng(5))
    keep = s.condition != "reference"
    s2 = calibrate.Survey(s.distance_m[keep], s.rssi_dbm[keep], s.condition[keep], s.seq_gap[keep])
    f = calibrate.fit(s2, calibrate.Budget(), mount_prior_db=3.0)
    assert not f.mount_identified and f.mount_loss_db == 3.0
    assert f.n == pytest.approx(2.8, abs=0.15)


def test_cli_writes_snippet(tmp_path):
    s, _ = calibrate.synthetic_survey(np.random.default_rng(7), frames=2000)
    p = tmp_path / "survey.csv"
    with p.open("w", newline="") as fh:
        w = csv.writer(fh)
        w.writerow(["time_iso", "tag_id", "lat", "lon", "distance_m", "rssi_dbm", "snr_db", "seq_gap", "condition"])
        for i, (d, r, c, g) in enumerate(zip(s.distance_m, s.rssi_dbm, s.condition, s.seq_gap)):
            w.writerow(
                [
                    f"2027-04-10T10:{i // 60 % 60:02d}:{i % 60:02d}Z",
                    "000007",
                    46.15,
                    9.35,
                    f"{d:.1f}",
                    f"{r:.1f}",
                    "0.0",
                    g,
                    c,
                ]
            )
    assert calibrate.main([str(p), "--out", str(tmp_path / "cal")]) == 0
    snippet = (tmp_path / "cal" / "channel.toml").read_text()
    assert snippet.startswith("[channel]") and "n = 2." in snippet and 'submerged = "partial"' in snippet

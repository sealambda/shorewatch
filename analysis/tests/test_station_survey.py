"""The station's survey export loads in calibrate.py (spec 14.8, ADR 0041).

`fixtures/station_survey.csv` is the station's golden export: the station test
`station/test/station/survey_test.exs` checks its own output against it byte
for byte, so a change on either side of the contract fails one of the two.
"""

import csv
from pathlib import Path

import numpy as np

import calibrate

FIXTURE = Path(__file__).parent / "fixtures" / "station_survey.csv"
CALIBRATE_COLUMNS = ["time_iso", "tag_id", "lat", "lon", "distance_m", "rssi_dbm", "snr_db", "seq_gap", "condition"]


def test_header_leads_with_the_columns_calibrate_reads():
    with FIXTURE.open(newline="") as f:
        header = next(csv.reader(f))
    assert header[: len(CALIBRATE_COLUMNS)] == CALIBRATE_COLUMNS


def test_station_export_loads_through_calibrate():
    s = calibrate.load_surveys([FIXTURE])
    assert len(s.distance_m) == 10
    assert s.seq_gap.tolist() == [0, 0, 2, 0, 2, 4, 0, 0, 2, 0]
    assert s.condition.tolist() == ["reference"] * 3 + ["submerged"] * 4 + ["riding"] * 3
    assert np.all((s.distance_m > 1000) & (s.distance_m < 2000))
    assert np.all((s.rssi_dbm < -100) & (s.rssi_dbm > -115)), "dBm, not the modem's ×10"


def test_fit_runs_on_a_station_export():
    fit = calibrate.fit(calibrate.load_surveys([FIXTURE]), calibrate.Budget())
    assert fit.method == "tobit"
    assert (fit.frames, fit.missed) == (10, 10)
    assert np.isfinite(fit.n) and np.isfinite(fit.sigma_db)

"""Configuration loading for the coverage pipeline."""

from __future__ import annotations

import json
import math
import tomllib
from dataclasses import dataclass, field
from pathlib import Path

from shapely.geometry import shape
from shapely.geometry.base import BaseGeometry


@dataclass(frozen=True)
class Site:
    name: str
    lat: float
    lon: float
    antenna_height_m: float
    note: str = ""
    above_water: bool = False  # height above the water level, not the DEM surface (spec 12.2)


@dataclass(frozen=True)
class Ground:
    permittivity: float
    conductivity_s_per_m: float


@dataclass(frozen=True)
class Link:
    tag_tx_power_dbm: float = 22.0
    tag_antenna_gain_dbi: float = 0.0
    station_antenna_gain_dbi: float = 3.0
    station_cable_loss_db: float = 1.5
    mount_loss_db: float = 3.0
    bw_hz: float = 125_000.0
    noise_figure_db: float = 6.0
    snr_threshold_db: float = -7.5
    margin_db: float = 15.0

    @property
    def noise_dbm(self) -> float:
        """Thermal noise floor: -174 + 10 log10(BW) + NF (spec 11.1)."""
        return -174.0 + 10.0 * math.log10(self.bw_hz) + self.noise_figure_db

    @property
    def sensitivity_dbm(self) -> float:
        return self.noise_dbm + self.snr_threshold_db

    @property
    def required_rssi_dbm(self) -> float:
        """RSSI needed for the summary: sensitivity + margin (spec 12)."""
        return self.sensitivity_dbm + self.margin_db

    def rssi_dbm(self, path_loss_db):
        """Received power at the station for a tag transmission."""
        return (
            self.tag_tx_power_dbm
            + self.tag_antenna_gain_dbi
            + self.station_antenna_gain_dbi
            - self.station_cable_loss_db
            - self.mount_loss_db
            - path_loss_db
        )


@dataclass(frozen=True)
class Propagation:
    model: str = "p526-delta-bullington"
    k_factor: float = 4.0 / 3.0
    profile_step_m: float = 30.0
    polarization: str = "vertical"
    max_range_m: float = 25_000.0
    rx_ground: str = "dem"
    water: Ground = Ground(80.0, 0.01)
    land: Ground = Ground(22.0, 0.003)


@dataclass(frozen=True)
class Sweep:
    """Shore sweep (spec 12.2): candidate sites on land near the water."""

    shore_m: float = 200.0
    step_m: float = 150.0
    heights_m: tuple[float, ...] = (3.0, 6.0, 12.0)
    h_rx_m: float = 0.3


@dataclass(frozen=True)
class Config:
    name: str
    freq_hz: float
    h_rx_m: tuple[float, ...]
    grid_m: float
    water_polygon: Path
    bbox_margin_deg: float
    dem: Path
    link: Link = field(default_factory=Link)
    propagation: Propagation = field(default_factory=Propagation)
    sweep: Sweep = field(default_factory=Sweep)

    def water_geometry(self) -> BaseGeometry:
        return load_polygon(self.water_polygon)

    def dem_bbox(self) -> tuple[float, float, float, float]:
        """(west, south, east, north) of the water polygon plus margin."""
        w, s, e, n = self.water_geometry().bounds
        m = self.bbox_margin_deg
        return (w - m, s - m, e + m, n + m)


def load_polygon(path: Path) -> BaseGeometry:
    """Union of all polygon features in a GeoJSON file."""
    data = json.loads(Path(path).read_text())
    feats = data["features"] if data.get("type") == "FeatureCollection" else [data]
    geoms = [shape(f["geometry"] if "geometry" in f else f) for f in feats]
    out = geoms[0]
    for g in geoms[1:]:
        out = out.union(g)
    return out


def load_config(path: Path | str) -> Config:
    path = Path(path).resolve()
    raw = tomllib.loads(path.read_text())
    base = path.parent
    spot = raw.get("spot", {})
    prop = dict(raw.get("propagation", {}))
    for key in ("water", "land"):
        if key in prop:
            prop[key] = Ground(**prop[key])
    sweep = dict(raw.get("sweep", {}))
    if "heights_m" in sweep:
        sweep["heights_m"] = tuple(float(h) for h in sweep["heights_m"])
    return Config(
        name=raw["name"],
        freq_hz=float(raw["freq_hz"]),
        h_rx_m=tuple(float(h) for h in raw["h_rx_m"]),
        grid_m=float(raw["grid_m"]),
        water_polygon=(base / spot["water_polygon"]).resolve(),
        bbox_margin_deg=float(spot.get("bbox_margin_deg", 0.03)),
        dem=(base / spot["dem"]).resolve(),
        link=Link(**raw.get("link", {})),
        propagation=Propagation(**prop),
        sweep=Sweep(**sweep),
    )


def _one_height(s: dict) -> bool:
    if ("antenna_height_m" in s) == ("antenna_above_water_m" in s):
        raise ValueError(f"site {s.get('name')}: give exactly one of antenna_height_m, antenna_above_water_m")
    return True


def load_sites(path: Path | str) -> tuple[list[Site], bool]:
    """Returns the sites and whether the file is marked as placeholder."""
    raw = tomllib.loads(Path(path).read_text())
    sites = [
        Site(
            name=s["name"],
            lat=float(s["lat"]),
            lon=float(s["lon"]),
            antenna_height_m=float(s.get("antenna_height_m", s.get("antenna_above_water_m"))),
            note=s.get("note", ""),
            above_water="antenna_above_water_m" in s,
        )
        for s in raw["site"]
        if _one_height(s)
    ]
    return sites, bool(raw.get("placeholder", False))

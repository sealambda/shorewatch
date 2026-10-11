"""Spot water from basemap tiles: orientation, seams, one ring (ADR 0014)."""

import gzip

import mapbox_vector_tile
from shapely.geometry import Point, Polygon, shape

import spot

Z = 15


def tile(lake_px, kind_detail="lake"):
    """One gzip MVT tile with a single water polygon in pixel coords (y down)."""
    layer = {
        "name": "water",
        "features": [{"geometry": Polygon(lake_px).wkt, "properties": {"kind": "water", "kind_detail": kind_detail}}],
    }
    return gzip.compress(mapbox_vector_tile.encode([layer], default_options={"y_coord_down": True}))


def test_north_west_quarter_maps_to_north_west():
    ((x, y),) = spot.tile_range([9.3555, 46.1405, 9.3556, 46.1406], Z)
    nw = [(0, 0), (2048, 0), (2048, 2048), (0, 2048)]
    [lake] = spot.lake_polygons(tile(nw), Z, x, y)
    to_ll = spot.tile_to_lonlat(Z, x, y, 4096)
    assert lake.contains(Point(to_ll(512, 512)))
    assert not lake.contains(Point(to_ll(3584, 3584)))
    assert to_ll(0, 0)[1] > to_ll(0, 4096)[1], "pixel y grows southwards"


def test_tiles_join_into_one_ring_and_rivers_are_ignored():
    ((x, y),) = spot.tile_range([9.3555, 46.1405, 9.3556, 46.1406], Z)
    lakes = spot.lake_polygons(tile([(1024, 1024), (4096, 1024), (4096, 3072), (1024, 3072)]), Z, x, y)
    lakes += spot.lake_polygons(tile([(0, 1024), (3072, 1024), (3072, 3072), (0, 3072)]), Z, x + 1, y)
    assert spot.lake_polygons(tile([(0, 0), (4096, 0), (4096, 4096)], "river"), Z, x, y) == []
    w, s = spot.tile_to_lonlat(Z, x, y, 4096)(0, 4096)
    e, n = spot.tile_to_lonlat(Z, x + 1, y, 4096)(4096, 0)
    water, notes = spot.water_from_lakes(lakes, [w, s, e, n], simplify_m=1)
    assert notes == []
    assert len(water.interiors) == 0
    assert len(water.exterior.coords) == 5, "two half-tiles merge into one rectangle"


# --- The whole `just spot` run on a synthetic extract --------------------------

import json  # noqa: E402
import math  # noqa: E402

import pytest  # noqa: E402
from pmtiles.tile import Compression, TileType, zxy_to_tileid  # noqa: E402
from pmtiles.writer import Writer  # noqa: E402


def basemap(path, tiles, bounds):
    """A tiny Protomaps-like extract: `tiles` maps (x, y) at Z to tile bytes."""
    with open(path, "wb") as f:
        w = Writer(f)
        for (x, y), data in sorted(tiles.items(), key=lambda kv: zxy_to_tileid(Z, *kv[0])):
            w.write_tile(zxy_to_tileid(Z, x, y), data)
        # Header bounds are whole 1e-7 degrees: round outwards to cover `bounds`.
        e7 = [math.floor(bounds[0] * 1e7), math.floor(bounds[1] * 1e7)]
        e7 += [math.ceil(bounds[2] * 1e7), math.ceil(bounds[3] * 1e7)]
        header = {"tile_type": TileType.MVT, "tile_compression": Compression.GZIP}
        header |= dict(zip(["min_lon_e7", "min_lat_e7", "max_lon_e7", "max_lat_e7"], e7))
        w.finalize(header, {"planetiler:buildtime": "2026-10-06T00:00:00.000Z"})


def lake_with_island(island=True):
    """A lake over most of one tile, an island in it, and a small pond."""
    layer = {
        "name": "water",
        "features": [
            {
                "geometry": Polygon(
                    [(400, 400), (3700, 400), (3700, 3700), (400, 3700)],
                    [[(1800, 1800), (2200, 1800), (2200, 2200), (1800, 2200)]] if island else [],
                ).wkt,
                "properties": {"kind": "water", "kind_detail": "lake"},
            },
            {
                "geometry": Polygon([(3850, 3850), (4000, 3850), (4000, 4000), (3850, 4000)]).wkt,
                "properties": {"kind": "water", "kind_detail": "lake"},
            },
        ],
    }
    return gzip.compress(mapbox_vector_tile.encode([layer], default_options={"y_coord_down": True}))


@pytest.fixture
def spot_files(tmp_path, monkeypatch):
    # Outputs are relative to the repository root, as in `just spot`.
    monkeypatch.setattr(spot, "REPO", tmp_path)
    ((x, y),) = spot.tile_range([9.3555, 46.1405, 9.3556, 46.1406], Z)
    to_ll = spot.tile_to_lonlat(Z, x, y, 4096)
    w, s = to_ll(0, 4096)
    e, n = to_ll(4096, 0)
    pm = tmp_path / "spot.pmtiles"
    basemap(pm, {(x, y): lake_with_island()}, [w, s, e, n])
    beach_lon, beach_lat = to_ll(300, 2000)  # on the shore west of the lake
    site_lon, site_lat = to_ll(100, 100)  # on land
    toml = tmp_path / "spot.toml"
    toml.write_text(
        f'name = "test-spot"\nplaceholder = true\nbbox = [{w}, {s}, {e}, {n}]\nsimplify_m = 1\n'
        'water_polygon = "water.geojson"\nstation_spot = "station.geojson"\n'
        f"launch_zones = [{{ lat = {beach_lat}, lon = {beach_lon}, radius_m = 70 }}]\n"
        f'[[station_site]]\nname = "site-a"\nlat = {site_lat}\nlon = {site_lon}\nantenna_height_m = 12\n'
    )
    return toml, pm, tmp_path


def test_writes_the_simulator_water_and_the_station_spot(spot_files, capsys):
    toml, pm, out = spot_files
    spot.main([str(toml), "--basemap", str(pm)])

    water = json.loads((out / "water.geojson").read_text())
    [feature] = water["features"]
    props = feature["properties"]
    assert props["role"] == "water"
    assert props["attribution"] == "© OpenStreetMap contributors (ODbL)"
    assert "2026-10-06" in props["source"]
    geom = feature["geometry"]
    assert geom["type"] == "Polygon" and len(geom["coordinates"]) == 1, "one outer ring, no holes"

    station = json.loads((out / "station.geojson").read_text())
    assert station["name"] == "test-spot (PLACEHOLDER)"
    roles = [f["properties"]["role"] for f in station["features"]]
    assert roles == ["water", "launch_zone", "station"]
    assert all(f["properties"]["placeholder"] for f in station["features"])
    assert station["features"][1]["properties"]["radius_m"] == 70

    report = capsys.readouterr().out
    assert "dropped 1 smaller lake(s)" in report
    assert "dropped 1 hole(s)" in report
    assert "station site-a: on land" in report
    assert "centroid" in report and "on water" in report


def test_refuses_a_missing_or_too_small_basemap(spot_files, tmp_path):
    toml, pm, _ = spot_files
    with pytest.raises(SystemExit, match="just basemap"):
        spot.main([str(toml), "--basemap", str(tmp_path / "none.pmtiles")])
    small = tmp_path / "small.pmtiles"
    ((x, y),) = spot.tile_range([9.3555, 46.1405, 9.3556, 46.1406], Z)
    basemap(small, {(x, y): lake_with_island()}, [9.35, 46.14, 9.351, 46.141])
    with pytest.raises(SystemExit, match="re-run `just basemap` with the spot bbox"):
        spot.main([str(toml), "--basemap", str(small)])


def test_no_lake_in_the_box_is_an_error():
    with pytest.raises(SystemExit, match="no lake polygons"):
        spot.water_from_lakes([], [9.35, 46.14, 9.36, 46.15], simplify_m=1)


def test_shore_places_merge_per_kind_and_keep_the_name(spot_files):
    toml, pm, out = spot_files
    ((x, y),) = spot.tile_range([9.3555, 46.1405, 9.3556, 46.1406], Z)
    poi = lambda px, kind, name=None: {  # noqa: E731
        "geometry": Point(px).wkt,
        "properties": {"kind": kind} | ({"name": name} if name else {}),
    }
    pois = {
        "name": "pois",
        "features": [
            poi((300, 300), "marina"),
            poi((310, 300), "marina", "Porto"),  # same harbour, about 1 m away
            poi((300, 3000), "marina", "Darsena"),  # another harbour
            poi((305, 300), "slipway"),  # a different kind is never merged
            poi((320, 320), "ferry_terminal", "Pier"),
            poi((2000, 2000), "bench"),
        ],
    }
    tile = gzip.decompress(lake_with_island())
    water = mapbox_vector_tile.decode(tile, default_options={"y_coord_down": True})["water"]
    layers = [
        {"name": "water", "features": [{"geometry": shape(f["geometry"]).wkt, "properties": f["properties"]}]}
        for f in water["features"][:1]
    ] + [pois]
    to_ll = spot.tile_to_lonlat(Z, x, y, 4096)
    w, s = to_ll(0, 4096)
    e, n = to_ll(4096, 0)
    data = gzip.compress(mapbox_vector_tile.encode(layers, default_options={"y_coord_down": True}))
    basemap(pm, {(x, y): data}, [w, s, e, n])

    spot.main([str(toml), "--basemap", str(pm)])
    station = json.loads((out / "station.geojson").read_text())
    places = [(f["properties"]["role"], f["properties"].get("name")) for f in station["features"][3:]]
    assert sorted(places, key=str) == sorted(
        [("ferry_pier", "Pier"), ("marina", "Porto"), ("marina", "Darsena"), ("slipway", None)], key=str
    )
    assert all("OpenStreetMap" in f["properties"]["attribution"] for f in station["features"][3:])

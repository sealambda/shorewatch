"""Spot water from basemap tiles: orientation, seams, one ring (ADR 0014)."""

import gzip

import mapbox_vector_tile
from shapely.geometry import Point, Polygon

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
    (x, y), = spot.tile_range([9.3555, 46.1405, 9.3556, 46.1406], Z)
    nw = [(0, 0), (2048, 0), (2048, 2048), (0, 2048)]
    [lake] = spot.lake_polygons(tile(nw), Z, x, y)
    to_ll = spot.tile_to_lonlat(Z, x, y, 4096)
    assert lake.contains(Point(to_ll(512, 512)))
    assert not lake.contains(Point(to_ll(3584, 3584)))
    assert to_ll(0, 0)[1] > to_ll(0, 4096)[1], "pixel y grows southwards"


def test_tiles_join_into_one_ring_and_rivers_are_ignored():
    (x, y), = spot.tile_range([9.3555, 46.1405, 9.3556, 46.1406], Z)
    lakes = spot.lake_polygons(tile([(1024, 1024), (4096, 1024), (4096, 3072), (1024, 3072)]), Z, x, y)
    lakes += spot.lake_polygons(tile([(0, 1024), (3072, 1024), (3072, 3072), (0, 3072)]), Z, x + 1, y)
    assert spot.lake_polygons(tile([(0, 0), (4096, 0), (4096, 4096)], "river"), Z, x, y) == []
    w, s = spot.tile_to_lonlat(Z, x, y, 4096)(0, 4096)
    e, n = spot.tile_to_lonlat(Z, x + 1, y, 4096)(4096, 0)
    water, notes = spot.water_from_lakes(lakes, [w, s, e, n], simplify_m=1)
    assert notes == []
    assert len(water.interiors) == 0
    assert len(water.exterior.coords) == 5, "two half-tiles merge into one rectangle"

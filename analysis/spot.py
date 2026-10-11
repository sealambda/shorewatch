"""Spot geometry from the basemap (spec 11.2, ADR 0014).

Reads a spot TOML (station site, launch zones, bounding box) and the local
Protomaps extract from `just basemap`. Writes:

- the simulator's water polygon (`water_polygon` in the TOML): the largest
  lake in the box, holes dropped, simplified to `simplify_m`;
- the station's default spot GeoJSON (`station_spot`): that water polygon,
  the launch zones, the station site and the shore places (marinas, slipways,
  ferry piers) from the basemap's points of interest (ADR 0086).

The extract is the map the dashboard draws, so the simulated water matches
what the operator sees. Both outputs are committed; only regeneration needs
the extract. Data © OpenStreetMap contributors (ODbL).

    uv run python spot.py ../scenarios/upper-como/spot.placeholder.toml
"""

import argparse
import gzip
import json
import math
import sys
import tomllib
from pathlib import Path

import mapbox_vector_tile
from pmtiles.reader import MmapSource, Reader
from shapely import affinity
from shapely.geometry import LineString, MultiPolygon, Point, Polygon, box, mapping, shape
from shapely.ops import transform, unary_union

REPO = Path(__file__).resolve().parent.parent


def tile_range(bbox, z):
    """Tiles (x, y) covering bbox = (min_lon, min_lat, max_lon, max_lat) at zoom z."""
    n = 2**z

    def xy(lon, lat):
        y = (1 - math.asinh(math.tan(math.radians(lat))) / math.pi) / 2 * n
        return int((lon + 180) / 360 * n), int(y)

    x0, y0 = xy(bbox[0], bbox[3])
    x1, y1 = xy(bbox[2], bbox[1])
    return [(x, y) for x in range(x0, x1 + 1) for y in range(y0, y1 + 1)]


def tile_to_lonlat(z, x, y, extent):
    """Maps MVT pixel coordinates (y down) of tile z/x/y to lon/lat."""
    n = 2**z

    def f(px, py, *_):
        lon = (x + px / extent) / n * 360 - 180
        lat = math.degrees(math.atan(math.sinh(math.pi * (1 - 2 * (y + py / extent) / n))))
        return lon, lat

    return f


def lake_polygons(tile_bytes, z, x, y):
    """Lake polygons (lon/lat) in one gzip MVT tile of the Protomaps basemap."""
    layer = mapbox_vector_tile.decode(gzip.decompress(tile_bytes), default_options={"y_coord_down": True}).get("water")
    if not layer:
        return []
    to_ll = tile_to_lonlat(z, x, y, layer["extent"])
    out = []
    for f in layer["features"]:
        if f["properties"].get("kind_detail") != "lake" or "Polygon" not in f["geometry"]["type"]:
            continue
        g = shape(f["geometry"]).buffer(0)
        out.append(transform(lambda xs, ys: tuple(zip(*(to_ll(a, b) for a, b in zip(xs, ys)))), g))
    return out


# Basemap point-of-interest kinds drawn as shore places, and their spot role (ADR 0086).
SHORE_KINDS = {"marina": "marina", "slipway": "slipway", "ferry_terminal": "ferry_pier"}


def shore_places(tile_bytes, z, x, y):
    """(role, lon, lat, name) for the shore points of interest in one gzip MVT tile."""
    layer = mapbox_vector_tile.decode(gzip.decompress(tile_bytes), default_options={"y_coord_down": True}).get("pois")
    if not layer:
        return []
    to_ll = tile_to_lonlat(z, x, y, layer["extent"])
    out = []
    for f in layer["features"]:
        role = SHORE_KINDS.get(f["properties"].get("kind"))
        if role and f["geometry"]["type"] == "Point":
            lon, lat = to_ll(*f["geometry"]["coordinates"])
            out.append((role, lon, lat, f["properties"].get("name")))
    return out


def merge_places(places, bbox, within_m):
    """Places inside bbox, one per role within `within_m`: a harbour is often mapped as
    several points, and tile buffers repeat points. Named points win."""
    fwd, _ = local_metres((bbox[1] + bbox[3]) / 2)
    inside = [p for p in places if box(*bbox).contains(Point(p[1], p[2]))]
    kept = []
    # ponytail: O(n²) over tens of places per spot.
    for p in sorted(inside, key=lambda p: (p[0], p[3] is None, p[1], p[2])):
        here = fwd(Point(p[1], p[2]))
        if not any(k[0] == p[0] and fwd(Point(k[1], k[2])).distance(here) < within_m for k in kept):
            kept.append(p)
    return kept


def local_metres(lat0):
    """Equirectangular metres around lat0, and back. Good to < 0.1% over a spot."""
    kx, ky = 111_320 * math.cos(math.radians(lat0)), 110_574

    def fwd(g):
        return affinity.scale(g, kx, ky, origin=(0, 0))

    def back(g):
        return affinity.scale(g, 1 / kx, 1 / ky, origin=(0, 0))

    return fwd, back


def water_from_lakes(lakes, bbox, simplify_m):
    """Largest single-ring lake polygon inside bbox, simplified. Returns (polygon, notes)."""
    fwd, back = local_metres((bbox[1] + bbox[3]) / 2)
    # Lakes are split at tile edges; a 0.5 m buffer out and back closes the seams.
    merged = back(fwd(unary_union(lakes)).buffer(0.5).buffer(-0.5)).intersection(box(*bbox))
    parts = list(merged.geoms) if isinstance(merged, MultiPolygon) else [merged]
    parts = [p for p in parts if isinstance(p, Polygon) and not p.is_empty]
    if not parts:
        raise SystemExit("no lake polygons in the bounding box")
    lake = max(parts, key=lambda p: fwd(p).area)
    notes = []
    if len(parts) > 1:
        notes.append(f"dropped {len(parts) - 1} smaller lake(s)")
    if lake.interiors:
        notes.append(f"dropped {len(lake.interiors)} hole(s) (islands): the simulator reads one outer ring")
    lake = Polygon(lake.exterior)
    lake = back(fwd(lake).simplify(simplify_m, preserve_topology=True))
    if not lake.is_valid or not isinstance(lake, Polygon):
        raise SystemExit("simplified water polygon is not a valid single polygon")
    return lake, notes


def rounded(geom):
    return json.loads(json.dumps(mapping(geom)), parse_float=lambda v: round(float(v), 6))


def report(water, spot):
    """Plain-language checks the operator can read: where things sit relative to the water."""
    fwd, _ = local_metres(water.centroid.y)
    w = fwd(water)
    lines = [f"water: {len(water.exterior.coords) - 1} vertices, {w.area / 1e6:.1f} km²"]
    c = water.centroid
    lines.append(f"centroid {c.y:.5f}, {c.x:.5f} is {'on water' if water.contains(c) else 'ON LAND'}")
    for s in spot.get("station_site", []):
        p = Point(s["lon"], s["lat"])
        where = "on water" if water.contains(p) else "on land"
        lines.append(f"station {s['name']}: {where}, {w.exterior.distance(fwd(p)):.0f} m from the shore")
    for z in spot.get("launch_zones", []):
        p = Point(z["lon"], z["lat"])
        d = w.exterior.distance(fwd(p))
        where = "on water" if water.contains(p) else "on land"
        lines.append(
            f"launch zone {z['lat']}, {z['lon']} r={z['radius_m']} m: centre {where}, {d:.0f} m from the shore"
        )
        # Launching riders head straight for the centroid (rider.rs), so that line should be water.
        seg = fwd(LineString([(p.x, p.y), (c.x, c.y)]))
        dry = seg.length - seg.intersection(w).length
        lines.append(f"  straight line to the centroid: {seg.length:.0f} m, {dry:.0f} m of it on land")
    return lines


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("spot", type=Path, help="spot TOML, e.g. scenarios/upper-como/spot.placeholder.toml")
    ap.add_argument("--basemap", type=Path, default=REPO / "station/priv/basemap/spot.pmtiles")
    ap.add_argument("--zoom", type=int, default=15)
    a = ap.parse_args(argv)

    spot = tomllib.loads(a.spot.read_text())
    bbox = spot["bbox"]
    simplify_m = spot.get("simplify_m", 10)
    if not a.basemap.exists():
        sys.exit(f"{a.basemap} not found: run `just basemap` first (online, once)")

    with open(a.basemap, "rb") as f:
        r = Reader(MmapSource(f))
        h, meta = r.header(), r.metadata()
        have = (h["min_lon_e7"] / 1e7, h["min_lat_e7"] / 1e7, h["max_lon_e7"] / 1e7, h["max_lat_e7"] / 1e7)
        if not (have[0] <= bbox[0] and have[1] <= bbox[1] and have[2] >= bbox[2] and have[3] >= bbox[3]):
            sys.exit(f"basemap covers {have}, spot bbox is {bbox}: re-run `just basemap` with the spot bbox")
        lakes, places = [], []
        for x, y in tile_range(bbox, a.zoom):
            data = r.get(a.zoom, x, y)
            if data:
                lakes += lake_polygons(data, a.zoom, x, y)
                places += shore_places(data, a.zoom, x, y)

    water, notes = water_from_lakes(lakes, bbox, simplify_m)
    source = {
        "source": f"Protomaps basemap (planetiler build {meta.get('planetiler:buildtime', '?')}), "
        f"water layer, kind_detail=lake, z{a.zoom}",
        "attribution": "© OpenStreetMap contributors (ODbL)",
        "simplify_m": simplify_m,
        "generated_by": "just spot",
    }
    placeholder = bool(spot.get("placeholder", False))

    water_path = REPO / spot["water_polygon"]
    water_fc = {
        "type": "FeatureCollection",
        "features": [
            {
                "type": "Feature",
                "properties": {"role": "water", "name": f"{spot['name']} water", **source},
                "geometry": rounded(water),
            }
        ],
    }
    water_path.write_text(json.dumps(water_fc, indent=1) + "\n")

    station_features = [
        water_fc["features"][0] | {"properties": water_fc["features"][0]["properties"] | {"placeholder": placeholder}}
    ]
    for z in spot.get("launch_zones", []):
        station_features.append(
            {
                "type": "Feature",
                "properties": {"role": "launch_zone", "radius_m": z["radius_m"], "placeholder": placeholder},
                "geometry": {"type": "Point", "coordinates": [z["lon"], z["lat"]]},
            }
        )
    for s in spot.get("station_site", [])[:1]:
        station_features.append(
            {
                "type": "Feature",
                "properties": {
                    "role": "station",
                    "name": s["name"],
                    "antenna_height_m": s["antenna_height_m"],
                    "placeholder": placeholder,
                },
                "geometry": {"type": "Point", "coordinates": [s["lon"], s["lat"]]},
            }
        )
    places = merge_places(places, bbox, spot.get("shore_merge_m", 300))
    for role, lon, lat, place_name in places:
        props = {"role": role} | ({"name": place_name} if place_name else {})
        station_features.append(
            {
                "type": "Feature",
                "properties": props | {"attribution": source["attribution"]},
                "geometry": {"type": "Point", "coordinates": [round(lon, 6), round(lat, 6)]},
            }
        )
    station_path = REPO / spot["station_spot"]
    name = spot["name"] + (" (PLACEHOLDER)" if placeholder else "")
    station_path.write_text(
        json.dumps({"type": "FeatureCollection", "name": name, "features": station_features}, indent=1) + "\n"
    )

    print(f"wrote {water_path.relative_to(REPO)} and {station_path.relative_to(REPO)}")
    counts = {r: sum(p[0] == r for p in places) for r in SHORE_KINDS.values()}
    notes.append("shore places: " + ", ".join(f"{n} {r}" for r, n in counts.items()))
    for line in notes + report(water, spot):
        print("  " + line)


if __name__ == "__main__":
    main()

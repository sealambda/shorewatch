# 0014 — Spot water from the basemap

Date: 2026-10-05 · Status: Accepted 2026-10-12 by Giorgio

## Context

The upper-Como water polygon was a hand-drawn 13-vertex placeholder. On the real map (ADR 0028), parts of it covered land and missed water. The launch zone sat about 150 m inland and 180 m outside the polygon. Riders heading out from it crossed Domaso on the map. The station's spot file was a hand-made copy of the same geometry, so the simulator and the station only agreed because the copies matched.

Giorgio gave the simulation spot on 2026-10-05:

- the station at 46.148633, 9.330871;
- the launch spot at the beach about 100 m from there.

He also asked for the water to come from the map rather than be drawn by hand.

## Decision

- **One spot file.** `scenarios/upper-como/spot.placeholder.toml` holds the bounding box, the station site and the launch zones.
  - The station is `site-a` at 46.148633, 9.330871. The 12 m antenna height stays an initial guess.
  - The launch zone is the beach south of Domaso, OpenStreetMap way 228729834. It is the beach's enclosing circle: centre 46.149109, 9.333255, radius 70 m. The beach is a strip about 140 m long; its centre is about 200 m from the station.
- **Water from the basemap.** `just spot` runs `analysis/spot.py`.
  - It reads the local Protomaps extract from `just basemap` and unions the z15 `water` polygons with `kind_detail = lake`.
  - It keeps the largest lake inside the box and drops holes, because the simulator reads one outer ring. Today that drops one 3,000 m² islet near Sorico.
  - It simplifies the ring to 10 m (`simplify_m`). The result has 436 vertices and 33 km².
- **Two generated outputs, both committed:**
  - `scenarios/upper-como/water.geojson` for the simulator and coverage;
  - `station/priv/spot/upper-como.placeholder.geojson` for the station.

  Both carry the extract's build date and OpenStreetMap (ODbL) attribution. The station file has no separate `boundary` feature, so the water is the boundary (spec 14.7).
- **Copies.** Scenario TOMLs, the spec 11.2 example and the test scenarios repeat the station and launch zone inline, because `[spot]` has no include mechanism. `analysis/radio_coverage/sites.placeholder.toml` `site-a` moved with the station.

## Consequences

- In one full 2 h run of the spec 11.2 scenario (seed 42, twin at 30×), the simulator put no rider on land: 0 of 35,220 rider samples and 0 of 1,174 RIB samples were outside the water and the launch zone. The straight launch line from the beach to the lake's centroid crosses no land.
- What the station draws is the reported fixes, which carry GNSS noise. In the first simulated hour, 159 of 9,195 fixes (1.7%) were up to 6 m onto land, all from riders stopped at the shore. One of 9,165 track segments cut 11 m of land.
- Riders still move in straight lines when launching, returning and escaping a shore. On a different spot with a peninsula in the way, they could cross land. `spot.py` prints whether the launch-to-centroid line crosses land, so check that output when the spot changes.
- With 436 vertices instead of 13, `sim regress` takes 3.9 s instead of 2.2 s. Every spec 16 row still passes: fresh position 97.1% of riding time (was 97.1%), SOS detection 99.8%, SEEN round trip 99.85%.
- Riders waiting on the beach are inside the launch zone but outside the lake, so `outside_boundary` still raises a WATCH for each of them from 60 s until `ashore` takes over at 120 s. This happened 9 times in the first 90 s of the twin.
- Coverage outputs in `analysis/out/` predate the new site and polygon. Re-run `just coverage` before using them.
- Regenerating needs `just basemap` first (online). The generated files change only when OpenStreetMap or the spot file changes.

# 0028 — Offline basemap

Date: 2026-10-05 · Status: Accepted 2026-10-12 by Giorgio · Amended by [0074](0074-shorewatch-day-chart-operator-view.md): light flavour, icon layers dropped; [0086](0086-shore-and-traffic-on-the-map.md): ferry routes and shore places drawn, boundaries dropped

## Context

Spec 14.5 already allowed a local Protomaps extract, but nothing produced one, so the map showed the spot polygons on a black background. Giorgio asked for an OpenStreetMap base layer, ideally one built for water sports such as OpenSeaMap.

The station must work with the network unplugged, so every map asset has to be prepared at build time.

- **OpenSeaMap's seamark layer** is raster tiles from a volunteer-run server. Its FAQ gives the tile licence (CC-BY-SA 2.0) but does not address bulk or offline download, and raster tiles cannot be restyled for the dark dashboard.
- **The OpenStreetMap tags OpenSeaMap renders**, drawn as vectors, were tried. On upper Lake Como that meant about 80 harbours, slipways, clubs, beaches and ferry piers, and no buoys or lights. Giorgio found the layer cluttered and not needed (2026-10-05), so it was removed.

## Decision

- **Basemap:** a Protomaps PMTiles extract of the spot's bounding box (zoom ≤ 15). It is drawn with `@protomaps/basemaps` 5.7.2, dark flavour, with water tinted navy. Place and road labels use Italian names where tagged, falling back to `name`.
- **Glyphs and sprites:** taken from `protomaps/basemaps-assets` at commit `028c18f713baecad011301ff7a69acc39bcc2ae7`. Only the glyph ranges for Latin script and general punctuation are kept (0–255, 256–511, 8192–8447).
- **What the station draws on top:** launch zones, the station and the tags. The basemap's points of interest (`pois`: marinas, shops and so on) are left out, so only riders catch the eye. The basemap already shows the water, so the spot's water polygon is drawn only when there is no basemap. The boundary is never drawn. The spot's water is itself derived from this extract (ADR 0014).
- **Tooling:** `just basemap` runs the whole step. The `pmtiles` CLI is pinned in `.tool-versions` (`github:protomaps/go-pmtiles 1.31.2`).
- **Serving:** every file lives in `station/priv/basemap/`, which is gitignored, and is served by `BasemapController`. `/basemap/spot.pmtiles` keeps its Range support, and fonts and sprites come from `/basemap/assets/…`. The directory is outside `priv/static` on purpose: in dev, `Plug.Static` answers 400 for any file there that is missing from its `:only` list, which had broken `/basemap/spot.pmtiles` since the route was added. This also keeps the extract out of `phx.digest`.

## Consequences

- Each asset is optional and is detected separately. With none of them, the station still boots and the map falls back to the spot's water on a plain background. With the extract but no glyphs, the map drops label layers instead of requesting fonts that are missing.
- A label that uses a script outside the kept glyph ranges loses those characters. For an Italian spot this does not arise. Add ranges if a spot needs them.
- `@protomaps/basemaps` and the daily build share a tile schema (v4 for basemaps 5.x). When either is bumped, check the map: layers that do not match the schema disappear silently.
- The extract changes whenever OpenStreetMap changes, so two builds can differ. It is not committed.

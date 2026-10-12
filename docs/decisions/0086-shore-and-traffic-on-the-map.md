# 0086 — Shore and traffic on the map: ferry routes, marinas, slipways, ferry piers

Date: 2026-10-11 · Status: Accepted 2026-10-12 by Giorgio · Amends [0028](0028-offline-basemap.md) and [0074](0074-shorewatch-day-chart-operator-view.md)

## Context

Giorgio asked for a map that shows what matters for water sports, such as marinas, docks and scheduled ferry routes, taking OpenSeaMap as inspiration. It should keep to what helps the people in the RIB and at the beach, with no needless detail.

On 2026-10-05 an OpenSeaMap-style layer was tried and removed as clutter (ADR 0028). It drew every harbour, slipway, club, beach and ferry pier, about 80 marks on upper Lake Como. This time the set is chosen by asking one question for each kind: does a rescuer act on it?

On the extract (Protomaps build of 2026-10-04):

- **Ferry routes** (`roads`, kind `ferry`) are in the tiles from zoom 12, with names such as "Dongo - Menaggio". The Protomaps style does not draw them at all.
- **Marinas** are points of interest from zoom 13. **Slipways** and **ferry terminals** appear only in the zoom-15 tiles. The phone opens the map at about zoom 14, so points read live from the tiles would be missing exactly when they are needed.
- **Piers** are already drawn by the basemap.
- **No buoys, lights or hazards** are mapped on this lake, as ADR 0028 also found.
- **County and town boundaries** cross the lake. On a light chart they look like routes.

## Decision

- **Kept, and why:**
  - **ferry routes**: scheduled traffic and its wake, which riders and the RIB must keep clear of;
  - **ferry piers**: where that traffic berths;
  - **marinas**: shelter, and a place to land a casualty;
  - **slipways**: where a RIB is launched or recovered.
- **Left out:** clubs, schools and shops, beach names, hospitals, bus stops and every other point of interest. A casualty handover point (where the ambulance meets the RIB) is specific to each site and is not in OpenStreetMap. It is open for Giorgio (spec 19).
- **Shore places live in the spot file** as Point features with roles `marina`, `slipway` and `ferry_pier` (spec 14.7). `just spot` takes them from the zoom-15 tiles inside the spot's box and merges points of the same kind within `shore_merge_m` of the spot TOML (300 m, initial guess), because one harbour is often mapped as several points: Marina di Domaso is four along 400 m. This gives:
  - the marks at every zoom;
  - the marks without the basemap;
  - places the operator can edit, for example to add the school's own slipway or to delete a marina that has closed.
- **Ferry routes are read from the basemap** (lines need no extraction). They are drawn in magenta, the chart colour for routes, as a thin dashed line with the route name along it from zoom 14. Blue, yellow, orange and red stay with the levels, and dashed ink stays with the rings, the launch zones and the drift arrow.
- **Shore marks are small ink-on-white discs**: an anchor for a marina and a ramp for a slipway. Ferry piers use a magenta ship, which ties them to the routes. Every shore layer sits under the tails, rider marks and names, and its labels give way to theirs.
- **Boundaries are not drawn.**
- **Frame riders.** A map button fits every rider with a fix back into view. Before, the map framed the riders once at load, and an operator who had panned away had no quick way back.

## Consequences

- `--color-route` is a new token in `app.css`. `DESIGN.md` lists it.
- The development spot file gains the shore places when `just spot` is re-run. A spot uploaded earlier keeps working without them.
- Ferry routes need the basemap; without it the map shows the shore places but no routes.
- OpenStreetMap is the source of the shore places, so the spot file carries its attribution on each one.

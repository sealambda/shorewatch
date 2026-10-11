# 0076 — Launch zones are inside the boundary; ashore away from launch is a WATCH

Date: 2026-10-11 · Status: Accepted

## Context

Two findings from the 30-rider wind-drop twin (spec 11.2), run against the station at 40×.

- **WATCH on the beach at launch.** The boundary defaults to the water polygon, and the beach is land. A rider waiting in the launch zone was outside the boundary, so `outside_boundary` raised a WATCH after 60 s. `ashore` suppressed it only at 120 s. The same run of beach points made `outside_boundary` true again as soon as a launching rider went faster than 1 m/s and `ashore` let go.
- **Silence ashore away from launch.** Four riders drifted onto the shore 2.4–4.9 km from the launch zone. Once they cancelled a pre-alert they showed nothing. Their fixes straddled the water's edge (73 inside and 65 outside out of 138), so `outside_boundary`'s 60 s run kept restarting. The owner's view: ashore away from the launch zone is not necessarily safe. It deserves a look.

## Decision

- **A point inside a launch zone is never outside the boundary.** Riders reach the water from the zone, and the zone rules already cover them there.
- **New rule `ashore_away`, level WATCH.** It applies when the latest state is not IDLE, and for `ashore_s` (120 s) every valid fix meets all of these:
  - it is outside every launch zone;
  - its speed is below `ashore_max_mps` (1 m/s);
  - it is outside the water polygon, or within `shore_margin_m` (20 m, initial guess) of the water's edge.

  The margin absorbs GNSS noise and the 10 m simplification of the water polygon, so a rider sitting on the rocks does not flicker in and out. While it holds it replaces `outside_boundary`. On land that rule flickered as the fixes crossed the edge, and each new raise chimes. It suppresses nothing else. A tag that has never left IDLE was not on the water, so it is left out.
- The sim still ends the wind-drop incident at the shore (ADR 0016). That is a statement about the simulated rider's ground truth, not about what the station shows.

## Consequences

- Waiting on the beach raises no WATCH. Only the `ashore` INFO appears after 2 min.
- A rider stranded on a far shore stays a WATCH until they ride, walk away faster than 1 m/s, or reach a launch zone.
- A rider stopped in the water within 20 m of the shore also gets this WATCH. That is acceptable: stopped near rocks is worth a look too.
- Tests are in `station/test/station/rules_engine_test.exs`.

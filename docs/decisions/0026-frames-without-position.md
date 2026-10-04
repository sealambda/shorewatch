# 0026 — Frames without a position

Date: 2026-10-04 · Status: Accepted

## Context

Spec 6.2 covered a tag that has lost its fix (last known position, `fix_valid` = 0, growing `fix_age`) but not a tag that has never had one. `TagApp::position` sends lat = lon = 0, `fix_age` = 255, `h_acc` = 255 in that case. The station plotted it at 0°N 0°E: an SOS from a tag switched on under a cliff flew the map to the Gulf of Guinea and showed a distance of about 5,000 km. `rib-cli` and the simulated RIB would steer there.

## Decision

- Spec 6.2 now defines it. A tag with no fix since boot sends lat = lon = 0 with `fix_valid` = 0. Receivers treat `fix_valid` = 0 with lat = lon = 0 as **no position**.
- `beacon-core` provides `Position::has_position()`, used by `rib-cli` and the simulator's RIB autopilot. The station has `Station.Frame.position?/1`.
- The station keeps the tag's last known position from earlier frames, adds no track point, counts the tag as outside launch zones, and shows "no fix since boot" in the drawer.

## Consequences

- No format change and no vector bump. 0,0 with `fix_valid` = 1 stays a valid position, and the "lat/lon at 0" vectors keep `fix_valid` set.
- A rider exactly at 0°N 0°E without a fix is misread. That is accepted.

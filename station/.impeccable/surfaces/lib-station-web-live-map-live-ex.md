---
version: 1
slug: "lib-station-web-live-map-live-ex"
primary_target: "lib/station_web/live/map_live.ex"
related_targets: ["lib/station_web/components/layouts.ex","lib/station_web/live/live_common.ex","assets/js/map_hook.js"]
---

# Live map (station operator view)

Scope: the live map page plus the shared chrome (header, alert cards, level badges, buttons) that Roster, Alerts, Setup and Survey inherit. Mode: Operate.

Audience and task: a beach operator in daylight with a phone. They count who is out, spot trouble, see where and which way, and act with Seen, Responding or Resolved. Investors see the same screen in demos.

Constraints: offline only; level colours are reserved for levels; the legal notice stays on every page; spec 14.4 is authoritative.

## Direction contract

THESIS: The lifeguard tower. It refuses the dark control room full of neon dots and spaghetti tracks.
OWN-WORLD: White enamel whiteboard, navy marker ink, sea-glass water and pale-sand land. Levels use flag-cloth colours: yellow triangle, orange diamond, red circle. The lifebuoy badge means a rescue is under way. Hyperlegible type with tabular figures.
STORY: Everyone is calm ink. Trouble is the only colour on screen. Tap a rider to see one burning track.
FIRST VIEWPORT: The map takes about 70% with range rings, ink chevrons, 60 s tails and names. The whiteboard rail holds the tally, the reversed top-alert plate, alert cards and a fixed-column rider board.
FORM: Patrolled beach, own list #5, seed 022ca9e7.
FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance

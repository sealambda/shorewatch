---
version: 1
slug: "lib-station-web-live-map-live-ex"
primary_target: "lib/station_web/live/map_live.ex"
related_targets: ["lib/station_web/components/layouts.ex","lib/station_web/live/live_common.ex","assets/js/map_hook.ts"]
---

# Live map (station operator view)

Scope: the live map page plus the shared chrome (header, navigation, alert cards, level marks) that Roster, Alerts, Setup and Survey inherit; every page is in scope for the 2026-10 redesign. Mode: Operate.

Audience and task: a beach operator in daylight with a phone (or a tablet, or the school's laptop). They count who is out, spot trouble, see where and which way, and act with Seen, Responding or Resolved. Investors see the same screen in demos.

Constraints: offline only; level colours are reserved for levels; the legal notice stays on every page; spec 14.4 is authoritative (ADR 0074 look, ADR 0128 structure). The DOM the LiveView tests assert stays: `#drawer` with its Close button, `#tag-list button[phx-value-id]`, `#open-alerts #alert-<id>` with Seen, Responding and Resolved, `#alarm-sound`, `alarm-indicator`, `#operator-name`.

## Direction contract

THESIS: The tower's who-is-out whiteboard beside the chart. Every rider is a tile in a fixed A to Z place; a rider in trouble leaves their place for the front row in their flag colour, so the board counts trouble before anyone reads a name. It refuses the scrolling table of thirty identical rows and the floating legend of everything.
OWN-WORLD: Lifeguard Tower, unchanged: navy marker ink on white enamel, shell board ground, flag-cloth level fills (yellow triangle, orange diamond, red circle, blue square) used only on tiles, plates and marks of riders in trouble, rescue green only for help coming, Atkinson Hyperlegible Next with tabular figures, 44 px targets, 2 px ink borders on controls.
STORY: At a glance the status line says "No open alerts" or counts trouble by level with its marks; the front row shows who, what, how far and the next step; the map beside it follows the fleet and pins trouble that is out of view. Tap a tile and the map flies to that rider and opens their panel; detail (times, radio, evidence) is one more tap.
FIRST VIEWPORT: Desktop: ink header with tabs; under the notice line, the board on the left (about 40%: status line, the top alert as a full-width reversed plate with its three actions, other trouble as compact rows in their flag colour with their next step, then every rider's tile A to Z, the places of riders in the front row held in dashes, idle tags folded) and the map on the right with the live key bottom-left, follow button top-right and edge pins. Phone: one-row top bar, board first, bottom bar Board · Map · Alerts · Roster; on the Map view the key is a button top-left; the Map view docks the top alert's plate at the bottom within thumb reach and opens the rider panel as a bottom sheet.
FORM: Whiteboard, position 5 on the grounded list, seed f20ea644.
FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance

Signature interaction: a tile jumping from its A to Z place to the front row in its flag colour when its rider's alert opens, and back when it closes (a 220 ms settle under motion-safe; instant under reduced motion).

Unresolved: none.

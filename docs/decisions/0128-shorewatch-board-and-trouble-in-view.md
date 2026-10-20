# 0128 — Shorewatch as a who-is-out board beside a map that keeps trouble in view

Date: 2026-10-20 · Status: Proposed · Spec 14.4 · Amends 0074 (layout, names, tails) and 0109 (where the map page shows clock times)

## Context

Giorgio asked for a redesign of the station app focused on the map, its legend and usability. It should be clear at a glance on a phone and on a laptop, show only what matters by default and put detail on demand. Running the old dashboard against the twin (upper Lake Como, 30 riders, 10×) showed:

- **Trouble off the map.** The map framed the riders once, when the page loaded. At the crash (t = 1900 s) the ALERT rider was 1.8 km ESE, outside the view at both widths. During the wind drop the cards listed seven riders in trouble over empty water. Spec 14.3 step 1, "its marker flashes", happened where nobody could see it.
- **The phone buried the job.**
  - The two-row header and the notice took about 145 px.
  - The map took 46% of the height.
  - The top alert's plate started below the fold.
  - The rider board started three screens down, after a 14-row legend.
- **A legend of everything.** The legend listed 14 symbols at all times and covered the beach corner of the map on desktop. Most rows described things that were not on the map.
- **Noise.**
  - Every card showed every timestamp, confirmation and evidence line, so a mass event buried the rider board.
  - The rider list re-sorted every second, because last heard was its second sort key.
  - It showed hex IDs and a ticking "Heard 0 s" for riders who were fine.
  - Every rider's 60 s tail was a 3 px line.
  - Thirty names collided at the fleet's zoom.

Giorgio kept the Lifeguard Tower look (ADR 0074). He chose a map that follows the fleet and pins trouble outside the view to its edge, and put every page in scope. From three structures the design round dealt (an incident timeline, a whiteboard, a triage column), he chose the whiteboard.

## Decision

**The board.** Beside the map is the tower's who-is-out whiteboard.

- A status line says "No open alerts" or counts the riders with open alerts by level, each count with its mark. It then gives the number of riders on the water and of idle tags.
- **Front row.** Each rider with an open WATCH, ALERT or SOS gets one tile there, in its level colour, highest level first.
  - The first tile is the reversed plate with Seen, Responding and Resolved.
  - The others are compact rows in their level colour with the rider, level and rule, distance and bearing, the alert's age and the next step only, so a wind drop (1 SOS, 6 ALERT, 16 WATCH in the twin) stays one glance long.
  - An alert for the station itself gets a tile too.
- **Every rider** keeps a fixed A to Z place. A rider in the front row leaves it held, ruled in dashes with its name, so no other tile moves:
  - mark, name, and distance and compass from the station;
  - how long ago a stale rider was heard;
  - an INFO rider stays in its place, in its level colour;
  - idle tags fold under a count.
- A rider moves to the front row when its alert opens and back to its held place when it closes. Places stay learnable, and the colour on the board counts the riders in trouble. The Alerts tab counts riders with open alerts, as the status line does.

**Layout.**

- **1024 px and wider:** the board on the left (about 40%) and the map on the right.
- **Below 1024 px:** Board and Map are two views of one page, Board first. A bottom bar holds Board, Map, Alerts and Roster, and Setup sits in the top bar. The Map view docks the top alert's plate at the bottom, within thumb reach.
- **Rider panel:** opens over the map's corner, or as a sheet on a phone. The map frames and flies around whatever covers it.

**The map follows the fleet.**

- It keeps every rider with a fix, and the station, in view. It re-frames when a rider leaves the view or the fleet has drawn together, until the operator pans, zooms or rotates the map.
- **Frame riders** shows whether the map is following. Pressing it frames everyone and starts following again.
- Selecting a rider flies to it. Closing the rider resumes following, if the flight paused it.

**Edge pins.**

- A rider with an open WATCH, ALERT or SOS outside the view is pinned to the map's edge, in its direction, with its level mark, its name and its distance from the station. A tap selects the rider.
- At most `edge_pins_max` (6) show, highest level first. A "+n" pin frames everyone.

**A key of what is on the map.**

- The key lists the symbols on the map now, with the number of riders behind each rider and level mark. **All symbols** shows the rest.
- It is open over the map's corner on a wide screen and a Key button on a phone. Each browser remembers whether it is open.
- The hook builds the key from what it draws, so the two cannot drift apart.

**Names where they matter.** A rider with an open alert, a stale rider and the selected rider are named at every zoom. Other riders are named from `names_min_zoom` (15). Names sit under the marks and give way to them, so a mass event never draws a name over a rider.

**Quiet wakes.**

- A calm rider's tail is 2 px and light.
- A rider with an open alert keeps the 3 px tail, in its level colour for ALERT and SOS.
- Ferry routes are quieter than any rider.

**Detail one tap away.**

- **Alert cards** show the rider, level and rule, distance and bearing, the alert's age, its newest step and the three actions. The newest step is one of: seen, responding, help confirmed, heard via a relay, or not heard for some time.
- Under **Times and details** on the map page are:
  - the times in three forms (ADR 0109);
  - the relay's RSSI and SNR;
  - the evidence for a silent tag;
  - the rider's other open alerts.
- The Alerts page uses the same card, so detail is one tap away there too.
- **The rider panel** puts distance and bearing, last heard and battery first, then the rider's open alerts with their actions, without repeating the panel's name, distance or confirmations. Under **Radio and tag** are RSSI and SNR, link margin, delivery, fix, time in state, the tag ID and the mobile responders.

**A list that holds still.** The Roster page sorts by level, then tags not heard lately, then name. A tag not heard lately reads "Last heard riding", not "Riding".

## Alternatives

- **Edge pins only, never moving the view.** Giorgio rejected it. On a phone in sunlight the operator should not have to reach for the frame button to see the crash.
- **Re-frame only on a new ALERT or SOS.** A WATCH drifting out of view, or a rider escalating while the operator looks elsewhere, would still leave the view.
- **An incident timeline under a full-width map** (the round's lead) and **a triage column of cards beside the map** (phone tabs Map, Alerts, Riders). Giorgio chose the board.
- **A new visual world.** Giorgio rejected it. The light day chart, the level shapes and colours, and Atkinson are product rules (spec 14.4), and the problems were structural.

## Consequences

- `names_min_zoom` and `edge_pins_max` are initial guesses in `config :station, StationWeb.Present`. The follow thresholds are constants in `map_hook.ts`: re-frame when the fleet fills under 35% of the view, at most every 1.5 s.
- The map's attribution starts collapsed; the board carries the OpenStreetMap and Protomaps line.
- ADR 0074's "One plate per screen" still holds: other tiles in trouble take their level colour as tiles, without the plate's lift or its full set of actions.
- ADR 0109's three forms still hold for every alert time; on the map page they are one tap away.

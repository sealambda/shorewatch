---
name: Shorewatch
description: The lifeguard tower's whiteboard. Navy ink on white enamel; colour is spent only on trouble.
colors:
  ink: "#0f2233"
  ink-2: "#3d5466"
  muted: "#5e7181"
  line: "#d5dee3"
  line-strong: "#9fb0bb"
  paper: "#ffffff"
  shell: "#f3f5f4"
  water: "#cfe7ec"
  land: "#ede8dc"
  help: "#0b7a5c"
  route: "#9b2c8a"
  lvl-info: "#1f6fb2"
  lvl-watch: "#f2c200"
  lvl-alert: "#f76707"
  lvl-sos: "#c8102e"
typography:
  headline:
    fontFamily: "Atkinson Hyperlegible Next, ui-sans-serif, system-ui, -apple-system, Segoe UI, Roboto, sans-serif"
    fontSize: "1.5rem"
    fontWeight: 800
  title:
    fontFamily: "Atkinson Hyperlegible Next, ui-sans-serif, system-ui, -apple-system, Segoe UI, Roboto, sans-serif"
    fontSize: "1.25rem"
    fontWeight: 800
  body:
    fontFamily: "Atkinson Hyperlegible Next, ui-sans-serif, system-ui, -apple-system, Segoe UI, Roboto, sans-serif"
    fontSize: "1rem"
    fontWeight: 400
    lineHeight: 1.5
  nav:
    fontFamily: "Atkinson Hyperlegible Next, ui-sans-serif, system-ui, -apple-system, Segoe UI, Roboto, sans-serif"
    fontSize: "0.9375rem"
    fontWeight: 700
  meta:
    fontFamily: "Atkinson Hyperlegible Next, ui-sans-serif, system-ui, -apple-system, Segoe UI, Roboto, sans-serif"
    fontSize: "0.875rem"
    fontWeight: 700
    fontFeature: "tnum"
  table-head:
    fontFamily: "Atkinson Hyperlegible Next, ui-sans-serif, system-ui, -apple-system, Segoe UI, Roboto, sans-serif"
    fontSize: "0.8125rem"
    fontWeight: 700
  label:
    fontFamily: "Atkinson Hyperlegible Next, ui-sans-serif, system-ui, -apple-system, Segoe UI, Roboto, sans-serif"
    fontSize: "0.75rem"
    fontWeight: 700
rounded:
  md: "0.375rem"
  lg: "0.5rem"
  xl: "0.75rem"
  full: "9999px"
spacing:
  touch: "44px"
  tile: "56px"
  nav-tab: "44px"
  header: "56px"
  card: "16px"
  gutter-sm: "12px"
  gutter: "16px"
  board: "clamp(26rem, 38vw, 38rem)"
  panel: "26rem"
  tile-min: "9.5rem"
components:
  button-primary:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.paper}"
    rounded: "{rounded.md}"
    padding: "0 16px"
    height: "{spacing.touch}"
  button-primary-hover:
    backgroundColor: "{colors.ink-2}"
  button-secondary:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    padding: "0 16px"
    height: "{spacing.touch}"
  button-secondary-hover:
    backgroundColor: "{colors.shell}"
  button-plate:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    height: "{spacing.touch}"
  input:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    padding: "8px 12px"
    height: "{spacing.touch}"
  panel:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.lg}"
    padding: "{spacing.card}"
  status-line:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    padding: "12px 16px"
  alert-card:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.lg}"
    padding: "{spacing.card}"
  alert-plate-sos:
    backgroundColor: "{colors.lvl-sos}"
    textColor: "{colors.paper}"
    rounded: "{rounded.lg}"
    padding: "{spacing.card}"
  alert-plate-alert:
    backgroundColor: "{colors.lvl-alert}"
    textColor: "{colors.ink}"
    rounded: "{rounded.lg}"
    padding: "{spacing.card}"
  alert-plate-watch:
    backgroundColor: "{colors.lvl-watch}"
    textColor: "{colors.ink}"
    rounded: "{rounded.lg}"
    padding: "{spacing.card}"
  alert-plate-info:
    backgroundColor: "{colors.lvl-info}"
    textColor: "{colors.paper}"
    rounded: "{rounded.lg}"
    padding: "{spacing.card}"
  trouble-row-watch:
    backgroundColor: "{colors.lvl-watch}"
    textColor: "{colors.ink}"
    rounded: "{rounded.lg}"
    padding: "8px 12px"
  trouble-row-alert:
    backgroundColor: "{colors.lvl-alert}"
    textColor: "{colors.ink}"
    rounded: "{rounded.lg}"
    padding: "8px 12px"
  trouble-row-sos:
    backgroundColor: "{colors.lvl-sos}"
    textColor: "{colors.paper}"
    rounded: "{rounded.lg}"
    padding: "8px 12px"
  rider-tile:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.lg}"
    padding: "8px 12px"
    height: "{spacing.tile}"
  rider-tile-hover:
    backgroundColor: "{colors.shell}"
  rider-tile-info:
    backgroundColor: "{colors.lvl-info}"
    textColor: "{colors.paper}"
    rounded: "{rounded.lg}"
    padding: "8px 12px"
    height: "{spacing.tile}"
  rider-tile-held:
    textColor: "{colors.ink-2}"
    rounded: "{rounded.lg}"
    padding: "8px 12px"
    height: "{spacing.tile}"
  rider-panel:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.lg}"
    width: "{spacing.panel}"
  rider-sheet:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.xl}"
  edge-pin:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.full}"
    padding: "0 10px 0 6px"
    height: "{spacing.touch}"
  map-key:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.lg}"
    width: "15.5rem"
  header:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.paper}"
    height: "{spacing.header}"
  nav-tab-active:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    height: "{spacing.nav-tab}"
  bottom-bar:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.paper}"
  bottom-tab-active:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    height: "{spacing.tile}"
  count-badge:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.full}"
    padding: "0 6px"
  alarm-pill-sos:
    backgroundColor: "{colors.lvl-sos}"
    textColor: "{colors.paper}"
    rounded: "{rounded.md}"
  alarm-pill-alert:
    backgroundColor: "{colors.lvl-alert}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
---

# Design System: Shorewatch

Normative product decisions live in spec 14.4 (`docs/spec/14-station-software.md`), ADR 0074 (`docs/decisions/0074-shorewatch-day-chart-operator-view.md`, the look) and ADR 0128 (`docs/decisions/0128-shorewatch-board-and-trouble-in-view.md`, the structure). This file records how they landed in the build. Sources: `assets/css/app.css` (tokens, board classes, key and pins), `assets/js/map_hook.ts`, `map_key.ts`, `map_pins.ts`, `map_marks.ts` (map), `lib/station_web/present.ex` (shapes, glyphs, level tables), `lib/station_web/live/live_common.ex` (alert card, marks), `lib/station_web/live/map_live.ex` (board, rider panel), `lib/station_web/components/layouts.ex` (chrome).

## Overview

**Creative North Star: "The Lifeguard Tower"**

Shorewatch is the who-is-out whiteboard in a lifeguard tower in daylight: white enamel, navy marker ink, beside a chart of sea-glass water and pale-sand land. It rejects the dark control room full of neon dots and spaghetti tracks, the scrolling table of thirty identical rows, and the floating legend of everything. Riders who are fine are drawn in calm ink, so trouble is the only colour on the screen.

The operator page is a board beside the chart. Every rider is a tile in a fixed A to Z place. A rider in trouble leaves that place for the front row in their flag colour, so the board counts trouble before anyone reads a name, and the place they left is held in dashes so no other tile moves. The map follows the fleet and pins trouble that is out of view to its edge. Every level carries three signals (colour, shape, glyph), and every number uses tabular figures. Detail (times, relay, radio, evidence) is one tap away behind a disclosure.

**Key Characteristics:**
- Light only. Ink on paper; the board and page ground is `shell`.
- Colour is reserved for alert levels, help that is coming and ferry traffic.
- One typeface, Atkinson Hyperlegible Next, self-hosted.
- 44 px minimum touch targets and 2 px ink borders on controls.
- A flat board; shadows only on things that float over the map or above it.

## Colors

A navy-ink-on-white neutral system with four flag-cloth level colours, one rescue green and one chart magenta, none of which appear decoratively.

### Primary
- **Marker Ink** (`ink`): text, borders, primary buttons, the header and the phone bottom bar, OK rider chevrons and dots, rider names on the map, tails and tracks for calm and WATCH riders, the focus outline, selection, the pressed Frame riders button.

### Secondary
Four flag-cloth colours, one per level.
- **Signal Blue** (`lvl-info`): INFO, on a square. An INFO rider's tile keeps its A to Z place in this colour.
- **Flag Yellow** (`lvl-watch`): WATCH, on a triangle. Ink text and glyphs on it.
- **Flag Orange** (`lvl-alert`): ALERT, on a diamond. Ink text and glyphs on it.
- **Flag Red** (`lvl-sos`): SOS, on a circle with "SOS" lettered on it. Paper text on it.

### Tertiary
- **Rescue Green** (`help`): the lifebuoy badge on the map, the "Tag confirms: rider knows help is coming" line in the rider panel, and its key entry. Nothing else.
- **Chart Magenta** (`route`): ferry routes, their names, ferry-pier marks and their key entry (ADR 0086). Nothing else. It leans purple so it never reads as SOS red.

### Neutral
- **Enamel** (`paper`): rider tiles, the status line, alert cards, panels, the rider panel, the map key, edge pins, the notice line, the active tab, the Alerts count badge, inputs and plate buttons.
- **Shell** (`shell`): page and board ground, hover fill on paper controls and tiles.
- **Ink 2** (`ink-2`): secondary text: subtitles, counts beside headings, distances on tiles, held-slot names, field labels, the notice line, key counts, edge-pin distances, map spot labels.
- **Muted** (`muted`): placeholders, the IDLE ring and its word, the key's "All symbols" divider head.
- **Line** (`line`): 1 px dividers, tile and card borders, the board's right edge. **Line Strong** (`line-strong`): resting input border, the held slot's dashed outline, the scrollbar thumb.
- **Sea Glass** (`water`) and **Pale Sand** (`land`): the map's water and land, and the map pane's ground before tiles load. The basemap's other land-use shades are retinted near `land` in `flavor()` in `map_hook.ts`. They are not tokens.

### Named Rules
**The Reserved Flag Rule.** Yellow, orange, red and blue mean levels and nothing else. Green means help is coming and nothing else. Magenta means ferry traffic and nothing else. "All clear" stays ink (`.ok-text`).

**The Notices Are Not Levels Rule.** `.warn` marks low battery, a rider not heard lately and non-level notices (dev key, replay rejections, survey "no tag") in bold ink with a dotted ink underline. It never uses a level colour. The Alerts count badge is ink on paper for the same reason.

**The Calm Ink Rule.** A rider with no open alert is ink. Colour on screen should be countable as the riders in trouble.

**The No Yellow on Water Rule.** WATCH tails and tracks draw in ink, because yellow vanishes on light water. Only ALERT and SOS lines take their level colour.

**The Single Source Rule.** Colours are defined once, in `@theme static` in `app.css`. The map hook, key and pins read them from CSS custom properties and never hard-code a level hex.

## Typography

**Font:** Atkinson Hyperlegible Next, a variable font (200 to 800), self-hosted at `priv/static/fonts/AtkinsonHyperlegibleNext-wght.woff2`, preloaded in the root layout, with the `ui-sans-serif, system-ui` stack as fallback.

**Character:** Built for legibility in sunlight. Heavy weights (700 and 800) carry hierarchy rather than size jumps.

### Hierarchy
- **Headline** (800, 1.5rem, tight leading): page h1 and the rider panel's rider name.
- **Title** (800, 1.25rem): the status line's counts and "No open alerts", section h2, the alert card's rider name, the wordmark (tight tracking). Board section heads ("On the water", "Idle") are 800 at body size.
- **Body** (400, 1rem): running text and table cells. Tile names are body size at 700.
- **Nav** (700, 0.9375rem): header tabs. Bottom-bar labels are 700 at label size under a 24 px icon.
- **Meta** (700, 0.875rem, tabular): the alert card's level · rule · distance line, ages, tile distances, edge-pin names (800) and distances.
- **Table head** (700, 0.8125rem, `ink-2`): table headers over a 2 px ink rule. The map key uses the same size at 700 (800 for its head).
- **Label** (700, 0.75rem): rider-panel field labels (`ink-2`), the level word in the level badge, the Alerts count badge (800), the notice line (400).

### Named Rules
**The Tabular Figures Rule.** Every number that updates (counts, times, distances, battery, hex IDs) uses `tabular-nums`. Tables get it by default.

**The Status-Only Caps Rule.** Uppercase is used only for the level word in the level badge (with wide tracking) and in the alarm pill. It is not a general label style.

**The Offline Font Rule.** No web-font CDN. Fonts ship in `priv/static/fonts`.

**Open item, not a rule.** Map labels (rider names, spot names, ring distances) render in the basemap's Noto Sans Medium and Noto Sans Italic glyph PBFs, not in Atkinson. Without the offline basemap there are no map labels at all. Future surfaces must not take Noto as the house face.

## Layout

- **Chrome:** a 56 px ink header, then the one-line legal notice on paper (`ink-2`, 0.75rem, with an info icon) on every page, then the in-flow sound-off banner when the browser blocks audio (ink, full width, 44 px; it pushes content down and covers nothing). From `lg` (1024 px) the header carries the tabs Map, Roster, Alerts (with its count badge) and Setup. Below `lg` it is one row: tower glyph and wordmark (screen-reader only under 22rem), the alarm pill, then a Setup gear and the operator as 44 px icons; a four-tab ink bottom bar (Board, Map, Alerts, Roster; 56 px tabs, icon over label) sits under the page and respects the safe-area inset.
- **Map page at `lg` and up:** the board (`board` width, `clamp(26rem, 38vw, 38rem)`) on the left on `shell` with a 1 px `line` right edge, scrolling on its own; the map fills the rest at full height.
- **Map page below `lg`:** one page, two views. Board is the default and fills the space between header and bottom bar; Map replaces it. The hidden map keeps its size (`visibility: hidden`) so it stays framed when shown.
- **Board order:** status line (paper, `line` bottom border), the front row (the first open alert as the reversed plate, then one full-width trouble row per other rider in trouble), "On the water" with its count, the A to Z tile grid (riders in the front row leave held slots), the folded Idle group, the basemap attribution.
- **Tile grid:** `repeat(auto-fill, minmax(9.5rem, 1fr))` with 8 px gaps and 12 px side padding; tiles are at least 56 px tall.
- **Over the map:** zoom and Frame riders top-right; the scale bottom-left; the key bottom-left (open) at `lg` and a Key button top-left on phones; attribution bottom-right; edge pins on whichever edge points to the rider, kept clear of the corner controls. At `lg` the rider panel is a `panel`-wide (26rem) card 12 px from the map's top-left corner. Below `lg` it is a bottom sheet up to `min(70%, 34rem)` tall, and while no rider is selected the top alert's plate docks 8 px from the bottom within thumb reach.
- **Framing:** the map follows the fleet. It frames everyone in the part of the map no panel covers, with 32 px padding plus 12 px at the sides for names, clearing the corner controls above and below the fleet or beside it, whichever leaves the fleet more of the view (max zoom 15).
- **Other pages:** a single column at a maximum of 5xl, with 12 px horizontal padding (16 px from `sm`) and 20 px vertical padding, scrolling between the chrome.
- **Rhythm:** 16 px card padding, 12 px in compact rows, 8 px between cards and tiles, gaps of 6 to 10 px between marks or icons and text.

## Elevation & Depth

The board is flat. Surfaces separate with 1 px `line` borders and tone (paper on shell). Shadows mark only what sits above the content: the map's controls and key (light), and the reversed plate, the rider panel and edge pins (deeper), the flash toast, and map markers (a 3 px canvas blur of ink at 35%). All shadows are ink-tinted, never black. The selected tile's ring is selection, not elevation.

### Shadow Vocabulary
- **Float** (`0 1px 2px rgb(15 34 51 / 0.18), 0 6px 16px rgb(15 34 51 / 0.12)`): MapLibre control groups and the map key.
- **Plate** (`0 2px 4px rgb(15 34 51 / 0.18), 0 10px 28px rgb(15 34 51 / 0.16)`): the reversed top-alert plate, the rider panel and sheet, edge pins.
- **Toast** (`0 2px 4px rgb(15 34 51 / 0.2), 0 10px 28px rgb(15 34 51 / 0.2)`): the flash.
- **Selected ring** (`0 0 0 2px paper, 0 0 0 4.5px ink`): the selected rider's tile or trouble row.

### Named Rules
**The Flat Board Rule.** Tiles, trouble rows and cards on the board are bordered or filled, never shadowed. Only the one plate lifts on the board; over the map, the rider panel, edge pins, the key and the controls float.

## Shapes

Corners are rounded gently: 0.375rem on controls (buttons, inputs, tabs, the alarm pill, the focus ring) and 0.5rem on containers (tiles, cards, panels, the plate, the rider panel at `lg`, the key, map controls). The phone sheet's top corners are 0.75rem. Mark discs, the count badge and edge pins are full pills or circles.

The level shapes are the system's signature and are defined once in `Present.marks/0`, on a 32-unit grid, for HTML, the map canvas, the key and the pins: OK is a chevron (moving) or a dot (stopped), a stale OK rider is the same shape hollow (paper fill, 2.5 ink stroke, ADR 0091), IDLE a hollow ring, INFO a square, WATCH a triangle, ALERT a diamond and SOS a circle. Level shapes take a 2 px ink stroke; OK shapes take a paper stroke. Rule glyphs are stroked on a 24-unit grid (2 to 2.75 stroke, round caps) and centred inside the shape. Map-only marks: the station is an ink rounded square with the tower glyph, a drift arrow is a dashed ink line ending in an ink arrowhead, and rescue is a lifebuoy on a white disc. Shore places are 20 px white discs with a 1.5 px rim and a glyph: an `ink-2` anchor (marina) or ramp (slipway), or a magenta ship (ferry pier).

The held slot is the one dashed container: a 2 px dashed `line-strong` outline on transparent ground.

### Named Rules
**The Three Signals Rule.** Every level shows its colour, its shape and its glyph together, on the map, in the key, on pins and in HTML alike. Never use colour alone.

## Components

### Buttons
- **Shape:** 0.375rem radius, 2 px border, at least 44 px tall, 16 px horizontal padding, bold 1rem text.
- **Primary (`.btn-hc`):** ink fill with paper text; hover moves to `ink-2`.
- **Secondary (`.btn-act`):** paper with ink text and an ink border; hover fills `shell`.
- **On a plate or trouble row:** `.btn-plate` is solid paper; `.btn-plate-ghost` is transparent with a `currentColor` border.
- **Text action (`.link-act`):** an underlined word (check out, reset, change, Radio columns) that still gives a 44 px target.
- **Disclosure:** a 44 px underlined bold summary with a chevron that turns 90° when open ("Times and details", "Radio and tag"). The Idle group's summary is the same at section-head size.
- **Disabled:** 40% opacity with a not-allowed cursor. **Focus:** global 3 px ink outline, offset 2 px.

**The Next Step Rule.** Only the operator's next action (Seen, then Responding, then Resolved) is the filled button. On a full card the others are outlined; on a trouble row only the next step shows.

### Status line
- Paper strip at the top of the board. With no open alerts: "No open alerts" with a check glyph, in ink. Otherwise one entry per level present, SOS first: a 28 px level mark, the count and the level word, at title size. Under it, "N on the water · N idle" in `ink-2` with the numbers in ink.

### Alert card and the reversed plate
- **Face:** a 44 px paper disc with the level mark, the rider name (title size, a link to the rider), the age top right ("4 min ago"), the level · rule · distance and bearing line, and the newest step (help confirmed, Responding since, Seen by, heard via a relay, or not heard for). Then the actions, which fill the row on phones.
- **Times and details:** behind the disclosure: Raised, Seen and Responding each with the viewer's local clock and UTC (`stamp`, ADR 0109), help confirmation, the relay path, notes, the evidence for a silent tag, and the rider's other open alerts.
- **Plate:** the face filled with its level colour (`Present.level_class/1`) with the Plate shadow; buttons switch to `.btn-plate` and `.btn-plate-ghost`, and the age stays at full strength for contrast.
- **Paper:** on the Alerts page, every open alert after the first is a paper card with a 1 px `line` border.
- **Compact:** a closed alert in the Alerts page's recent list: 12 px padding, a 32 px mark, no actions.
- **Flat:** inside the rider panel, no card of its own: one level · rule · age line, its step and the actions, separated by `line` rules.

**The One Plate Rule.** Exactly one reversed plate on screen: the most urgent open alert (the first in the front row and on the Alerts page). The phone's docked plate is the same alert in the Map view, where the board is hidden, and it gives way to the rider panel.

### Trouble row
- Every other rider in trouble is a compact full-width row in its level colour, no border, no shadow: a 32 px paper disc with the mark, the name, the age, the level · rule line, distance and bearing with "not heard N" and the newest step inline, and only the next step as a `.btn-plate`. A tap anywhere selects the rider.

### Rider tile and held slot
- **Tile:** paper, 1 px `line` border, 0.5rem radius, at least 56 px, 8 by 12 px padding; the level mark (heading-rotated chevron, dot, or hollow when stale), the name in bold, and distance with compass point in `ink-2`, or "N ago" as `.warn` when stale. Hover fills `shell`. IDLE tiles are `ink-2`. An INFO rider's tile is Signal Blue with the mark on a paper disc.
- **Held slot:** the place a front-row rider left: 2 px dashed `line-strong`, transparent, the name in `ink-2`, a 16 px level mark and the level word with an up-arrow icon. Hover fills paper; a tap selects the rider.
- **Selected:** the Selected ring.
- **Arrival:** a tile entering the front row settles in (220 ms, `cubic-bezier(0.16, 1, 0.3, 1)`, from 6 px up at 98% scale and 40% opacity) only under `prefers-reduced-motion: no-preference`.

### Rider panel
- Paper with the Plate shadow: the level mark at 44 px, the name at headline size, a subtitle (level · state · speed) in `ink-2`, and a 44 px close button. Three facts at 1.125rem/800: From station (with a rotated bearing arrow), Heard and Battery (`.warn` when stale or low). Then the rider's open alerts, flat. Then what the tag confirmed (help coming in Rescue Green, SEEN received, impact, the relay) and the "Radio and tag" disclosure: a two-column fact grid ruled in `line` (tag, time in state, last seen, fix, RSSI and SNR, link margin, delivery).

### Inputs
- **Style (`.input-hc`):** paper, a 2 px `line-strong` border, 0.375rem radius, at least 44 px tall, `muted` placeholders. **Focus:** the border turns ink and the default outline is removed.
- **Error (`.error-box`):** paper with a 2 px ink border and bold text. Errors are ink, not red.

### Navigation
- **Header:** ink, with the tower glyph and the "Shorewatch" wordmark. Tabs are 44 px with a 16 px heroicon and a label, in paper at 80% opacity; hover raises them to full paper on a 10% paper wash. The active tab is a paper chip with ink text.
- **Bottom bar (below `lg`):** ink, four 56 px tabs with a 24 px icon over the label, same states as the header tabs.
- **Count badge:** on the Alerts tab, the number of riders with open alerts (the same total as the status line): a paper pill with ink text and a 1 px ink ring, 0.75rem/800, tabular. Hidden at zero.
- **Alarm pill:** filled with the level colour (SOS red or ALERT orange), extrabold uppercase, with a bell. On a phone it shows the level word only. A white ring pulses around it every 1.2 s; under reduced motion it becomes a static 2 px ring.

### Level mark and badge
- `level_mark` is the HTML twin of the map marker: the same paths, the same glyph placement, and the SOS letters set at 800 weight. `level_badge` pairs the mark with the uppercase level word, used in the Roster table. IDLE and OK words are `muted`.

### Map key
- A paper card with the Float shadow, 0.8125rem/700. Open, it is 15.5rem wide, headed "On the map" with a 44 px close button, and lists only the symbols on the map now, each with its live count in `ink-2` (riding, stopped, unheard, each level, help coming, drift, search, relay); "All symbols" adds "The chart" (fixed furniture) and "Not on the map now" under `line` dividers. Shut, it is a 44 px "Key" button carrying the three trouble shapes. Its open state is remembered per browser.

### Edge pins
- A rider with an open WATCH, ALERT or SOS out of view is pinned to the map edge in its direction: a 44 px paper pill with a 2 px ink border and the Plate shadow, a 28 px level mark, the name (0.875rem/800, truncated), distance from the station in `ink-2`, and an arrow. Pins on one edge push apart; past the pin limit (`edge_pins_max`) the rest fold into one centred "+N more off the map" pin at the foot. A tap selects the rider.

### Map
- **Follow:** the map follows the fleet until the operator drags, zooms or turns it; Frame riders (top-right) is pressed (ink fill) while following and resumes it. Flying to a rider pauses following; closing the panel resumes it.
- **Layer order, bottom to top:** basemap without its boundaries; spot zones (ink at 6%, dashed 1.5 px outline); range rings (1 px dashed ink at 30%); ferry routes (dashed magenta at 50%, 1 to 1.75 px by zoom, names along the line from zoom 14); shore places (names from zoom 14); tails; drift line; search area and path; the selected track (3.5 px on a 7 px paper casing); pulse; station; drift head; map labels; rider names; calm marks; level marks; their lifebuoy badges; SOS marks; the SOS lifebuoy badges. A lower level's lifebuoy never covers an SOS.
- **Tails:** `tail_s` (60 s, initial guess), fading from the rider back. Calm riders leave a quiet 2 px wake (45% to 5%); riders with an open alert a 3 px tail (90% to 8%).
- **Marks:** base sizes IDLE 16, OK 22, INFO 24, WATCH and ALERT 32, SOS 36 px, scaled with zoom from 75% (calm), 80% (levels) and 92% (SOS) at zoom 11 to full size at zoom 14.
- **Names:** in their own layer under the marks, ink with a 2.5 px paper halo, 12 px (14 px from WATCH up), urgent names placed first and offset past their own mark. Calm riders are named from zoom 15 (`names_min_zoom`); riders with an open alert, stale riders (with "· N ago") and the selected rider are named at every zoom.
- **Selection** dims riders without an open alert (marks to 30%, names to 35%, tails to 30% of their opacity) and draws the selected rider's full track. An unacknowledged ALERT or SOS pulses in its level colour (a 1.6 s ring, scaled with zoom); reduced motion shows a static ring sized by zoom instead.

### Flash
- An ink toast with paper text and the Toast shadow. Info messages fade after 5 s; errors stay.

## Do's and Don'ts

### Do:
- **Do** take every colour from the `@theme static` tokens, and read them in JS from CSS custom properties.
- **Do** draw every level with its shape and glyph from `Present.marks/0`, in HTML via `level_mark` and on the map, key and pins via the shared marks.
- **Do** keep calm riders, all-clear text, notices, errors, counts and chrome in ink.
- **Do** give exactly one alert on screen the reversed plate: the most urgent one.
- **Do** keep every rider's A to Z place: a rider in the front row leaves a held slot, so no other tile moves.
- **Do** put times, relay detail and evidence behind a disclosure; the face shows who, what, where, the newest step and the next action.
- **Do** make touch targets at least 44 px and use tabular figures for every live number.
- **Do** provide a static fallback for every pulse and settle under `prefers-reduced-motion`.

### Don't:
- **Don't** use yellow, orange, red or blue for anything but levels, green for anything but help that is coming, or magenta for anything but ferries.
- **Don't** build a dark, neon control-room look: no dark map, no glowing dots, no full-history tracks for every rider.
- **Don't** draw WATCH lines in yellow on water.
- **Don't** load fonts, tiles or scripts from the network.
- **Don't** shadow tiles, trouble rows or cards on the board. Lift only the plate and what floats over the map.
- **Don't** list every symbol in a standing legend: the key shows what is on the map now.

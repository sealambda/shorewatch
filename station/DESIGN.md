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
  full: "9999px"
spacing:
  touch: "44px"
  row: "48px"
  nav-tab: "44px"
  header: "56px"
  card: "16px"
  gutter-sm: "12px"
  gutter: "16px"
  rail: "26rem"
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
  header:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.paper}"
    height: "{spacing.header}"
  nav-tab-active:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    height: "{spacing.nav-tab}"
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

Normative product decisions live in spec 14.4 (`docs/spec/14-station-software.md`) and ADR 0074 (`docs/decisions/0074-shorewatch-day-chart-operator-view.md`). This file records how they landed in the build. Sources: `assets/css/app.css` (tokens), `assets/js/map_hook.ts` (map), `lib/station_web/present.ex` (shapes, glyphs, level tables), `lib/station_web/live/live_common.ex` (cards, marks).

## Overview

**Creative North Star: "The Lifeguard Tower"**

Shorewatch is the whiteboard in a lifeguard tower in daylight: white enamel, navy marker ink, a chart of sea-glass water and pale-sand land. It rejects the dark control room full of neon dots and spaghetti tracks. Riders who are fine are drawn in calm ink, so trouble is the only colour on the screen.

The layout is dense and built for a glance. The map fills most of the viewport. A whiteboard rail holds the tally, one reversed plate for the most urgent alert, alert cards and a fixed-column rider board. Every level carries three signals (colour, shape, glyph) and every number uses tabular figures.

**Key Characteristics:**
- Light only. Ink on paper; the only page ground is `shell`.
- Colour is reserved for alert levels and for help that is coming.
- One typeface, Atkinson Hyperlegible Next, self-hosted.
- 44 px minimum touch targets and 2 px ink borders on controls.
- Flat rail; shadows only on things that float.

## Colors

A navy-ink-on-white neutral system with four flag-cloth level colours and one rescue green, none of which appear decoratively.

### Primary
- **Marker Ink** (`ink`): text, borders, primary buttons, the header bar, OK rider chevrons and dots, tails and tracks for calm and WATCH riders, focus outline, selection.

### Secondary
Four flag-cloth colours, one per level.
- **Signal Blue** (`lvl-info`): INFO, on a square.
- **Flag Yellow** (`lvl-watch`): WATCH, on a triangle. Ink text and glyphs on it.
- **Flag Orange** (`lvl-alert`): ALERT, on a diamond. Ink text and glyphs on it.
- **Flag Red** (`lvl-sos`): SOS, on a circle with "SOS" lettered on it. Paper text on it.

### Tertiary
- **Rescue Green** (`help`): the lifebuoy badge on the map, "help coming" lines in the drawer, and the legend entry. Nothing else.
- **Chart Magenta** (`route`): ferry routes, their names, ferry-pier marks and their legend entry (ADR 0086). Nothing else. It leans purple so it never reads as SOS red.

### Neutral
- **Enamel** (`paper`): cards, panels, the tally, the drawer, the notice line, the active nav tab, inputs and plate buttons.
- **Shell** (`shell`): page ground, the rail, hover fill on paper controls, IDLE plate ground.
- **Ink 2** (`ink-2`): secondary text such as table heads, subtitles, the notice line and map spot labels.
- **Muted** (`muted`): de-emphasised meta (counts, column heads, the IDLE ring and its glyph).
- **Line** (`line`): 1 px dividers and card borders. **Line Strong** (`line-strong`): resting input border.
- **Sea Glass** (`water`) and **Pale Sand** (`land`): the map's water and land. The basemap's other land-use shades are retinted near `land` in `flavor()` in `map_hook.ts`. They are not tokens.

### Named Rules
**The Reserved Flag Rule.** Yellow, orange, red and blue mean levels and nothing else. Green means help is coming and nothing else. Magenta means ferry traffic and nothing else. "All clear" stays ink (`.ok-text`).

**Notices are not levels.** `.warn` marks low battery and non-level notices (dev key, replay rejections, survey "no tag") in bold ink with a dotted ink underline. It never uses a level colour.

**The Calm Ink Rule.** A rider with no open alert is ink. Colour on screen should be countable as the riders in trouble.

**The No Yellow on Water Rule.** WATCH tails and tracks draw in ink, because yellow vanishes on light water. Only ALERT and SOS lines take their level colour.

**The Single Source Rule.** Colours are defined once, in `@theme static` in `app.css`. The map hook reads them from CSS custom properties and never hard-codes a level hex.

## Typography

**Font:** Atkinson Hyperlegible Next, a variable font (200 to 800), self-hosted at `priv/static/fonts/AtkinsonHyperlegibleNext-wght.woff2`, preloaded in the root layout, with the `ui-sans-serif, system-ui` stack as fallback.

**Character:** Built for legibility in sunlight. Heavy weights (700 and 800) carry hierarchy rather than size jumps.

### Hierarchy
- **Headline** (800, 1.5rem, tight leading on names): page h1, the drawer's rider name, tally numerals.
- **Title** (800, 1.25rem): section h2, the alert card's rider name, the wordmark (with tight tracking).
- **Body** (400, 1rem): running text and table cells.
- **Nav** (700, 0.9375rem): header tabs.
- **Meta** (700, 0.875rem, tabular): the alert card's level and rule line, times and distances.
- **Table head** (700, 0.8125rem, `ink-2`): table headers over a 2 px ink rule.
- **Label** (700, 0.75rem): legend, rider-board column heads, drawer field labels (`muted`).

### Named Rules
**The Tabular Figures Rule.** Every number that updates (counts, times, distances, battery, hex IDs) uses `tabular-nums`. Tables get it by default.

**The Status-Only Caps Rule.** Uppercase with wide tracking is used only for the level word in the level badge and in the alarm pill. It is not a general label style.

**The Offline Font Rule.** No web-font CDN. Fonts ship in `priv/static/fonts`.

**Open item, not a rule.** Map labels (rider names, spot names, ring distances) render in the basemap's Noto Sans Medium and Noto Sans Italic glyph PBFs, not in Atkinson. Without the offline basemap there are no map labels at all. Future surfaces must not take Noto as the house face.

## Layout

- **Map page:** map and rail sit side by side at `lg` and up. The map is `flex-1` at full height; the rail is fixed at `rail` (26rem), scrolls on its own and has a left border. Below `lg` they stack: the map takes 52vh (at least 20rem) and the rail follows. The legend floats top-left over the map from `sm` up and becomes a strip under the map on phones.
- **Rail order:** tally, then the drawer (when a rider is selected), the open-alert cards with the plate first, the rider board and the basemap attribution.
- **Rider board:** a fixed 5-column grid (`1.5rem | 1fr | 5.5rem | 4.5rem | 3.25rem`: mark, rider, state, distance, last heard). Rows are 48 px tall with right-aligned numbers.
- **Other pages:** a single column at a maximum of 5xl, with 12 px horizontal padding (16 px from `sm`) and 20 px vertical padding.
- **Chrome:** a 56 px ink header. Nav tabs drop to a full-width row on phones. Under the header, every page carries the one-line legal notice on paper.
- **Rhythm:** 16 px card padding, 12 px in compact cards, 8 px between cards, and gaps of 6 to 8 px between icons and text.

## Elevation & Depth

The system is flat. The rail and the pages separate surfaces with 1 px `line` borders and tone (paper on shell). Shadows mark only things that sit above the content: map controls and the legend (light), the reversed plate and the flash toast (deeper), and map markers (a 3 px canvas blur of ink at 35%). All shadows are ink-tinted, never black.

### Shadow Vocabulary
- **Float** (`0 1px 2px rgb(15 34 51 / 0.18), 0 6px 16px rgb(15 34 51 / 0.12)`): MapLibre control groups and the floating legend.
- **Plate** (`0 2px 4px rgb(15 34 51 / 0.18), 0 10px 28px rgb(15 34 51 / 0.16)`): the reversed top-alert plate.
- **Toast** (`0 2px 4px rgb(15 34 51 / 0.2), 0 10px 28px rgb(15 34 51 / 0.2)`): the flash.

### Named Rules
**The Flat Rail Rule.** Cards in the rail are bordered, not shadowed. Only the one plate lifts.

## Shapes

Corners are rounded gently: 0.375rem on controls (buttons, inputs, nav tabs, the alarm pill, the focus ring) and 0.5rem on containers (cards, panels, the plate, the legend, map controls). Mark discs are full circles.

The level shapes are the system's signature and are defined once in `Present.marks/0`, on a 32-unit grid, for both HTML and the map canvas: OK is a chevron (moving) or a dot (stopped), IDLE a hollow ring, INFO a square, WATCH a triangle, ALERT a diamond and SOS a circle. Level shapes take a 2 px ink stroke; OK shapes take a paper stroke. Rule glyphs are stroked on a 24-unit grid (2 to 2.75 stroke, round caps) and centred inside the shape. Map-only marks: the station is an ink rounded square with the tower glyph, a drift arrow is a dashed ink line ending in an ink arrowhead, and rescue is a lifebuoy on a white disc. Shore places are 20 px white discs with a 1.5 px rim and a glyph: an `ink-2` anchor (marina) or ramp (slipway), or a magenta ship (ferry pier).

### Named Rules
**The Three Signals Rule.** Every level shows its colour, its shape and its glyph together, on the map and in HTML alike. Never use colour alone.

## Components

### Buttons
- **Shape:** 0.375rem radius, 2 px border, at least 44 px tall, 16 px horizontal padding, bold 1rem text.
- **Primary (`.btn-hc`):** ink fill with paper text; hover moves to `ink-2`.
- **Secondary (`.btn-act`):** paper with ink text and an ink border; hover fills `shell`.
- **On a plate:** `.btn-plate` is solid paper; `.btn-plate-ghost` is transparent with a `currentColor` border.
- **Text action (`.link-act`):** an underlined word (check out, reset, remove, sign out, the header's operator link) that still gives a 44 px target.
- **Disabled:** 40% opacity with a not-allowed cursor. **Focus:** global 3 px ink outline, offset 2 px.

**The Next Step Rule.** In an alert card, only the operator's next action (Seen, then Responding, then Resolved) is the filled button. The others are outlined.

### Alert card and the reversed plate
- **Card:** paper with a 1 px `line` border, 0.5rem radius and 16 px padding. A 44 px paper disc holds the level mark; the rider name is 1.25rem/800; the meta line reads level · rule · distance and bearing. The alert's age sits top right ("4 min ago"); a "Raised" line gives the viewer's local clock and UTC (`stamp`, ADR 0109), and the Seen and Responding lines carry the same three forms.
- **Plate:** the same card filled with its level colour (`Present.level_class/1`), lifted with the Plate shadow.
- **Compact:** 12 px padding with a 32 px mark and no action buttons, as used in lists.

**The One Plate Rule.** Exactly one reversed plate per screen: the most urgent open alert (`plate={i == 0}` on Map and Alerts). Every other card stays paper.

### Inputs
- **Style (`.input-hc`):** paper, a 2 px `line-strong` border, 0.375rem radius, at least 44 px tall. **Focus:** the border turns ink and the default outline is removed.
- **Error (`.error-box`):** paper with a 2 px ink border and bold text. Errors are ink, not red.

### Navigation
- An ink header with the tower glyph and the "Shorewatch" wordmark. Tabs are 44 px tall, like every other touch target, with a heroicon and a label, in paper at 80% opacity; hover raises them to full paper on a 10% paper wash. The active tab is a paper chip with ink text.
- **Alarm pill:** filled with the level colour (SOS red or ALERT orange), extrabold uppercase. On a phone it shows the bell and the level word only, and the operator link is an icon, so the header keeps two rows. A white ring pulses around it every 1.2 s; under reduced motion it becomes a static 2 px ring.

### Level mark and badge
- `level_mark` is the HTML twin of the map marker: the same paths, the same glyph placement, and the SOS letters set at 800 weight. `level_badge` pairs the mark with the level word. IDLE and OK words are `muted`.

### Map
- **Layer order, bottom to top:** basemap without its boundaries; spot zones (ink at 6%, with a dashed 1.5 px outline); range rings (1 px dashed ink at 30%); ferry routes (1–2 px dashed magenta at 65%, names along the line from zoom 14); shore places (names from zoom 14, giving way to riders); `tail_s` tails (60 s, initial guess; 3 px, fading from 90% to 8% opacity); drift line; the selected track (3.5 px with a paper casing); pulse; station; labels; markers (calm, then levels, then SOS on top); rescue badge.
- **Marker sizes:** IDLE 16, OK 22, INFO 24, WATCH and ALERT 32, SOS 36. Names have a paper halo: 12 px, or 14 px from WATCH up.
- **Selection** dims riders at INFO and below to 30% (spec 14.4 says riders without an open alert; the build also dims INFO) and draws the selected rider's full track. An unacknowledged ALERT or SOS pulses in its level colour (a 1.6 s ring); reduced motion shows a static ring instead.

### Flash
- An ink toast with paper text and the Toast shadow. Info messages fade after 5 s; errors stay and get a 2 px paper ring.

## Do's and Don'ts

### Do:
- **Do** take every colour from the `@theme static` tokens, and read them in JS from CSS custom properties.
- **Do** draw every level with its shape and glyph from `Present.marks/0`, in HTML via `level_mark` and on the map via the hook.
- **Do** keep calm riders, all-clear text, errors and chrome in ink.
- **Do** give exactly one alert per screen the reversed plate: the most urgent one.
- **Do** make touch targets at least 44 px and use tabular figures for every live number.
- **Do** provide a static fallback for every pulse under `prefers-reduced-motion`.

### Don't:
- **Don't** use yellow, orange, red or blue for anything but levels, or green for anything but help that is coming.
- **Don't** build a dark, neon control-room look: no dark map, no glowing dots, no full-history tracks for every rider.
- **Don't** draw WATCH lines in yellow on water.
- **Don't** load fonts, tiles or scripts from the network.
- **Don't** shadow rail cards. Lift only the plate and floating map furniture.

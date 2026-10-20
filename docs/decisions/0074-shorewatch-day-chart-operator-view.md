# 0074 — Shorewatch: a day-chart operator view with short tails and shape-coded levels

Date: 2026-10-08 · Status: Accepted 2026-10-12 by Giorgio; layout, rider names and tails amended by 0128 (proposed)

## Context

Giorgio found the dashboard not good enough to show investors and first backers. A review of the twin demo (30 riders, upper Lake Como) found these problems:

- **Spaghetti.** Every tag drew its last 60 track points, about 15 minutes. With 30 riders the tracks covered the water, and a rider in trouble had to be found among them.
- **Colour alone.** Every marker was the same circle and only its colour carried the level, which fails for colour-blind operators. Twenty-nine bright green "OK" dots and badges also competed with the one that mattered.
- **No rescue cue.** Nothing on the map showed that help was already on its way.
- **A night-time look for a daytime job.** It used a dark map with neon markers, while the operator stands on a beach in sunlight (spec 14.4 already asked for "readable in sunlight"). The yellow notice strip used the colour that WATCH also uses.
- **Rough edges.** "SOS SOS" on alert cards. The header wrapped on a phone. The drawer stayed highlighted on the map after it was closed. And riders had no names in the demo.

Giorgio chose the scene ("beach, in daylight"), the name (Shorewatch, from Claude's proposals; Spotter was dropped as too close to Globalstar SPOT) and the look: a lifeguard tower, with a whiteboard of who is out, beach-flag colours for levels, and colour spent only on trouble.

## Decision

Spec 14.4 and 14.5 are normative; this records why.

- **Light day chart.** The `@protomaps/basemaps` light flavour, retinted to sea-glass water and pale land. The basemap's icon layers are dropped, so the dark sprites already in `priv/basemap` still serve and `just basemap` needs no re-run.
- **Shape-coded levels.** Shapes follow safety-sign convention: a triangle warns, a diamond alerts, a circle is SOS. The rule's icon goes inside the marker. Riders who are fine are ink chevrons, so colour on the map means trouble. Yellow, orange, red and blue are kept for levels; chrome, branding and the notice are navy ink on white.
- **Short tails, full track on demand.** The tail is a rule-time window, so the twin at 10–20× shows the same tail as real time. It is 60 s by default because riding tags beacon every 15 s (ADR 0010): a literal "few seconds" would draw nothing. The full track is pushed only for the selected tag, which also cuts what every flush sends.
- **Dimming spares emergencies.** Selecting a rider dims only the riders without an open alert.
- **Heading from positions.** The chevron points along the last tail segment, and only above `heading_min_mps`. Below it a dot is shown, for the same reason ADR 0027 computes drift from positions: GNSS course scatters at low speed.
- **Rescue badge** only on a tag with an open alert. Either the operator pressed Responding, or in an emergency the tag reports `responder_coming`. That flag clears when the emergency ends (spec 7.8). `seen_by` is not used: it keeps answers from earlier emergencies.
- **Drift arrow** for a tag with an open drifting alert. It shows the drifting rule's own measure: net displacement over the drift window, drawn forward by the same time. It answers "which way" during a wind drop, when tails are a few metres long.
- **One card per rider.** A wind drop opened 47 alerts for 30 riders, and the cards buried the rider board. The map shows one card per rider, for its highest open alert, with the rider's other open alerts listed inside it. The tally counts riders. The Alerts page keeps every alert with its own actions.
- **Twin marker.** `mix station.twin` sets `:twin_demo`. The notice line under the header then adds "Digital twin: simulated riders, synthetic names." at every width, so screenshots of the demo carry their own label.
- **Names ahead of riders.** Each name is placed on the side its rider is heading toward, so the rider's tail does not run through it.
- **Pulse means unacknowledged.** An ALERT or SOS marker pulses until Seen and then holds still. Reduced motion gets a static ring.
- **Type.** Atkinson Hyperlegible Next (OFL) is bundled in `priv/static/fonts`, subset to Latin, 32 KB. It is pinned to google/fonts commit `95f4904fc8bcf26d3420fe315560c96417c6dec7`. It was designed for low-vision legibility and keeps 0/O, 1/l/I and 8/B apart, which matters for hex tag IDs read in glare.
- **Demo names.** `mix station.twin --demo-names` (used by `just twin`) checks every simulated tag in under a synthetic first name through `Roster.check_in`. The twin uses its own fresh database, so nothing reaches the dev database.

## Consequences

- `tail_s` and `heading_min_mps` are initial guesses in `config :station, StationWeb.Present`.
- The map still works with no basemap. It then draws the spot's water polygon on the land colour and leaves out labels when glyphs are missing.
- Map labels use the basemap's Noto Sans glyphs, not Atkinson Hyperlegible Next, and there are no rider names without `just basemap`. Fixing both needs Atkinson SDF glyph files built at build time. This is open.
- Amends ADR 0028, which chose the dark flavour.
- Deck screenshots taken before this change show the old look.

# 0120 — Mountain and forest sports, paragliding and avalanche rescue are non-goals

Date: 2026-10-12 · Status: Proposed · Amends the spec 2 non-goals

## Context

Once the tag is more than a wing-and-kite device, other outdoor sports look like natural extensions: hiking, trail running and mountain biking in the hills around the lake, paragliding from the same slopes, and ski touring in winter. The review asks to record which of them the project will not take on, and why, so that the question is not reopened every season. The three cases fail for different reasons, so they are kept apart below, in one record because they make one decision: the product is for people on the water.

## Decision

### Mountain and forest sports: a non-goal

- **The limit is infrastructure, not the tag.** LoRa at 869 MHz over open water reaches kilometres from one mast. In valleys and forest, terrain and foliage cut it to hundreds of metres. Coverage then needs many gateways or a relay mesh, and someone to site, power and maintain them.
- **Nothing on the tag would change:** the same GNSS, the same frame, a different profile. So the tag offers nothing new, and the cost is all infrastructure.
- **The station's model is the water.** Its rules assume a water polygon, launch zones, drift and a rescue boat a few hundred metres away. On land the rescue chain is mountain rescue through 112, and that chain already has its own tools.
- Nothing in the format prevents someone from deploying more stations later. It is just not this project's goal.

### Paragliding: a non-goal, with an interoperability note

- **FANET and FLARM already exist.** Pilots already carry them, and they are built for air-to-air and air-to-ground traffic. A third system in the cockpit helps nobody.
- **The note.** Paragliders from the slopes above Lake Como sometimes land in the lake, where the station and the RIB are. A station could one day listen to FANET with a second modem configured for it, and show a pilot down in the water. That would be a station feature, not a tag one. Tags cannot do it: one radio hears one configuration at a time, so hearing FANET would mean time-sharing reception, taken from relay listening (ADR 0112). It is not planned.

### Avalanche rescue: never

- **Avalanche transceivers are a standardised 457 kHz system** (EN 300 718). Every rescuer, every searcher and every search procedure relies on that one frequency and its search pattern.
- **This device must never be positioned as one.** A LoRa tag in a skier's pocket would give false confidence and would not be found by a standard search. It is not designed, tested or certified for burial.
- **The product copy says so.** Next to "awareness tool, not a certified distress device", it says: "not an avalanche transceiver; never use it for avalanche safety".

## Alternatives

- **Treat land sports as "adopt later".** That would leave the door open to a deployment the station's rules and the rescue chain do not fit. Rejected. A real request would start a new decision with its own infrastructure plan.
- **Build a FANET bridge into the tag.** One radio, one configuration at a time. It would cost relay listening and add a second protocol to certify (section 22). Rejected.
- **Say nothing about avalanches.** The risk is that people misuse it, not that the project builds it, so it must be stated explicitly. Rejected.

## Consequences

- The spec 2 non-goals gain these three. Spec 20.6 gains the FANET station note under "not planned". Spec 19's "not certified" row adds the avalanche wording to the product copy.

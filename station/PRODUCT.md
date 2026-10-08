# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

- **Primary: the spot operator.** An instructor or beach marshal at a kite or wing-foil school, standing at the launch area in daylight with a phone or tablet. They glance between the water and the screen, often in sunglasses, while doing other work. Their job: know every rider is fine, notice at once when one is not, see where they are and which way they drift, and tell the rider help is coming.
- **Secondary:** the same people at the school desk on a laptop. During a demo, investors and early backers watch this screen to judge the product.

## Product Purpose

Shorewatch is the shore-station dashboard of the Rescue Beacon system (Sealambda). Low-cost LoRa tags on the riders broadcast position and state. One station on the beach receives them, tracks everyone, raises alarms (SOS button, crash, stillness, lost contact, drifting) and serves this dashboard over its own Wi-Fi with no internet. Success: an operator spots a rider in trouble within seconds, acts in three taps (Seen, Responding, Resolved), and the rider's tag confirms that help is coming.

## Positioning

PLBs and satellite messengers alert distant services or contacts. Rescue Beacon alerts the people with a boat 500 m away, works with no internet or cellular coverage, and closes the loop to the rider ("seen", "help coming") over the same radio. Everything is proven in simulation before hardware.

## Operating Context

- A beach station (Raspberry Pi appliance) with its own Wi-Fi access point at `rescue.local`. Phones and tablets connect over that Wi-Fi. A physical buzzer and strobe sound for ALERT and SOS.
- 10 to 30 riders on the water at once. Mass events happen: when the wind drops, many riders drift at the same time.
- Alert levels in order: INFO < WATCH < ALERT < SOS. Tag states: IDLE, RIDING, STOPPED, PRE-ALERT, ALERT, SOS.
- Operator flow: an alert appears, its marker flashes and the alarm sounds. **Seen** silences the alarm, **Responding** sends "help coming" to the rider, **Resolved** closes the alert.
- A rescue boat (RIB) answers tags over the radio. Its answers are known to the station, but not its position.
- Demos run against a real-time digital twin of 30 simulated riders on upper Lake Como. The demo's rider names are synthetic.

## Capabilities and Constraints

- Phoenix LiveView with Tailwind CSS. The map uses MapLibre GL with an offline Protomaps basemap.
- **Offline by design.** No CDN, web fonts or runtime downloads. Every asset is bundled or produced at build time.
- Values marked *initial guess* in the spec live in config, never in code.
- The spec in `docs/spec/` is the source of truth. UI behaviour is specified in spec 14.4, and decisions are recorded as ADRs in `docs/decisions/`.
- Viewing is open on the local Wi-Fi. An optional operator PIN gates actions.
- Legal notice required on every page: "Awareness tool, not a certified distress device. In an emergency call 112."

## Brand Commitments

- Company: Sealambda. System name: Rescue Beacon. Dashboard name: **Shorewatch**, chosen by Giorgio on 2026-10-08 from names Claude proposed (Shorewatch, Vedetta, Spotter). No trademark check has been done. Spotter was rejected as too close to Globalstar SPOT.
- No logo asset exists for Shorewatch. The Sealambda mark is an eye with a pupil, used on the PCB silkscreen.

## Evidence on Hand

- Simulation results under `results/`, including capacity and regression runs.
- The twin demo (`just twin`): 30 riders, a crash at 30 min, a wind drop at 60 min, and a RIB that answers alerts.
- A previous investor deck: claude.ai artifact "Rescue Beacon".
- No customers, pilots, field tests or testimonials yet. Do not invent any.

## Product Principles

1. **Trouble is unmistakable at a glance.** A rider in trouble must stand out from 29 who are fine, in sunlight, from arm's length.
2. **Calm when all is well.** Riders who are fine stay quiet so that the exceptions are what the eye sees.
3. **Never colour alone.** Every level and state has a shape or icon as well as a colour.
4. **Honest about what it knows.** Show the age of every position and how certain it is. Never suggest certainty the radio cannot give.
5. **Offline, every time.** It works with the network cable unplugged.

## Accessibility & Inclusion

- High contrast that stays readable in direct sunlight and through polarised sunglasses.
- Colour-blind-safe level encoding: colour plus icon plus text.
- Touch targets of at least 44 px. Usable one-handed on a phone.
- The chime and the physical alarm are the audible cues. Visuals must not rely on motion alone; respect reduced motion.

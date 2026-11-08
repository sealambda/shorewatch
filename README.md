# Shorewatch

**Open hardware and software that show a wind-sports spot's own rescuers where every rider is, and raise the alarm when one needs help. It needs no phone signal and no internet.**

Wing-foil and kite riders wear a small LoRa tag. A box on the shore hears every tag, shows a live map on its own Wi-Fi, and sounds an alarm when a rider presses SOS, stops for too long, crashes hard or goes silent. The person with the boat sees who, where and how long ago.

> **Intended use and limits.** Shorewatch helps a spot's own rescuers notice and find riders. It does not alert emergency services, it can miss alerts, and it is not a certified distress device. Keep your normal safety cover. **In an emergency, call 112.**

> [!WARNING]
> **Status: prototype, not yet built.** Everything below works **in simulation**. The tag board is designed but not yet manufactured. No tag has transmitted over the air, been worn, or been in the water, and nothing has been measured. It is not CE-marked and not for sale. Do not use it as safety cover. [What works today](#status) · [What we still need to prove](#has-it-been-tested-on-the-water)

<p align="center">
  <img src="docs/images/station-dashboard.webp" alt="Shorewatch dashboard during a simulated SOS on Lake Como: a red SOS card for rider Giulia, 1.5 km east-south-east, with Seen, Responding and Resolved buttons and a grid of 30 riders; on the map, the station, range rings, the launch zone, ferry routes, rider arrows with trails, and Giulia's SOS marker with a help-coming badge" width="100%">
</p>
<p align="center"><sub>The station dashboard during a simulated SOS: the digital twin, 30 riders with synthetic names, after the wind drops. The scenario's virtual rescue boat answered automatically, so the tag reports that help is coming.</sub></p>

<p align="center">
  <img src="docs/images/tag-board.webp" alt="Rendered rider tag board, rev B: RAK4630 LoRa module, MAX-M10S GNSS, charger and buzzer on a 42 × 43 mm four-layer board" width="49%">
  <img src="docs/images/tag-enclosure.webp" alt="Rendered tag enclosure, closed, with the SOS button in the lid" width="44%">
</p>
<p align="center"><sub>The rider tag, rev B: the 42 × 43 mm board and its enclosure. These are renders generated from the design files, not photographs. Nothing has been built yet.</sub></p>

## Why

On lakes and coasts, riders are hard to see from shore. The common incidents are ordinary: the wind dies and leaves riders stranded far out, gear breaks, or someone is hurt in a crash at speed. The help that matters is usually a school's or club's boat about 500 m away. Existing devices don't serve that boat. Personal locator beacons and satellite messengers alert a distant rescue centre or a contact list, cost hundreds of euros per rider, and need the rider to act. Phones are rarely usable from the water.

Shorewatch is built for the boat on the beach. It tracks every rider all the time, raises alerts automatically, and keeps every part of the system on site.

## What happens

1. **The rider wears a tag** on the helmet, vest or board. It sends its position every 5–30 s, more often when something is wrong.
2. **Something goes wrong.** The rider holds the button for SOS, or the tag notices a stop that lasts too long or a hard impact. For automatic alerts, the tag first beeps a pre-alert, and the rider can cancel it with one press if they're fine.
3. **The shore alarms.** Every phone and tablet on the station's Wi-Fi shows the rider in red with distance, bearing and how fresh the position is. A siren on the hut is planned.
4. **The rider hears the answer.** Within about a second, the station's radio answers automatically, and the tag beeps twice: *the station has received your alarm*. This happens before a person has looked. When an operator taps **Responding**, or a rescue boat's receiver answers, the tag beeps four times: *help is coming*. If the station can't reach the rider directly, a nearby rider's tag relays the message.

## What you need at a spot

| Part | What it is | Rough cost (estimate, prototype quantities) |
| --- | --- | --- |
| Rider tag | 42 × 43 mm board (nRF52840 + SX1262 LoRa, u-blox GNSS, accelerometer, barometer, charger, buzzer) in a printed shell designed to seal and float, with a stainless SOS button | about €100–150 each at 10–20 units ([spec 18](docs/spec/18-hardware-bill-of-materials.md), [21.6](docs/spec/21-custom-boards.md)) |
| Shore station | Raspberry Pi 4 running the station, a LoRa modem on USB, an outdoor 868 MHz antenna on a mast, a relay-driven siren or strobe | about €250–300 |
| Screens | Any phone, tablet or laptop with a browser, on the station's own Wi-Fi | — |

Prices come from published component and assembly fees and haven't been verified with real orders. Battery life is budgeted, not measured: about 21 hours on a 1000 mAh cell, at no more than 46 mA on average ([spec 10](docs/spec/10-firmware-tag-and-modem.md)). Tags are designed to charge and update through a sealed USB-C port. The port board hasn't been designed yet.

## Try it in simulation

You don't need any hardware. A **digital twin** runs the real tag software for 30 simulated riders on Lake Como, over a modelled radio channel, against the real station.

You need [Nix](https://nixos.org/download) with flakes. The first run downloads the toolchain and builds the simulator, which can take 30–60 minutes. After that everything works offline.

```sh
nix develop          # or `direnv allow`: every tool, pinned by flake.lock
just station-setup   # once, online: Elixir and npm packages
just twin            # 30 riders, the wind drops, 20× speed
```

Open http://localhost:4000, tap the page once to allow sound, then type `sos 7` in the terminal. More things to try:

- `battery 9 3` or `ride_out 5`: a tag goes silent.
- `modem 0xF00001 deaf 300`: break the station's own radio and watch it notice.
- `just twin scenarios/e2e/relay-out-of-range.toml`, then `sos 1`: the station can't hear rider 1, so rider 2's tag relays the SOS.
- `just twin-stations`: two stations of one operator, each answering distress in its own area.

Run `just basemap` once while online for an OpenStreetMap basemap. Without it, the map has a plain background.

## How it works

```mermaid
flowchart LR
  T[Rider tag] -- LoRa 869.525 MHz --> M[Radio modem]
  F[Tag out of station range] -. relayed by a nearby tag .-> T
  M -- USB serial --> S[Shore station]
  S -- its own Wi-Fi --> P[Phones and tablets]
  S -- "received / help coming" --> M
```

- **One Rust core everywhere.** The `no_std` crate [`beacon-core`](rust/core) holds the codec, crypto, tag state machine and scheduler. It runs unchanged in the tag firmware, in the simulator, and inside the station (as an Elixir NIF). It holds no global state and takes clock, randomness and I/O as arguments, and its firmware paths must not panic.
- **Simulation first.** A [simulator and digital twin](docs/spec/11-simulator-and-digital-twin.md) inject faults into the radio, the modem and the link, and gate every change: the nightly regression gates on how old the station's view of each rider gets. Hardware tests are kept for what simulation can't answer: an antenna near the water and range in the real world.
- **A small, open radio protocol.** [Spec 6](docs/spec/06-over-the-air-protocol-v0.md) defines 25-byte frames at SF7, an AES-128-CTR body with an AES-CMAC tag, and slotted acknowledgements inside the tag's receive window. It is broadcast and stateless, so any receiver with the operator's key decodes every frame. JSON [test vectors](spec/test-vectors) are checked by Rust, both station codecs and an independent Python implementation.
- **Offline by design.** The station is a [Phoenix LiveView](station) app on a read-only [Nerves](station_fw) image. No cloud, no CDN assets, and no runtime internet.
- **Hardware as code.** The tag's netlist is [Python (SKiDL)](hw), checked against part tables, ngspice simulations and a DRC/ERC/parity suite. The layout is routed by hand in KiCad 10, and the enclosure is code too.

The full design is in [`docs/spec/`](docs/spec/README.md), the source of truth. Decisions are recorded as ADRs in [`docs/decisions/`](docs/decisions/README.md).

## Hardware

Rev B of the rider tag is a 42 × 43 mm four-layer board: a RAK4630 module (nRF52840 and SX1262), a u-blox MAX-M10S GNSS receiver, a LIS2DH12 accelerometer, an SPA06 barometer, a BQ24073 charger and a buzzer. It is **designed and checked, and not yet manufactured** ([spec 21](docs/spec/21-custom-boards.md)). Its design review was tool-assisted and lists its open findings ([review report](hw/validation/REPORT.md)). An independent human review is welcome. The enclosure is designed to be sealed and to float. Its buoyancy is calculated, and none of the sealing, buoyancy or RF figures has been tested ([spec 23](docs/spec/23-enclosure-antennas-and-power.md)). The USB-C port board is not designed yet.

| Top | Bottom |
| --- | --- |
| <img src="docs/images/tag-board-top.webp" alt="Rev B board, top side, rendered" width="100%"> | <img src="docs/images/tag-board-bottom.webp" alt="Rev B board, bottom side, rendered" width="100%"> |
| <img src="docs/images/tag-copper-top.svg" alt="Rev B top copper layer" width="100%"> | <img src="docs/images/tag-copper-bottom.svg" alt="Rev B bottom copper layer, mirrored as seen from below" width="100%"> |

All renders, not photographs. The bottom copper is mirrored, as seen from below. `just hw-images` regenerates every image from the board and the enclosure code.

<details>
<summary>The enclosure, open (render)</summary>

<img src="docs/images/tag-enclosure-open.webp" alt="Tag enclosure open" width="70%">
</details>

To build one: install KiCad 10.0.8 and ngspice, which come from outside Nix. Then `just hw-fab` writes JLCPCB order files (Gerbers, BOM, pick-and-place). [Procedure 09](docs/procedures/09-ordering-rev-b.md) covers ordering, and [procedure 07](docs/procedures/07-rev-b-bring-up.md) covers bring-up. Off-board parts are listed in [spec 18](docs/spec/18-hardware-bill-of-materials.md). Until bring-up passes, treat the design as unproven.

## Status

"Done" means done in simulation and CI. No milestone has been verified on real hardware yet.

| Milestone | Status | Demo |
| --- | --- | --- |
| M0: specs and test vectors | Done. Vectors cross-checked in Rust, both station codecs and an independent Python checker | `just conformance` |
| M1: core crate | Done: one test per state-machine transition and relay rule, plus property tests and mutation testing | `just test-core` |
| M2: simulator | Done. At 30 riders on one channel, the station's position is under 30 s old for 97 % of riding time ([ADR 0013](docs/decisions/0013-position-age-gates-regression.md)) | `just sweep` |
| M3: coverage planning | Terrain-aware coverage maps and a shore-site ranking. The real site list and the boat run are pending | `just coverage` |
| M4: replay and tuning | GPX/FIT replay done. Thresholds wait for real riding sessions | `just gen-tracks && just replay results/synthetic-tracks results/synthetic-tracks` |
| M5: station and real-time twin | Done, with an end-to-end suite and a school-day soak test against the twin | `just twin` |
| M6: tag board and firmware bring-up | Rev B designed and checked (DRC, ERC, netlist parity, ngspice). **Not manufactured.** On a reference kit, the button, impact and reset logs await review ([findings](docs/procedures/findings.md)) | `just hw-check` |
| M7: hardware in the loop | Implemented against a virtual serial port. Needs a real tag | `cargo run -p beacon-sim --bin sim -- hil --modem /dev/ttyACM0 <scenario>` |
| M8: field kit and calibration | Calibration tools tested on synthetic surveys. The Pi image boots in QEMU. **Float, seal, range and battery are not tested.** This is the one risk that could sink the concept ([spec 19](docs/spec/19-risks-limitations-and-open-questions.md)) | `just station-fw-qemu-check` |
| M9: sport profiles, dinghy pilot | Designed ([spec 24](docs/spec/24-sport-profiles.md)) | — |

More demo commands and details for each milestone are in [docs/milestones.md](docs/milestones.md). The plan is in [spec 17](docs/spec/17-milestones.md).

## FAQ

### Has it been tested on the water?

No, and that is the first thing to prove. An antenna that sits low or under water may lose most frames. Our calculation says a rider in the water could be heard at about 1.7–3.4 km from a 12 m mast, depending on how much the body and mount cost ([spec 25, F3](docs/spec/25-radio-protocol-review-and-future-work.md)), but nothing has been measured. Next comes the order of the rev B boards, then a bench radio link, a float test of helmet, vest and board mounts, and a boat run measuring signal strength against distance ([procedures](docs/procedures/README.md)). Results will be published here, good or bad.

### Why not an AIS MOB beacon, a PLB, a Garmin inReach, or a phone?

They solve different problems, and you can carry one alongside a tag.

| | Who is alerted | Tracks everyone before an incident | Automatic alerts | Needs |
| --- | --- | --- | --- | --- |
| **PLB** (406 MHz) | Rescue coordination centre via satellite | No | No, the rider activates it | Registration, a few hundred euros per rider |
| **AIS MOB beacon** | Boats with an AIS receiver nearby | No | Usually manual or on immersion | An AIS display on the rescue boat |
| **Satellite messenger** | Global centre or your contacts | Yes, with a subscription | No | Subscription per rider |
| **Phone app** | Contacts or a server | Yes | Some | Mobile signal, a phone you can use in the water |
| **Shorewatch** | The spot's own operator and boat | Yes, every rider | Yes: stopped, impact, lost contact, plus SOS | A shore station in range; not certified |

### Why not Meshtastic or LoRaWAN?

We looked hard at both ([spec 25.4](docs/spec/25-radio-protocol-review-and-future-work.md)):

- **Meshtastic.** Its default settings use about 10× our airtime per position, and its flooding would saturate the channel with 30 riders every 15 s. Default channels don't check integrity, so anyone with the key can forge an SOS. It also has no deterministic core we could verify the safety behaviour against. A bridge on the station side is a welcome contribution.
- **LoRaWAN.** Per-device joins stop "any receiver with the key can decode", which a rescue boat needs. Its downlinks also make acknowledgements expensive.

We reuse what works: the RAK modules Meshtastic made popular, and a LoRaWAN-class concentrator as a future station radio.

### Does "seen" on the tag mean a person saw my alarm?

**Not in this version.** Two short beeps mean *the station received your alarm*, and that answer is automatic. Four beeps mean an operator tapped **Responding**: *help is coming*. Keep doing everything else you would do to be seen and heard. Whether the first answer should wait for a person is an open design question.

### What happens when the wind drops and everyone stops at once?

Every tag first beeps a pre-alert, after 5 minutes stopped for wing or 8 for kite, and a rider who is fine cancels it with one press. Launch zones on the beach don't alert. A mass wind drop is exactly the default `just twin` scenario. But the thresholds are initial guesses, and the real false-alarm rate is unknown until we have real sessions to tune against ([spec 13](docs/spec/13-event-algorithm-replay-and-tuning.md), [spec 24](docs/spec/24-sport-profiles.md)).

### Who watches the screen? What if the station fails?

Today the alarm plays in the browser on every phone and tablet on the station's Wi-Fi, after one tap to allow sound. A hardware siren driven by the station is designed, and an alarm that still sounds when the station's computer dies comes after v0. The station raises its own alarms when its radio or storage fails, and runs from a read-only image. The station host is still a single point of failure ([spec 19](docs/spec/19-risks-limitations-and-open-questions.md)). Plan your operation as if it might fail.

### How does the boat find the rider?

In v0, the shore reads out distance, bearing and position age, for example over VHF. A receiver for the boat itself, showing an arrow and distance, is designed for later ([spec 15](docs/spec/15-rib-compatibility-requirements.md)). It already exists as a virtual responder in the simulator.

### Is it legal to use?

The radio uses one channel at 869.525 MHz, in the EU/CH sub-band that allows 500 mW at a 10 % duty cycle. Tags stay under 1.5 % ([spec 5](docs/spec/05-radio-parameters-and-regulatory-limits.md)). A product placed on the market needs CE conformity under the Radio Equipment Directive, and this one doesn't have it ([spec 22](docs/spec/22-conformity.md)). Building your own for experiments is up to you and your local rules.

### Can someone fake an SOS?

Frames are encrypted and authenticated with one key per operator. Anyone holding that key, for example from a lost tag, could forge frames. v0 accepts that risk, and per-device keys are planned ([spec 19](docs/spec/19-risks-limitations-and-open-questions.md)). Please report security issues privately: see [SECURITY.md](SECURITY.md).

### Will a visiting rider's tag show up on my station?

Not yet. Each operator has its own key, so another operator's tags are ignored. Letting any station hear any rider in distress is the direction of [spec 25.6](docs/spec/25-radio-protocol-review-and-future-work.md): an open distress protocol in the spirit of FANET for paragliders.

### Can I use it at my school or club?

Not as safety cover. Once boards exist, we are looking for one or two schools to run it **in shadow mode**, alongside their normal cover, to measure range and false alarms. If that's you, open a discussion.

### Was this built with AI?

Yes, largely with Claude Code, and the commit history shows it. A human sets the direction and makes the decisions. The agent writes most of the code and the spec under strict rules ([`CLAUDE.md`](CLAUDE.md)): the spec comes first, decisions are recorded as ADRs, the core is deterministic and tested, and no hardware test may be marked as passed by the agent. Each one is a written procedure that a person runs and reports. That's why the repo has so much paper: it is the agent's working memory and the reviewer's audit trail. Judge it by the tests and, soon, by the measurements.

## Contributing

Contributions are welcome, and most of the work doesn't need hardware: simulator fault scenarios, the station UI and its accessibility, fuzz targets, replay importers for phone and watch logs, and the coverage tools. Start with [CONTRIBUTING.md](CONTRIBUTING.md). `just --list` shows every recipe, `just check` runs the fast lints, and `just ci` runs everything CI runs.

<details>
<summary>Repository layout</summary>

In the code, Shorewatch goes by its internal codename `beacon` (`beacon-core`, `beacon-sim` and the others).

```
docs/spec/            the specification (authoritative)
docs/decisions/       architecture decision records
docs/procedures/      step-by-step hardware test procedures
spec/test-vectors/    protocol vectors and an independent Python checker
rust/core/            beacon-core: no_std codec, crypto, state machine, scheduler
rust/sim/             simulator and digital twin
rust/tools/           vector generator, provisioning, image signer, RIB CLI
rust/fw-*/            bootloader, tag and modem firmware (thumbv7em-none-eabihf)
station/              Phoenix LiveView shore station
station_fw/           Nerves firmware for the field Raspberry Pi
hw/                   tag board as code: SKiDL netlist, part tables, checks, ngspice
analysis/             Python coverage, calibration and replay tools
scenarios/            simulator scenarios and spot files
```
</details>

## Licence

Copyright © 2026 Sealambda.

- **Software:** GPL-3.0 ([LICENSE](LICENSE)).
- **Hardware designs** (the tag board and enclosure in `hw/`): CERN-OHL-S-2.0 ([hw/LICENSE](hw/LICENSE)).
- **Map data** in `scenarios/` and `station/priv/spot/`: © OpenStreetMap contributors, [ODbL](https://opendatacommons.org/licenses/odbl/).

[NOTICE](NOTICE) lists exactly which files fall under which licence, including the specification and test vectors.

The bootloader's development signing key in `rust/fw-boot/keys/` is public on purpose. Never use it for units that leave the lab.

Third-party components and their licences are listed in [NOTICE](NOTICE).

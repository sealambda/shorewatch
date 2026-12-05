# Shorewatch

**Open hardware and software that show a wind-sports spot's own rescuers where every rider is, and raise the alarm when one needs help. No phone signal, no internet.**

Wing-foil and kite riders wear a small LoRa tag. A station on the shore hears every tag, shows a live map, and sounds an alarm when a rider presses SOS, stops for too long, crashes hard or goes silent. Ashore or on a RIB, rescuers see who, where and how long ago.

<p align="center">
  <img src="docs/images/station-dashboard.webp" alt="Shorewatch dashboard during a simulated SOS on Lake Como: a red SOS card for rider Giulia with Seen, Responding and Resolved buttons, a grid of 30 riders, and a map with the station, range rings, rider trails and Giulia's SOS marker" width="100%">
</p>
<p align="center"><sub>The station dashboard during a simulated SOS on Lake Como. Giulia asked for help, the shore answered, and her tag has told her so.</sub></p>

<p align="center">
  <img src="docs/images/tag-board.webp" alt="Rendered rider tag board, rev B: RAK4630 LoRa module, MAX-M10S GNSS, charger and buzzer on a 42 × 38 mm four-layer board" width="49%">
  <img src="docs/images/tag-enclosure.webp" alt="Rendered tag enclosure, closed, with the SOS button in the lid" width="44%">
</p>
<p align="center"><sub>The rider tag, rev B: a 42 × 38 mm board and its enclosure, rendered from the design files.</sub></p>

> **Intended use.** Shorewatch is an awareness tool for a spot's own rescuers, not a certified distress device, and it does not alert the emergency services. Keep your normal safety cover. **In an emergency, call 112.**

**Status:** in active development. The whole system runs end to end in simulation today, the firmware has been tested on WisBlock hardware since October, LoRa link and GNSS included, and the first rev B tag boards come next. [Details and roadmap](#status).

## Why

On lakes and coasts, riders are hard to see from shore. The common incidents are ordinary: the wind dies and leaves riders stranded far out, gear breaks, or someone is hurt in a crash at speed. The help that matters is usually a school's or club's RIB 500 m away.

Existing devices don't serve that scenario. Personal locator beacons and satellite messengers alert a distant rescue centre or a contact list, cost hundreds of euros per rider, and need the rider to act. Phones are hardly usable from the water. Shorewatch is built for the boat on the beach: it tracks every rider all the time, raises alerts on its own, and needs no internet.

## What happens

1. **The rider wears a tag** on the helmet, vest or board. It sends its position every 5–30 s, more often when something is wrong.
2. **Something goes wrong.** The rider holds the button for SOS, or the tag notices a long stop or a hard impact. A rider who is fine cancels an automatic alert with one press.
3. **The shore alarms.** Every phone and tablet on the station's Wi-Fi shows the rider in red, with distance, bearing and how fresh the position is. The alarm repeats until someone acknowledges it.
4. **The rider hears the answer.** Within about a second the station answers automatically, and the tag beeps twice: *the station has your alarm*. When an operator taps **Responding**, or a rescue boat's receiver answers, it beeps four times: *help is coming*. If the station can't reach the rider directly, a nearby rider's tag relays the message.

## What a spot needs

| Part | What it is | Rough cost |
| --- | --- | --- |
| Rider tag | 42 × 38 mm board (nRF52840 and SX1262 LoRa, u-blox GNSS, accelerometer and gyroscope, charger, buzzer) in a printed enclosure designed to seal and float, with a stainless SOS button | about €100–150 each at 10–20 units |
| Shore station | Raspberry Pi 4, a LoRa modem on USB, an outdoor 868 MHz antenna on a mast, a siren or strobe | about €250–300 |
| Screens | Any phone, tablet or laptop with a browser, on the station's own Wi-Fi | — |

The full bill of materials is in [spec 18](docs/spec/18-hardware-bill-of-materials.md).

## Try it

You don't need any hardware. A **digital twin** runs the real tag software for 30 simulated riders on Lake Como, over a modelled radio channel, against the real station.

You need [Nix](https://nixos.org/download) with flakes. The first run downloads the toolchain and builds the simulator, which can take 30–60 minutes. After that everything works offline.

```sh
nix develop          # or `direnv allow`: every tool, pinned by flake.lock
just station-setup   # once, online: Elixir and npm packages
just twin            # 30 riders, the wind drops, 20× speed
```

Open http://localhost:4000 and tap the page once to allow sound. The terminal shows each component under [process-compose](https://f1bonacc1.github.io/process-compose/): select `twin`, press Tab and type `sos 7` (Ctrl-A Esc leaves it). More things to try:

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

- **One Rust core everywhere.** The `no_std` crate [`beacon-core`](rust/core) holds the codec, crypto, tag state machine and scheduler. The same code runs in the tag firmware, in the simulator and inside the station. It is deterministic: no global state, no panics on firmware paths, and clock, randomness and I/O passed in as arguments.
- **Simulation first.** A [simulator and digital twin](docs/spec/11-simulator-and-digital-twin.md) run the real tag code over a modelled radio channel and inject faults into the radio, the modem and the link. Every push is gated on how fresh the station's view of each rider stays. Hardware tests are kept for what simulation can't answer: an antenna near the water and range in the real world.
- **A small, open radio protocol.** [Spec 6](docs/spec/06-over-the-air-protocol-v0.md) defines 25-byte encrypted and authenticated frames, with slotted acknowledgements. It is broadcast and stateless, so any receiver with the operator's key decodes every frame. [Test vectors](spec/test-vectors) are checked in Rust, Elixir and Python. The aim is an open distress protocol that any station can hear, in the spirit of FANET for paragliders ([spec 25.6](docs/spec/25-radio-protocol-review-and-future-work.md)).
- **Offline by design.** The station is a [Phoenix LiveView](station) app on a read-only [Nerves](station_fw) image. No cloud, no CDN assets, no runtime internet.
- **Hardware as code.** The tag's netlist is [Python (SKiDL)](hw), checked against datasheet part tables, ngspice simulations and a DRC, ERC and parity suite. The board is routed by hand in KiCad 10, and the enclosure is code too.

The full design is in [`docs/spec/`](docs/spec/README.md), the source of truth. Decisions are recorded as ADRs in [`docs/decisions/`](docs/decisions/README.md).

## Hardware

Rev B of the rider tag is a 42 × 38 mm four-layer board: a RAK4630 module (nRF52840 and SX1262), a u-blox MAX-M10S GNSS receiver, an LSM6DSV accelerometer and gyroscope, a BQ24073 charger and a buzzer ([spec 21](docs/spec/21-custom-boards.md)). Its enclosure is designed to seal and to float ([spec 23](docs/spec/23-enclosure-antennas-and-power.md)).

| Top | Bottom |
| --- | --- |
| <img src="docs/images/tag-board-top.webp" alt="Rev B board, top side, rendered" width="100%"> | <img src="docs/images/tag-board-bottom.webp" alt="Rev B board, bottom side, rendered" width="100%"> |
| <img src="docs/images/tag-copper-top.svg" alt="Rev B top copper layer" width="100%"> | <img src="docs/images/tag-copper-bottom.svg" alt="Rev B bottom copper layer, mirrored as seen from below" width="100%"> |
| <img src="docs/images/tag-copper-in1.svg" alt="Rev B inner layer 1, the ground plane" width="100%"> | <img src="docs/images/tag-copper-in2.svg" alt="Rev B inner layer 2, the 3V3 plane" width="100%"> |

These are renders: `just hw-images` regenerates every image from the board and the enclosure code. The bottom copper is mirrored, as seen from below; the last row is the two inner planes, ground and 3V3, seen from the top.

<details>
<summary>The enclosure, open (render)</summary>

<img src="docs/images/tag-enclosure-open.webp" alt="Tag enclosure open" width="70%">
</details>

To build one, install KiCad 10.0.8 and ngspice, which come from outside Nix, then run `just hw-fab` for the JLCPCB order files. [Procedure 09](docs/procedures/09-ordering-rev-b.md) covers ordering and [procedure 07](docs/procedures/07-rev-b-bring-up.md) bring-up. Rev B hasn't had its first fabrication run yet, so if you order ahead of us, tell us how bring-up goes.

## Status

The core, the simulator and the station are built and tested, and the system runs end to end in simulation. The firmware has been tested on WisBlock hardware since October 2026: a tag on the move sends its GNSS position over LoRa to a modem, and flashing, provisioning, the SOS button, impact detection and recovery after a reset work on the bench. The rev B board passes its automated design checks. Next come the first boards and their bring-up, then float and range tests on the water and a pilot with a school, alongside its normal safety cover.

| Milestone | Status | Demo |
| --- | --- | --- |
| M0: specs and test vectors | Done | `just conformance` |
| M1: core crate | Done | `just test-core` |
| M2: simulator | Done. With 30 riders on one channel, positions stay under 30 s old for 97 % of riding time | `just sweep` |
| M3: coverage planning | Coverage maps and shore-site ranking done. Next: real sites and a boat run | `just coverage` |
| M4: replay and tuning | Replay and labelling done. Next: tuning on recorded sessions | `just gen-tracks && just replay results/synthetic-tracks results/synthetic-tracks` |
| M5: station and real-time twin | Done | `just twin` |
| M6: tag board and firmware bring-up | Rev B designed and checked in CI, firmware, LoRa link and GNSS tested on WisBlock. Next: fabrication | `just hw-check` |
| M7: hardware in the loop | Runs against a virtual serial port. Next: a real tag | `cargo run -p beacon-sim --bin sim -- hil --modem /dev/ttyACM0 <scenario>` |
| M8: field kit and calibration | Calibration tools done, Pi image boots in QEMU. Next: field days | `just station-fw-qemu-check` |
| M9: sport profiles, dinghy pilot | Designed | — |

"Done" means implemented and passing in CI. Details and more demo commands are in [docs/milestones.md](docs/milestones.md), and the plan is [spec 17](docs/spec/17-milestones.md).

## FAQ

### Why not an AIS MOB beacon, a PLB, a Garmin inReach, or a phone?

They solve different problems, and you can carry one alongside a tag.

| | Who is alerted | Tracks everyone before an incident | Automatic alerts | Needs |
| --- | --- | --- | --- | --- |
| **PLB** (406 MHz) | Rescue coordination centre via satellite | No | No, the rider activates it | Registration, a few hundred euros per rider |
| **AIS MOB beacon** | Boats with an AIS receiver nearby | No | Usually manual or on immersion | An AIS display on the rescue boat |
| **Satellite messenger** | Global centre or your contacts | Yes, with a subscription | No | Subscription per rider |
| **Phone app** | Contacts or a server | Yes | Some | Mobile signal, a phone you can use in the water |
| **Shorewatch** | The spot's own operator and boat | Yes, every rider | Yes: stopped, impact, lost contact, plus SOS | A shore station in range |

### Why not Meshtastic or LoRaWAN?

We looked hard at both ([spec 25.4](docs/spec/25-radio-protocol-review-and-future-work.md)). Meshtastic's default settings use about 10× our airtime per position, its flooding would saturate the channel with 30 riders, and its default channels have no integrity check. LoRaWAN's per-device joins stop "any receiver with the key can decode", which a rescue boat needs, and its downlinks make acknowledgements expensive.

We reuse what works: the RAK modules Meshtastic made popular, and a LoRaWAN-class concentrator as a future station radio. A Meshtastic bridge on the station side is a welcome contribution.

### What happens when the wind drops and everyone stops at once?

Every tag first beeps a pre-alert, after 5 minutes stopped for wing or 8 for kite, and a rider who is fine cancels it with one press. Launch zones on the beach don't alert. A mass wind drop is exactly the default `just twin` scenario. The thresholds are per-sport parameters, and a replay tool tunes them against recorded sessions ([spec 13](docs/spec/13-event-algorithm-replay-and-tuning.md)).

### What about radio rules?

The radio uses one channel at 869.525 MHz, in the licence-free EU and Swiss sub-band that allows 500 mW at a 10 % duty cycle. Tags stay under 1.5 % ([spec 5](docs/spec/05-radio-parameters-and-regulatory-limits.md)). The route to CE marking under the Radio Equipment Directive is set out in [spec 22](docs/spec/22-conformity.md). If you build your own, your local radio rules apply.

### Can someone fake an SOS?

Frames are encrypted and authenticated with one key per operator: without it, nobody can read or forge them. Per-device keys, which also cover a lost tag, are planned for v1. Please report security issues privately: see [SECURITY.md](SECURITY.md).

### Can I use it at my school or club?

We are looking for one or two schools to pilot it alongside their normal safety cover, once the first tags are built. If that's you, open a discussion.

### Was this built with AI?

Yes, largely with Claude Code, and the commit history shows it. A human sets the direction and makes the decisions. The agent writes most of the code and the spec under strict rules ([`CLAUDE.md`](CLAUDE.md)): the spec comes first, decisions are recorded as ADRs, the core is deterministic and tested, and a hardware result only counts when a person has run the written procedure and reported its output.

## Licence

Each part has the licence that suits what it is for ([ADR 0002](docs/decisions/0002-project-metadata.md)). Copyright © 2026 Sealambda GmbH and the Shorewatch contributors.

| Part | Licence |
| --- | --- |
| Protocol spec, test vectors and docs | [CC-BY-4.0](LICENSES/CC-BY-4.0.txt) |
| `beacon-core`, simulator, tools, analysis | [Apache-2.0](LICENSES/Apache-2.0.txt) |
| Tag, modem and bootloader firmware | [MPL-2.0](LICENSES/MPL-2.0.txt) |
| Hardware: board, netlist code, enclosure | [CERN-OHL-W-2.0](LICENSES/CERN-OHL-W-2.0.txt) |
| Station | [AGPL-3.0-only](LICENSES/AGPL-3.0-only.txt) |

[`REUSE.toml`](REUSE.toml) records the licence of every file. Third-party files, among them map data from OpenStreetMap (ODbL), keep their own licences: see [NOTICE.md](NOTICE.md). Contributions are made under a [contributor licence agreement](CLA.md).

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

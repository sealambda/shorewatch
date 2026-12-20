# Shorewatch

**Open hardware and software that show a wind-sports spot's own rescuers where every rider is,
and raise the alarm when one needs help. No phone signal, no internet.**

Wing-foil and kite riders wear a small LoRa tag.
A station on the shore hears every tag, shows a live map,
and sounds an alarm when a rider presses SOS,
stops for too long, crashes hard or goes silent.
Ashore or on a RIB, rescuers see who, where and how long ago.

### The software

| ![Screenshot of the Shorewatch station dashboard](docs/images/station-dashboard.webp) |
| :---: |
| *The station dashboard during a simulated SOS on Lake Como. Giulia asked for help, the shore answered, and her tag acknowleged that.* |

### The hardware

| ![A yellow box with a stainless steel button on top and USB-C port on the side](docs/images/tag-enclosure.webp) |
| :---: |
| *Rendering of the closed tag prototype* |

| ![PCB, showing a LoRa module, a GNSS module, accelerometer, a buzzer, battery connector](docs/images/tag-board.webp) |
| :---: |
| *Rendering of a rider tag board* |

> **Intended use.** Shorewatch is an awareness tool for a spot's own rescuers, it does not alert the emergency services.  
  **In an emergency, call 112/911.**

## Why

On lakes and coasts, riders are hard to see from shore.
The wind dies or gear breaks and riders are unable to swim ashore; or someone is hurt in a crash at speed.
A RIB 500 meters away could easily pick them up, but it's hard to know if someone is just resting or they actually need help from there.

Existing devices don't really serve that scenario.
Personal locator beacons and satellite messengers alert a distant rescue centre or a contact list,
cost hundreds of euros per rider, and need the rider to act first.
Phones aren't easy to use from the water.

Shorewatch is built for boats on the beach: it tracks every rider all the time, raises alerts on its own, and needs no internet.

## How it works

1. **The rider wears a tag** on the helmet, vest or board. It sends its position every 5–30 s, more often when something is wrong.
2. **Something goes wrong.** The rider holds the button for SOS, or the tag notices a long stop or a hard impact. A rider who is fine cancels an automatic alert with one press.
3. **The shore alarms.** The station shows the rider in red, with distance, bearing and how fresh the position is. The alarm repeats until someone acknowledges it.
4. **The rider hears the answer.** Within about a second the station sends a confirmation, and the tag beeps twice: *the station has your alarm*.
   When an operator taps **Responding**, or a rescue boat's receiver answers, it beeps four times: *help is coming*.
   If the station can't reach the rider directly, a nearby rider's tag relays the message.

## What a spot needs

| Part | What it is |
| --- | --- |
| Rider tag | 42 × 38 mm board (nRF52840 and SX1262 LoRa, GNSS, accelerometer and gyroscope, charger, buzzer) in a printed enclosure designed to seal and float, with a stainless SOS button |
| Shore station | Raspberry Pi 4, a LoRa modem on USB, an outdoor 868 MHz antenna on a mast, a siren or strobe |
| Screens | Any phone, tablet or laptop with a browser, on the station's own Wi-Fi |

The full bill of materials is in [spec 18](docs/spec/18-hardware-bill-of-materials.md).

## Try it

You don't need any hardware. A **digital twin** runs the real tag software for 30 simulated riders on Lake Como, over a modelled radio channel, against the real station software.

We recommend using [Nix](https://nixos.org/download). The first run downloads the toolchain and builds the simulator, which can take 30–60 minutes. After that everything works offline.

```sh
nix develop          # or `direnv allow`: every tool, pinned by flake.lock
just station-setup   # once, online: Elixir and npm packages
just twin            # 30 riders, the wind drops, 20× speed
```

Open http://localhost:4000

The terminal shows each component under [process-compose](https://f1bonacc1.github.io/process-compose/):
select `twin`, press Tab and type `sos 7` (Ctrl-A Esc leaves it). More things to try:

- `battery 9 3` or `ride_out 5`: a tag goes silent.
- `modem 0xF00001 deaf 300`: break the station's own radio and watch it notice.
- `just twin scenarios/e2e/relay-out-of-range.toml`, then `sos 1`: the station can't hear rider 1, so rider 2's tag relays the SOS.
- `just twin-stations`: two stations of one operator, each answering distress in its own area.

Run `just basemap` once while online for an OpenStreetMap basemap. Without it, the map has a plain background.

## How it works

```mermaid
flowchart LR
  T[Rider tag] -- LoRa --> M[Radio modem]
  F[Tag out of station range] -. relayed by a nearby tag .-> T
  M -- USB serial --> S[Shore station]
  S -- its own Wi-Fi --> P[Phones and tablets]
  S -- "received / help coming" --> M
```

- **Shared Rust core.** The `no_std` crate [`beacon-core`](rust/core) holds the codec, crypto, tag state machine and scheduler.
  The same code runs in the tag firmware, in the simulator and inside the station.
  It is sans-I/O and deterministic: no global state, no panics on firmware paths, and clock, randomness and I/O are passed in as arguments.
- **Simulation first.** A [simulator and digital twin](docs/spec/11-simulator-and-digital-twin.md)
  run the real tag code over a modelled radio channel and inject faults into the radio, the modem and the link.
- **Open radio protocol.** [Spec 6](docs/spec/06-over-the-air-protocol-v0.md) defines 25-byte encrypted and authenticated frames,
  with slotted acknowledgements. It is broadcast and stateless, so any receiver with the operator's key decodes every frame.
  [Test vectors](spec/test-vectors) are checked in Rust, Elixir and Python.
  The aim is an open distress protocol that any station can hear ([spec 25.6](docs/spec/25-radio-protocol-review-and-future-work.md)).
- **Offline by design.** The station is a [Phoenix LiveView](station) app on a read-only [Nerves](station_fw) image.
- **Hardware as code.** The tag's netlist is [Python (SKiDL)](hw), checked against datasheet part tables,
  ngspice simulations and a DRC, ERC and parity suite.
  The board is routed in KiCad 10 (with freerouting and by hand), and the enclosure is defined as code too.

The full design is in [`docs/spec/`](docs/spec/README.md). Decisions are recorded as ADRs in [`docs/decisions/`](docs/decisions/README.md).

## Hardware

The rider tag is a 42 × 38 mm four-layer board - [spec 21](docs/spec/21-custom-boards.md)

- RAK4630 module (nRF52840 + SX1262)
- u-blox MAX-M10S or Quectel L76K GNSS receiver (firmware supports both - just a BOM change and 1 jumper)
- LSM6DSV accelerometer and gyroscope
- BQ24073 charger
- buzzer and vibration motor
- SOS button
 
The enclosure is designed to be waterproof and to float ([spec 23](docs/spec/23-enclosure-antennas-and-power.md)).

| Top | Bottom |
| :---: | :---: |
| ![Rev B board, top side, rendered](docs/images/tag-board-top.webp) | ![Rev B board, bottom side, rendered](docs/images/tag-board-bottom.webp) |
| ![Rev B top copper layer](docs/images/tag-copper-top.svg) | ![Rev B bottom copper layer, mirrored as seen from below](docs/images/tag-copper-bottom.svg) |

The same tag may be used as station modem too - although a new design will be provided to increase the bandwidth and reduce the BOM just to what's needed on a station.

| ![Tag enclosure open showing the board inside](docs/images/tag-enclosure-open.webp) |
| :--: |
| *Rendering of the enclosure showing the board inside* |

## FAQ

### Why not an AIS MOB beacon, a PLB, a Garmin inReach, or a phone?

They solve different problems.

| | Who is alerted | Tracks everyone before an incident | Automatic alerts | Needs |
| --- | --- | --- | --- | --- |
| **PLB** (406 MHz) | MRCC via satellite | No | No, the rider activates it | Registration, a few hundred euros per rider |
| **AIS MOB beacon** | Boats with an AIS receiver nearby | No | Usually manual or on immersion | An AIS display on the rescue boat |
| **Satellite messenger** | Global centre or your contacts | Yes, with a subscription | No | Subscription per rider |
| **Phone app** | Contacts or a server | Yes | Some | Mobile signal, a phone you can use in the water |
| **Shorewatch** | The closest boat and beach stations | Yes, every rider | Yes: stopped, impact, lost contact | Station in range |

### Why not Meshtastic or LoRaWAN?

We considered both ([spec 25.4](docs/spec/25-radio-protocol-review-and-future-work.md)).

Meshtastic uses about 10× our airtime per position,
this would saturate the channel with 30 riders;
channel messages have no integrity check.

LoRaWAN star-topology would prevent both a shore station and 1 (or more) RIB from seeing a tag in distress,
only one of those could be the gateway - the others would then have to get the data back from the Internet.

### What about radio rules?

The radio uses one channel at 869.525 MHz, in the licence-free EU and Swiss sub-band that allows 500 mW at a 10 % duty cycle. Tags stay under 1.5 % ([spec 5](docs/spec/05-radio-parameters-and-regulatory-limits.md)).

If you build your own, your local radio rules apply.

### Can someone fake an SOS?

Frames are encrypted and authenticated with one key per operator: without it, nobody can read or forge them.

Per-device keys, which also cover a lost tag, are planned for v1. Please report security issues privately: see [SECURITY.md](SECURITY.md).

### Can I use it at my school or club?

We are looking for one or two schools to pilot it. If that's you, open a discussion or [send an email](hello@sealambda.com).

## Licence

Each part has the licence that suits what it is for ([ADR 0002](docs/decisions/0002-project-metadata.md)).

*Copyright © 2026 Sealambda GmbH and the Shorewatch contributors.*

| Part | Licence |
| --- | --- |
| Protocol spec, test vectors and docs | [CC-BY-4.0](LICENSES/CC-BY-4.0.txt) |
| `beacon-core`, simulator, tools, analysis | [Apache-2.0](LICENSES/Apache-2.0.txt) |
| Tag, modem and bootloader firmware | [MPL-2.0](LICENSES/MPL-2.0.txt) |
| Hardware: board, netlist code, enclosure | [CERN-OHL-W-2.0](LICENSES/CERN-OHL-W-2.0.txt) |
| Station | [AGPL-3.0-only](LICENSES/AGPL-3.0-only.txt) |

[`REUSE.toml`](REUSE.toml) records the licence of every file. Third-party files, among them map data from OpenStreetMap (ODbL), keep their own licences: see [NOTICE.md](NOTICE.md). Contributions are made under a [contributor licence agreement](CLA.md).

## Contributing

Contributions are welcome. Some ideas are simulator fault scenarios, improving the station UI and its accessibility, new fuzz targets, replay importers for phone and watch logs, and the coverage tools.

Start with [CONTRIBUTING.md](CONTRIBUTING.md).

`just --list` shows every recipe, `just check` runs the fast lints, and `just ci` runs everything CI runs.

<details>
<summary>Repository layout</summary>

In the code, Shorewatch goes by its internal codename `beacon` (`beacon-core`, `beacon-sim` and the others).

```
docs/spec/            the specification
docs/decisions/       architecture decision records
docs/procedures/      step-by-step hardware test procedures
spec/test-vectors/    protocol vectors and an independent Python checker
rust/core/            beacon-core: no_std codec, crypto, state machine, scheduler
rust/sim/             simulator and digital twin
rust/tools/           vector generator, provisioning, image signer, RIB CLI
rust/fw-*/            bootloader, tag and modem firmware
station/              Phoenix LiveView shore station
station_fw/           Nerves firmware for the field Raspberry Pi
hw/                   tag board as code: SKiDL netlist, part tables, checks, ngspice
analysis/             Python coverage, calibration and replay tools
scenarios/            simulator scenarios and spot files
```
</details>

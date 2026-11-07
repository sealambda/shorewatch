# Wind-sports rescue beacon (codename `beacon`)

A low-cost LoRa system that shows a spot's rescuers where every wing-foil and kite rider is, and raises an alarm when one needs help. It needs no internet or cellular coverage.

> **Awareness tool, not a certified distress device. In an emergency call 112.**

<p align="center">
  <img src="docs/images/tag-board.webp" alt="Rendered rider tag board, rev B: RAK4630 LoRa module, MAX-M10S GNSS, charger and buzzer on a 42 × 43 mm four-layer board" width="49%">
  <img src="docs/images/tag-enclosure.webp" alt="Rendered tag enclosure, closed, with the SOS button in the lid" width="44%">
</p>

## How it works

```mermaid
flowchart LR
  T[Rider tag] -- LoRa --> M[Radio modem]
  F[Tag out of station range] -. relayed by a nearby tag .-> T
  M -- USB serial --> S[Shore station]
  S -- its own Wi-Fi --> P[Phones and tablets]
  S -- SEEN / help coming --> M
```

- **Tags** on each rider broadcast their GNSS position and state every 5–30 s. Alerts come from the SOS button and from automatic rules: stopped too long, impact, lost contact.
- **The shore station** decodes, tracks and alarms, shows a live map on its own Wi-Fi, and sends the operator's acknowledgement back to the rider. A nearby rider's tag relays it when the station cannot reach the rider directly.
- **One Rust core** (codec, crypto, state machine, scheduler) runs in the tag firmware, the simulator and the station.
- **Simulation first.** A digital twin runs the real core against a modelled radio channel, so every feature, and every fault, is tested before hardware.

## Hardware

The rider tag, rev B: a 42 × 43 mm four-layer board with a RAK4630 module (nRF52840 and SX1262 LoRa), a u-blox MAX-M10S GNSS receiver, a LIS2DH12 accelerometer, an SPA06 barometer, a BQ24073 charger and a buzzer. It is designed as code and laid out in KiCad 10 ([spec 21](docs/spec/21-custom-boards.md)). It sits in a sealed, buoyant enclosure ([spec 23](docs/spec/23-enclosure-antennas-and-power.md)).

| Top | Bottom |
| --- | --- |
| <img src="docs/images/tag-board-top.webp" alt="Rev B board, top side, rendered" width="100%"> | <img src="docs/images/tag-board-bottom.webp" alt="Rev B board, bottom side, rendered" width="100%"> |
| <img src="docs/images/tag-copper-top.svg" alt="Rev B top copper layer" width="100%"> | <img src="docs/images/tag-copper-bottom.svg" alt="Rev B bottom copper layer, mirrored as seen from below" width="100%"> |
| <img src="docs/images/tag-enclosure.webp" alt="Tag enclosure closed, with the SOS button in the lid" width="100%"> | <img src="docs/images/tag-enclosure-open.webp" alt="Tag enclosure open" width="100%"> |

The bottom copper is mirrored, as seen from below. Enclosure colours are illustrative. `just hw-images` regenerates every image from the board and the enclosure code.

The spec lives in [`docs/spec/`](docs/spec/README.md) and is the source of truth. Decisions are recorded in [`docs/decisions/`](docs/decisions/README.md), and working conventions in [`CLAUDE.md`](CLAUDE.md).

## Quickstart

Prerequisites:

- [Nix](https://nixos.org/download) with flakes. `nix develop` gives Erlang/OTP, Elixir, Rust (from `rust-toolchain.toml`, with the firmware target), `just`, Node.js, uv and the quality tools, all pinned by `flake.lock` (ADR 0069). With [direnv](https://direnv.net), `direnv allow` enters the shell on `cd`.
- KiCad 10.0.8 and ngspice, for the hardware recipes only (spec 4).

```sh
nix develop          # or: direnv allow
just station-setup   # once, online: Hex deps (station, station_fw), nerves_bootstrap, npm packages, esbuild/tailwind binaries
just check           # fast: every format check and lint, no tests
just ci              # everything CI runs on push, except the online audit
just test-cov        # coverage with floors; HTML in rust/target/llvm-cov/html, station/cover, analysis/htmlcov
just mutants         # mutation testing of beacon-core (slow)
just mutants-diff    # mutants on the core lines changed since origin/main (minutes; CI runs it by hand: gh workflow run mutants --ref <branch>)
just audit           # online: RustSec advisories, crate sources, retired and vulnerable Hex packages
nix build .#station  # the station release; nixosModules.station deploys it (docs/procedures/10-nixos-station.md)
just --list          # all recipes
```

After `just station-setup` (and one build of each Rust crate) everything runs with the network unplugged, including the `just twin` demo. For a real map under the dashboard, run `just basemap` once while online. It fetches an OpenStreetMap basemap (ADR 0028), and without it the map falls back to a plain background.

## Milestone demos

| Milestone | Status | Demo command |
| --- | --- | --- |
| M0: repo, specs, test vectors | done | `just conformance` checks the committed vectors are current and pass in Rust, in both station codecs and in an independent Python implementation |
| M1: core crate | done, with the relay, SHORE and alert reason (ADRs 0112–0114, proposed) | `just test-core` runs the `beacon-core` tests (one per 7.2 transition row, one per 7.9 relay rule, proptests, vectors) and builds it for `thumbv7em-none-eabihf` |
| M2: simulator, batch mode | done, with tag-to-tag links, relays and SHORE (ADR 0112); ADR 0010 accepted (SF7, 15 s riding interval); the nightly gates on position age (ADR 0013); relay channel load in a dense crowd is report only, above its 2% target (ADR 0112, open) | `just sweep` writes `results/sweep.csv` and `results/capacity.html`; `just regression` (spec 16 check, every push) passes every gating row, the relay rows included |
| M3: coverage pipeline | pipeline, shore sweep and the station's estimated coverage layer in Setup done, on the Rust engine `beacon-coverage` (spec 12.2); the site ranking awaits the real site list; the layer on the Pi and the boat run await procedure 16 | `just coverage` writes `analysis/out/summary.md`, GeoTIFFs, PNG overlays and KML; `just coverage-sweep` writes `analysis/out/sweep/sweep.csv`, `.geojson` and `.png`, the shore ranked with a second station; `just coverage-assets`, then `just twin` and Setup → *Station position and estimated coverage* |
| M4: event replay and tuning | GPX/FIT replay, labelling and Pareto sweep done; phone-log importers and the thresholds ADR await sample data | `just gen-tracks && just replay results/synthetic-tracks results/synthetic-tracks` |
| M5: station MVP and real-time twin | done, with relayed frames, the SHORE beacon and the alert reason (ADRs 0112–0114) | `just twin scenarios/e2e/relay-out-of-range.toml`, then `sos 1`: the SOS card says "via" rider 2, the rider the station can hear; after `just station-setup` (online, once), `just twin` serves the offline dashboard at http://localhost:4000 against the twin at 20× (type `sos 7`, or `battery 9 3` and `ride_out 5` for silent tags, or `modem 0xF00001 deaf 300` to break the station's modem); `just e2e` runs the end-to-end suite; `just twin-stations` runs two stations of one operator on one twin, dashboards at http://localhost:4000 and :4001, each answering distress in its own area (ADR 0137) |
| M6: custom board and firmware bring-up [HW] | circuit designed as rev A, reviewed against every data sheet (ADR 0059), and its firmware ported (section 21); rev B laid out by hand (ADR 0066) and chosen for the order (ADR 0067); rev A's board and generated layout retired (ADR 0104); **awaiting the JLCPCB order** (procedure 09) and bring-up (procedure 07) | `just hw-check` checks the rev B board (rules, ngspice, DRC, netlist parity, schematic parity and ERC, JLC CPL offsets); `just hw-route` runs the pinned, offline Freerouting on a DSN exported from it; `just hw-schematic` writes the read-only KiCad schematic (`hw/tag/tag-rev-b.kicad_sch`, PDF in `hw/out/`); `just hw-fab` writes rev B's JLCPCB order files; `just fw-build` builds the bootloader for every target, the modem and both tag boards, and checks each tag build links only its own GNSS receiver (the kit's RAK12501, rev A/B's MAX-M10S; ADR 0038); `just fw-sign tag` builds and signs a tag image for the bootloader, and `just fw-update tag` sends it over USB DFU (procedure 11) |
| M7: hardware-in-the-loop | `sim hil` implemented and tested against a pty; acceptance needs a real tag | `cargo run -p beacon-sim --bin sim -- hil --modem /dev/ttyACM0 <scenario>` |
| M8: field kit and calibration [HW] | `analysis/calibrate.py` (tested on synthetic surveys) and the station survey export with condition marks (ADR 0041); the Nerves image for a Pi 4 builds and boots in QEMU (`just station-fw-qemu-check`), with its boot on hardware in procedure 13 (ADR 0108) | `just twin scenarios/upper-como-survey.toml`, then Setup → Survey → Download CSV; `cd analysis && uv run python calibrate.py <csv>` recovers the scenario's n = 3.0 and σ = 6 dB (ADR 0041) |
| M9: sport profiles and the dinghy pilot | not started; designed in spec 24 (ADR 0115) | none yet |

Provisioning a tag: `just provision --help` (registry + USB console, spec 10.3).

Roaming tags (ADR 0051, 0015): `just sim-batch scenarios/upper-como-visitors.toml 20` puts visiting tags on the spot and reports them under `visitors` in `results/batch/summary.json`.

## Layout

```
docs/spec/            spec split per section (authoritative)
docs/decisions/       ADRs
docs/procedures/      [HW] test procedures
docs/images/          README renders (just hw-images)
spec/test-vectors/    v0.json, modem-v0.json, check_vectors.py
rust/core/            beacon-core: no_std codec, crypto, state machine, scheduler
rust/sim/             beacon-sim: simulator and digital twin
rust/tools/           vecgen, provisioning, rib-cli
rust/fw-tag/          tag firmware (thumbv7em-none-eabihf)
rust/fw-modem/        modem firmware (thumbv7em-none-eabihf)
station/              Phoenix LiveView station
station_fw/           Nerves firmware around station for the field Pi 4 (ADR 0108)
hw/                   custom boards as code: SKiDL netlist, part tables, checks, ngspice
analysis/             Python coverage and replay tools
scenarios/            simulator scenarios and spot files
```

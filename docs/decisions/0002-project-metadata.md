# 0002 — Licence, repository host, first profile, codename

Date: 2026-10-03 · Status: Accepted (answers from Giorgio, section 19 open questions); licence and host amended 2026-11-28

## Decision

- **Licence: one per part, chosen for what each part is for** (Giorgio, 2026-11-28). `REUSE.toml` records it for every file, and `reuse lint` checks it.

  | Part | Licence | Why |
  | --- | --- | --- |
  | Protocol spec (`docs/`) and test vectors (`spec/test-vectors/*.json`) | CC-BY-4.0 | Anyone can build a compatible RIB app, receiver or FANET bridge. A dated public spec also counts as prior art |
  | `beacon-core` | Apache-2.0 | Permissive, with an explicit patent grant: the Rust norm, and the widest reach for the protocol |
  | Host tools: `beacon-sim`, `beacon-tools`, `beacon-coverage`, the fuzz targets, `analysis/`, scenarios, build and CI files | Apache-2.0 | They exist to work with the protocol. The station's NIF links `beacon-coverage`, so it must stay permissive |
  | Firmware: `fw-tag`, `fw-modem`, `fw-boot`, `fw-board` | MPL-2.0 | A clone's changes to our files come back. Unlike GPL-3.0, it doesn't oblige letting buyers install any build, so signed-only firmware stays possible |
  | Hardware: `hw/` (netlist code, part tables, KiCad project, enclosure) | CERN-OHL-W-2.0 | Improvements to the design stay open, and others can still combine it with their own parts. A clone still pays for its own RED assessment |
  | Station: `station/`, `station_fw/` | AGPL-3.0-only | Schools can run and audit it. Anyone who runs a modified station for others, over the network included, publishes the changes |
  | Cloud and fleet features (later) | Proprietary | A service, kept outside this repository |
  | Map data derived from OpenStreetMap (the spot GeoJSON) | ODbL-1.0 | Required by OpenStreetMap's licence |

  Third-party files keep their own licences, listed in `NOTICE.md`.
- **Copyright holder:** Sealambda GmbH, which holds the rights to the work done so far.
- **Contributions:** a contributor licence agreement (`CLA.md`, the Apache ICLA as adapted for Chironium), signed once through the CLA Assistant bot. It lets Sealambda also offer the station under a commercial licence. No DCO.
- **Repository host and CI:** `sealambda/shorewatch` on GitHub, with its history published as it is. The same CI jobs run locally through `just ci`.
- **First sport profile:** wing. `SportProfile::Wing` is the default, and M4 tuning starts with wing sessions.
- **Name:** the public and commercial name is **Shorewatch**, the name the dashboard already carried (ADR 0074). Public text avoids "beacon", which suggests a certified distress device (PLB, EPIRB, avalanche transceiver; ADR 0120).
- **Codename:** `beacon` stays internal: packages `beacon-core`, `beacon-sim`, `beacon-tools`, and the Elixir app `station`. Renaming them would touch every spec section and ADR and gain nothing.

## Alternatives considered

- **GPL-3.0 for the firmware** (Meshtastic's choice). It requires installation information for user products, so owners must be able to install a modified build. That rules out a bootloader that accepts only our signed images.
- **The station proprietary for now, opened later as AGPL.** Opening can't be undone, but the station is this repository's demo (`just twin`). A closed station would leave visitors without the right to run it. Schools pay for a certified kit, its setup and support, and the open protocol already lets anyone write their own station.
- **A DCO instead of a CLA.** Lighter for contributors, but it would rule out a commercial licence for the station.

## Still open

Station sites (M3), rider tracks and a phone sensor log (M4), and the false-alarm targets (sections 13 and 16).

## History

- 2026-11-28: the licence and the host were decided. Until then, the licence was "closed for now": no licence file, no `license` fields. The repository was local only, with a CI workflow written for no particular host.
- 2026-11-08: the public name Shorewatch was added (Giorgio). Before that, only the codename `beacon` was settled.

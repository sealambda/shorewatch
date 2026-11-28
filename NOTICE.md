# Notices

Shorewatch is copyright © 2026 Sealambda GmbH and the Shorewatch contributors. Each part has its own licence ([ADR 0002](docs/decisions/0002-project-metadata.md)). [`REUSE.toml`](REUSE.toml) records it for every file, and [`LICENSES/`](LICENSES) holds the texts.

This file covers what the project's own licences don't: third-party content in this repository, and what you owe when you ship a build. Dependencies fetched by cargo, mix, npm and uv carry their own licences, listed in the lock files. `just lint-repo` checks the Rust ones against an allow list (`rust/deny.toml`).

## Third-party content in this repository

- **Map data from OpenStreetMap.** The water and spot outlines in `scenarios/**/*.geojson` and `station/priv/spot/*.geojson` are derived from OpenStreetMap through the Protomaps basemap. They are available under the [Open Database License 1.0](LICENSES/ODbL-1.0.txt): © OpenStreetMap contributors. The dashboard screenshot `docs/images/station-dashboard.webp` shows the same basemap. The station credits it on its map.
- **Atkinson Hyperlegible Next**, the station's font (`station/priv/static/fonts/`): © 2020-2024 The Atkinson Hyperlegible Next Project Authors, under the [SIL Open Font License 1.1](LICENSES/OFL-1.1.txt). Its licence text sits beside it.
- **topbar** (`station/assets/vendor/topbar.js`): © 2024 Buu Nguyen, [MIT](LICENSES/MIT.txt).
- **Phoenix generator files** (`station/assets/vendor/heroicons.js`, `station/priv/static/favicon.ico`, `station/priv/static/images/logo.svg`): © 2014 Chris McCord, [MIT](LICENSES/MIT.txt).
- **KiCad library footprints** (`hw/lib/beacon.pretty/Filter_1411-5_1.4x1.1mm.kicad_mod` and `U.FL_Hirose_U.FL-R-SMT-1_Vertical.kicad_mod`): from the KiCad library, under [CC-BY-SA-4.0](LICENSES/CC-BY-SA-4.0.txt) with the [KiCad libraries exception](LICENSES/KiCad-libraries-exception.txt). We trimmed their silkscreen to JLCPCB's limits (ADR 0140). The exception keeps designs that use them, and the files generated from those designs, free of CC-BY-SA.
- **The H5VU13U footprint** (`hw/lib/beacon.pretty/DFN1006-3L_H5VU13U.kicad_mod`) began as an `easyeda2kicad` import of LCSC part C20615795. We checked its pads against the datasheet drawing and redrew its silkscreen (spec 21, ADR 0140), and license it with the rest of `hw/` under CERN-OHL-W-2.0.

## When you ship a build

- **Station firmware images** (`station_fw`, Nerves) contain Linux, Buildroot packages and other components under the GPL and other licences. Whoever distributes an image must offer their source, as the Nerves system's licence information lists it.
- **A station release** bundles browser code under MIT and BSD licences: MapLibre GL JS, PMTiles, Protomaps basemaps, daisyUI, Heroicons, topbar and Phoenix. Their licence notices ship with the release.
- **Tag and modem firmware** is MPL-2.0. A device that carries it comes with a way to get the source of those files, and with the licence notices of the Rust crates built into it.

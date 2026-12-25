## 4. Repository layout and toolchains

One monorepo with a host Rust workspace, two firmware crates built for their own target, the Elixir station, and Python analysis tools. `beacon` is the internal codename; the product is Shorewatch (ADR 0002).

```
beacon/
├── CLAUDE.md                 working conventions (section 1)
├── README.md                 quickstart + one demo command per milestone
├── REUSE.toml                licence of every file (ADR 0002); texts in LICENSES/, third-party notes in NOTICE.md
├── justfile                  ci, test, twin, fw-flash, …
├── docs/
│   ├── spec/                 this spec, split per section (source of truth)
│   ├── decisions/            ADRs
│   └── procedures/           [HW] test procedures
├── spec/test-vectors/        JSON vectors shared by Rust and Elixir
├── rust/
│   ├── Cargo.toml            host workspace: core, sim, tools, coverage
│   ├── core/                 package beacon-core (ADR 0001): no_std, no alloc: codec, crypto, state machine, scheduler
│   ├── coverage/             package beacon-coverage: P.526 engine for Python (pyo3) and the station NIF (12.2)
│   ├── sim/                  simulator, digital twin, HIL bridge, replay
│   ├── tools/                provisioning CLI, image signer, test-vector generator, rib-cli
│   ├── fw-boot/              Bootloader: embassy-boot, USB DFU, signed images (own target)
│   ├── fw-tag/               Embassy firmware (own target, not in host workspace)
│   └── fw-modem/             Embassy firmware (own target, not in host workspace)
├── station/                  Phoenix app; native/beacon_nif = Rustler wrapper of core
├── station_fw/               Nerves firmware wrapping station (M8)
├── analysis/                 Python: coverage pipeline, replay labelling, plots
├── web/planner/              public coverage planner: static site of precomputed overlays (12.2, planned)
├── hw/                       custom boards as code: SKiDL netlists, checks, KiCad project (section 21)
└── scenarios/                TOML scenarios, GeoJSON spot files, sample tracks, map extracts
```

Every tool comes from the Nix dev shell in `flake.nix` (`nix develop`), pinned by `flake.lock` (ADR 0069), except where the table says otherwise.

| Area | Toolchain | Notes |
| --- | --- | --- |
| Rust host | Current stable, pinned in `rust-toolchain.toml`, which the Nix shell reads through rust-overlay | cargo-nextest (doctests through `cargo test --doc`), clippy, proptest. `beacon-coverage` (12.2) builds for Python with maturin, pinned in `rust/coverage/pyproject.toml`; uv fetches it and builds the extension with the shell's cargo when `analysis/` syncs |
| Firmware | Same toolchain + `thumbv7em-none-eabihf`, probe-rs, defmt | Firmware crates carry their own `.cargo/config.toml` and `memory.x` |
| Station | Current stable Elixir/OTP, Node.js, esbuild, TypeScript (`tsc`), biome, tailwind and the `pmtiles` CLI for the build-time basemap, from the Nix shell; Phoenix + LiveView, Rustler | No CDN: TypeScript bundled with esbuild, which strips types without checking them, so `tsc --noEmit` checks them; map assets cut locally by `just basemap` (ADR 0028). `nix build .#station` builds the release offline in the Nix sandbox; `nixosModules.station` runs it on NixOS (ADR 0069) |
| Analysis | Python 3.12, managed with `uv` | numpy, rasterio, plotly; GDAL via Docker if needed |
| Hardware | Python 3.12 with `uv` (SKiDL pinned in `hw/uv.lock`); KiCad 10.0.8 or newer (`kicad-cli`) and ngspice from Homebrew, outside Nix; Java for Freerouting from the Nix shell | Homebrew does not pin versions, so `just hw-tools` fails on a KiCad older than 10.0.8, and CI runs exactly that minimum in its container (ADR 0145). Library parts imported with `easyeda2kicad` are committed under `hw/lib/`, so builds never fetch them (section 21). README renders only (`just hw-images`, ADR 0133): Blender 5.3.0 or newer from Homebrew, and 3D part models fetched once into `hw/.cache/`, never committed; `hw-check` flags them stale from an input stamp |
| Coverage tools | Docker image | Signal-Server or the Python fallback (section 12) |
| Nerves | Added in M8 | Poncho layout: `station_fw` depends on `station` |
| Quality tools | `cargo-llvm-cov`, `cargo-deny`, `cargo-mutants`, `cargo-shear`, `cargo-hack`, `ruff`, `actionlint`, `zizmor`, `shellcheck`, `deadnix` and `statix` from the Nix shell; `cargo-fuzz` with a pinned nightly from the `fuzz` shell (`nix develop .#fuzz`); the `llvm-tools` component in `rust-toolchain.toml`; Credo, Sobelow, Dialyzer (dialyxir) and mix_audit as station dev deps | Test coverage, mutation testing, fuzzing, dependency audit, Python lint and format, Elixir style, Phoenix security lint, Elixir success typing, TypeScript lint, unused dependencies, feature combinations, workflow, shell and Nix lint (ADR 0060 and its amendments). Elixir uses the built-in `mix test --cover`; Python uses `pytest-cov` from the `analysis` dev group |

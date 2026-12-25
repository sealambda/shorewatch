# 0069 — Nix for the toolchain, the station package and NixOS deployment

Date: 2026-10-10 · Status: Accepted 2026-10-12 by Giorgio

## Context

Tools came from mise and `.tool-versions`. Rust came from rustup, and Python came from uv. There were no instructions for building or running the station anywhere except a laptop with a dev environment. Giorgio deploys with NixOS and asked for the station to be packaged with Nix, and for Nix to replace mise for development.

## Decision

- **`flake.nix` at the repo root, nixpkgs-unstable.** The stable channel lacks Elixir 1.20 and OTP 29. `flake.lock` is the version pin, and it changes only through a reviewed `nix flake update`.
  - **Dev shell (`nix develop`, or `direnv allow` for `.envrc`):** Erlang 29 and Elixir 1.20, plus `just`, Node.js 24, esbuild, tailwind, `pmtiles`, cargo-llvm-cov, cargo-deny, cargo-mutants, ruff, uv, probe-rs, Temurin 25 for Freerouting, and nixfmt.
  - **Rust** comes from rust-overlay, which reads `rust-toolchain.toml`. That file stays the one Rust pin, components and firmware target included.
  - **Python** stays with uv. Each project's `requires-python` and `uv.lock` pin it. A Nix Python would load manylinux wheels such as rasterio without the system's `libstdc++`.
  - **KiCad** stays outside Nix: a minimum version in spec 4, that exact version in the CI container.
- **`.tool-versions` is removed**, and so is every `mise` call.
  - `just mutants` runs `cargo mutants` from the shell.
  - `hw/beacon_hw/layout.py` runs `java` from the shell.
- **esbuild and tailwind come from nixpkgs**, in the shell and in the package, through the `MIX_ESBUILD_PATH`/`MIX_TAILWIND_PATH` hooks that both Hex packages document. The configured esbuild version moves from 0.25.4 to nixpkgs' 0.27.2, so dev and release bundle with the same binary. Without the variables, mix downloads the configured versions as before.
- **`packages.station`** is a `mixRelease` that builds in the sandbox with no network.
  - Every input is fetched by hash: Hex and git deps (`fetchMixDeps`), npm packages (`fetchNpmDeps`) and the NIF's crates (`importCargoLock`).
  - Rustler compiles `beacon_nif` during the build with the pinned toolchain.
  - `config/prod.exs` sets `exqlite force_build`, so SQLite compiles from source instead of being downloaded. The resulting release has no network dependency at build time or at runtime (spec 1, offline by design).
  - When `mix.lock` or `assets/package-lock.json` changes, set the matching `hash` in `nix/station.nix` to `lib.fakeHash` and copy the hash the build reports. Nix does not notice a stale hash on a machine that still has the old output, so only a fresh machine such as CI fails.
  - The default spot is found at runtime under the release's `priv/`. Compile-time config had frozen it to the build directory.
- **`nixosModules.station`** runs the release as a hardened systemd service.
  - The service runs under a dynamic user, with its state in `/var/lib/station` (the SQLite database) and the `dialout` group for the modem.
  - Secrets come from `environmentFile`, never the store. `SECRET_KEY_BASE` is generated on first start and kept, which closes that half of the spec 19 appliance item for NixOS.
  - Erlang distribution is off.
  - `config/runtime.exs` gains `BEACON_BASEMAP`, because a release's own `priv/` is read-only in the store.
  - Migrations already run at boot (`Ecto.Migrator` in the supervision tree).
- **CI** installs Nix and runs each job as `nix develop -c just <job>`. `setup-rust-toolchain`, `setup-uv` and `mise-action` are gone, except in `hardware`. That job's KiCad container has no Nix, so it gets `just` 1.58.0 from `taiki-e/install-action` and keeps `setup-uv`.
- **A new CI job, `nix`,** runs `nix flake check`. That builds the package and boots a NixOS VM test: the service starts, serves the digested dashboard with its default spot and keeps its secret across a restart. The build sandbox is off by default on macOS, so this sandboxed Linux build is the one that proves the package builds offline.
- CI loses the cargo registry cache that `setup-rust-toolchain` set up. Crates download in each job.

## Not adopted

- **A Nix-built Python and analysis environment** (uv2nix or poetry2nix): more code for no gain while uv already pins it.
- **A binary cache** (Cachix, FlakeHub). The closures come from cache.nixos.org, and only `station` and the VM test build from source. Add one if CI time hurts.
- **lefthook** and similar commit hooks, as in ADR 0060.

## Consequences

- One command gives the whole toolchain on macOS and Linux. On NixOS hosts, uv's downloaded Python needs `programs.nix-ld`.
- **The field appliance stays on Nerves** (Giorgio, 2026-10-10; spec 3 and 17). An unattended box at the beach needs a read-only root, A/B updates that revert on their own and offline `.fw` updates, which Nerves has out of the box and stock NixOS does not. NixOS runs every host with a disk and an operator: dev machines, CI, a laptop station (M1–M7) and any future server. Both wrap the same `station` app and run the same tests. Revisit if the field host becomes a mini PC with an SSD and a UPS, or needs several non-BEAM services; then plan an image-based NixOS (repart, sysupdate, read-only root), not a stock install.
- **[HW]** procedure 10 checks the module on a real host with the modem attached.
- **Known:** a fresh database logs `database is locked` from the pool once at first boot, while the migrator creates it. The pool reconnects and the station runs normally. Whether a non-Nix release does the same is not checked yet.

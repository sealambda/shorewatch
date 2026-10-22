# Working conventions (spec section 1)

The spec lives in `docs/spec/` and is the source of truth. `rescue-beacon-implementation.md` at the repo root is the original single-file draft and is superseded.

- **Order.** Work milestone by milestone (`docs/spec/17-milestones.md`). Each milestone ends with green tests and a one-line demo command in `README.md`.
- **Spec first.** Change `docs/spec/` first, then the code. Record each decision as a short ADR in `docs/decisions/NNNN-title.md` and add it to the index there.
- **ADRs are few and current.** Write one only for a decision with a real alternative someone might come back to. A revert, rename or fix updates the status line of the ADR it touches instead. Amending an ADR rewrites its decision to the current state, history at the end, same number. Read an ADR only when the spec or a code comment cites it: the spec says what holds now.
- **Frozen bytes.** Once a frame in an over-the-air or modem format has left the lab (a unit speaking it given to anyone outside the lab, or its vectors used outside this repo; bench hardware reflashed with every change does not count), any change bumps its version field and regenerates the vectors (`just vectors`). Before that, amend the format in place, additively where possible (ADR 0111). `just vectors-check` must stay clean.
- **[HW] tasks.** Write the code plus a step-by-step procedure in `docs/procedures/`, then stop and ask Giorgio to run it and paste the output. Never mark a [HW] task as passed yourself.
- **Parameters, not decisions.** Values marked *initial guess* go in config (`beacon_core::params`, scenario TOML, station config), never hard-coded.
- **Offline by design.** No cloud services, runtime internet dependencies or CDN assets. The station must work with the network cable unplugged.
- **Determinism.** `beacon-core` takes clock, RNG and I/O through arguments and traits, holds no global state, and never panics on firmware paths (return `Result`). Clippy denies `unwrap`, `expect` and `panic` there.
- **Dependencies.** Pin versions; commit lockfiles. If a crate's API differs from what the spec assumes, follow the crate and note it in an ADR.
- **Hardware facts** (pins, TCXO voltage, RF switch) come from RAK documentation and existing open-source board definitions. Cite the source in a code comment.
- **Ask, don't guess** for station sites, rider data, naming and licensing (spec section 19).

## Layout

- `rust/`: host workspace with `core/` (package `beacon-core`, no_std), `sim/` (`beacon-sim`) and `tools/` (`beacon-tools`: vecgen, provisioning, image signer, rib-cli). `fw-boot/` (bootloader), `fw-tag/` and `fw-modem/` build separately for `thumbv7em-none-eabihf`.
- `station/`: Phoenix LiveView app. `native/beacon_nif` is a Rustler wrapper around `beacon-core`.
- `spec/test-vectors/`: JSON vectors shared by Rust, Elixir and the independent Python checker.
- `analysis/`: Python tools, run with `uv`.
- `scenarios/`: simulator TOML scenarios and spot GeoJSON.

## Commands

Every tool comes from `flake.nix` (ADR 0069): run recipes inside `nix develop` (or `direnv allow` once, for `.envrc`), e.g. `nix develop -c just ci`. Rust stays pinned in `rust-toolchain.toml`, Python per project by uv. `just --list` shows every recipe. `just ci` runs the full local CI.

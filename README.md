# Wind-sports rescue beacon (codename `beacon`)

A low-cost LoRa system that shows a spot's rescuers where every wing-foil and kite rider is, and raises an alarm when one needs help. It needs no internet or cellular coverage.

> **Awareness tool, not a certified distress device. In an emergency call 112.**

The spec lives in [`docs/spec/`](docs/spec/README.md) and is the source of truth. Decisions are recorded in [`docs/decisions/`](docs/decisions/README.md), and working conventions in [`CLAUDE.md`](CLAUDE.md).

## Quickstart

Prerequisites:

- [mise](https://mise.jdx.dev): `mise install` pins Erlang/OTP, Elixir and `just` from `.tool-versions`.
- rustup: the toolchain and firmware target are pinned in `rust-toolchain.toml`.
- [uv](https://docs.astral.sh/uv/) for the Python tools.

```sh
mise install
just ci          # everything CI runs on push
just --list      # all recipes
```

## Milestone demos

| Milestone | Status | Demo command |
| --- | --- | --- |
| M0: repo, specs, test vectors | done | `just conformance` checks the committed vectors are current and pass in Rust and in an independent Python implementation |
| M1: core crate | done | `just test-core` runs the `beacon-core` tests (one per 7.2 transition row, proptests, vectors) and builds it for `thumbv7em-none-eabihf` |

## Layout

```
docs/spec/            spec split per section (authoritative)
docs/decisions/       ADRs
docs/procedures/      [HW] test procedures
spec/test-vectors/    v0.json, modem-v0.json, check_vectors.py
rust/core/            beacon-core: no_std codec, crypto, state machine, scheduler
rust/sim/             beacon-sim: simulator and digital twin
rust/tools/           vecgen, provisioning, rib-cli
rust/fw-tag/          tag firmware (thumbv7em-none-eabihf)
rust/fw-modem/        modem firmware (thumbv7em-none-eabihf)
station/              Phoenix LiveView station
analysis/             Python coverage and replay tools
scenarios/            simulator scenarios and spot files
```

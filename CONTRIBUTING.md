# Contributing

Thank you for looking. Most of the work doesn't need hardware: the digital twin runs the real tag and station software on your machine.

## Setup

- **Nix with flakes** is the supported path for everything except the board tools. `nix develop` (or `direnv allow` once) gives every tool, pinned by `flake.lock`, on `aarch64-darwin`, `aarch64-linux` and `x86_64-linux`.
- **The first run is heavy.** The dev shell is about 3.4 GiB, and building the simulator on top takes 30–60 minutes. After that everything works offline.
- **Board tools (`hw/`) are the exception.** KiCad 10.0.8 or newer and ngspice come from Homebrew, outside Nix (spec 4). `just hw-tools` checks them. You only need them for the `just hw-*` recipes.
- `just station-setup` once, online, fetches the Elixir and npm packages. Then `just twin` starts the twin (see the README).
- `just --list` shows every recipe. `just check` runs the fast lints, and `just ci` runs everything CI runs.

## How a change lands

The rules are in [spec 1, Working conventions](docs/spec/01-working-conventions.md). In short:

- **The spec is the source of truth.** If your change alters behaviour, update the section of `docs/spec/` it touches in the same pull request. A fix or a test that changes no behaviour leaves the spec alone.
- **ADRs are the maintainer's job.** When a change involves a decision with a real alternative, the maintainer records it in `docs/decisions/`. You don't need to write one.
- **Test vectors stay clean.** `just vectors-check` must pass. A change to an over-the-air or modem frame regenerates them with `just vectors`.
- **`beacon-core` is deterministic.** Clock, RNG and I/O come in through arguments and traits, and firmware paths return `Result`: clippy denies `unwrap`, `expect` and `panic` there.
- **Offline by design.** No cloud services, runtime internet dependencies or CDN assets. The station must work with the network cable unplugged.
- **Pin dependency versions** and commit the lockfiles.

## Hardware results

A hardware result counts only when a person has run the written procedure in `docs/procedures/` on real hardware and reported its output. Code alone never marks a hardware task as passed. Use the *Hardware finding* issue form, and paste the output as it came.

## Rider data

Field reports and recorded sessions are welcome. Remove names, tag IDs and tracks of anyone who hasn't agreed to share them.

## AI-assisted contributions

Welcome. Say so in the pull request. They meet the same tests and the same review, and you answer for what you submit. This project is largely written with Claude Code itself (see the README).

## Good first areas

- Simulator fault scenarios (`scenarios/`, spec 11).
- The station UI and its accessibility.
- Fuzz targets for the decoders of outside bytes (`rust/fuzz/`).
- Replay importers for phone and watch logs (M4, spec 13).
- Splitting `just station-setup`, so the twin doesn't pull in Nerves.
- Silencing the Elixir "quoted keyword" warnings.

## Licence and the CLA

Each part of the repository has its own licence (see the README and `REUSE.toml`). A new file takes the licence of the folder it is in, and `reuse lint` (in `just lint-repo`) checks that every file has one. A third-party file gets its own entry in `REUSE.toml` and `NOTICE.md`.

Before your first pull request is merged, sign the [contributor licence agreement](CLA.md) once: the CLA Assistant bot asks you to post one sentence as a comment on the pull request. You keep the rights to your work. The agreement lets Sealambda also offer the project under other terms, such as a commercial licence for the station. To contribute on behalf of a company, email hello@sealambda.com first.

## Security

Please don't open public issues for vulnerabilities. See [SECURITY.md](SECURITY.md).

# 0001 — `core` crate is packaged as `beacon-core`

Date: 2026-10-03 · Status: Accepted

## Context

Spec section 4 names the shared crate `rust/core/`. Rust's built-in `core` library sits in every crate's extern prelude, so a dependency named `core` would shadow it. Every `use core::…` in the tag firmware, modem firmware, simulator and NIF would then resolve to our crate and break.

## Decision

The directory stays `rust/core/`. The Cargo package is `beacon-core` and the library is `beacon_core`. Spec sections 4 and 17 now say so, and the M1 acceptance command is `cargo test -p beacon-core`.

## Consequences

- Dependents write `beacon-core = { path = "../core" }` and `use beacon_core::…`.
- When the codename changes (section 19), rename the package together with the other `beacon-*` crates.

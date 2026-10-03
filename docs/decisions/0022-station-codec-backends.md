# 0022 — Two station codec backends, both conformance-tested

Date: 2026-10-03 · Status: Accepted

## Context

Spec 14 asks for a Rustler NIF wrapping `beacon-core`. Spec 19 names Rustler cross-compilation for Nerves as a risk, with a pure-Elixir codec as the fallback. Either must pass the shared vectors.

## Decision

`Station.Codec` delegates to a backend chosen by `config :station, :codec_backend` (or `BEACON_CODEC`):

- `:nif` (default): `native/beacon_nif` calls `beacon_core::frame` and `beacon_core::modem_proto`. Its build uses `CARGO_TARGET_DIR=_build/cargo`.
- `:pure`: `Station.Codec.Pure` implements the same frame codec and modem framing on `:crypto`:
  - `aes_128_ecb` for key derivation;
  - `aes_128_ctr`;
  - CMAC through `:crypto.mac(:cmac, :aes_128_cbc, …)`.

Both backends are tested against every frame, error and modem vector, against each other on 200 random frames, and in the SOS integration flow.

## Consequences

The Nerves image can switch to `:pure` without code changes if the NIF cross-compile is painful. Any byte-level change must update both backends, and the shared vectors catch it if one is missed.

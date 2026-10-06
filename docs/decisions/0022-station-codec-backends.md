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

## Amendment (2026-10-06): same errors, no truncation

The ADR 0060 tests found that the backends returned different error atoms for some malformed input, and that both truncated out-of-range values on encode, e.g. SEEN level 300 went out as 44 (spec 19). Wire bytes were never affected.

- **`beacon-core` is the reference.** Pure now returns the NIF's atoms:
  - trailing bytes after a modem message are `too_long`, as in core's reader;
  - a `tx_rejected` reason outside 1–4 is `bad_value`;
  - an RX or TX frame over 255 bytes is `too_long`;
  - a missing or non-integer field is `bad_term`.
- **Encode rejects instead of truncating.** Rustler's integer decoders truncate (`300 as u8`), so the NIF range-checks every field itself. A value outside its field is `out_of_range`: the wire width, narrowed where spec 6 defines the values:
  - SEEN level and responder kind 1–3;
  - state 0–5;
  - flags bits 6–7 zero;
  - battery 0–100 or 255.

  A `src_id` outside 1–0xFFFFFE stays `reserved_id`. Modem messages get width checks only: the modem refuses an invalid CONFIG itself (ADR 0031), and Setup validates the values first.
- **Fixed order.** Both check the key, the type, `src_id`, `seq`, then the fields in wire order, so input with several faults gets the same atom. For modem messages, an unknown tag is `unknown_type` and a known tag with the wrong arity is `bad_term`.
- **Core is unchanged.** It checks only IDs and u24 widths on encode, so the NIF wrapper adds the spec 6 checks before calling it. Decoding stays permissive: a received SEEN level 0 still decodes, and the caller judges it.
- **`codec_parity_test.exs`** runs the spec 19 cases, every out-of-range field, message shapes, short and long modem payloads, and random payloads, fields and frames through both backends. It asserts identical results.

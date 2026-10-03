# 0020 — Station serial transport and toolchain smoke test

Date: 2026-10-03 · Status: Accepted

## Context

Erlang/OTP 29.1 and Elixir 1.20.4 are very new. The station depends on three native pieces: Rustler (the `beacon_nif` codec), `ecto_sqlite3` (exqlite C NIF) and `circuits_uart` (C port program). The twin exposes modems as macOS/Linux pseudo-terminals (ADR 0006).

## Smoke test (2026-10-03, macOS arm64)

A throwaway project with the pinned versions checked each piece:

- **Rustler 0.38.0** compiled a NIF with Rust 1.99, loaded it and called it.
- **ecto_sqlite3 0.25** created a database and migrated it.
- **circuits_uart 1.6** opened a pty created with Python `pty.openpty()`. Active-mode reads and writes worked in both directions, including 0x00 bytes.
  - **Finding:** bytes written by the other side *before* the port was opened are discarded.

## Decision

- `Station.Radio` uses `circuits_uart` for real modems and twin ptys. A transport behaviour lets tests use an in-process `Station.FakeModem` that speaks the same wire protocol.
- Because pre-open bytes are lost, the station never waits for HELLO. It sends CONFIG, PING and GET_STATUS on open, and again on every HELLO. ADR 0006 already requires this of hosts.
- No fallback is needed. If a future OTP breaks `circuits_uart`, the transport behaviour leaves room for a raw `:file` / port-program transport.

## Consequences

- `test/station/twin_test.exs` (tag `fake_twin`) runs the circuits_uart path against a Python fake twin on a real pty at 20× speed.
- The Nerves build (M8) still has to prove the Rustler cross-compile. The pure-Elixir codec (ADR 0022) is the fallback.

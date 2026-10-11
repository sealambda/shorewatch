# 0078 — The station checks the modem's settings, recycles a silent link, and needs a modem in production

Date: 2026-10-11 · Status: Accepted (Giorgio took the proposed defaults, 2026-10-11)

## Context

ADR 0075 #4, #5 and #6.

- **#4.** CONFIG write results were discarded. GET_STATUS was sent only on connect and on HELLO, and the configuration in the reply was never compared with `Config.radio()`. A modem on the wrong frequency or spreading factor still answers PING, so only the silence rule could notice, and it needs at least 3 active tags.
- **#5.** With `BEACON_MODEM` unset, `link_ok?` is true, so `radio_down` was never raised (ADR 0025). A production station started without its modem was silent and looked healthy.
- **#6.** A stale PONG raised `radio_down`, but the Radio never closed and reopened the port, so a modem that re-enumerated was not found again.

## Decision

- **Poll and compare.** The Radio sends GET_STATUS on its PING timer once `status_interval_ms` (30 s, initial guess) has passed, as well as on connect and HELLO. It compares the STATUS config with `Config.radio()`. On a mismatch it logs `modem_config_mismatch` and sends CONFIG again. After two mismatches in a row, `Radio.health/0` reports `config_mismatch: true`. Rules treats that like a link fault: the station is deaf and `radio_down` is raised. A matching STATUS resets the count, and it clears on the usual proof: a matching STATUS and a fresh PONG on an open link.
- **Recycle a silent link.** When the link is open but no PONG has come for `radio_down_after_s` plus one PING interval, the Radio closes the port and opens it again, and logs `modem_recycled`. The extra PING interval leaves Rules at least one tick to raise `radio_down` before the reopened link resets the PONG clock. The alert then stays open until a PONG proves the modem answers (ADR 0072).
- **A modem in production.** `config/runtime.exs` raises in `:prod` when `BEACON_MODEM` is unset. The NixOS module's `modemDevice` has no default, and the docs recommend a `/dev/serial/by-id/` path. The NixOS VM check sets a device that does not exist: the station starts, cannot open it, and raises `radio_down`, which is what a missing modem should do. Development, tests and the twin may still run without a modem.

## Consequences

- An operator who changes the radio settings in Setup sends CONFIG at once. The next STATUS, at most 30 s later, confirms it. A modem that refuses the new settings raises `radio_down` within about a minute.
- A production host cannot start the dashboard alone, for a demo, without a modem path. Use the development server for that.
- A modem that keeps re-enumerating is reopened every `radio_down_after_s` plus 10 s, which is harmless.

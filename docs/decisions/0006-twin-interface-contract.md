# 0006 — Digital-twin interface contract

Date: 2026-10-03 · Status: Accepted; amendment proposed by ADRs 0112 and 0113: `GET /state` also reports the sources each tag relays and whether it is covered (spec 11.9)

## Context

Spec 11.4 says the station must not be able to tell the twin from real hardware, and that tests, `rib-cli` and humans can inject events. The simulator, the station and `rib-cli` are built in parallel, so they need one shared contract.

## Decision

### Launch and discovery

`sim twin <scenario.toml> [--speed 20] [--control 127.0.0.1:0] [--seed N] [--tx-late-tolerance-ms MS]`

On stdout the twin prints JSON lines. Consumers ignore unknown `event` values.

```json
{"event":"receiver","kind":"station","id":15728641,"pty":"/dev/ttys004"}
{"event":"receiver","kind":"rib","id":15794177,"pty":"/dev/ttys005"}
{"event":"ready","control":"http://127.0.0.1:53123","speed":20.0,"key":"000102030405060708090a0b0c0d0e0f"}
```

- There is one `receiver` line per `[[station]]` and `[[rib]]` in the scenario. `ready` comes last.
- Later lines are optional log events, for example `{"event":"tx",...}`.

### Modem emulation (spec 8, byte-exact)

- Each pseudo-terminal speaks the spec 8 protocol. HELLO is written at startup.
- Hosts send CONFIG and PING right after opening the port and do not wait for HELLO.
- The **modem clock** counts µs since that modem's boot, so it runs `speed` times faster than the wall clock. Until a `modem … reboot`, it is simulation time since twin start (ADR 0110).
- `TX` with `tx_at_us = 0` transmits at once. A `tx_at_us` more than `--tx-late-tolerance-ms` (simulation ms, default 0) in the past gets `TX_REJECTED` reason 2.
- The 10% rolling-hour cap uses `beacon_core::duty` and rejects with reason 1.
- `TX_DONE` is sent at TX end.
- `RX.rx_done_us` is the end of the frame at that receiver, on that modem's clock. RSSI and SNR come from the channel model, ×10.
- A transmitting receiver hears nothing (half-duplex).

### Identities and key

- Riders are numbered `1..=count` and **tag ID = rider number** (0x000001 …). Station and RIB IDs come from the scenario. (Amended 2026-10-06 by ADR 0015: tag IDs may come from the scenario, `riders.first_id` or `riders.ids`. Rider numbers still address riders, and `/state` reports both, plus `visitor`. Tag ID = rider number remains the default.)
- Scenario `[keys] community_key = "<32 hex>"` sets the key. The default is the test-vector key `000102030405060708090a0b0c0d0e0f`, for development only.

### Control interface

The same command grammar works on stdin and over HTTP/1.1 at the `control` address.

- `POST /cmd` with a one-line body, answered by `{"ok":true}` or HTTP 400 with `{"ok":false,"error":"…"}`. Commands:
  - `sos <rider>`
  - `crash <rider>`
  - `wind_drop`
  - `kill <rider>`
  - `submerge <rider> <secs>`
  - `press <rider> short|hold3|hold10`
  - `pause`, `resume`
  - `modem <receiver id> reboot|deaf <secs>|hang <secs>|garble <p>` (ADR 0110, spec 11.8)
- `GET /state` returns the world state:
  `{"t_ms", "tags":[{"rider","id","visitor","lat","lon","state","seq","alive","submerged","flags":{…},"seen_level"}], "ribs":[{"id","lat","lon","heading_deg","speed_mps","target"}]}`. (`visitor` added by ADR 0015.)
  - `seen_level` is the highest SEEN level the tag accepted in its current emergency.
- `GET /rib/<id>` returns that RIB's own GNSS: `{"lat","lon","heading_deg","speed_mps"}`.
- `POST /rib/<id>/steer` takes `{"lat","lon","speed_mps"}` or `{"stop":true}`. This is the helm.

### RIBs

- A `[[rib]]` with `behaviour = "dispatch_on_alert"` runs an in-process autopilot. It decodes only the frames its own virtual modem receives, steers to the latest SOS or ALERT position at `speed_mps`, and answers with SEEN level 2 in the mobile slot (`rx_done` + 900 ms ± 50 ms).
- `behaviour = "external"` leaves the RIB to `rib-cli`.
- `rib-cli --pty <path> --control <url> --id <rib id> [--auto] [--seq-file F]`:
  - decodes with `beacon-core`;
  - prints bearing and distance from its own position (`GET /rib/<id>`) to each active SOS or ALERT;
  - on a keypress (or automatically with `--auto`), sends SEEN level 2 through its modem and steers through `/steer`.
  - There is **no IP link to the station**. The control port stands in for the boat's GNSS and helm, not for a network.

### Station side

- `BEACON_MODEM=<pty or /dev/ttyACM0>` selects the port.
- `BEACON_TIME_SCALE=<speed>` scales the station's rule clock, so a 120 s lost-contact timer means 120 simulated seconds.
- SEEN scheduling uses the modem clock (`rx_done_us` + 400 ms) and is unaffected by the time scale.

## Consequences

- The station, `rib-cli` and the e2e tests depend only on this contract and spec 8, never on simulator internals.
- At 20× speed, the 400 ms shore slot is 20 ms of wall time. Late SEENs show up as `TX_REJECTED` reason 2, and `--tx-late-tolerance-ms` exists for slow CI machines.

## History

- 2026-10-12, ADR 0110: modem fault commands; each modem's clock restarts at its own reboot.

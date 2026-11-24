## 3. System architecture

Rider tags broadcast over LoRa; a dumb radio modem hands raw frames to the station host, which decodes, tracks, alerts and answers. The future RIB receiver is the same modem talking to a phone instead of the station.

```mermaid
flowchart LR
  T[Rider tags] -- LoRa --> M[Radio modem]
  M -- USB serial --> S[Station host]
  S -- SEEN --> M
  S -- its own Wi-Fi --> P[Phones and tablets]
  T -- LoRa --> R["RIB receiver (later):<br/>modem and phone app"]
  SIM["Simulator: virtual tags,<br/>channel and modems"] -. same serial protocol .-> S
```

Every receiver decodes tag frames on its own, so the RIB never depends on the shore or on internet. In tests, the simulator stands in for tags, RF and modem behind the same serial protocol.

| Component | Hardware | Software | Role |
| --- | --- | --- | --- |
| Rider tag | RAK4631 + RAK12501 GNSS + RAK1904 accelerometer + buzzer + button + LiPo, on helmet or vest; RAK15001 log flash, BLE antenna and sealed charge-and-data connector, idle in v0 (section 18) | `fw-tag` (Rust, Embassy) | Broadcasts BEACON/SOS, runs the event state machine, receives SEEN |
| Radio modem | RAK4631 on a base board, USB to host, outdoor antenna; later a rev B board, or a tag converted by a USB update (ADR 0121) | `fw-modem` (Rust, Embassy) | Dumb transceiver: forwards raw frames with RSSI/SNR, transmits frames on request, enforces duty cycle. Never holds the key |
| Station host | A laptop, or any NixOS host via `nixosModules.station`, in M1–M7; a Raspberry Pi on Nerves from M8 (ADR 0069) | `station` (Elixir, Phoenix LiveView, SQLite) | Decodes, tracks, applies station-side rules, raises alerts, drives the alarm, serves the dashboard, sends SEEN |
| Simulator / digital twin | Development machine | `sim` (Rust) | Virtual tags running the real `core`, channel model, virtual modems on pseudo-terminals, batch metrics |
| RIB receiver (later) | Same modem hardware + BLE, antenna on the console | `fw-modem` + BLE transport; phone app using `core` via UniFFI | Mobile listener and responder, independent of shore and internet |

**Data flow:** tag → RF → modem → USB serial (section 8) → `Station.Radio` → codec → tracker → rules → alerts → UI and alarm → SEEN frame → modem → RF → tag.

**Operating modes**

- **Offline (v0 default):** the station runs its own Wi-Fi access point; phones and tablets open the dashboard locally.
- **Hybrid (post-v0):** the station also pushes its append-only event log to a cloud endpoint whenever any uplink exists, queueing while offline.
- **Cloud (post-v0):** several stations feed one backend for remote viewers and push notifications. The cloud is a mirror, never a dependency.

**Growth (section 20):** community, school and weather features use a second data path. Tags log at full rate and upload on shore over USB or BLE, and the LoRa channel stays for safety (ADR 0050).

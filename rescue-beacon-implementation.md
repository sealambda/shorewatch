# Wind-Sports Rescue Beacon — Implementation Spec v0

Oct 3, 2026 · @Giorgio Azzinnaro

## 1. How to use this spec (for Claude Code)

This spec defines v0 of the system. Implement it milestone by milestone (section 17), keeping everything testable without hardware until M6.

- **Order.** Work in milestone order. Each milestone ends with green tests and a one-line demo command recorded in the README.
- **Source of truth.** At M0, split this spec into `docs/spec/*.md` in the repo. From then on the repo copy is authoritative. Change the spec first, then the code, and record each decision as a short ADR in `docs/decisions/NNNN-title.md`.
- **Frozen bytes.** Any change to an over-the-air or modem format bumps its version field and regenerates the test vectors.
- **\[HW\] tasks** need physical hardware. Write the code plus a step-by-step procedure in `docs/procedures/`, then stop and ask Giorgio to run it and paste the output. Never mark a \[HW\] task as passed yourself.
- **Parameters, not decisions.** Values marked *initial guess* go in config, never hard-coded. They get tuned in M4 and M8.
- **Offline by design.** No cloud services, no runtime internet dependencies, no CDN assets. The station must work with the network cable unplugged.
- **Determinism.** `core` takes clock, RNG and I/O through traits, holds no global state, and never panics on firmware paths (return `Result`).
- **Dependencies.** Pin versions. If a crate's API differs from what this spec assumes, follow the crate and note it in an ADR.
- **Hardware facts.** Take pins, TCXO voltage and RF-switch details from RAK's documentation and existing open-source board definitions (for example Meshtastic's RAK4631 variant and RadioLib examples). Cite the source in a code comment.
- **Ask, don't guess,** for station sites, rider data, naming and licensing (section 19).

## 2. Project overview

A low-cost LoRa system that shows a spot's rescuers where every wing-foil and kite rider is, and raises an alarm when one needs help, with no dependency on internet or cellular coverage.

Riders on lakes and coasts are hard to see. Typical incidents are the wind shutting off and leaving riders stranded, gear failure, and injury after a crash at speed. PLBs and satellite messengers are expensive and alert distant services or contacts, not the people with a boat 500 m away.

**v0 goals**

1. A tag on the rider broadcasts GNSS position and state every 5–30 s.
2. A shore station receives, tracks, detects events, sounds an alarm and shows a live map over its own Wi-Fi.
3. Alerts come from an SOS button and from automatic rules (stopped too long, impact, lost contact).
4. The operator's acknowledgement reaches the rider's tag ("seen", "help coming").
5. Everything is verified in simulation before hardware.

**Non-goals for v0:** a certified distress device; cloud or multi-site operation; the RIB receiver hardware and phone app (but v0 must stay compatible, section 15); a custom PCB; per-device key management; tags relaying for each other.

**Principles**

- **Broadcast and stateless.** Tags only broadcast. Any receiver with the community key decodes every frame. There are no joins and no sessions.
- **Local-first.** The station is the source of truth on site. Internet is optional and only used for later sync.
- **One core everywhere.** The same Rust `core` crate (codec, crypto, state machine, scheduler) runs in the tag firmware, the simulator, the station via a NIF, and later the RIB app.
- **Simulation-first.** Every feature lands with a simulated test. Hardware tests cover only what simulation cannot answer: a submerged antenna and real-world range.

## 3. System architecture

Rider tags broadcast over LoRa; a dumb radio modem hands raw frames to the station host, which decodes, tracks, alerts and answers. The future RIB receiver is the same modem talking to a phone instead of the station.

&#91;embedded content: system architecture · tags, shore station, future RIB, simulator\]

Every receiver decodes tag frames on its own, so the RIB never depends on the shore or on internet. In tests, the simulator stands in for tags, RF and modem behind the same serial protocol.

| Component | Hardware | Software | Role |
| --- | --- | --- | --- |
| Rider tag | RAK4631 + RAK12500 GNSS + RAK1904 accelerometer + buzzer + button + LiPo, on helmet or vest | `fw-tag` (Rust, Embassy) | Broadcasts BEACON/SOS, runs the event state machine, receives SEEN |
| Radio modem | RAK4631 on a base board, USB to host, outdoor antenna | `fw-modem` (Rust, Embassy) | Dumb transceiver: forwards raw frames with RSSI/SNR, transmits frames on request, enforces duty cycle. Never holds the key |
| Station host | Laptop in M1–M7, Raspberry Pi on Nerves from M8 | `station` (Elixir, Phoenix LiveView, SQLite) | Decodes, tracks, applies station-side rules, raises alerts, drives the alarm, serves the dashboard, sends SEEN |
| Simulator / digital twin | Development machine | `sim` (Rust) | Virtual tags running the real `core`, channel model, virtual modems on pseudo-terminals, batch metrics |
| RIB receiver (later) | Same modem hardware + BLE, antenna on the console | `fw-modem` + BLE transport; phone app using `core` via UniFFI | Mobile listener and responder, independent of shore and internet |

**Data flow:** tag → RF → modem → USB serial (section 8) → `Station.Radio` → codec → tracker → rules → alerts → UI and alarm → SEEN frame → modem → RF → tag.

**Operating modes**

- **Offline (v0 default):** the station runs its own Wi-Fi access point; phones and tablets open the dashboard locally.
- **Hybrid (post-v0):** the station also pushes its append-only event log to a cloud endpoint whenever any uplink exists, queueing while offline.
- **Cloud (post-v0):** several stations feed one backend for remote viewers and push notifications. The cloud is a mirror, never a dependency.

## 4. Repository layout and toolchains

One monorepo with a host Rust workspace, two firmware crates built for their own target, the Elixir station, and Python analysis tools. The codename `beacon` is a placeholder.

```
beacon/
├── CLAUDE.md                 working conventions (section 1)
├── README.md                 quickstart + one demo command per milestone
├── justfile                  ci, test, twin, fw-flash, …
├── docs/
│   ├── spec/                 this spec, split per section (source of truth)
│   ├── decisions/            ADRs
│   └── procedures/           [HW] test procedures
├── spec/test-vectors/        JSON vectors shared by Rust and Elixir
├── rust/
│   ├── Cargo.toml            host workspace: core, sim, tools
│   ├── core/                 no_std, no alloc: codec, crypto, state machine, scheduler
│   ├── sim/                  simulator, digital twin, HIL bridge, replay
│   ├── tools/                provisioning CLI, test-vector generator, rib-cli
│   ├── fw-tag/               Embassy firmware (own target, not in host workspace)
│   └── fw-modem/             Embassy firmware (own target, not in host workspace)
├── station/                  Phoenix app; native/beacon_nif = Rustler wrapper of core
├── station_fw/               Nerves firmware wrapping station (M8)
├── analysis/                 Python: coverage pipeline, replay labelling, plots
└── scenarios/                TOML scenarios, GeoJSON spot files, sample tracks, map extracts
```

| Area | Toolchain | Notes |
| --- | --- | --- |
| Rust host | Current stable, pinned in `rust-toolchain.toml` | `cargo test`, clippy, proptest |
| Firmware | Same toolchain + `thumbv7em-none-eabihf`, probe-rs, defmt | Firmware crates carry their own `.cargo/config.toml` and `memory.x` |
| Station | Current stable Elixir/OTP pinned in `.tool-versions`, Phoenix + LiveView, Rustler | No CDN: JS and map assets bundled with esbuild |
| Analysis | Python 3.12, managed with `uv` | numpy, rasterio, plotly; GDAL via Docker if needed |
| Coverage tools | Docker image | Signal-Server or the Python fallback (section 12) |
| Nerves | Added in M8 | Poncho layout: `station_fw` depends on `station` |

## 5. Radio parameters and regulatory limits

All devices use one fixed LoRa channel at 869.525 MHz, SF7/BW125, inside the EU 869.40–869.65 MHz sub-band, which allows 500 mW ERP at a 10% duty cycle and applies identically in Italy and Switzerland. Every value below is configurable; SF and interval are confirmed by the M2 sweep.

| Parameter | Default | Notes |
| --- | --- | --- |
| Centre frequency | 869.525 MHz | The whole channel must stay within 869.400–869.650 MHz |
| Bandwidth | 125 kHz |  |
| Spreading factor | 7 | Sweep 7–9 in M2 |
| Coding rate | 4/5 |  |
| Preamble | 8 symbols |  |
| Header / CRC | Explicit header, CRC on |  |
| Sync word | Private, 0x12 (SX126x register value 0x1424) | Differs from LoRaWAN (0x34) and Meshtastic (0x2B) |
| Tag TX power | 22 dBm conducted | ERP = P + antenna gain − cable loss − 2.15 dB must stay ≤ 27 dBm (500 mW) |
| Station TX power | 14 dBm | Used only for SEEN |
| Duty cycle | ≤ 10% per transmitter over a rolling hour | Enforced in the tag scheduler and in modem firmware |
| Airtime, 25-byte frame | ≈ 61.7 ms | Semtech formula; validate against Semtech's LoRa calculator |
| Airtime, 19-byte SEEN | ≈ 51.5 ms | Same formula |

The sub-band is shared with Meshtastic's EU default channel. Different sync words mean neither side decodes the other, but their frames still collide, so the simulator models background traffic as a configurable Poisson rate (default 0).

The airtime formula, used in `core::airtime` and in tests:

```latex
T = (n_{pre} + 4.25)\,T_{sym} + \left(8 + \max\left(\left\lceil \frac{8PL - 4SF + 28 + 16\,CRC - 20\,IH}{4(SF - 2DE)} \right\rceil (CR + 4),\ 0\right)\right) T_{sym}, \quad T_{sym} = \frac{2^{SF}}{BW}
```

PL = payload bytes, IH = 1 for implicit header, DE = 1 when low-data-rate optimisation is on (symbol time above 16 ms), CR = 1 for 4/5.

## 6. Over-the-air protocol v0

Every frame is a 7-byte cleartext header, an AES-128-CTR encrypted body and a 4-byte CMAC tag: 25 bytes for BEACON and SOS, 19 bytes for SEEN. All integers are little-endian.

### 6.1 Header (7 bytes, cleartext, authenticated)

| Offset | Size | Field | Encoding |
| --- | --- | --- | --- |
| 0 | 1 | `ver_type` | High nibble = protocol version (0 for this spec); low nibble = message type |
| 1 | 3 | `src_id` | u24 sender ID; 0x000000 and 0xFFFFFF reserved |
| 4 | 3 | `seq` | u24 per-sender counter, strictly increasing, never reused under one key |

| Type | Name | Sent by | Body |
| --- | --- | --- | --- |
| 0x1 | BEACON | Tag | Position body, 14 bytes |
| 0x2 | SOS | Tag | Position body, 14 bytes |
| 0x3 | SEEN | Station or mobile responder | SEEN body, 8 bytes |
| 0x4 | RELAY | Reserved for mobile responders (section 15) | To be specified |
| 0x5–0xF | Reserved |  | Receivers drop unknown types |

**ID ranges:** tags 0x000001–0x0FFFFF; shore stations 0xF00000–0xF0FFFF; mobile responders 0xF10000–0xF1FFFF. The provisioning tool allocates IDs from a per-deployment registry file.

### 6.2 Position body (BEACON and SOS, 14 bytes)

| Offset | Size | Field | Encoding |
| --- | --- | --- | --- |
| 0 | 3 | `lat` | i24 = round(lat × 2^23 / 90), clamped; ≈ 1.2 m resolution |
| 3 | 3 | `lon` | i24 = round(lon × 2^23 / 180), clamped; ≈ 1.7 m at 46°N |
| 6 | 1 | `speed` | u8, 0.1 m/s units, saturates at 255 (25.5 m/s ≈ 50 kn) |
| 7 | 1 | `course` | u8, degrees × 256 / 360 |
| 8 | 1 | `state` | u8 enum from section 7 |
| 9 | 1 | `flags` | bit0 fix\_valid, bit1 low\_battery, bit2 impact\_detected, bit3 seen\_received, bit4 responder\_coming, bit5 test\_mode, bits 6–7 zero |
| 10 | 1 | `battery` | u8 percent 0–100; 255 = unknown |
| 11 | 1 | `fix_age` | u8 seconds since last valid fix, saturating |
| 12 | 1 | `h_acc` | u8 metres of estimated horizontal accuracy, saturating |
| 13 | 1 | `state_age` | u8 time in current state in 10 s units, saturating (≈ 42 min) |

Without a current fix, the tag still transmits its last known position with `fix_valid` = 0 and a growing `fix_age`. A submerged rider must keep sending whatever gets through.

### 6.3 SEEN body (8 bytes)

| Offset | Size | Field | Encoding |
| --- | --- | --- | --- |
| 0 | 3 | `target_id` | u24 tag being acknowledged |
| 3 | 3 | `target_seq` | u24 seq of the frame being answered |
| 6 | 1 | `level` | 1 = received (automatic), 2 = responder coming (operator), 3 = resolved by operator |
| 7 | 1 | `responder_kind` | 1 = shore station, 2 = mobile responder, 3 = rider tag (reserved) |

### 6.4 Crypto

- **Key.** One AES-128 community key K per deployment, provisioned on every tag, station and future RIB app. Modems never hold it.
- **Derived keys.** K\_enc = AES-ECB(K, 0x01 ‖ 0x00×15); K\_mic = AES-ECB(K, 0x02 ‖ 0x00×15).
- **Encryption.** AES-128-CTR with K\_enc. Counter block = 0x01 ‖ `ver_type` ‖ `src_id` (3) ‖ `seq` (3) ‖ 0x00×7 ‖ block index (1 byte, starting at 1).
- **Integrity.** MIC = first 4 bytes of AES-CMAC(K\_mic, header ‖ ciphertext). Receivers verify before decrypting and drop failures, counting them as foreign or corrupt.
- **Libraries.** Rust: RustCrypto `aes`, `ctr`, `cmac` (no\_std). Elixir fallback: `:crypto` (`aes_128_ctr`, CMAC via `:crypto.mac/4`).

### 6.5 Sequence numbers and replay

- **Persistence.** Each sender stores `seq_reserved` in flash (or SQLite for the station). On boot it sets `seq = seq_reserved`, then writes `seq_reserved += 1024` before the first transmission, and again whenever `seq` reaches it.
- **Wrap.** At 2^24 the sender stops transmitting and logs an error requiring re-provisioning. At one frame per 5 s that is about 2.6 years of continuous use.
- **Receivers** keep, per `src_id`, the highest seq seen plus a 64-entry bitmap. Accept a higher seq (forward jumps up to 2^20) or an unseen seq up to 64 behind; drop duplicates but record their RSSI. Station state survives restarts via SQLite.

### 6.6 Test vectors

`tools/vecgen` writes `spec/test-vectors/v0.json` with key, input fields and expected frame hex. Minimum cases: normal BEACON; BEACON without fix; SOS; SEEN levels 1, 2 and 3; latitude and longitude at 0, ±90 and ±180; speed and age saturation; a frame with a bad MIC. Both `core` and the station codec must pass all of them in CI.

**Known limitation:** a shared key lets anyone holding a provisioned device forge frames. Accepted for v0; v1 adds per-device keys with a station-side key table.

## 7. Tag behaviour

The tag escalates from riding to stopped to a local pre-alert the rider can cancel, and only then to an ALERT broadcast; SOS is one 3-second press away from any state. The state machine lives in `core::state` and is pure: inputs plus time in, state and actions out.

### 7.1 States

| Value | State | Meaning | Beacon interval |
| --- | --- | --- | --- |
| 0 | IDLE | Powered, not yet riding, or inside a launch zone | 30 s |
| 1 | RIDING | Speed ≥ v\_ride sustained | 10 s |
| 2 | STOPPED | Speed < v\_stop sustained, outside launch zones | 10 s |
| 3 | PRE\_ALERT | Stopped too long; buzzer warns the rider, who can cancel | 10 s |
| 4 | ALERT | Pre-alert not cancelled, or impact followed by stillness | 5 s |
| 5 | SOS | Manual SOS | 5 s |

Low battery is a flag, not a state. Below 5% battery every interval becomes at least 60 s, except SOS, which drops only to 10 s.

### 7.2 Transitions

| From | Trigger | To | Action |
| --- | --- | --- | --- |
| Any | Button held ≥ 3 s | SOS | SOS buzz; transmit immediately |
| SOS | Button held ≥ 10 s | RIDING or STOPPED by current speed | Cancel buzz; transmit BEACON immediately |
| SOS, ALERT | SEEN level 3 received | RIDING or STOPPED by current speed | Resolved chirp |
| IDLE, STOPPED | Speed ≥ v\_ride for t\_ride\_confirm | RIDING |  |
| RIDING | Speed < v\_stop for t\_stop\_confirm | STOPPED | Start stop timer |
| STOPPED | Stop timer ≥ T\_prealert | PRE\_ALERT | Pre-alert buzz every 5 s |
| PRE\_ALERT | Short press | STOPPED | Reset stop timer; confirmation chirp |
| PRE\_ALERT | Speed ≥ v\_ride for t\_ride\_confirm | RIDING |  |
| PRE\_ALERT | Time in state ≥ T\_cancel | ALERT | Transmit immediately; open RX windows |
| RIDING, STOPPED | Impact ≥ G\_impact, then speed < v\_stop within t\_impact\_window | PRE\_ALERT with T\_cancel\_impact | Set impact\_detected until next RIDING |
| ALERT | Short press | STOPPED | Rider reports OK; transmit immediately |
| ALERT | Speed ≥ v\_ride for 60 s | RIDING | Auto-cleared; station logs "cleared by motion" |
| STOPPED, PRE\_ALERT | Inside a launch zone with speed < v\_stop | IDLE | Session ends quietly on the beach |

IDLE never escalates on its own. Hard landings at speed do not trigger: speed stays above v\_stop, so no transition follows the impact.

### 7.3 Parameters per sport profile (initial guesses, tuned in M4)

| Parameter | Wing | Kite | Meaning |
| --- | --- | --- | --- |
| v\_ride | 3.0 m/s | 3.0 m/s | ≈ 5.8 kn |
| v\_stop | 1.0 m/s | 1.0 m/s | ≈ 1.9 kn |
| t\_ride\_confirm | 10 s | 10 s |  |
| t\_stop\_confirm | 20 s | 20 s |  |
| T\_prealert | 300 s | 480 s | Kite relaunches take longer |
| T\_cancel | 60 s | 60 s |  |
| T\_cancel\_impact | 30 s | 30 s |  |
| G\_impact | 6 g | 8 g | LIS3DH high-g interrupt threshold |
| t\_impact\_window | 10 s | 10 s |  |

### 7.4 Speed and fix handling

- Use u-blox NAV-PVT ground speed at 1 Hz, median of the last 5 samples.
- Ignore samples with speed accuracy worse than 1 m/s.
- No valid fix for more than 30 s while not IDLE counts as stopped: riding riders have sky view, submerged ones do not.
- **Launch zones** are circles (lat, lon, radius) provisioned per deployment, so a rider walking up the beach does not raise alerts.

### 7.5 Button and buzzer

- **Button:** short press < 1 s = cancel or OK; hold 3 s = SOS; hold 10 s while in SOS = cancel SOS.
- **Buzzer patterns** (initial, to be validated for audibility in wind):
  - Pre-alert: 3 short beeps every 5 s.
  - SOS sent: 1 long beep.
  - SEEN level 1: 2 short beeps.
  - SEEN level 2: 4 short beeps.
  - Cancel or resolved: 1 short chirp.
  - Low battery: 1 short beep every 60 s.

### 7.6 Transmit scheduling and RX windows

- Interval by state (7.1) with uniform jitter of ±10% to avoid synchronised collisions.
- Transmit immediately on entering ALERT or SOS and on every cancel.
- The scheduler enforces the duty-cycle ledger (360 s of airtime per rolling hour). In normal operation tags stay below 1.5%.
- **RX window:** after every transmission in ALERT or SOS, the tag listens from TX end + 200 ms to TX end + 1500 ms.
- **Responder slots:** the shore station transmits SEEN at its RX timestamp + 400 ms, mobile responders at + 900 ms, each with ±50 ms jitter, so both fit in one window without colliding.
- On receiving SEEN, the tag sets `seen_received` (level ≥ 1) or `responder_coming` (level 2) in its following frames, which tells the station the loop is closed. It keeps transmitting at the SOS or ALERT rate so rescuers keep getting positions.
- GNSS runs continuously at 1 Hz during a session; power-save modes come after M6 measurements.

## 8. Radio modem serial protocol

The modem and its host exchange COBS-framed binary messages over USB CDC-ACM. The same framing runs over a pseudo-terminal in the digital twin and, later, over a BLE serial service on the RIB, so the station cannot tell real hardware from simulation.

**Framing.** Each frame is `msg_type (u8) ‖ payload ‖ crc16 (LE)`, CRC-16/CCITT-FALSE over type and payload, COBS-encoded, terminated by 0x00. Integers are little-endian. The modem clock is a u64 microsecond counter since boot.

**Host → modem**

| Type | Name | Payload |
| --- | --- | --- |
| 0x01 | CONFIG | freq\_hz u32, sf u8, bw\_khz u16, cr u8 (5–8 = 4/5–4/8), preamble u16, sync\_word u8, tx\_power\_dbm i8 |
| 0x02 | TX | tx\_at\_us u64 (modem clock; 0 = as soon as possible), len u8, frame bytes |
| 0x03 | PING | token u32 |
| 0x04 | GET\_STATUS | (empty) |

**Modem → host**

| Type | Name | Payload |
| --- | --- | --- |
| 0x81 | RX | rx\_done\_us u64, rssi\_dbm\_x10 i16, snr\_db\_x10 i16, len u8, frame bytes |
| 0x82 | TX\_DONE | tx\_end\_us u64, airtime\_us u32 |
| 0x83 | TX\_REJECTED | reason u8: 1 duty cycle, 2 too late, 3 busy, 4 bad config |
| 0x84 | PONG | token u32, modem\_now\_us u64 |
| 0x85 | STATUS | fw\_version u32, uptime\_s u32, duty\_used\_ms\_last\_hour u32, rx\_count u32, crc\_error\_count u32, then the current CONFIG fields |
| 0x86 | LOG | level u8, UTF-8 text |
| 0x87 | HELLO | protocol\_version u8, fw\_version u32, radio\_chip u8; sent at boot |

**Behaviour**

- The modem receives continuously except while transmitting. It forwards every frame with a valid LoRa CRC and never decrypts.
- `rx_done_us` timestamps the end of reception. The host maps modem time to host time with PING/PONG every 10 s.
- `TX` with `tx_at_us` lets the host schedule SEEN precisely at `rx_done_us` + slot delay. If that moment has already passed, the modem replies TX\_REJECTED reason 2.
- The modem keeps its own rolling one-hour airtime ledger and rejects any TX that would exceed 10%. The host may lower the cap, never raise it.
- On HELLO the host re-sends CONFIG. A hardware watchdog reboots the modem if the radio stops responding.

## 9. Core crate

`core` holds all logic shared by tag, modem, simulator, station and the future RIB app. It is `#![no_std]`, allocation-free and deterministic, with an optional `std` feature (serde, extra helpers) for host crates.

**Constraints**

- No panics outside tests: deny `unwrap_used`, `expect_used`, `panic` in clippy; warn on `indexing_slicing`.
- Time, randomness, storage and radio arrive through traits, never globals.
- Encoders write into caller-provided fixed buffers; decoders borrow from input slices.

| Module | Responsibility |
| --- | --- |
| `frame` | Header, message types, encode/decode of BEACON, SOS, SEEN |
| `crypto` | Key derivation, AES-CTR, CMAC tag (RustCrypto crates) |
| `geo` | i24 lat/lon codec, distance and bearing, point-in-circle for launch zones |
| `airtime` | Semtech airtime formula (section 5) |
| `duty` | Rolling one-hour airtime ledger, shared by tag scheduler and modem |
| `sched` | Next TX time per state, jitter from injected RNG, RX window timing, responder slots |
| `state` | Tag state machine (section 7) as a pure step function |
| `params` | Sport profiles and runtime config |
| `ubx` | Minimal u-blox UBX parser (NAV-PVT) and the legacy M8 configuration messages (CFG-PRT, CFG-MSG, CFG-RATE) |
| `modem_proto` | COBS framing, CRC, modem message encode/decode (section 8) |
| `replay` | Per-sender seq window used by receivers (section 6.5) |
| `tag` | `TagApp`: the tag's whole application as events in, actions out |

**`TagApp` is the key API.** It must be a synchronous, pure event → actions function so the simulator can run hundreds of tags without one async runtime each:

```rust
pub enum Event { Tick, Fix(Fix), NoFix, Impact { g: u8 }, Button(Press), Rx(RxFrame), TxDone { end: Instant } }
pub enum Action { Transmit { frame: FrameBuf, at: Instant }, OpenRx { from: Instant, until: Instant }, Buzz(Pattern), Persist(SeqReserve) }

impl TagApp {
    pub fn new(cfg: TagConfig, keys: Keys, seq: u32) -> Self;
    pub fn handle(&mut self, now: Instant, ev: Event, rng: &mut impl RngCore, out: &mut ActionBuf) -> Result<(), CoreError>;
    pub fn state(&self) -> State;
}
```

The firmware's main loop maps hardware events to `Event` and executes each `Action`; the simulator does the same against modelled hardware. Hardware traits for firmware (`Radio`, `Gnss`, `Imu`, `Buzzer`, `Button`, `Storage`, `Clock`) live in the firmware crates, not in `core`, using async fn in traits. Signatures above are a sketch: adjust names freely, keep the shape.

## 10. Firmware (tag and modem)

Both binaries target the RAK4631 (nRF52840 + SX1262) with Embassy, lora-phy for the radio, defmt logging, and probe-rs flashing over SWD. The factory UF2 bootloader is overwritten; document how to restore it. No SoftDevice and no BLE in v0.

**Board facts to verify** (from RAK documentation and the Meshtastic RAK4631 variant; cite sources in comments): SX1262 SPI pins, NSS, BUSY, DIO1, NRESET; RF switch control (DIO2) and antenna-switch power enable; TCXO voltage on DIO3; I2C pins per WisBlock slot; the switched 3V3\_S peripheral rail enable; RAK12500 interface, reset and enable pins; RAK1904 interrupt pin; RAK18001 buzzer pin; battery voltage divider ratio.

### 10.1 `fw-tag`

| Task | Responsibility |
| --- | --- |
| `gnss` | Configure ZOE-M8Q for UBX NAV-PVT at 1 Hz; feed `Event::Fix` / `NoFix` |
| `imu` | Configure LIS3DH high-g interrupt at G\_impact; wake on INT; feed `Event::Impact` |
| `button` | Debounce; classify short, 3 s and 10 s holds; feed `Event::Button` |
| `app` | Owns `TagApp`; executes actions |
| `radio` | Transmit frames; open RX windows; feed `Event::Rx` and `Event::TxDone` |
| `buzzer` | Play patterns |
| `battery` | SAADC battery reading every 60 s; percent via a LiPo discharge curve |
| `storage` | `seq_reserved` and config in internal flash (`sequential-storage` crate) |
| `usb` | Provisioning console (below), active only when USB is connected |

**Provisioning console** over USB CDC, line-based: `id <hex>`, `key <32 hex>`, `profile wing|kite`, `zone add <lat> <lon> <radius_m>`, `zone clear`, `test on|off`, `show`. `tools/beacon-provision` wraps it and reads IDs from the deployment registry. The key sits in plain internal flash in v0 (noted in section 19).

**Test mode** beacons every 2 s with `test_mode` set, for field surveys (3% duty cycle).

**Power targets** to verify in M6: average session current ≤ 40 mA with GNSS continuous, so ≥ 12 h on a 1000 mAh LiPo. A hard power switch handles off.

### 10.2 `fw-modem`

USB CDC with the protocol from section 8; continuous RX; scheduled TX against the modem clock; duty-cycle ledger from `core::duty`; status LED for RX/TX; watchdog. It does not decode application frames.

## 11. Simulator and digital twin

`sim` runs the real `core::TagApp` for every virtual tag against a modelled radio channel, in two modes: batch Monte Carlo for metrics, and a real-time twin that the real station software connects to as if it were hardware.

### 11.1 Channel model

- **Link budget:** RSSI = P\_tx + G\_tx + G\_rx − PL − cable loss − mount loss. Noise = −174 + 10·log10(BW) + NF, with NF = 6 dB, giving SNR.
- **Path loss models** (selectable per station):
  - `log_distance`: PL = 31.2 + 10·n·log10(d / 1 m) + Xσ, with n = 2.8 and σ = 6 dB as initial guesses (31.2 dB is free-space loss at 1 m, 868 MHz).
  - `two_ray`: flat-water two-ray ground reflection.
  - `raster`: bilinear sample of a coverage raster from section 12, plus Xσ.
- **Decode threshold** by SNR: SF7 −7.5 dB, SF8 −10, SF9 −12.5, SF10 −15, SF11 −17.5, SF12 −20.
- **Mount and water:** mount loss 3 dB while riding (initial guess). While a tag is submerged, the default is total loss (`submerged = "drop"`); a `partial` option adds a configurable loss. Field data replaces both in M8.
- **Collisions:** frames on the same frequency and SF that overlap in time collide. The strongest survives only if it is ≥ 6 dB (configurable) above the sum of the others; otherwise all are lost.
- **Half-duplex:** a transmitting receiver hears nothing.
- **Background traffic:** optional Poisson foreign frames with a given rate, airtime and RSSI distribution.
- **Timing:** discrete events at 1 ms resolution; every frame is an interval in time.

### 11.2 Scenarios

Scenarios are TOML files. Coordinates below are rough placeholders for upper Lake Como; Giorgio supplies real sites and launch zones.

```toml
name = "upper-como-30-riders-wind-drop"
seed = 42
duration_s = 7200

[spot]
origin = { lat = 46.15, lon = 9.35 }                       # placeholder
water_polygon = "scenarios/upper-como/water.geojson"
launch_zones = [{ lat = 46.152, lon = 9.330, radius_m = 120 }]  # placeholder
wind_from_deg = 200

[radio]
freq_hz = 869525000
sf = 7
bw_khz = 125
tag_tx_power_dbm = 22

[channel]
model = "log_distance"
n = 2.8
sigma_db = 6.0
mount_loss_db = 3.0
submerged = "drop"
capture_db = 6.0
background_rate_hz = 0.0

[[station]]
id = 0xF00001
pos = { lat = 46.16, lon = 9.33 }                           # placeholder
antenna_height_m = 12
antenna_gain_dbi = 3
cable_loss_db = 1.5
# coverage_raster = "analysis/out/site-a-h1.0.tif"

[[rib]]
id = 0xF10001
start = { lat = 46.152, lon = 9.330 }
speed_mps = 8
behaviour = "dispatch_on_alert"

[riders]
count = 30
profile_mix = { wing = 0.6, kite = 0.4 }
tracks = "synthetic"            # or a directory of GPX files

[[events]]
at_s = 1800
kind = "crash"
rider = 7
submerged_s = [5, 20]

[[events]]
at_s = 3600
kind = "wind_drop"
```

**Synthetic tracks** (every distribution configurable; initial guesses):

- Reaches at 60–110° to the wind; riding speed 7–10 m/s for wing, 8–13 m/s for kite.
- Gybes every 300–1200 m.
- Falls as a Poisson process, lasting 5–60 s; rests of 1–4 min on the board; kite relaunches of 2–6 min.
- `wind_drop`: speeds decay over 2–5 min, then riders drift downwind at 0.3–0.8 m/s.
- `crash`: speed to zero with random submersion intervals.
- `kill`: the tag goes silent, as with a dead battery.

### 11.3 Batch mode

`sim batch <scenario> --runs 200 --out results/` writes per-run JSON and a summary of:

- Packet delivery ratio per receiver, by distance bin.
- Collision rate and duty cycle per tag.
- Detection latency (event → first station decode) for SOS and ALERT, as p50/p95/p99.
- False alerts per rider-hour, split by rule.
- SEEN round-trip success rate and latency.
- Lost-contact false alarms.

`sim sweep` runs grids (riders 10–100, interval 5–30 s, SF 7–9) to CSV; `analysis/plots.py` draws capacity curves.

### 11.4 Real-time twin

- `sim twin <scenario> --speed 1.0` creates one pseudo-terminal per receiver (each station and each RIB) speaking the section 8 protocol, and prints their paths. The station opens one exactly as it would `/dev/ttyACM0`.
- A control interface on stdin or a local HTTP port injects events live: `sos 7`, `crash 3`, `wind_drop`, `kill 12`, `submerge 4 30`, `press 5 short`.
- `tools/rib-cli` attaches to the RIB's pseudo-terminal, decodes with `core`, prints bearing and distance from its own simulated position to each active SOS or ALERT, and sends SEEN level 2 on a keypress. It is the stand-in for the future phone app.

### 11.5 Hardware-in-the-loop bridge (M7)

`sim hil --modem /dev/ttyACM0 <scenario>` joins a real modem to the twin. Frames the real modem receives from a real tag enter the twin as one more tag. SEEN frames addressed to that tag go out through the real modem. One real tag and 30 virtual ones then share a single dashboard at the desk.

### 11.6 Validating the simulator

- Airtime matches the values in section 5.
- Collision and capture logic have unit tests.
- A pure-ALOHA sanity scenario (N tags, no fading, offered load G) gives throughput within ±5% of G·e^(−2G).

## 12. Coverage modelling pipeline

For each candidate station site, precompute a terrain-aware path-loss raster over the water. The simulator samples it, and it ranks sites before anything is mounted.

- **Elevation data:** Copernicus DEM GLO-30 (30 m, free) for the bounding box of the spot; swissALTI3D is optional where the area is Swiss. `analysis/coverage/fetch_dem.py` downloads and mosaics the tiles.
- **Propagation tool (decision rule):** try Signal-Server (Longley-Rice / ITM) in Docker first. If building it or converting the DEM proves fiddly, implement ITU-R P.526 Bullington knife-edge diffraction over DEM profiles in Python (numpy, rasterio). That is adequate for line of sight over a lake. Record the choice in an ADR.
- **Inputs:** site lat/lon, antenna height above ground, rider antenna height h\_rx ∈ {0.3, 1.0, 1.8} m (in water, vest, helmet while riding), 869.5 MHz, 30 m grid clipped to the water polygon.
- **Outputs:**
  - `analysis/out/<site>-h<h_rx>.tif`: float32 path loss in dB.
  - A PNG overlay and a KML for Google Earth.
  - A summary table: share of the riding area with predicted RSSI ≥ sensitivity + 15 dB margin, per site and height.
- **Simulator hookup:** `model = "raster"` with `coverage_raster` set (section 11.1).
- **First deliverable:** a comparison of 3–5 candidate sites on upper Lake Como, supplied by Giorgio.

## 13. Event-algorithm replay and tuning

Alert thresholds are tuned on real rides before any tag exists. The inputs are GPS tracks riders already record, plus phone sensor logs as a stand-in for the accelerometer.

- **Inputs:**
  - GPX and FIT exports from riders' watches and session apps.
  - Phone logs from Sensor Logger or phyphox (CSV with GPS and accelerometer at about 100 Hz), with the phone strapped to the vest.
  - Ask Giorgio for sample files before writing the phone importers, because formats vary by app version.
- **Labels:** one CSV per session with `start_iso, end_iso, label`, where label is one of riding, fall, rest, relaunch, incident, ashore. `analysis/label.py` plots speed and acceleration with Plotly and helps mark spans.
- **Replay:** `sim replay --tracks <dir> --labels <dir> --profile wing --params params.toml` feeds each session through the real `core` state machine. GNSS is resampled to 1 Hz; impact events come from the accelerometer log at G\_impact. The output lists every alert with its timestamp, matched against labels.
- **Metrics:** PRE\_ALERTs and ALERTs per rider-hour, missed incidents, detection delay.
- **Sweep:** a parameter grid producing a Pareto plot of false ALERTs per rider-hour against detection delay. The chosen defaults per profile go into an ADR.
- **Initial targets (Giorgio to confirm):** ALERT false alarms ≤ 1 per 20 rider-hours; incident detection ≤ T\_prealert + T\_cancel + 30 s. Pre-alerts that only the rider hears are cheap; alerts that reach the station are not.
- **No data yet?** Use the synthetic incident generator from section 11.2 (wind drop, crash with stillness) until real tracks arrive.

## 14. Station software

The station is an Elixir/Phoenix LiveView app that works fully offline. It reads the modem, tracks every tag, raises alerts, drives a physical alarm and serves the dashboard to phones and tablets over local Wi-Fi.

**Stack**

- Elixir, Phoenix + LiveView, Ecto + SQLite (`ecto_sqlite3`), `circuits_uart`.
- MapLibre GL JS with a local PMTiles basemap, bundled with esbuild. Nothing is fetched from a CDN.
- Rustler NIF `beacon_nif` wrapping `core` for frame decode/encode and modem framing. Fallback if cross-compiling the NIF for Nerves causes friction: a pure Elixir codec using `:crypto`. Either way it must pass the shared test vectors.
- No Ash: the appliance stays minimal.

### 14.1 Modules

| Module | Responsibility |
| --- | --- |
| `Station.Radio` | Owns the serial port (real device or twin pseudo-terminal), COBS framing, CONFIG on HELLO, PING/PONG clock sync; emits `{:rx, frame, meta}` |
| `Station.Codec` | Verify and decode frames; build SEEN frames (NIF) |
| `Station.Tracker` | Live per-tag state in ETS: last frame, 30-minute track ring buffer, link stats (RSSI, SNR, delivery ratio from seq gaps), replay window |
| `Station.Rules` | Station-side detection (14.2), run on every frame and on a 1 s tick |
| `Station.Alerts` | Alert lifecycle raised → acknowledged → responding → resolved; persistence; PubSub to the UI |
| `Station.Responder` | Builds SEEN with the station's `src_id` and persisted seq; schedules TX at `rx_done_us` + 400 ms |
| `Station.Alarm` | Behaviour with `Console` (dev) and `Gpio` (Nerves relay driving buzzer and strobe) implementations; pattern per level |
| `Station.Roster` | Maps tag IDs to rider names for the day; check-in and check-out |
| `Station.Config` | Spot config: water polygon, launch zones, boundary, thresholds |
| `StationWeb` | LiveView pages (14.4) |

### 14.2 Station-side rules

| Rule | Condition (initial guesses) | Level |
| --- | --- | --- |
| SOS | Frame type SOS | SOS |
| Tag alert | State = ALERT | ALERT |
| Tag pre-alert | State = PRE\_ALERT | WATCH |
| Lost contact | No frame for 120 s from a tag whose last state ≠ IDLE and whose last position is outside launch zones | WATCH at 120 s, ALERT at 300 s |
| Drifting | Over 5 min: mean speed 0.2–1.0 m/s, heading within ±30°, state ≠ RIDING | WATCH |
| Outside boundary | Outside the boundary polygon for 60 s | WATCH |
| Low battery | `low_battery` flag while on the water | INFO |
| Ashore | Inside a launch zone, speed < 1 m/s for 2 min | INFO; suppresses the rules above |

Levels in order: INFO < WATCH < ALERT < SOS. The physical alarm sounds on ALERT and SOS; WATCH is visual plus a soft chime in the browser.

### 14.3 Operator flow

1. An alert appears: its marker flashes, it jumps to the top of the roster, and the alarm sounds.
2. **Seen** silences the alarm and logs who acknowledged.
3. **Responding** sends SEEN level 2, so the rider hears "help coming".
4. **Resolved** sends SEEN level 3 and closes the alert.

Without operator action, the station automatically answers every SOS or ALERT frame with SEEN level 1. The modem's duty-cycle cap bounds this.

### 14.4 UI

- **Live map (default):** a marker per tag coloured by level, track tails, the station marker. Tapping a marker opens a drawer with rider name, state, time in state, battery, last seen, RSSI, and bearing and distance from the station.
- **Roster:** every tag sorted by level, then last seen.
- **Alerts:** open and recent alerts with their actions.
- **Setup:** device registry (ID ↔ rider name), spot config as GeoJSON upload, radio config, alarm test button.
- High-contrast theme readable in sunlight, usable on a phone. An optional 4–6 digit operator PIN gates actions; viewing is open on the local Wi-Fi.

### 14.5 Data model (SQLite)

| Table | Key fields |
| --- | --- |
| `devices` | id (u24), kind (tag / station / mobile), label, profile, last\_seq, seq\_bitmap |
| `sessions` | id, device\_id, rider\_name, started\_at, ended\_at |
| `frames` | id, device\_id, seq, type, received\_at, rssi, snr, decoded (JSON), receiver\_id; kept 7 days |
| `positions` | device\_id, ts, lat, lon, speed, course, state |
| `alerts` | id (ULID), device\_id, level, rule, raised\_at, acked\_at, responding\_at, resolved\_at, actor, notes |
| `events` | id (ULID), ts, kind, payload (JSON); append-only audit log and future sync outbox (`synced_at` null) |
| `config` | key, value (JSON), including the responder's `seq_reserved` |

**Offline maps:** a script cuts a PMTiles extract of the spot's bounding box from the Protomaps OpenStreetMap basemap and stores it in `priv/static`. Show OpenStreetMap attribution.

### 14.6 Nerves appliance (M8)

- `station_fw` is a poncho project depending on `station`. Target `rpi4`, or `rpi5` if the Nerves system supports it by then.
- VintageNet runs a WPA2 Wi-Fi access point per spot with a static IP, DHCP server and mDNS name `rescue.local`. Ethernet or a 4G router is an optional uplink.
- `circuits_gpio` drives the alarm relay. SQLite lives on the writable application partition.
- Clock: NTP when online; otherwise the Pi 5 RTC with its battery, or an RTC module on a Pi 4. Timestamps only matter for logs.
- Updates by SD card or USB in v0; NervesHub later.

**Hybrid and cloud (post-v0):** a `Sync` process pushes unsynced `events` rows in batches whenever an uplink exists. Not built in v0, but IDs are ULIDs and the log is append-only so it can be added without migration pain.

## 15. RIB compatibility requirements

v0 does not build the RIB receiver. These seven rules keep it a drop-in later, and the twin checks them continuously.

1. **Stateless broadcast.** Any receiver with the key decodes every frame; tags keep no state about receivers.
2. **Own SEEN slot.** SEEN carries `responder_kind`, and mobiles answer at `rx_done` + 900 ms, so station and RIB never collide (section 7.6).
3. **Transport-independent modem protocol.** The same COBS frames run over USB now and over a BLE GATT serial service later.
4. **Portable core.** `core` stays no\_std and allocation-free, so a thin `core-ffi` crate (std + UniFFI) can wrap it for Android and iOS.
5. **Virtual RIB in every twin run.** `rib-cli`, dispatched on ALERT, must reach the target using RF frames only, with no IP link to the station. It runs as a regression test.
6. **RELAY reserved.** Message type 0x4 is held for a mobile rebroadcasting the latest frame of a tag the shore has lost; it is specified later.
7. **ID range reserved.** Mobile responders use 0xF10000–0xF1FFFF.

**Later hardware sketch:** the same RAK4631 plus BLE (Nordic SoftDevice S140 or an Embassy BLE stack, evaluated then), an external antenna 1–2 m up on the console or A-frame, 12 V supply, and a phone app that shows a bearing arrow and distance first, the map second.

## 16. Testing, CI and regression thresholds

Every push runs host tests, firmware builds, cross-language conformance and an accelerated end-to-end twin run. Long scenario regressions run nightly and fail the build if they miss their thresholds.

**Test layers**

- **Rust host:** `cargo test` for `core` and `sim`. Use proptest for codec round trips and state-machine invariants, for example: SOS is never left without a 10 s hold or SEEN level 3; scheduled airtime never exceeds the duty-cycle budget.
- **Transition coverage:** every row of the section 7.2 table has a named test.
- **Firmware:** both binaries build for `thumbv7em-none-eabihf`; clippy denies `unwrap`, `expect` and `panic` in `core` and firmware.
- **Conformance:** `spec/test-vectors/v0.json` is checked by `core` and by the station codec.
- **Station:** `mix test`, including integration tests through an in-process fake modem.
- **End to end:** the station runs against `sim twin` at 20× speed and asserts alerts, SEEN round trips and the virtual-RIB dispatch.

**Scenario regression thresholds** (fixed seeds; initial targets, revised after M4 and M8)

| Check | Scenario | Threshold |
| --- | --- | --- |
| Station delivery ratio | 30 riders, 10 s interval, SF7, riding tags within 3 km | ≥ 90% |
| SOS detection | SOS from a tag in line of sight, not continuously submerged | Decoded within 15 s in ≥ 99% of runs |
| SEEN round trip | Same | Delivered to the tag within 30 s of the SOS in ≥ 95% of runs |
| Lost-contact false alarms | Baseline scenario, no incidents | ≤ 1 WATCH per 10 rider-hours |
| Virtual RIB | Crash scenario with dispatch | Reaches within 20 m of the target using RF frames only |

**CI jobs** (GitHub Actions, assuming a repo under the Sealambda organisation; confirm): `rust-host`, `rust-fw`, `station`, `conformance`, `e2e-twin` on every push; `scenario-regression` nightly.

## 17. Milestones

M0–M5 need no hardware and fit October–December 2026. Bench work (M6–M7) follows in January 2027, field days in April 2027, and a pilot at one school in May–June 2027. Durations assume one developer working with Claude Code.

&#91;embedded content: roadmap · 4 phases, 3 gates, Oct 2026 – Jun 2027\]

Each gate is a go/no-go: don't buy bench hardware until the twin demo runs offline, and don't start the pilot until the mount is chosen from float-test data.

### M0 — Repo, specs, test vectors (≈ 1 week)

- [ ] Monorepo per section 4; `CLAUDE.md` from section 1; this spec split into `docs/spec/`
- [ ] `rust-toolchain.toml`, `.tool-versions`, `justfile`, CI skeleton green
- [ ] `tools/vecgen` writes `spec/test-vectors/v0.json`

Acceptance: `just ci` passes locally and in CI; vectors committed.

### M1 — Core crate (≈ 2 weeks)

- [ ] Modules from section 9: frame, crypto, geo, airtime, duty, sched, state, params, ubx, modem\_proto, replay
- [ ] `TagApp` event → actions API
- [ ] Tests: vectors, proptest round trips, one test per transition row, airtime ≈ 61.7 ms for 25 bytes at SF7/BW125

Acceptance: `cargo test -p core` green; `core` builds for `thumbv7em-none-eabihf`.

### M2 — Simulator, batch mode (≈ 2 weeks)

- [ ] Channel model, collisions with capture, duty cycle, scenarios, synthetic tracks
- [ ] `sim batch` and `sim sweep` with JSON/CSV output; `analysis/plots.py`
- [ ] ALOHA sanity scenario within ±5% of theory

Acceptance: capacity curves produced; ADR fixing SF and beacon intervals.

### M3 — Coverage pipeline (≈ 1 week, parallel to M2)

- [ ] DEM fetch, propagation tool per the section 12 decision rule, rasters and overlays
- [ ] `raster` model in the simulator

Acceptance: coverage comparison of Giorgio's candidate sites; ADR ranking them. Needs input: the site list.

### M4 — Event replay and tuning (≈ 1–2 weeks)

- [ ] GPX, FIT and phone-log importers; labelling tool; `sim replay`; parameter sweep and Pareto plot

Acceptance: ADR with thresholds per sport profile. Needs input: rider tracks and one phone log.

### M5 — Station MVP and real-time twin (≈ 3 weeks)

- [ ] Station modules from section 14 on a laptop: NIF, SQLite, LiveView pages, console alarm
- [ ] `sim twin` with pseudo-terminals and control interface; `rib-cli`
- [ ] End-to-end tests: 30 tags; SOS → operator Responding → `responder_coming` visible in the tag's next frames; `wind_drop` → Drifting; `kill` → Lost contact; virtual RIB dispatch

Acceptance: `just twin` runs the full demo with the network disconnected.

### M6 — Firmware bring-up \[HW\] (≈ 2 weeks)

- [ ] `fw-modem`: CONFIG, TX, RX, STATUS over USB
- [ ] `fw-tag`: GNSS, IMU interrupt, button, buzzer, battery, storage, provisioning, `TagApp` integration
- [ ] Procedures: bench radio link, outdoor GNSS fix, current measurement

Acceptance: Giorgio runs the procedures; real tag frames decoded by the station through the real modem; average session current recorded.

### M7 — Hardware-in-the-loop (≈ 1 week)

- [ ] `sim hil` bridge: one real tag plus virtual tags on one dashboard

Acceptance: the M5 end-to-end suite passes with one real tag on the desk.

### M8 — Field kit and calibration \[HW\] (≈ 2 weeks + field days)

- [ ] `station_fw` Nerves image: access point, mDNS, GPIO alarm
- [ ] Tag test mode and a station survey export (CSV: time, tag position, distance to station, RSSI, SNR, seq gaps)
- [ ] `analysis/calibrate.py` fits n, σ, mount loss and submersion loss from survey CSVs and updates scenario defaults
- [ ] Procedures: range run from a boat; float test with the tag on helmet, vest shoulder and board

Acceptance: calibrated channel parameters committed; ADR choosing the mounting location; regression thresholds revised.

## 18. Hardware bill of materials

Bench hardware for M6 costs about €230–260 and field additions for M8 about €200–250. Nothing needs buying before January 2027. Prices are approximate and unverified; check them at order time.

**Bench (M6): two tags and one modem**

| Item | Qty | Purpose | ≈ Unit price |
| --- | --- | --- | --- |
| RAK4631 WisBlock Core (nRF52840 + SX1262) | 3 | 2 tags + 1 modem | €25 |
| RAK19007 WisBlock Base Board | 3 | Carrier, USB, battery connector | €10 |
| RAK12500 GNSS module (u-blox ZOE-M8Q) | 2 | Tag positioning | €20 |
| RAK1904 accelerometer (LIS3DH) | 2 | Impact detection | €5 |
| RAK18001 buzzer module | 2 | Rider feedback | €5 |
| IP67 panel-mount momentary push button | 2 | SOS and cancel | €5 |
| LiPo 3.7 V, about 1000 mAh, JST-PH 2.0 | 2 | Tag battery; check connector polarity before plugging in, many are reversed | €8 |
| IP67 enclosure (RAK Unify or a generic box of about 100 × 70 × 40 mm) | 2 | Tag housing | €15 |
| 868 MHz antenna with iPEX-to-SMA pigtail | 3 | Tags and modem | €8 |
| Raspberry Pi Debug Probe (CMSIS-DAP) or RAKDAP1 | 1 | SWD flashing with probe-rs | €15 |

**Field additions (M8): station hardware**

| Item | Qty | Purpose | ≈ Unit price |
| --- | --- | --- | --- |
| Raspberry Pi 4 (4 GB) or Pi 5, PSU and SD card | 1 | Station host on Nerves | €80–100 |
| Outdoor 868 MHz fibreglass antenna (N-type), 3–5 m low-loss coax, SMA adapter | 1 | Station antenna | €60–90 |
| Lightning arrester and grounding kit | 1 | Only for a mast installation | €25 |
| IP67 enclosure with cable glands | 1 | Station housing | €30 |
| Relay module and 12 V buzzer/strobe | 1 | Physical alarm | €25 |
| USB power meter, or Nordic PPK2 for precise profiling | 1 | Power measurement | €15 or €100 |

**Sourcing:** RAKwireless store (EU shipping), Mouser or DigiKey (duty-paid into Switzerland and Italy); Pi-Shop.ch or Berrybase for Raspberry Pi parts; Distrelec, Amazon.it or Amazon.de for antennas, enclosures and buttons.

## 19. Risks, limitations and open questions

The one risk that can sink the concept is a submerged or low antenna losing most packets; everything else has a known mitigation.

| Risk or limitation | Impact | Mitigation |
| --- | --- | --- |
| Antenna at or under the water loses most frames | Core concept | M8 float test as early as possible; compare helmet, vest and board mounts; lost-contact rule as a backstop |
| Shared community key allows forged frames | False alerts possible | Accepted for v0; per-device keys and a station key table in v1 |
| Key stored in plain internal flash | Key extractable from a lost tag | Accepted for v0; nRF52840 access-port protection or a secure element later |
| One channel limits capacity | Roughly tens of riders per spot | M2 sweep quantifies it; SX1302 concentrator and several channels later |
| Sub-band shared with Meshtastic's EU default | Extra collisions | Background traffic in the simulator; check local traffic during M8 |
| Rustler NIF cross-compiling for Nerves | Station build friction | Pure Elixir codec fallback validated by test vectors |
| BLE maturity in embedded Rust | Delays the RIB receiver | Evaluate SoftDevice S140 against Embassy BLE at the RIB phase |
| Own radio device needs RED conformity before sale | Cannot sell tags | Certified modules for testing; plan the RED assessment before any paid pilot units |
| Not a certified distress device | Liability | UI and product copy say "awareness tool, call 112 in an emergency" |

**Open questions for Giorgio**

- [ ] Candidate station sites on upper Lake Como: coordinates, mounting height, power available
- [ ] Sample GPX/FIT sessions and one phone sensor log from a ride
- [ ] Which sport profile comes first (wing or kite)?
- [ ] Repository host and CI: GitHub under the Sealambda organisation?
- [ ] License: open source or closed?
- [ ] Product name to replace the `beacon` codename
- [ ] Acceptable false-alarm targets (sections 13 and 16)

## 9. Core crate

`core` holds all logic shared by tag, modem, simulator, station and the future RIB app. It is `#![no_std]`, allocation-free and deterministic, with an optional `std` feature (serde, extra helpers) for host crates.

**Constraints**

- No panics outside tests: deny `unwrap_used`, `expect_used`, `panic` in clippy; warn on `indexing_slicing`. Every decoder in `core` of bytes that arrive from outside (radio, modem serial link, GNSS UART) has a property test that feeds it arbitrary input and only expects a result or an error.
- No silent lossy casts: clippy warns on `cast_possible_truncation`, `cast_sign_loss` and `cast_possible_wrap`. An intended one uses `cast_signed()`, `cast_unsigned()` or `try_from`, or carries an `allow` with its reason.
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
| `ubx` | Minimal u-blox UBX parser (NAV-PVT, ACK) and the M10 CFG-VALSET encoder. A length above 512 bytes is a false header after lost bytes, and the parser resyncs at once (ADR 0037). The legacy M8 messages went with the RAK12500 (ADR 0038) |
| `nmea` | Minimal NMEA 0183 for the L76K (ADR 0038): a streaming, checksum-checked sentence parser that resyncs on `$`, integer-only RMC and GGA decoding into `Fix` with h_acc and speed_acc from HDOP × `params::NmeaAccuracy`, and sentence framing for PCAS commands |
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

As implemented (ADR 0005): `Event` also carries `Battery { percent }`; `Action` adds the informational `StateChanged` and `SeenAccepted`; `TagApp::new` returns `Result` and rejects non-tag IDs; time is `Instant`/`Duration` in milliseconds; randomness uses `rand_core::Rng` (rand_core 0.10 renamed `RngCore`). Callers invoke `handle` at least once per second and at `next_tx_at()`.

The firmware's main loop maps hardware events to `Event` and executes each `Action`; the simulator does the same against modelled hardware. Hardware traits for firmware (`Radio`, `Gnss`, `Imu`, `Buzzer`, `Button`, `Storage`, `Clock`) live in the firmware crates, not in `core`, using async fn in traits. Signatures above are a sketch: adjust names freely, keep the shape.

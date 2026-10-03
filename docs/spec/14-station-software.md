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

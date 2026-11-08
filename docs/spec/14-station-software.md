## 14. Station software

The station is an Elixir/Phoenix LiveView app that works fully offline. It reads the modem, tracks every tag, raises alerts, drives a physical alarm and serves the dashboard to phones and tablets over local Wi-Fi.

**Stack**

- Elixir, Phoenix + LiveView, Ecto + SQLite (`ecto_sqlite3`), `circuits_uart`.
- MapLibre GL JS with a local PMTiles basemap, driven by strict TypeScript bundled with esbuild. Nothing is fetched from a CDN.
- Rustler NIF `beacon_nif` wrapping `core` for frame decode/encode and modem framing. Fallback if cross-compiling the NIF for Nerves causes friction: a pure Elixir codec using `:crypto`. Either way it must pass the shared test vectors.
- No Ash: the appliance stays minimal.

### 14.1 Modules

| Module | Responsibility |
| --- | --- |
| `Station.Radio` | Owns the serial port (real device or twin pseudo-terminal), COBS framing, CONFIG on HELLO, PING/PONG clock sync; emits `{:rx, frame, meta}` |
| `Station.Codec` | Verify and decode frames, unwrapping RELAY (6.7); build SEEN frames (NIF) |
| `Station.Tracker` | Live per-tag state in ETS: last frame, 30-minute track ring buffer, link stats (RSSI, SNR, delivery ratio from seq gaps), 5-minute link history, last known battery, when the current state started (14.7), replay window. Logs each state change as a `tag_state` event |
| `Station.Rules` | Station-side detection (14.2), run on every frame and on a 1 s tick |
| `Station.Alerts` | Alert lifecycle raised → acknowledged → responding → resolved; persistence; PubSub to the UI |
| `Station.Responder` | Builds SEEN with the station's `src_id` and persisted seq; schedules TX at `rx_done_us` + 400 ms, or in the deferred slot inside another station's area (14.10) |
| `Station.Shore` | Sends the SHORE beacon (6.8, ADR 0113) every `shore_period_s` (60 s, initial guess) ± 10% on the rule clock, from the Responder's seq reservation. A busy or duty-capped TX is retried a second later; SEENs always come first, so it also waits a second while any TX is pending at the modem. Logs another station's SHORE as a neighbour heard (`neighbour_heard` event) |
| `Station.Alarm` | Behaviour with `Console` (dev) and `StationFw.Relay` (Nerves relay driving siren and strobe, 14.6) implementations; pattern per level |
| `Station.Roster` | Maps tag IDs to rider names for the day; check-in and check-out |
| `Station.Config` | Spot config: water polygon, launch zones, boundary, thresholds |
| `Station.Survey` | Survey condition marks and the CSV export for channel calibration (14.8) |
| `StationWeb` | LiveView pages (14.4) |

### 14.2 Station-side rules

| Rule | Condition (initial guesses) | Level |
| --- | --- | --- |
| SOS | Frame type SOS | SOS |
| Tag alert | State = ALERT; the card names the alert reason (6.2, ADR 0114) | ALERT |
| Tag pre-alert | State = PRE\_ALERT; the card names the alert reason | WATCH |
| Lost contact | No frame from a tag whose last state ≠ IDLE and whose last position is outside launch zones, for 120 s or 3 expected beacon intervals, whichever is longer (ADR 0090) | WATCH at 120 s (or 3 intervals), ALERT at 300 s |
| Drifting | Over 5 min: mean speed 0.2–1.0 m/s, heading within ±30°, state ≠ RIDING | WATCH |
| Outside boundary | Outside the boundary polygon for 60 s; a point inside a launch zone is never outside (ADR 0076) | WATCH |
| Low battery | Last known battery reading carries `low_battery`, while on the water; below `critical_battery_pct` (5%), where the tag stretches its beacons (ADR 0090) | INFO; WATCH below critical |
| Weak link | Last state ≠ IDLE, outside launch zones, and over the last minute the median link margin is below 3 dB (at least 5 frames), or over the last 2 minutes fewer than half the frames sent arrived, counted from seq gaps, while those that did arrive have a median margin below 6 dB (ADR 0092) | INFO |
| Ashore | Last state ≠ IDLE, inside a launch zone, speed < 1 m/s for 2 min. An IDLE tag there is suppressed the same way but raises nothing: it never left the beach | INFO; suppresses the rules above |
| Ashore away from launch | Last state ≠ IDLE; outside launch zones, speed < 1 m/s and on land or within 20 m of the water's edge for 2 min (ADR 0076) | WATCH; replaces outside boundary, suppresses nothing else |
| Separation (ADR 0116, M9) | A crew tag and its paired boat tag (`devices.paired_with`) apart beyond `sep_distance_m` plus the GNSS and staleness allowance for `sep_t` (24.2) | WATCH; ALERT while the boat tag is in a capsize PRE_ALERT or ALERT |
| Remote resolution (ADR 0122) | A frame carries `resolved_remotely`, and this station did not send SEEN level 3 in the emergency episode the tag has just left. Latched per episode: it holds until the tag starts a new episode or an operator resolves it, so it never clears itself | ALERT: "SOS or ALERT resolved by another device" |
| Sensor fault (ADR 0129) | The newest frame carries `sensor_fault`. Launch zones and ashore do not suppress it: the dock is where a bad tag should be caught | WATCH: "Sensor fault: impact or motion detection off" |
| Flooding (ADR 0129) | At least `flood_duplicates` (10) duplicate frames from the tag within `flood_window_s` (60 s), relayed copies not counted: a tag stuck re-sending a frame and eroding everyone's position age. Not suppressed ashore | WATCH: "Tag flooding the channel: call the rider in" |
| No fix (ADR 0129) | The tag's frames have carried no valid fix (`fix_valid` = 0) for `no_fix_watch_s` (600 s, initial guess), from its last frame with a fix or the first frame heard. The run is timed between frames, so neither silence nor deaf time counts. Launch zones and ashore do not suppress it | WATCH: "No GNSS fix: position not updating" |
| Radio down | The station cannot hear: modem link closed, or no PONG, for 30 s; or the modem reports radio settings other than the station's twice in a row; or no frame from anyone for 60 s while at least 3 tags were active (last state ≠ IDLE, outside launch zones) | ALERT, raised once for the station itself (ADR 0025, 0078) |

Levels in order: INFO < WATCH < ALERT < SOS. The physical alarm sounds on ALERT and SOS; WATCH is visual plus a soft chime in the browser. Until the physical alarm exists (M8), every page repeats the ALERT and SOS sound in the browser (14.4, ADR 0085).

### 14.3 Operator flow

1. An alert appears: its marker flashes, it jumps to the top of the roster, and the alarm sounds.
2. **Seen** silences the alarm and logs who acknowledged.
3. **Responding** sends SEEN level 2, so the rider hears "help coming".
4. **Resolved** sends SEEN level 3 and closes the alert.

Without operator action, the station automatically answers SOS and ALERT frames with SEEN level 1 **until the tag's frames carry `seen_received`**. After Responding it answers with level 2 until the frames carry `responder_coming`, and after Resolved with level 3 until the tag leaves SOS/ALERT. Mobile responders follow the same rule.

An operator's level belongs to the **emergency episode** it was given in (ADR 0071). A new episode starts when the tag's newest frame shows a new emergency:
- an SOS or ALERT after a non-emergency frame;
- a switch between ALERT and SOS;
- the same state re-entered, which shows as `seen_received` back to 0 or a lower `state_age`. The flags clear only on entering IDLE, RIDING or STOPPED (7.8).

A new episode is answered from level 1, so a Resolved never cancels an emergency it was not given for, even when the frame in between was lost. Answering only until acknowledged keeps SEENs from crowding the channel in a mass event, and the modem's duty-cycle cap is the backstop (ADR 0009).

### 14.4 UI

The dashboard carries the product name, **Shorewatch** (ADR 0074, ADR 0002).

- **Live map (default):** a light day-chart basemap (14.5), the station, the launch zones, and range rings at 250 m, 500 m and 1 km from the station. A marker per tag. A rider with an open alert, a stale rider and the selected rider carry their name beside the marker at every zoom; other riders from `names_min_zoom` (15, initial guess). At the fleet's zoom the names on the map are then the ones the operator needs, instead of thirty names that collide and are culled at random (ADR 0128).
  - **Shore and traffic (ADR 0086).** What a RIB crew or the beach needs, and nothing else: ferry routes as thin magenta lines (chart convention), and the spot's marinas and slipways as small ink marks and its ferry piers as magenta ones, with their names from zoom 14. They sit under every rider mark and name. Administrative boundaries are not drawn: over water they read as routes.
  - **Trouble stays in view (ADR 0128).** The map follows the fleet. It keeps every rider with a fix and the station in view, and re-frames when a rider leaves the view or the fleet has drawn together, until the operator pans, zooms or rotates the map. The **Frame riders** button frames them and follows again; it shows whether the map is following. Selecting a rider flies to it and keeps it in view. While the map is not following, each rider with an open WATCH, ALERT or SOS outside the view gets an **edge pin**: its level mark, name and distance from the station, on the map's edge in its direction. A tap on the pin selects the rider. At most `edge_pins_max` (6, initial guess) pins show, highest level first, and a "+n" pin for the rest frames every rider. Under reduced motion the map re-frames without the flight. Before this the map framed the riders once, when the page loaded, and a crash 1.8 km out or a whole wind drop could happen off-screen.
  - **Key (ADR 0128).** The map's key lists the symbols on the map now, with the number of riders behind each rider and level mark, and **All symbols** lists the rest. It explains what the operator is looking at, not everything the map could draw. On a wide screen it is open over the map's corner; on a phone it is a Key button.
  - **Level by colour, shape and icon, never colour alone:**
    - a rider with no open alert is an ink chevron pointing along their track, or an ink dot below `heading_min_mps` (1.5 m/s, initial guess);
    - IDLE is a hollow grey ring;
    - INFO is a blue square, WATCH a yellow triangle, ALERT an orange diamond, SOS a red circle with "SOS" on it.
  - The icon inside the marker names the open alert's rule, or for a tag alert or pre-alert, its alert reason: stopped, impact, capsize, submersion (ADR 0114). A reserved reason shows the rule's icon and "reason *n*" in the card.
  - An unacknowledged ALERT or SOS pulses. A static ring is shown instead when the browser asks for reduced motion.
  - **Rescue under way:** a lifebuoy badge on a tag with an open alert when the operator pressed Responding, or, in an emergency, when the tag reports `responder_coming` (a responder's level 2 reached it). The alert card says the same.
  - **Drift:** a tag with an open drifting alert gets a dashed arrow, its net drift over the drift window drawn forward by the same time.
  - **Stale (ADR 0091).** A tag whose last state ≠ IDLE and that has missed `stale_after_missed` expected beacons (2, initial guess) shows its real last-seen age beside the name ("45 s ago"). Without an open alert its chevron or dot is drawn hollow; with one it keeps its level mark, so a silent SOS still reads as SOS. Stale is not an alert. Before this, a tag silent for 2 minutes looked like one heard a second ago.
  - **Where to look (ADR 0091).** A tag with an open lost-contact alert, or a stale tag with an open SOS or ALERT, gets two hypotheses that grow with its real silence time, capped at `search_max_s` (10 min, initial guess):
    - *kept riding*, only when its last state was RIDING: a dotted line from the last fix along the net bearing of its last `search_heading_s` (30 s, initial guess) of fixes, and at least its last two, which at the edge of range can be minutes apart, at the median reported speed over its last 60 s, ending in a hollow mark labelled with the distance. The line stops where it leaves the water; from a last fix off the water there is no shore ahead to stop at. Riders gybe every 300–1200 m, so after a minute or two it shows a direction, not a point;
    - *drifting*: a thin ink circle of radius `drift_max_mps` × silence time, centred on the last fix moved by the tag's own drift over the drift window when it had one (the drift arrow's measure).
  - **Tails:** each tag shows only its last `tail_s` of track (60 s of rule time, initial guess, about four beacons while riding). A calm rider's tail is thin and light, a wake behind the chevron. A rider with an open alert keeps a full-weight tail, in its level colour for ALERT and SOS. Selecting a tag draws its full 30-minute track and dims the other tags without an open alert.
  - **Rider panel (ADR 0128).** Tapping a marker, a pin or a rider opens the rider's panel, over the map's corner (a sheet on a phone). It shows the name, level and state, distance and bearing from the station, last heard and battery, then the rider's open alerts with their actions, and what the tag confirmed (seen, help coming), impact and relay. The rider's open alerts sit in the panel with their actions, without repeating the panel's name, distance or confirmations. Under **Radio and tag** are time in state (14.7), fix, RSSI and SNR, link margin, delivery, the tag ID and the mobile responders that answered.
  - **Lost-contact evidence (ADR 0091).** The alert card and the drawer of a stale tag show what the station knew when it last heard the tag, as facts, not a verdict: last known battery; link margin and its change over the `evidence_trend_s` (120 s) before the silence: "fading" after a drop of `evidence_fade_db` (6 dB) or more, "strong until silent" at `evidence_strong_db` (10 dB) or more (initial guesses); last state, speed and impact flag; distance and bearing from the station. The station cannot tell a dead battery, a submerged antenna, a headland and the edge of range apart; the operator can, with these.
  - **The board (ADR 0128).** Beside the map, the tower's who-is-out board:
    - a **status line**: "No open alerts", or the riders with open alerts counted by level, each count with its mark; then riders on the water and idle tags;
    - the **front row**: one tile per rider with an open WATCH, ALERT or SOS, highest level first, oldest first within a level, in its level colour. The rider's highest open alert speaks for the tile, and the rider's other open alerts are listed in its details. The first is the reversed plate with all three actions. The others are compact rows in their level colour with the rider, level and rule, distance and bearing, the alert's age and the operator's next step, so a mass event stays one glance long. An alert for the station itself (radio down, storage down) takes a tile as the station;
    - **every rider** as a tile in a fixed A to Z place: mark, name, distance and compass from the station, and how long ago a stale rider was heard. A rider in the front row leaves its place held, ruled in dashes with its name, so no other tile moves. An INFO rider keeps its place, in its level colour. Idle tags are folded under a count;
    - the map's attribution line.

    A rider moves to the front row when its alert opens and back to its held place when it closes, so places stay learnable and colour on the board counts the riders in trouble. The Alerts tab counts riders with open alerts, as the status line does; the Alerts page lists every alert.
  - **Phone and tablet (ADR 0128).** Below 1024 px the board and the map are two views of the same page, **Board** (first) and **Map**, switched from a bottom bar that also holds Alerts and Roster; Setup is in the top bar. The Map view docks the top alert's plate at the bottom of the map, within thumb reach, and the rider panel opens as a sheet over the map. The map frames and flies around what covers it.
  - When the digital twin feeds the station, the header says the riders are simulated.
- **Roster:** every tag sorted by level, then tags not heard lately, then by name, so the list holds still while tags beacon (ADR 0128). A tag not heard lately shows the state it was last heard in ("Last heard riding"). Checking a rider out asks first.
- **Alerts:** open alerts by level, oldest first within a level, with their actions and, one tap away as on the board, their times and details; recently closed alerts; and the log, one line per event.
- **Setup:** device registry (ID ↔ rider name), spot config as GeoJSON upload, radio config, alarm test button, the estimated coverage layer for placing the station, computed and cached by the station (12.2), and a link to **Survey** (condition marks and the CSV export for M8, 14.8).
- High-contrast light theme readable in sunlight, usable on a phone. Yellow, orange, red and blue belong to the levels; navigation, branding and notices never use them. Type is Atkinson Hyperlegible Next, bundled, with tabular figures. An optional 4–6 digit operator PIN gates actions; viewing is open on the local Wi-Fi. If the PIN cannot be read (a database error), actions are locked, not opened.
- **Every page chimes** for a newly raised WATCH, ALERT or SOS, so a WATCH, which has no physical alarm, is heard whichever page is open.
- **The browser alarm (ADR 0085).** Until the M8 GPIO alarm, the browser is the station's only sound, so every page repeats it:
  - while the server's alarm level is ALERT or SOS, the page sounds that level every `chime_repeat_s` (5 s, initial guess) until the alarm is acknowledged;
  - ALERT and SOS have different patterns: three even beeps for ALERT, a two-tone siren for SOS;
  - the page sounds at once when the alarm level rises (a WATCH escalating to ALERT, an SOS on top of an ALERT) and when it loads while the alarm is on, after a reconnect too;
  - while the browser blocks sound, which it does until the first tap after the page loads, a banner says so and a tap on it turns sound on.
- **Times (ADR 0109).** Every alert time (raised, seen, responding) and every log line shows the time in three forms (on alert cards, one tap away under **Times and details**, ADR 0128): the age (for example "4 min ago"), the viewer's local clock with its zone, and UTC, the standard for radio traffic. The browser supplies the local zone, so the station needs no time-zone setting. Without JavaScript only UTC shows. The Survey page and its CSV stay in UTC only (14.8).
- **Last seen** is the real time since the station last heard the tag. The lost-contact rules use their own silence clock, which deaf time and restarts move forward (14.7). Shown to an operator, that clock would say a tag was heard more recently than it was (ADR 0073).

### 14.5 Data model (SQLite)

| Table | Key fields |
| --- | --- |
| `devices` | id (u24), kind (tag / station / mobile), label, profile, paired\_with (a boat tag for a crew tag, set in Setup for the day; ADR 0116), last\_seq, seq\_bitmap |
| `sessions` | id, device\_id, rider\_name, started\_at, ended\_at |
| `frames` | id, device\_id, seq, type, received\_at, rssi, snr, decoded (JSON), receiver\_id, via\_id (the relayer, null for a direct frame, 14.9); kept 7 days |
| `positions` | device\_id, ts, lat, lon, speed, course, state; kept 7 days (ADR 0029) |
| `alerts` | id (ULID), device\_id, level, rule, raised\_at, acked\_at, responding\_at, resolved\_at, actor, notes |
| `events` | id (ULID), ts, kind, payload (JSON); append-only audit log and future sync outbox (`synced_at` null) |
| `config` | key, value (JSON), including the responder's `seq_reserved` |

`positions`, `events` and `devices` are also the contract a future event app reads, read-only (20.6, ADR 0118). Changing their meaning means checking that contract.

SQLite runs in WAL mode with `synchronous=NORMAL` (the `ecto_sqlite3` defaults): a commit does not wait for an fsync, and a power cut can lose the last commits but never corrupts the file. The one write that must survive a power cut, the responder's `seq_reserved`, commits with `synchronous=FULL` (6.5, ADR 0093).

**Offline maps:** `just basemap` runs online, once, at build time and stores everything the map draws apart from live data under `priv/basemap` (ADR 0028):

- a PMTiles extract of a bounding box from the Protomaps OpenStreetMap basemap, by default the whole of Lake Como (`scenarios/lake-como/spot.toml`'s box, the same as the coverage assets), so every station and area on the lake has a map, drawn with the pinned `@protomaps/basemaps` light flavour, retinted for sunlight (ADR 0074);
- the glyphs and sprites that style needs, from a pinned `protomaps/basemaps-assets` commit.

On the basemap the station draws the launch zones, the station, the range rings, the spot's shore places (14.7), the basemap's ferry routes and the tags; the basemap already shows the water and the piers. The basemap's icon layers (shields, one-way arrows, points of interest) and its administrative boundaries are left out (ADR 0086). Each file is optional: without them the map draws the spot's water polygon on a plain background instead. Show OpenStreetMap and Protomaps attribution.

### 14.6 Nerves appliance (M8)

- `station_fw` is a poncho project depending on `station`, built for `rpi4` (ADR 0108). It runs the same Rustler NIF as every other host, cross-compiled for `aarch64-unknown-linux-gnu` by `station_fw`'s own compiler. `just station-fw` builds the image, and `just station-fw-burn` writes it with the unit's settings. Before any Pi, `just station-fw-qemu-check` boots the same firmware in QEMU (`qemu_aarch64`): the station starts from burnt settings, keeps its secret across a reboot, and stays down without a key. QEMU checks the userland, not the Pi's kernel, Wi-Fi, GPIO or USB modem.
- **Per-unit settings** are written into the SD card's U-Boot environment when it is burnt (`config/provisioning.conf`), so one image serves every spot:

  | Variable at burn time | Setting | If missing |
  | --- | --- | --- |
  | `BEACON_KEY` | community key, 32 hex | the station does not start |
  | `BEACON_STATION_ID` | `src_id`, 0xF00000–0xF0FFFF | the station does not start |
  | `BEACON_WIFI_SSID`, `BEACON_WIFI_PSK` | access point, WPA2, passphrase 8–63 characters | no access point; Ethernet still serves |
  | `BEACON_WIFI_COUNTRY` | Wi-Fi regulatory domain, e.g. `CH` or `IT` | `00`, the world domain |
  | `BEACON_PIN` | operator PIN | no PIN, as on a laptop |
  | `BEACON_MODEM` | modem device | `/dev/ttyACM0` |

  `StationFw.Boot` reads them at boot, generates `SECRET_KEY_BASE` into `/data` once, configures the station and then starts it. The log names any setting that is missing.
- VintageNet runs the access point at 192.168.4.1/24 with a DHCP server. Its DNS server and mDNS both answer `rescue.local`, and the dashboard listens on port 80. Ethernet takes DHCP and is an optional uplink, as is a 4G router.
- `circuits_gpio` drives the alarm relay through `StationFw.Relay`: SOS turns the siren and the strobe on, and ALERT switches both on and off once a second. The pins are config (`config :station_fw, :relay`). Until they are set, the console alarm runs and boot logs a warning. SQLite lives on the writable application partition, at `/data/station.db`.
- Clock: NTP when online; otherwise the time `nerves_time` last saved, until an RTC module is chosen (Pi 4) or the rpi5 target adds the Pi 5's RTC. Timestamps matter for logs and for survey marks entered with an explicit time (14.8).
- Updates by SD card or USB in v0 (`mix upload`); NervesHub later.
- **Web access.** The release serves plain HTTP and starts the web server without `PHX_SERVER`. The access point is WPA2, and a closed network has no certificate authority, so TLS would only add browser warnings. The URL host defaults to `rescue.local` (`PHX_HOST`). The LiveView socket accepts the origin the page was loaded from (`check_origin: :conn`), so the dashboard works at `rescue.local` and at the access point's IP while other sites still cannot open the socket. `PHX_CHECK_ORIGIN` (comma-separated, e.g. `//rescue.local,//192.168.4.1`) pins a fixed list instead.

**Hybrid and cloud (post-v0):** a `Sync` process pushes unsynced `events` rows in batches whenever an uplink exists. Not built in v0, but IDs are ULIDs and the log is append-only so it can be added without migration pain.

### 14.7 Clarifications (v0 decisions, ADRs 0020–0023)

- **Codec backends.** `Station.Codec` has two interchangeable backends: the Rustler NIF around `beacon-core` (default) and pure Elixir on `:crypto` (`BEACON_CODEC=pure`, the Nerves fallback). `mix test` runs both against `spec/test-vectors/v0.json` and `modem-v0.json` (ADR 0022). Both return the same error atom for the same malformed input, and both refuse out-of-range values on encode instead of truncating them (ADR 0022 amendment).
- **Serial transport.** `circuits_uart` opens both `/dev/ttyACM*` and twin pseudo-terminals. It discards bytes received before the port is opened, so the station sends CONFIG, PING and GET_STATUS as soon as it opens the port and again on every HELLO (ADR 0020). On a real host, name the modem by its `/dev/serial/by-id/` path, which survives replugging.
- **Modem checks (ADR 0078).**
  - **Settings.** The station asks for STATUS every `status_interval_ms` (30 s, initial guess) and compares the radio settings in it with its own. On a mismatch it sends CONFIG again. Two mismatches in a row count as radio down, the station is deaf meanwhile, and a matching STATUS is the proof that clears it, with a PONG. A HELLO also forgets the modem clock mapping, and a modem clock that runs backwards between two PONGs starts a new one, because a rebooted modem's clock restarts at 0 (ADR 0110).
  - **Recovery.** A link open but without a PONG for `radio_down_after_s` plus one PING interval is closed and opened again, so a modem that re-enumerated is found again.
  - **No modem.** A production release refuses to start without `BEACON_MODEM`. Development and the twin may run without one.
- **Rule clock.** Station rules run on `Station.Clock`, scaled by `BEACON_TIME_SCALE` to match `sim twin --speed`. So do the modem link's timers: the PING and STATUS intervals, the PONG age and the link recycle, so a hung twin modem raises radio down after 30 simulated seconds at any speed (ADR 0072). PING round trips and the modem clock mapping stay physical, in wall time. SEEN timing uses only the modem clock (`tx_at_us = rx_done_us + 400 ms ± 50 ms`). Wall-clock UTC timestamps are written to the database for logs (ADR 0023).
- **SEEN delivery.** A tag listens only in the RX window after its own transmission, so an operator's Responding (level 2) or Resolved (level 3) goes out as the answer to that tag's next SOS or ALERT frame. Until then each unacknowledged frame gets level 1 (ADR 0009). The requested level is forgotten as soon as the tag sends a non-emergency frame (ADR 0021).
- **No database write on the SEEN path.** Between a received emergency frame and its SEEN request to the modem, the station does no SQLite write. The sequence reservation is written at start-up and topped up ahead of need (6.5). The SEEN's `events` row goes to `Station.Store`, which writes it with its next batch. An SD-card fsync, or the store's batch holding SQLite's write lock, could otherwise push a SEEN past its slot (ADR 0070).
- **Rejections.** TX_REJECTED is matched to the newest pending TX (rejections are immediate), TX_DONE to the oldest. Rejections are logged as `seen_rejected` events. The next emergency frame produces a fresh attempt. A frame the serial protocol cannot carry (over 255 bytes) is refused before it reaches the modem with reason `too_long`; only a closed link gives `not_connected`. At most 8 TX wait for a reply, twice the modem's queue (10.5); beyond that the oldest fails with `no_reply` (ADR 0075 #11). Neither counts toward radio down, which watches the link and its PONGs (ADR 0025).
- **Ashore suppression** covers the automatic rules only: lost contact, drifting, outside boundary, low battery and weak link. It never suppresses SOS or the tag's own ALERT or PRE_ALERT (ADR 0021).
- **Drifting** is computed from positions, not from reported speed and course (ADR 0027). It needs at least 5 valid fixes spanning ≥ 80% of the 5-minute window:
  - "mean speed" is the net displacement between the oldest and newest fix divided by the time between them;
  - "heading within ±30°" means every 60 s segment of the track heads within 30° of the net bearing.

  GNSS heading of motion scatters by tens of degrees at drift speeds, while a few metres of position noise are small against 60–240 m of drift.
- **Outside boundary** uses only frames with `fix_valid`. When the spot has no `boundary` feature, the water polygon is the boundary.
- **Alert identity.** There is one open alert per (device, rule). Lost contact escalates the same alert from WATCH to ALERT; escalation clears the acknowledgement so the alarm sounds again.
- **Auto-resolution.** When a condition disappears, its alert resolves with actor `auto` and a note. Examples: "rider reported OK", "tag back to RIDING" (after a SEEN level 3, or a rider OK whose frame was lost; the tag never clears ALERT on motion, spec 7.2), "contact restored".
- **Operator resolution** closes the alert and suppresses the same (device, rule) until the condition clears, rises above the resolved level, or the tag starts a new emergency episode. A tag still in SOS while level 3 is on its way does not re-raise; a rider who presses SOS again does, and Responding on a still-open emergency alert carries over to the new episode (ADR 0071).
- **INFO alerts** (low battery above critical, weak link, ashore) appear in the alert lists but never sound the alarm or chime.
- **Expected interval (ADR 0090).** The station predicts each tag's next beacon from its newest frame, as the tag does (7.1): the interval for its state, 2 s in test mode, and the critical-battery floors (60 s, 10 s in SOS) when the battery reading is below `critical_battery_pct`. The values live in station config, mirroring `beacon_core::params`. Stale marks, lost contact and weak link count in these intervals.
- **Last known battery (ADR 0090).** The battery rules and the evidence use the newest frame whose battery is not 255 (unknown), with its `low_battery` flag. An unknown reading, such as from a tag rebooting on a sagging cell, never clears a low-battery alert. A known reading above the low threshold does.
- **Low battery escalates** within its one (device, rule) alert, as lost contact does: INFO, then WATCH below critical, which clears the acknowledgement so the chime sounds.
- **Weak link (ADR 0092).** Link margin is a frame's SNR minus the decode threshold of the station's spreading factor (SF7 −7.5 dB, as in 11.1), from the best receiver of that frame. The tracker keeps each tag's last 5 minutes of margins, RSSI and the seq gap before each frame, whether or not the frame had a position. Losses are counted from those seq gaps, which hold when the beacon interval changes; a count against the newest interval does not, and fired on every rider leaving the beach. A gap is capped by the beacons that fit between the two frames, so a reboot's jump to the next reserved seq block (6.5) is not a loss. Only listening time counts, as for lost contact. The loss half counts only while the frames that arrive are weak too (`weak_link_loss_margin_db`, 6 dB): frames lost near the station are a fall or a dunking, not range. Thresholds (`weak_link_margin_db` 3 dB, `weak_link_window_s` 60 s with at least 5 frames, `weak_link_loss_window_s` 120 s, `weak_link_min_delivery` 0.5, `weak_link_loss_margin_db` 6 dB) were tuned with `sim batch` (11.3) and are checked again against M8 data. Falls and submersions still dip the link, which is why it stays INFO. It auto-resolves "link recovered".
- **Spot file.** The spot is a GeoJSON FeatureCollection whose features carry `properties.role`:
  - `water` and `boundary`: Polygon or MultiPolygon;
  - `launch_zone`: Point plus `radius_m`;
  - `station`: Point plus `antenna_height_m` (above the DEM surface) or `antenna_above_water_m` (above the water level), not both (12.2). Without either, the station has no coverage layer.
  - `marina`, `slipway` and `ferry_pier`: Point plus an optional `name`. Shore places for the map only (14.4); no rule reads them. `just spot` takes them from the basemap's points of interest and merges points of the same kind within `shore_merge_m` (300 m, initial guess); the operator can add their own, such as the school's slipway (ADR 0086).

  It is stored in the `config` table. The development default `priv/spot/upper-como.placeholder.geojson` is generated by `just spot` from `scenarios/upper-como/spot.placeholder.toml` and the basemap's water (ADR 0014), so it matches the simulator's spot. It is flagged as a placeholder in the UI.
- **Operator identity.** Each browser session records an operator name, logged as the alert `actor`. With a PIN configured, actions need a session unlocked with the current PIN, and changing the PIN locks every session.
- **Persistence batching.** `frames`, `positions` and device replay windows are written in 0.5 s batches. After a crash, at most the last half-second of replay-window updates is lost.
- **Appliance boot.** The station creates and migrates its SQLite database at startup.
- **Restart recovery.** After a reboot or a crash of any pipeline process, the station resumes where it was (ADR 0024):
  - the tracker restores each tag's last frame, 30-minute track, link history, last known battery and when its state started from `frames`, without logging `tag_state` events for what it rebuilt;
  - open alerts stay open with their acknowledgement, the alarm re-sounds for unacknowledged ALERT and SOS alerts, and an operator's Responding (SEEN level 2) is re-applied;
  - a tag with no restored frame never resolves or raises alerts until it is heard again.

  The receive pipeline runs under its own supervisor, `rest_for_one` in start order, so a crashed process restarts everything that depends on it while the dashboard stays up.
- **Deaf time.** Lost contact counts only time during which the station could hear. Time the station was down (restart) or deaf (radio down, 14.2) pauses every tag's silence clock, so an outage never turns into a burst of lost-contact alerts, and a tag that was already silent before the outage resumes from where it was (ADR 0024, 0025).
- **Radio down** is one alert for the station's own ID, rule `radio_down`, level ALERT. It sounds the alarm. While it is open, per-tag lost contact is held. It auto-resolves ("radio restored") only on proof that the station hears again (ADR 0072):
  - for a link fault, a PONG on the open link (an opened port alone is not proof);
  - for the silence trigger, a frame;
  - for an alert left open by an earlier run, a frame, unless the new run sees the fault itself.

  While the radio is neither down nor proven healthy, such as the first 30 s after a restart with the modem still missing, an open alert and its acknowledgement are left alone. The deaf period is kept by the tracker, so a crash of the rules process does not count the outage so far as silence. Deaf time starts when the station detects it; the detection delay (up to 60 s) counts as silence.
- **Storage down (ADR 0077).** A database that cannot be written (disk full, an SD card remounted read-only, a corrupt file) never stops alerting:
  - alerts live in memory first and are written after, best-effort: raising, escalating, acknowledging, Responding, resolving and auto-clearing all still work and still drive the alarm and the Responder;
  - `events` rows and the batched `frames`, `positions` and replay windows that fail to write are logged and dropped;
  - the station raises one ALERT for its own ID, rule `storage_down`, which sounds the alarm. It clears on proof: the next write that succeeds. Then every open alert is written again, so those changed while storage was down are stored;
  - the Responder keeps answering with the sequence numbers already reserved, and stops only when they run out, as when the sequence space is exhausted. It retries the reservation every 5 s, off the SEEN path.
- **Frames without a position** (6.2: `fix_valid` = 0, lat = lon = 0) update state, flags and link statistics but add no track point, and the tag keeps its last known position. Such a tag counts as outside launch zones (ADR 0026).
- **Spot validation.** A spot GeoJSON with malformed geometry (water, boundary, launch zone or station) is rejected on upload. A stored spot is loaded leniently at boot: invalid features are logged and dropped, so a bad polygon cannot crash-loop the rules.
- **Replay rejections** (6.5: too old, too far ahead) are counted per device and shown in Setup with a per-device "reset replay window" action, the recovery path after a tag is re-keyed or loses its sequence (ADR 0033).
- **Time in state (ADR 0136).** The tracker keeps, per tag, when its current state started, on the station's clock. The frame's `state_age` (6.2) dates it; the station never waits to see the change itself.
  - **A new state** starts with the tag's newest frame when there was no earlier frame, the state differs, or the tag shows it left and re-entered the state: a lower `state_age`, `seen_received` back to 0 (as for episodes, 14.3), or a `state_age` step that cannot reach back to the stored start, by more than `state_since_slack_s` (10 s, initial guess, for relay and queueing delays). Its start is the receive time minus `state_age`.
  - **Otherwise** a newer frame only moves the start earlier, when its own receive time minus `state_age` is earlier. Each frame's value is the start of its step, so the start converges on the truth from above. A late frame from the replay window's past changes nothing.
  - **The drawer** shows the time since that start, in real time, so it keeps growing between frames and past 255. A start taken from a saturated frame (255) is only a bound: the drawer says "over".
- **State changes are logged (ADR 0136).** Each new state, as defined above, writes a `tag_state` event through `Station.Store`, off the SEEN path: `device_id`, `seq`, `state`, `reason`, `from` (the previous state, null when the station holds no earlier frame of the tag), `since` (UTC), `since_capped`, `via` (the relayer, 14.9), `test_mode`, and `lat`/`lon` when the frame has a position. Together with the alert and operator events, these are the timeline of a later incident report (20.6).

### 14.8 Survey export (M8, ADR 0041)

Range runs and float tests (spec 17 M8) put tags in test mode: 2 s beacons with the `test_mode` flag (7.8). The station already stores every frame it accepts; the survey export turns them into the CSV that `analysis/calibrate.py` fits.

- **Condition marks.** The station cannot tell a held-up antenna from a submerged one, so an operator records it. A mark has a tag, a condition (`reference`, `riding` or `submerged`), an optional label such as "helmet", and an optional time, so the boat crew's written notes can be entered after the run. A mark applies to that tag's frames from its time until the tag's next mark; frames before any mark are `riding`. Marks are `survey_mark` rows in `events`. A wrong one is withdrawn with a `survey_mark_void` row, so the log stays append-only.
- **Rows.** One row per BEACON or SOS frame that the station's own receiver accepted from the tag. By default only frames with `test_mode` are exported. Rows without a usable position are dropped: no position (6.2), a 0,0 position, or `fix_age` above `max_fix_age_s` (30 s, initial guess).
- **Columns.** First the columns calibrate reads: `time_iso, tag_id, lat, lon, distance_m, rssi_dbm, snr_db, seq_gap, condition`. Then `label, seq, fix_valid, fix_age_s, h_acc_m, state, test_mode`. Times are UTC; RSSI is in dBm and SNR in dB.
- **Distance** is the horizontal great-circle distance from the spot's `station` point, as in the simulator's channel models; antenna height is not included.
- **`seq_gap`** is the number of seqs missed just before the frame, modulo 2^24. It is computed over every frame accepted from that tag before any row is dropped: a frame without a fix was still received, so it ends a gap. A reboot jumps to the next reserved seq block (6.5), so a gap is capped at round(elapsed / `test_mode_interval_s`) − 1, with the interval in station config (2 s, initial guess).
- **Access.** Rider positions are personal data. Adding marks and downloading the export (`GET /survey/export.csv?from=…&to=…&tag=…`) need the operator PIN when one is set, like every action (14.4). Each download is logged as a `survey_export` event.
- **Range (ADR 0079).** An export covers at most `max_range_h` (24 h, initial guess) of `received_at`. `from` is required; an empty `to` means `from` plus the maximum. The CSV is streamed tag by tag inside one read transaction, never built in memory. SQLite runs in WAL mode, so that read never blocks the station's writes.
- **Retention.** Frames are kept 7 days (14.5), so export within a week of the run. Marks stay in `events`.
- **Clock.** Marks with an explicit time are compared with `frames.received_at`, so the station clock must be right on survey days (NTP or the RTC, 14.6). The page shows the station clock in UTC.

### 14.9 Relayed frames (ADR 0112)

A RELAY (6.7) carries two frames, and the station handles each as its own sender's.

- **The RELAY itself** is the relayer's frame. It passes the relayer's replay window and updates the relayer's last seen, link statistics and seq gaps (14.7), so a relay is never counted as a lost beacon. A lost relay counts as a loss only within the gap cap, which counts beacons, so relay losses are undercounted. A RELAY has no position, state or battery, and changes none of them: the expected interval (ADR 0090) and stale marks follow the relayer's newest frame that carries a state.
- **The inner frame** is the distressed tag's frame. It passes that tag's replay window and drives its state, position, rules, alerts and silence clock, exactly as if it had been heard directly. A duplicate of a frame already heard, directly or through another relayer, is dropped.
- **It is not a link sample.** A relayed frame adds nothing to the distressed tag's link history, weak-link counts or survey rows (14.8). Its RSSI and SNR are the relayer's (6.7), not the station's.
- **The operator sees the path.** The drawer and the alert card say "via <relayer's rider name or ID>", with the relayer's RSSI and SNR, and the relayer's last position is drawn as a small ink mark joined to the tag by a dotted line. The `frames` row records `via_id`, and its RSSI and SNR are the relayer's (6.7). The RELAY itself is stored as the relayer's `relay` row.
- **The Responder** answers a relayed SOS or ALERT exactly as a direct one, at the RELAY's `rx_done_us` + 400 ms, with `target_seq` = the inner frame's seq. The relayer passes the SEEN back (7.9).

### 14.10 Several stations of one operator (ADR 0137)

One operator's stations share its community key (6.4), so each can read and answer every one of its tags. Areas of responsibility decide which of them answers, from the frame alone, so stations that cannot reach each other still decide the same way.

- **Areas in the spot.** An area is a spot feature with `role` = `"area"` (Polygon or MultiPolygon) and `properties.station_id` (an integer, or a string such as `"0xF00001"`). Every station of the operator loads the same set. The spot may also carry one `station` point per station, each with its `station_id`. A station draws and follows the point with its own ID, else the first point without one.
- **Checks when the spot is saved.** It is refused when an area has no valid `station_id`, a station has two areas, two areas overlap (a shared edge is not an overlap), or areas exist but none is this station's. That last one is the partial set: a station without an area would answer at + 400 ms inside another's area. At boot a stored spot whose areas fail these checks loses all of its areas, with an error in the log, and the station answers as without areas.
- **Whose area.** The frame's own position, even with `fix_valid` = 0 (6.2). A frame with no position (6.2, ADR 0026) is in no area. A point exactly on a shared edge belongs to exactly one area: point-in-polygon counts crossings half-open.
- **Which slot** (7.6):
  - **In this station's area:** the shore slot, + 400 ms, as for a single station.
  - **In another station's area:** level 1 only for a frame without `seen_received` whose `state_age` is at least `seen_defer_s` (10 s, initial guess), in the deferred slot, + 650 ms ± 50 ms. Operator levels 2 and 3 are never held back, and also go in the deferred slot, so they never collide with the owner's level 1.
  - **No position, or in no area:** `no_position_slot`, `own` (+ 400 ms, the default) or `deferred` (+ 650 ms). With two stations and no areas, giving one of them `deferred` keeps their SEENs apart.
- **A new state restarts the wait.** `state_age` restarts when a tag goes from ALERT to SOS, so a deferring station that has not answered waits `seen_defer_s` again. The owner gets the first seconds of every episode.
- **The drawer shows the rule** for the selected tag: this station's area, another station's area (with when this station steps in), or no area.
- **Shared code.** `beacon_core::areas` holds the decision for the simulator. The station implements it in `Station.Areas`. Both pass `spec/test-vectors/areas-v0.json`.
- `seen_defer_s`, `deferred_slot_ms` and `no_position_slot` are `Station.Responder` settings. The simulator reads them from `beacon_core::params::SchedParams` and the scenario (11.2).

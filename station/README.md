# Station (spec 14)

Phoenix LiveView shore station. It reads the radio modem, tracks every tag, raises alerts, drives the alarm, answers SOS and ALERT frames with SEEN, and serves the dashboard over local Wi-Fi. It needs no internet at runtime: JS, CSS and the optional basemap are bundled or local.

> Awareness tool, not a certified distress device. In an emergency call 112.

## Setup and run

```sh
cd station
mix setup            # deps, SQLite DB, assets (tailwind/esbuild binaries + npm ci, build-time only)
mix phx.server       # http://localhost:4000
mix test             # unit, conformance (both codecs), integration via the fake modem, LiveView
```

The Rustler NIF (`native/beacon_nif`, a wrapper of `rust/core`) compiles automatically with the pinned Rust toolchain into `_build/cargo`.

### Environment

| Variable | Meaning | Default |
| --- | --- | --- |
| `BEACON_MODEM` | Modem serial port: `/dev/ttyACM0` or a twin pseudo-terminal | none (map works, no radio) |
| `BEACON_KEY` | Community key, 32 hex characters | test-vector key (development only, flagged in Setup) |
| `BEACON_STATION_ID` | This station's ID, `0xF00000`–`0xF0FFFF` | `0xF00001` |
| `BEACON_TIME_SCALE` | Rule-clock speed-up, matching `sim twin --speed` | `1.0` |
| `BEACON_CODEC` | `nif` or `pure` (Elixir on `:crypto`, the Nerves fallback) | `nif` |
| `BEACON_PIN` | Operator PIN (4–6 digits) gating actions | none |
| `BEACON_SPOT` | Spot GeoJSON loaded at first boot | `priv/spot/upper-como.placeholder.geojson` |
| `BEACON_DB` | SQLite database path | `station_dev.db` |
| `PORT` | HTTP port | `4000` |

## Against the digital twin (ADR 0006)

```sh
mix station.twin ../scenarios/upper-como-30-riders-wind-drop.toml --speed 20
```

This command:

1. starts `sim twin` (override the launcher with `BEACON_SIM_CMD`);
2. reads its `receiver` and `ready` JSON lines;
3. points the station at the station pty with the twin's speed, key and station ID;
4. serves the dashboard.

Commands typed on stdin go to the twin's control port, for example `sos 7`, `kill 12`, `wind_drop` or `press 5 short`.

To wire it up by hand:

```sh
BEACON_MODEM=/dev/ttys004 BEACON_TIME_SCALE=20 mix phx.server
```

Elixir API for tests: `Station.Twin.start/1`, `apply_station_env/2`, `command/2` and `state/1`.

- `mix test --include fake_twin` runs the serial path against `test/support/fake_twin.py`, a small Python stand-in on a real pty (needs `uv`).
- `mix test.e2e` runs `test/e2e/twin_e2e_test.exs` against the real `sim twin` at 20×.

## Offline basemap

```sh
just basemap [min_lon,min_lat,max_lon,max_lat]   # or scripts/fetch_basemap.sh
```

This is a build-time step that needs internet once and the `pmtiles` CLI (pinned in `.tool-versions`, `mise install`). It writes into `priv/basemap/` (ADR 0028):

- `spot.pmtiles`: a Protomaps OpenStreetMap extract of the bounding box, drawn in the Protomaps dark style;
- `fonts/` and `sprites/`: the glyphs and icons that style needs.

Every file is optional. Without them, the map shows the spot's water on a plain background. With them, the map draws only the launch zones, the station and the tags on top, and shows OpenStreetMap and Protomaps attribution.

## Spot configuration

The spot is a GeoJSON FeatureCollection, uploaded in Setup. Each feature carries `properties.role`:

- `water`: Polygon or MultiPolygon;
- `boundary`: Polygon or MultiPolygon, used by the outside-boundary rule;
- `launch_zone`: Point with `radius_m`;
- `station`: Point with `antenna_height_m`.

The bundled `upper-como.placeholder.geojson` is a rough placeholder. Real sites and launch zones come from Giorgio.

## Modules (spec 14.1)

| Module | Responsibility |
| --- | --- |
| `Station.Radio` | Serial link (`circuits_uart` or the in-process `FakeModem`), COBS framing, CONFIG + PING on open and HELLO, PING/PONG clock sync, TX on the modem clock |
| `Station.Codec` | Frame verify/decode, SEEN build, modem messages; `Nif` and `Pure` backends |
| `Station.Ingest` | RX pipeline: decode → tracker → responder → rules |
| `Station.Tracker` | ETS per tag: last frame, 30-min track, RSSI/SNR, delivery ratio, replay window (persisted) |
| `Station.Rules` / `Rules.Engine` | Spec 14.2 rules on every frame and on a 1 s rule-clock tick |
| `Station.Alerts` | Raised → acknowledged → responding → resolved; PubSub; audit events |
| `Station.Responder` | Automatic SEEN level 1; level 2 and 3 after operator action; persisted `seq_reserved` |
| `Station.Alarm` | `Console` (development) and `Gpio` (Nerves stub) behaviour |
| `Station.Roster` | Device registry and rider check-in |
| `Station.Config` | Spot, radio config, operator PIN |
| `Station.Clock` | Scaled rule clock (`BEACON_TIME_SCALE`) or manual clock for tests |
| `Station.Store` / `Station.Janitor` | Batched SQLite writes; 7-day retention |
| `StationWeb` | Map, Roster, Alerts and Setup LiveViews |

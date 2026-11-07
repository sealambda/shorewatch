# This file is responsible for configuring your application
# and its dependencies with the aid of the Config module.
#
# This configuration file is loaded before any dependency and
# is restricted to this project.

# General application configuration
import Config

config :station,
  ecto_repos: [Station.Repo],
  generators: [timestamp_type: :utc_datetime]

# --- Station (spec 14). Values marked "initial guess" in the spec live here,
# never in code. runtime.exs applies BEACON_* environment overrides.
config :station,
  # :nif (Rustler wrapper of beacon-core) or :pure (Elixir on :crypto, spec 19 fallback)
  codec_backend: :nif,
  # Test-vector key, DEVELOPMENT ONLY. Deployments set BEACON_KEY (32 hex chars).
  community_key: Base.decode16!("000102030405060708090A0B0C0D0E0F"),
  # This station's src_id for SEEN frames (shore stations 0xF00000–0xF0FFFF).
  station_id: 0xF00001,
  # Rule-clock speed-up; matches `sim twin --speed` (ADR 0006).
  time_scale: 1.0,
  # Serial port of the radio modem (real /dev/ttyACM0 or a twin pseudo-terminal).
  modem_device: nil,
  # Station radio (spec 5): station TX power 14 dBm, for SEEN and SHORE.
  radio: %{
    freq_hz: 869_525_000,
    sf: 7,
    bw_khz: 125,
    cr: 5,
    preamble: 8,
    sync_word: 0x12,
    tx_power_dbm: 14
  },
  # Spot config (GeoJSON) loaded at first boot; replace via Setup. Nil: the
  # placeholder in priv/spot, found at runtime (a path here is frozen at build).
  spot_file: nil,
  alarm: Station.Alarm.Console,
  # Optional 4–6 digit operator PIN gating actions (nil = open).
  operator_pin: nil

config :station, Station.Rules,
  # spec 14.2 (initial guesses)
  lost_contact_watch_s: 120,
  lost_contact_alert_s: 300,
  # Lost contact waits at least this many expected beacons (ADR 0090).
  lost_contact_min_missed: 3,
  # Flooding (ADR 0129): this many duplicate frames from one tag within the
  # window. A babbling tag sends about 100 a minute; a healthy one at most one
  # per emergency episode.
  flood_duplicates: 10,
  flood_window_s: 60,
  # No fix (ADR 0129): frames without a valid fix for this long. A cold start
  # outdoors fixes within a minute; a dead receiver or antenna lead never does.
  no_fix_watch_s: 600,
  # The tag's beacon intervals (spec 7.1, beacon_core::params), so the station
  # knows when the next frame is due (ADR 0090).
  beacon_interval_s: %{idle: 30, riding: 15, stopped: 15, pre_alert: 15, alert: 5, sos: 5},
  test_mode_interval_s: 2,
  critical_battery_pct: 5,
  critical_min_interval_s: 60,
  critical_min_interval_sos_s: 10,
  # Weak link (ADR 0092): median margin over weak_link_window_s (at least
  # weak_link_min_frames frames) below weak_link_margin_db, or fewer than
  # weak_link_min_delivery of the frames sent over weak_link_loss_window_s
  # arrived, counted from seq gaps, while the median margin of those that
  # did is below weak_link_loss_margin_db (a fall near the station loses
  # frames too). Tuned with sim batch, 2026-10-11.
  weak_link_margin_db: 3,
  weak_link_window_s: 60,
  weak_link_min_frames: 5,
  weak_link_loss_window_s: 120,
  weak_link_min_delivery: 0.5,
  weak_link_loss_margin_db: 6,
  drift_window_s: 300,
  drift_min_mps: 0.2,
  drift_max_mps: 1.0,
  drift_heading_tol_deg: 30,
  # drifting heading is checked per track segment of this length (ADR 0027)
  drift_segment_s: 60,
  drift_min_samples: 5,
  outside_boundary_s: 60,
  ashore_max_mps: 1.0,
  ashore_s: 120,
  # ashore away from launch: on land or this close to the water's edge (ADR 0076)
  shore_margin_m: 20,
  # radio down (spec 14.2, ADR 0025; initial guesses)
  radio_down_after_s: 30,
  radio_silent_after_s: 60,
  radio_silent_min_active: 3,
  tick_ms: 1000

config :station, Station.Responder,
  # spec 7.6: shore slot rx_done + 400 ms ± 50 ms
  shore_slot_ms: 400,
  slot_jitter_ms: 50,
  seq_reserve_step: 1024,
  # spec 14.10, ADR 0137: inside another station's area, the deferred slot
  # rx_done + 650 ms, only once the tag is unanswered for `seen_defer_s`
  # (initial guess). Without a position or in no area: `no_position_slot`.
  deferred_slot_ms: 650,
  seen_defer_s: 10,
  no_position_slot: :own

# SHORE beacon (spec 6.8, ADR 0113): every period_s ± 10% (initial guess).
config :station, Station.Shore, period_s: 60

# state_since_slack_s: spec 14.7 time in state, relay and queueing delays (initial guess).
config :station, Station.Tracker,
  track_window_s: 1800,
  link_window_s: 300,
  state_since_slack_s: 10

# Live map (spec 14.4, ADR 0074; initial guesses). Tails and the heading cue
# are in rule-clock seconds, like the track they are cut from.
# Until the M8 GPIO alarm, the browser repeats ALERT and SOS every
# `chime_repeat_s` until acknowledged (ADR 0085; initial guess).
config :station, StationWeb.Layouts, chime_repeat_s: 5

config :station, StationWeb.Present,
  # last part of each tag's track drawn on the map: ~4 beacons while riding
  tail_s: 60,
  # below this speed a tag is a dot, not a chevron (GNSS course scatters)
  heading_min_mps: 1.5,
  # Silent tags (ADR 0091, initial guesses). Stale after this many expected
  # beacons; search hypotheses grow for at most search_max_s, ridden along the
  # bearing of the last search_heading_s of fixes at the median speed of the
  # last search_speed_s.
  stale_after_missed: 2,
  search_max_s: 600,
  search_heading_s: 30,
  search_speed_s: 60,
  # Lost-contact evidence: the link trend over evidence_trend_s before the
  # silence is "fading" after a drop of evidence_fade_db, "strong until
  # silent" at evidence_strong_db or more.
  evidence_trend_s: 120,
  evidence_fade_db: 6,
  evidence_strong_db: 10,
  range_rings_m: [250, 500, 1000],
  # Trouble in view (ADR 0128): calm riders' names from this zoom; at most
  # this many edge pins for trouble outside the view.
  names_min_zoom: 15,
  edge_pins_max: 6

config :station, Station.Radio, ping_interval_ms: 10_000

config :station, Station.Janitor,
  frames_retention_days: 7,
  interval_ms: 3_600_000,
  delete_chunk: 1_000

config :station, Station.Survey,
  # spec 14.8, ADR 0041 (initial guesses). The tag's test-mode interval (spec
  # 7.8, beacon_core::params::test_mode_interval) caps sequence gaps across a
  # reboot; rows whose fix is older than max_fix_age_s are dropped (the tag
  # itself trusts a fix for 30 s, spec 7.8).
  test_mode_interval_s: 2.0,
  max_fix_age_s: 30,
  # One download covers at most this much (ADR 0079; initial guess).
  max_range_h: 24

# Configure the endpoint
config :station, StationWeb.Endpoint,
  url: [host: "localhost"],
  adapter: Bandit.PhoenixAdapter,
  render_errors: [
    formats: [html: StationWeb.ErrorHTML, json: StationWeb.ErrorJSON],
    layout: false
  ],
  pubsub_server: Station.PubSub,
  live_view: [signing_salt: "R0o2inMp"]

# Configure LiveView
config :phoenix_live_view,
  # the attribute set on all root tags. Used for Phoenix.LiveView.ColocatedCSS.
  root_tag_attribute: "phx-r"

# Configure esbuild (the version is required). The Nix shell and package set
# MIX_ESBUILD_PATH to nixpkgs' esbuild, whose version this matches; without it
# mix downloads this version (ADR 0069).
config :esbuild,
  version: "0.27.2",
  path: System.get_env("MIX_ESBUILD_PATH"),
  station: [
    args:
      ~w(js/app.ts --bundle --target=es2022 --outdir=../priv/static/assets/js --external:/fonts/* --external:/images/* --alias:@=. --loader:.woff2=file --loader:.svg=file),
    cd: Path.expand("../assets", __DIR__),
    env: %{"NODE_PATH" => [Path.expand("../deps", __DIR__), Mix.Project.build_path()]}
  ],
  # MapLibre GL 6 runs its tile worker as a separate ES module that imports a
  # shared chunk. The app bundle cannot inline it, so bundle the worker into one
  # self-contained module served next to app.js (see map_hook.ts setWorkerUrl).
  maplibre_worker: [
    args:
      ~w(node_modules/maplibre-gl/dist/maplibre-gl-worker.mjs --bundle --format=esm --target=es2022 --outfile=../priv/static/assets/js/maplibre-gl-worker.js),
    cd: Path.expand("../assets", __DIR__)
  ]

# Configure tailwind (the version is required); MIX_TAILWIND_PATH as for esbuild.
config :tailwind,
  version: "4.3.3",
  path: System.get_env("MIX_TAILWIND_PATH"),
  station: [
    args: ~w(
      --input=assets/css/app.css
      --output=priv/static/assets/css/app.css
    ),
    cd: Path.expand("..", __DIR__),
    env: %{"NODE_PATH" => [Path.expand("../deps", __DIR__), Mix.Project.build_path()]}
  ]

# Configure Elixir's Logger
config :logger, :default_formatter,
  format: "$time $metadata[$level] $message\n",
  metadata: [:request_id]

# Use Jason for JSON parsing in Phoenix
config :phoenix, :json_library, Jason

# Import environment specific config. This must remain at the bottom
# of this file so it overrides the configuration defined above.
import_config "#{config_env()}.exs"

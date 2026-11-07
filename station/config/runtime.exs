import Config

# config/runtime.exs is executed for all environments, including
# during releases. It is executed after compilation and before the
# system starts, so it is typically used to load production configuration
# and secrets from environment variables or elsewhere. Do not define
# any compile-time configuration in here, as it won't be applied.
# The block below contains prod specific runtime configuration.

# ## Using releases
#
# A prod release always starts the web server (the appliance, spec 14.6):
#
#     DATABASE_PATH=/data/station.db SECRET_KEY_BASE=… bin/station start
#
# In other environments PHX_SERVER=true enables it.
# --- Station overrides (ADR 0006, spec 14). Unset variables keep config.exs values.
if dev = System.get_env("BEACON_MODEM") do
  config :station, modem_device: dev
end

if scale = System.get_env("BEACON_TIME_SCALE") do
  {f, _} = Float.parse(scale)
  config :station, time_scale: f
end

if key = System.get_env("BEACON_KEY") do
  case Base.decode16(String.trim(key), case: :mixed) do
    {:ok, <<_::binary-16>> = k} -> config :station, community_key: k
    _ -> raise "BEACON_KEY must be 32 hex characters"
  end
end

if id = System.get_env("BEACON_STATION_ID") do
  n =
    case id do
      "0x" <> hex -> String.to_integer(hex, 16)
      dec -> String.to_integer(dec)
    end

  unless n in 0xF00000..0xF0FFFF, do: raise("BEACON_STATION_ID must be within 0xF00000–0xF0FFFF")
  config :station, station_id: n
end

# The slot for a distress frame without a position or in no area (14.10):
# "deferred" on the second of two stations without areas keeps their SEENs apart.
case System.get_env("BEACON_NO_POSITION_SLOT") do
  nil -> :ok
  "own" -> config :station, Station.Responder, no_position_slot: :own
  "deferred" -> config :station, Station.Responder, no_position_slot: :deferred
  _ -> raise "BEACON_NO_POSITION_SLOT must be own or deferred"
end

if codec = System.get_env("BEACON_CODEC") do
  config :station, codec_backend: String.to_existing_atom(codec)
end

if pin = System.get_env("BEACON_PIN") do
  config :station, operator_pin: pin
end

if spot = System.get_env("BEACON_SPOT") do
  config :station, spot_file: spot
end

# The basemap's spot.pmtiles, with fonts/ and sprites/ beside it (ADR 0028).
# A release otherwise looks in its own priv/basemap, read-only under Nix (ADR 0069).
if basemap = System.get_env("BEACON_BASEMAP") do
  config :station, basemap_path: basemap
end

if db = System.get_env("BEACON_DB") do
  config :station, Station.Repo, database: db
end

if System.get_env("PHX_SERVER") do
  config :station, StationWeb.Endpoint, server: true
end

config :station, StationWeb.Endpoint,
  http: [port: String.to_integer(System.get_env("PORT", "4000"))]

if config_env() == :dev do
  # Reload browser tabs when matching files change.
  config :station, StationWeb.Endpoint,
    live_reload: [
      web_console_logger: true,
      patterns: [
        # Static assets, except user uploads
        ~r"priv/static/(?!uploads/).*\.(js|css|png|jpeg|jpg|gif|svg)$"E,
        # Router, Controllers, LiveViews and LiveComponents
        ~r"lib/station_web/router\.ex$"E,
        ~r"lib/station_web/(controllers|live|components)/.*\.(ex|heex)$"E
      ]
    ]
end

if config_env() == :prod do
  # Without a modem the station hears nothing and raises no radio_down, so a
  # production release refuses to start (ADR 0078).
  System.get_env("BEACON_MODEM") ||
    raise """
    environment variable BEACON_MODEM is missing.
    Point it at the radio modem, preferably by its /dev/serial/by-id/ path.
    """

  database_path =
    System.get_env("DATABASE_PATH") ||
      raise """
      environment variable DATABASE_PATH is missing.
      For example: /etc/station/station.db
      """

  config :station, Station.Repo,
    database: database_path,
    pool_size: String.to_integer(System.get_env("POOL_SIZE") || "5")

  # The secret key base is used to sign/encrypt cookies and other secrets.
  # A default value is used in config/dev.exs and config/test.exs but you
  # want to use a different value for prod and you most likely don't want
  # to check this value into version control, so we use an environment
  # variable instead.
  secret_key_base =
    System.get_env("SECRET_KEY_BASE") ||
      raise """
      environment variable SECRET_KEY_BASE is missing.
      You can generate one by calling: mix phx.gen.secret
      """

  # The station is an offline appliance reached at http://rescue.local or by
  # the access point's IP (spec 14.6): plain HTTP, no TLS. PHX_HOST changes the
  # URL host. The LiveView socket accepts the origin the page itself came from
  # (`:conn`), so it works by name and by IP while other sites still cannot
  # open it; PHX_CHECK_ORIGIN ("//rescue.local,//192.168.4.1") pins a list.
  host = System.get_env("PHX_HOST") || "rescue.local"
  port = String.to_integer(System.get_env("PORT", "4000"))

  check_origin =
    case System.get_env("PHX_CHECK_ORIGIN") do
      nil -> :conn
      "" -> :conn
      list -> list |> String.split(",", trim: true) |> Enum.map(&String.trim/1)
    end

  config :station, StationWeb.Endpoint,
    url: [host: host, port: port, scheme: "http"],
    check_origin: check_origin,
    http: [
      # Bind on every interface, IPv4 and IPv6 (Bandit options).
      ip: {0, 0, 0, 0, 0, 0, 0, 0},
      port: port
    ],
    # The appliance serves the dashboard whenever it runs (no PHX_SERVER needed).
    server: true,
    secret_key_base: secret_key_base
end

import Config

# config/runtime.exs is executed for all environments, including
# during releases. It is executed after compilation and before the
# system starts, so it is typically used to load production configuration
# and secrets from environment variables or elsewhere. Do not define
# any compile-time configuration in here, as it won't be applied.
# The block below contains prod specific runtime configuration.

# ## Using releases
#
# If you use `mix release`, you need to explicitly enable the server
# by passing the PHX_SERVER=true when you start it:
#
#     PHX_SERVER=true bin/station start
#
# Alternatively, you can use `mix phx.gen.release` to generate a `bin/server`
# script that automatically sets the env var above.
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

if codec = System.get_env("BEACON_CODEC") do
  config :station, codec_backend: String.to_existing_atom(codec)
end

if pin = System.get_env("BEACON_PIN") do
  config :station, operator_pin: pin
end

if spot = System.get_env("BEACON_SPOT") do
  config :station, spot_file: spot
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

  host = System.get_env("PHX_HOST") || "example.com"

  config :station, :dns_cluster_query, System.get_env("DNS_CLUSTER_QUERY")

  config :station, StationWeb.Endpoint,
    url: [host: host, port: 443, scheme: "https"],
    http: [
      # Enable IPv6 and bind on all interfaces.
      # Set it to  {0, 0, 0, 0, 0, 0, 0, 1} for local network only access.
      # See the documentation on https://bandit.hexdocs.pm/Bandit.html#t:options/0
      # for details about using IPv6 vs IPv4 and loopback vs public addresses.
      ip: {0, 0, 0, 0, 0, 0, 0, 0}
    ],
    secret_key_base: secret_key_base

  # ## SSL Support
  #
  # To get SSL working, you will need to add the `https` key
  # to your endpoint configuration:
  #
  #     config :station, StationWeb.Endpoint,
  #       https: [
  #         ...,
  #         port: 443,
  #         cipher_suite: :strong,
  #         keyfile: System.get_env("SOME_APP_SSL_KEY_PATH"),
  #         certfile: System.get_env("SOME_APP_SSL_CERT_PATH")
  #       ]
  #
  # The `cipher_suite` is set to `:strong` to support only the
  # latest and more secure SSL ciphers. This means old browsers
  # and clients may not be supported. You can set it to
  # `:compatible` for wider support.
  #
  # `:keyfile` and `:certfile` expect an absolute path to the key
  # and cert in disk or a relative path inside priv, for example
  # "priv/ssl/server.key". For all supported SSL configuration
  # options, see https://plug.hexdocs.pm/Plug.SSL.html#configure/1
  #
  # We also recommend setting `force_ssl` in your config/prod.exs,
  # ensuring no data is ever sent via http, always redirecting to https:
  #
  #     config :station, StationWeb.Endpoint,
  #       force_ssl: [hsts: true]
  #
  # Check `Plug.SSL` for all available options in `force_ssl`.
end

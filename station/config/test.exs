import Config

# Configure your database
#
# The MIX_TEST_PARTITION environment variable can be used
# to provide built-in test partitioning in CI environment.
# Run `mix help test` for more information.
config :station, Station.Repo,
  database: Path.expand("../station_test.db", __DIR__),
  pool_size: 5,
  pool: Ecto.Adapters.SQL.Sandbox

# We don't run a server during test. If one is required,
# you can enable the server option below.
config :station, StationWeb.Endpoint,
  http: [ip: {127, 0, 0, 1}, port: 4002],
  secret_key_base: "buAwmhuYY4qTIXtlemE/jJtamUqY1DHzTu/wNXCs7Xyv2qfIV8FIXFJrDdNgyCFD",
  server: false

# Tests start the pipeline themselves (Station.PipelineCase) on a manual clock.
config :station,
  start_pipeline: false,
  start_coverage: false,
  skip_migrations: true,
  clock_mode: :manual,
  # SQLite refuses `PRAGMA synchronous` inside a transaction, and the sandbox
  # holds one open; durable_write_test.exs runs outside it (ADR 0093).
  full_sync: false

# Print only warnings and errors during test
config :logger, level: :warning

# Initialize plugs at runtime for faster test compilation
config :phoenix, :plug_init_mode, :runtime

# Enable helpful, but potentially expensive runtime checks
config :phoenix_live_view,
  enable_expensive_runtime_checks: true

# Sort query params output of verified routes for robust url comparisons
config :phoenix,
  sort_verified_routes_query_params: true

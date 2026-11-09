defmodule Station.MixProject do
  use Mix.Project

  def project do
    [
      app: :station,
      version: "0.1.0",
      elixir: "~> 1.20",
      elixirc_paths: elixirc_paths(Mix.env()),
      start_permanent: Mix.env() == :prod,
      aliases: aliases(),
      deps: deps(),
      compilers: [:phoenix_live_view] ++ Mix.compilers(),
      # `mix test --cover` (ADR 0060). The floor sits a little below the
      # measured total. Ignored: NIF stubs (replaced at load), hardware-only
      # modules ([HW] procedures), the twin launcher (`just e2e`) and test
      # support.
      test_coverage: [
        summary: [threshold: 88],
        ignore_modules: [
          Station.Codec.Nif,
          Station.Radio.UART,
          Station.Twin,
          Mix.Tasks.Station.Twin,
          Station.DataCase,
          Station.PipelineCase
        ]
      ],
      listeners: [Phoenix.CodeReloader],
      # `mix dialyzer` (ADR 0060 amendment). The PLTs live in priv/plts/ (gitignored)
      # so CI can cache them. With :unmatched_returns, a dropped result is either
      # matched, handled, or discarded explicitly with `_ =`.
      dialyzer: [
        plt_add_apps: [:mix, :ex_unit, :iex],
        plt_local_path: "priv/plts",
        plt_core_path: "priv/plts",
        flags: [:unmatched_returns, :error_handling, :extra_return, :missing_return, :underspecs]
      ]
    ]
  end

  # Configuration for the OTP application.
  #
  # Type `mix help compile.app` for more information.
  def application do
    [
      mod: {Station.Application, []},
      extra_applications: [:logger, :runtime_tools, :inets]
    ]
  end

  def cli do
    [
      preferred_envs: [precommit: :test, "test.e2e": :test, "test.soak": :test]
    ]
  end

  # Specifies which paths to compile per environment.
  defp elixirc_paths(:test), do: ["lib", "test/support"]
  defp elixirc_paths(_), do: ["lib"]

  # Specifies your project dependencies.
  #
  # Type `mix help deps` for examples and options.
  defp deps do
    [
      {:phoenix, "~> 1.8.15"},
      {:phoenix_ecto, "~> 4.5"},
      {:ecto_sql, "~> 3.13"},
      {:ecto_sqlite3, "~> 0.25.0"},
      {:rustler, "~> 0.38.0"},
      {:circuits_uart, "~> 1.6"},
      {:phoenix_html, "~> 4.1"},
      {:phoenix_live_reload, "~> 1.2", only: :dev},
      {:phoenix_live_view, "~> 1.2.0"},
      {:lazy_html, ">= 0.1.0", only: :test},
      {:esbuild, "~> 0.10", runtime: Mix.env() == :dev},
      {:tailwind, "~> 0.5", runtime: Mix.env() == :dev},
      {:heroicons,
       github: "tailwindlabs/heroicons",
       tag: "v2.2.0",
       sparse: "optimized",
       app: false,
       compile: false,
       depth: 1},
      {:daisyui,
       github: "saadeghi/daisyui",
       tag: "v5.5.20",
       sparse: "packages/bundle",
       app: false,
       compile: false,
       depth: 1},
      {:telemetry_metrics, "~> 1.0"},
      {:telemetry_poller, "~> 1.0"},
      {:jason, "~> 1.2"},
      {:bandit, "~> 1.5"},
      # Static analysis (ADR 0060 amendment): style, Phoenix security, Hex advisories.
      {:credo, "~> 1.7", only: [:dev, :test], runtime: false},
      {:sobelow, "~> 0.14", only: [:dev, :test], runtime: false},
      {:mix_audit, "~> 2.1", only: [:dev, :test], runtime: false},
      # Success typing (ADR 0060 amendment); the PLT lives in priv/plts/ for the CI cache.
      {:dialyxir, "~> 1.4", only: [:dev, :test], runtime: false}
    ]
  end

  # Aliases are shortcuts or tasks specific to the current project.
  # For example, to install project dependencies and perform other setup tasks, run:
  #
  #     $ mix setup
  #
  # See the documentation for `Mix` for more info on aliases.
  defp aliases do
    [
      setup: ["deps.get", "ecto.setup", "assets.setup", "assets.build"],
      "ecto.setup": ["ecto.create", "ecto.migrate", "run priv/repo/seeds.exs"],
      "ecto.reset": ["ecto.drop", "ecto.setup"],
      test: ["ecto.create --quiet", "ecto.migrate --quiet", "test"],
      "test.e2e": ["ecto.create --quiet", "ecto.migrate --quiet", "test --only e2e"],
      "test.soak": ["ecto.create --quiet", "ecto.migrate --quiet", "test --only soak"],
      "assets.setup": [
        "tailwind.install --if-missing",
        "esbuild.install --if-missing",
        "cmd --cd assets npm ci --no-audit --no-fund"
      ],
      "assets.build": [
        "compile",
        "tailwind station",
        "esbuild station",
        "esbuild maplibre_worker"
      ],
      "assets.deploy": [
        "tailwind station --minify",
        "esbuild station --minify",
        "esbuild maplibre_worker --minify",
        "phx.digest"
      ],
      precommit: ["compile --warnings-as-errors", "deps.unlock --unused", "format", "test"]
    ]
  end
end

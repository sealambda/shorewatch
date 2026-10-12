defmodule Mix.Tasks.Compile.BeaconNif do
  @moduledoc """
  Cross-compiles the station's Rustler NIF for the Pi into this app's priv
  (ADR 0108). Rustler would copy it into ../station/priv/native, over the
  laptop's own build, so the target config skips Rustler's compilation and
  loads this copy instead. Cargo links through the Nerves toolchain's $CC.
  """
  use Mix.Task.Compiler

  @triple "aarch64-unknown-linux-gnu"

  @impl true
  def run(_args) do
    manifest = Path.expand("../station/native/beacon_nif/Cargo.toml", __DIR__)
    target_dir = Path.join(Mix.Project.build_path(), "cargo")

    env = [
      {"CARGO_TARGET_DIR", target_dir},
      {"CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER", Path.expand("scripts/nerves-cc", __DIR__)}
    ]

    args = ["build", "--release", "--locked", "--target", @triple, "--manifest-path", manifest]

    case System.cmd("cargo", args, env: env, into: IO.stream(), stderr_to_stdout: true) do
      {_, 0} ->
        priv = Path.join(Mix.Project.app_path(), "priv/native")
        File.mkdir_p!(priv)

        File.cp!(
          Path.join(target_dir, "#{@triple}/release/libbeacon_nif.so"),
          Path.join(priv, "beacon_nif.so")
        )

        {:ok, []}

      {_, status} ->
        Mix.raise("cargo build of beacon_nif for #{@triple} failed (#{status})")
    end
  end
end

defmodule StationFw.MixProject do
  use Mix.Project

  # Nerves firmware for the field station (spec 14.6, ADR 0108): a poncho
  # project around ../station. Build with `just station-fw` (MIX_TARGET=rpi4);
  # `just station-fw-qemu` boots it in QEMU (MIX_TARGET=qemu_aarch64).
  @app :station_fw
  @version "0.1.0"
  @all_targets [:rpi4, :qemu_aarch64]

  def project do
    [
      app: @app,
      version: @version,
      elixir: "~> 1.20",
      archives: [nerves_bootstrap: "~> 1.17"],
      start_permanent: Mix.env() == :prod,
      deps: deps(),
      # The QEMU system pins its own nerves_system_br and toolchain.
      lockfile: if(Mix.target() == :qemu_aarch64, do: "mix.qemu.lock", else: "mix.lock"),
      deps_path: if(Mix.target() == :qemu_aarch64, do: "deps.qemu", else: "deps"),
      compilers: compilers(Mix.target()),
      # Target-only modules, absent from host builds (the tests).
      elixirc_options: [no_warn_undefined: [Circuits.GPIO, Nerves.Runtime.KV, VintageNet]],
      releases: [{@app, release()}]
    ]
  end

  defp compilers(:host), do: Mix.compilers()
  defp compilers(_target), do: Mix.compilers() ++ [:beacon_nif]

  def cli do
    [preferred_targets: [run: :host, test: :host]]
  end

  def application do
    [
      mod: {StationFw.Application, []},
      extra_applications: [:logger, :runtime_tools]
    ]
  end

  defp deps do
    [
      {:nerves, "~> 1.15", runtime: false},
      {:shoehorn, "~> 0.9.3"},
      {:logger_backends, "~> 1.0"},
      {:ring_logger, "~> 0.11.7"},
      {:toolshed, "~> 0.5.0"},
      # Not started by the release: StationFw.Boot configures it first (ADR 0108).
      {:station, path: "../station", runtime: false},
      {:nerves_runtime, "~> 0.13.13", targets: @all_targets},
      {:nerves_pack, "~> 0.7.2", targets: @all_targets},
      {:circuits_gpio, "~> 2.3", targets: @all_targets}
    ] ++ system(Mix.target())
  end

  # The two systems pin different toolchains, so only one is resolved at a time.
  defp system(:qemu_aarch64),
    do: [{:nerves_system_qemu_aarch64, "~> 0.3.5", runtime: false, targets: :qemu_aarch64}]

  defp system(_), do: [{:nerves_system_rpi4, "~> 2.1", runtime: false, targets: :rpi4}]

  def release do
    [
      overwrite: true,
      applications: [station: :load],
      cookie: "#{@app}_cookie",
      include_erts: &Nerves.Release.erts/0,
      steps: [&Nerves.Release.init/1, :assemble, &prune/1],
      strip_beams: Mix.env() == :prod or [keep: ["Docs"]]
    ]
  end

  # Not for the Pi: the station's Dialyzer PLTs, and its NIF built for the
  # laptop (the Pi loads station_fw's cross-compiled one).
  defp prune(release) do
    release.path
    |> Path.join("lib/station-*/priv/{plts,native}")
    |> Path.wildcard()
    |> Enum.each(&File.rm_rf!/1)

    release
  end
end

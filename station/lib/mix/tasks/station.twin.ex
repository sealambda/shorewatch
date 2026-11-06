defmodule Mix.Tasks.Station.Twin do
  @shortdoc "Runs the station against `sim twin` (ADR 0006)"
  @moduledoc """
  Starts the digital twin, points the station at its station pty and serves
  the dashboard. Lines typed on stdin go to the twin's control interface
  (`sos 7`, `crash 3`, `wind_drop`, `kill 12`, `submerge 4 30`, `press 5 short`).

  With the station's coverage assets (`just coverage-assets`), the twin's
  station links run over that terrain, and the simulated antenna follows the
  station point and height saved in Setup (spec 11.4, ADR 0135).

      mix station.twin ../scenarios/upper-como-30.toml --speed 20

  Options:

    * `--speed` – twin speed-up, also the station's rule-clock scale (default 20)
    * `--sim-cmd` – command prefix for the simulator (default: cargo run of
      `beacon-sim`, or `BEACON_SIM_CMD`)
    * `--station-id` – pick a station receiver when the scenario has several
    * `--port` – HTTP port for the dashboard (default 4000)
    * `--demo-names` – check every simulated tag in under a synthetic first
      name, so the demo shows riders rather than tag IDs (ADR 0074)
  """
  use Mix.Task

  @impl true
  def run(argv) do
    {opts, args} =
      OptionParser.parse!(argv,
        strict: [
          speed: :float,
          sim_cmd: :string,
          station_id: :string,
          port: :integer,
          demo_names: :boolean
        ]
      )

    scenario =
      List.first(args) || Mix.raise("usage: mix station.twin <scenario.toml> [--speed 20]")

    Mix.Task.run("compile")

    Mix.shell().info("Starting twin for #{scenario} …")
    terrain = Station.Coverage.assets_dir()

    terrain_args =
      if File.regular?(Path.join(terrain, "coverage.json")) do
        Mix.shell().info("Twin radio: terrain from #{terrain} (ADR 0135)")
        ["--terrain", terrain]
      else
        Mix.shell().info(
          "Twin radio: the scenario's model, without terrain. `just coverage-assets` adds it."
        )

        []
      end

    twin =
      case Station.Twin.start(
             scenario: Path.expand(scenario),
             speed: opts[:speed] || 20,
             cmd: opts[:sim_cmd],
             args: terrain_args
           ) do
        {:ok, t} -> t
        {:error, e} -> Mix.raise("twin failed: #{inspect(e)}")
      end

    id = opts[:station_id] && parse_id(opts[:station_id])
    r = Station.Twin.apply_station_env(twin, id)

    Application.put_env(
      :station,
      StationWeb.Endpoint,
      Keyword.merge(Application.get_env(:station, StationWeb.Endpoint, []),
        server: true,
        http: [ip: {0, 0, 0, 0}, port: opts[:port] || 4000]
      )
    )

    Mix.shell().info(
      "Station #{Integer.to_string(r.id, 16)} on #{r.pty}, rule clock ×#{twin.speed}"
    )

    Mix.shell().info(
      "Dashboard: http://localhost:#{opts[:port] || 4000}  · control: #{twin.control}"
    )

    # config/runtime.exs reads PORT when the app starts, overriding put_env.
    System.put_env("PORT", to_string(opts[:port] || 4000))

    # Every twin run is a new simulated world whose tags start their seqs from
    # zero, so a database from an earlier run would reject them all as replays
    # (spec 6.5). Use a fresh database unless BEACON_DB is set explicitly.
    unless System.get_env("BEACON_DB") do
      db = Path.join(Mix.Project.build_path(), "station_twin.db")
      Enum.each([db, db <> "-wal", db <> "-shm"], &remove_stale/1)

      System.put_env("BEACON_DB", db)
    end

    # The header says the riders are simulated (ADR 0074).
    Application.put_env(:station, :twin_demo, true)
    Mix.Task.run("app.start")
    if opts[:demo_names], do: check_in_demo_names(twin)

    # The simulated antenna follows the spot's station, now and on every change.
    :ok = Phoenix.PubSub.subscribe(Station.PubSub, "config")
    follow(twin, r.id, Station.Config.spot().station)

    {:ok, _} = Task.start(fn -> relay_stdin(twin) end)
    Process.flag(:trap_exit, true)
    wait(twin, r.id)
  end

  defp follow(twin, id, spot_station) do
    case Station.Twin.move_command(id, spot_station) do
      nil ->
        Mix.shell().info("Twin station not moved: the spot's station has no antenna height")

      line ->
        case Station.Twin.command(twin, line) do
          {:ok, _} -> Mix.shell().info("Twin: " <> line)
          err -> Mix.shell().error("Twin refused `#{line}`: #{inspect(err)}")
        end
    end
  end

  # Synthetic, alphabetical so nobody mistakes them for real riders.
  @demo_names ~w(Alba Bruno Chiara Dario Elena Fabio Giulia Hugo Irene Jonas Kira Luca
                 Marta Nico Olga Pietro Quinn Rosa Sami Tea Ugo Vera Wes Xenia Yara Zeno
                 Anouk Bea Cyril Dora Emil Fritz Greta Hanne Ivo Jana)

  defp check_in_demo_names(twin) do
    case Station.Twin.state(twin) do
      {:ok, %{"tags" => tags}} ->
        # Visitors come from another spot, so nobody here checks them in.
        ids = for(t <- tags, not t["visitor"], do: t["id"]) |> Enum.sort()

        for {id, name} <- Enum.zip(ids, Stream.cycle(@demo_names)),
            is_nil(Station.Roster.rider_name(id)) do
          Station.Roster.check_in(id, name)
        end

        Mix.shell().info("Checked in #{length(ids)} demo riders (synthetic names)")

      other ->
        Mix.shell().error("demo names skipped: twin state #{inspect(other)}")
    end
  end

  defp parse_id("0x" <> hex), do: String.to_integer(hex, 16)
  defp parse_id(dec), do: String.to_integer(dec)

  # p10: allow R1 -- tail recursion that ends at stdin EOF (development task) (ADR 0075).
  defp relay_stdin(twin) do
    case IO.gets("") do
      :eof ->
        :ok

      line ->
        case String.trim(line) do
          "" -> :ok
          cmd -> IO.puts(inspect(Station.Twin.command(twin, cmd)))
        end

        relay_stdin(twin)
    end
  end

  # p10: allow R1 -- tail recursion that ends when the twin exits (development task) (ADR 0075).
  defp wait(twin, id) do
    port = twin.port

    receive do
      {^port, {:exit_status, s}} ->
        Mix.raise("twin exited with status #{s}")

      {^port, {:data, {:eol, line}}} ->
        require Logger
        Logger.debug("twin: " <> line)
        wait(twin, id)

      {:spot_changed, spot} ->
        follow(twin, id, spot.station)
        wait(twin, id)

      _ ->
        wait(twin, id)
    end
  end

  # A stale database left behind would reject every tag as a replay.
  defp remove_stale(file) do
    case File.rm(file) do
      :ok -> :ok
      {:error, :enoent} -> :ok
      {:error, reason} -> Mix.raise("cannot remove #{file}: #{:file.format_error(reason)}")
    end
  end
end

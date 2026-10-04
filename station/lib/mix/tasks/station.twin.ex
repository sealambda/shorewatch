defmodule Mix.Tasks.Station.Twin do
  @shortdoc "Runs the station against `sim twin` (ADR 0006)"
  @moduledoc """
  Starts the digital twin, points the station at its station pty and serves
  the dashboard. Lines typed on stdin go to the twin's control interface
  (`sos 7`, `crash 3`, `wind_drop`, `kill 12`, `submerge 4 30`, `press 5 short`).

      mix station.twin ../scenarios/upper-como-30.toml --speed 20

  Options:

    * `--speed` – twin speed-up, also the station's rule-clock scale (default 20)
    * `--sim-cmd` – command prefix for the simulator (default: cargo run of
      `beacon-sim`, or `BEACON_SIM_CMD`)
    * `--station-id` – pick a station receiver when the scenario has several
    * `--port` – HTTP port for the dashboard (default 4000)
  """
  use Mix.Task

  @impl true
  def run(argv) do
    {opts, args} =
      OptionParser.parse!(argv,
        strict: [speed: :float, sim_cmd: :string, station_id: :string, port: :integer]
      )

    scenario =
      List.first(args) || Mix.raise("usage: mix station.twin <scenario.toml> [--speed 20]")

    Mix.Task.run("compile")

    Mix.shell().info("Starting twin for #{scenario} …")

    twin =
      case Station.Twin.start(
             scenario: Path.expand(scenario),
             speed: opts[:speed] || 20,
             cmd: opts[:sim_cmd]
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
      for f <- [db, db <> "-wal", db <> "-shm"], do: File.rm(f)
      System.put_env("BEACON_DB", db)
    end

    Mix.Task.run("app.start")

    Task.start(fn -> relay_stdin(twin) end)
    Process.flag(:trap_exit, true)
    wait(twin)
  end

  defp parse_id("0x" <> hex), do: String.to_integer(hex, 16)
  defp parse_id(dec), do: String.to_integer(dec)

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

  defp wait(twin) do
    port = twin.port

    receive do
      {^port, {:exit_status, s}} ->
        Mix.raise("twin exited with status #{s}")

      {^port, {:data, {:eol, line}}} ->
        require Logger
        Logger.debug("twin: " <> line)
        wait(twin)

      _ ->
        wait(twin)
    end
  end
end

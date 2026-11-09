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

  **Several stations (14.10, ADR 0137).** `--all-stations` serves this station
  and starts one more VM per other station receiver of the scenario, each
  attached to the same twin with `--attach`, on the next ports, with its own
  database. Each loads the scenario's spot, areas included, and its slot for
  frames in no area. The extra VMs exit when this one does.

      mix station.twin ../scenarios/two-stations/two-stations.toml --all-stations

  **Under IEx (ADR 0138).** `iex -S mix station.twin --attach <control> --watch`
  joins a twin running in its own terminal (`just twin` runs both under
  process-compose): IEx keeps stdin, and twin commands are typed into the
  twin's own terminal instead.

  Options:

    * `--speed` – twin speed-up, also the station's rule-clock scale (default 20)
    * `--sim-cmd` – command prefix for the simulator (default: cargo run of
      `beacon-sim`, or `BEACON_SIM_CMD`)
    * `--station-id` – pick a station receiver when the scenario has several
    * `--port` – HTTP port for the dashboard (default 4000)
    * `--demo-names` – check every simulated tag in under a synthetic first
      name, so the demo shows riders rather than tag IDs (ADR 0074)
    * `--all-stations` – also run every other station receiver, one VM each
    * `--attach` – the control URL of a running twin to join instead of
      starting one; the first station receiver unless `--station-id`. Exits
      when stdin closes, except under IEx
    * `--watch` – run the asset watchers and code reloader when attached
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
          demo_names: :boolean,
          all_stations: :boolean,
          attach: :string,
          watch: :boolean
        ]
      )

    iex? = iex?(opts)
    Mix.Task.run("compile")
    port = opts[:port] || 4000

    twin =
      case opts[:attach] do
        nil -> start_twin(args, opts)
        url -> attach(url)
      end

    id = opts[:station_id] && parse_id(opts[:station_id])
    r = Station.Twin.apply_station_env(twin, id)

    put_endpoint(port, twin.port || opts[:watch])

    hex = Integer.to_string(r.id, 16)
    Mix.shell().info("Station #{hex} on #{r.pty}, rule clock ×#{twin.speed}")
    Mix.shell().info("Dashboard: http://localhost:#{port}  · control: #{twin.control}")

    # config/runtime.exs reads PORT when the app starts, overriding put_env.
    System.put_env("PORT", to_string(port))

    # Every twin run is a new simulated world whose tags start their seqs from
    # zero, so a database from an earlier run would reject them all as replays
    # (spec 6.5). Use a fresh database unless BEACON_DB is set explicitly; an
    # attached station gets its own, so it never deletes another's.
    unless System.get_env("BEACON_DB") do
      name = if twin.port, do: "station_twin.db", else: "station_twin_#{hex}.db"
      db = Path.join(Mix.Project.build_path(), name)
      Enum.each([db, db <> "-wal", db <> "-shm"], &remove_stale/1)

      System.put_env("BEACON_DB", db)
    end

    others =
      if opts[:all_stations] && twin.port,
        do: Map.new(spawn_others(twin, r.id, port, opts)),
        else: %{}

    # The header says the riders are simulated (ADR 0074).
    Application.put_env(:station, :twin_demo, true)
    Mix.Task.run("app.start")
    if opts[:demo_names], do: check_in_demo_names(twin)

    # The simulated antenna follows the spot's station, now and on every change.
    :ok = Phoenix.PubSub.subscribe(Station.PubSub, "config")
    follow(twin, r.id, Station.Config.spot().station)

    if wait_until(fn -> Station.Radio.status().sync != nil end, 30_000),
      do: Mix.shell().info("Station #{hex} ready"),
      else: Mix.shell().error("Station #{hex}: no modem link after 30 s")

    serve(iex?, twin, r.id, others)
  end

  # IEx owns stdin and starts its shell only once this task returns, so only
  # a station attached to a twin running elsewhere can run under it.
  defp iex?(opts) do
    iex? = Code.ensure_loaded?(IEx) and IEx.started?()

    if iex? and (is_nil(opts[:attach]) or opts[:all_stations]),
      do: Mix.raise("under IEx, attach to a running twin: --attach <control> (`just twin`)")

    iex?
  end

  # One set of asset watchers is enough: the attached VMs serve what the
  # first one builds, unless one of them is the first (`--watch`).
  defp put_endpoint(port, watch?) do
    endpoint =
      Keyword.merge(Application.get_env(:station, StationWeb.Endpoint, []),
        server: true,
        http: [ip: {0, 0, 0, 0}, port: port]
      )

    endpoint =
      if watch?,
        do: endpoint,
        else: Keyword.merge(endpoint, watchers: [], code_reloader: false)

    Application.put_env(:station, StationWeb.Endpoint, endpoint)
  end

  # Under IEx the shell starts when this returns, so a process of its own
  # follows the spot; otherwise stdin carries twin commands.
  defp serve(true, twin, id, others) do
    :ok = Phoenix.PubSub.unsubscribe(Station.PubSub, "config")

    {:ok, _} =
      Task.start(fn ->
        :ok = Phoenix.PubSub.subscribe(Station.PubSub, "config")
        wait(twin, id, others)
      end)

    :ok
  end

  defp serve(false, twin, id, others) do
    {:ok, _} = Task.start(fn -> relay_stdin(twin) end)
    Process.flag(:trap_exit, true)
    wait(twin, id, others)
  end

  defp start_twin(args, opts) do
    scenario =
      List.first(args) || Mix.raise("usage: mix station.twin <scenario.toml> [--speed 20]")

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

    case Station.Twin.start(
           scenario: Path.expand(scenario),
           speed: opts[:speed] || 20,
           cmd: opts[:sim_cmd],
           args: terrain_args
         ) do
      {:ok, t} -> t
      {:error, e} -> Mix.raise("twin failed: #{inspect(e)}")
    end
  end

  defp attach(url) do
    case Station.Twin.attach(url) do
      {:ok, t} -> t
      {:error, e} -> Mix.raise("cannot attach to the twin at #{url}: #{inspect(e)}")
    end
  end

  # One VM per other station receiver, attached to this twin, on the next
  # ports. Their stdin is this VM's port pipe: it closes however this VM
  # ends, and they exit with it.
  defp spawn_others(twin, own_id, port, opts) do
    mix = System.find_executable("mix") || Mix.raise("mix not on PATH")
    stations = for %{kind: "station", id: id} <- twin.receivers, id != own_id, do: id

    for {id, i} <- Enum.with_index(stations, 1) do
      hex = Integer.to_string(id, 16)

      args =
        ["station.twin", "--attach", twin.control, "--station-id", "0x" <> hex] ++
          ["--port", to_string(port + i)] ++ if(opts[:demo_names], do: ["--demo-names"], else: [])

      p =
        Port.open({:spawn_executable, mix}, [
          :binary,
          :exit_status,
          :use_stdio,
          :stderr_to_stdout,
          {:line, 65_536},
          args: args,
          cd: File.cwd!(),
          env: [{~c"BEACON_DB", false}, {~c"PORT", false}]
        ])

      Mix.shell().info("Station #{hex}: starting on http://localhost:#{port + i}")
      {p, hex}
    end
  end

  # p10: allow R1 -- polls until the condition holds or the deadline passes (development task) (ADR 0075).
  defp wait_until(fun, ms) do
    cond do
      fun.() ->
        true

      ms <= 0 ->
        false

      true ->
        Process.sleep(100)
        wait_until(fun, ms - 100)
    end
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
      # An attached station ends with the VM that started it.
      :eof when twin.port == nil ->
        System.halt(0)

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
  defp wait(twin, id, others) do
    port = twin.port

    receive do
      {^port, {:exit_status, s}} ->
        Mix.raise("twin exited with status #{s}")

      {^port, {:data, {:eol, line}}} ->
        require Logger
        Logger.debug("twin: " <> line)
        wait(twin, id, others)

      {p, {:data, {:eol, line}}} when is_map_key(others, p) ->
        IO.puts("[#{others[p]}] " <> line)
        wait(twin, id, others)

      {p, {:exit_status, s}} when is_map_key(others, p) ->
        Mix.shell().error("Station #{others[p]} exited with status #{s}")
        wait(twin, id, Map.delete(others, p))

      {:spot_changed, spot} ->
        follow(twin, id, spot.station)
        wait(twin, id, others)

      _ ->
        wait(twin, id, others)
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

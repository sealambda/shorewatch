defmodule Station.Twin do
  @moduledoc """
  Client for the digital twin (`sim twin`, ADR 0006), used by
  `mix station.twin` and by end-to-end tests.

      {:ok, twin} = Station.Twin.start(scenario: "../scenarios/x.toml", speed: 20)
      Station.Twin.apply_station_env(twin)        # BEACON_MODEM / time scale / key / station id
      Station.Twin.command(twin, "sos 7")
      Station.Twin.state(twin)

  The twin's stdout carries JSON lines: one `receiver` per station / RIB, then
  `ready` with the control URL. Later lines are logged at debug level.

  Another station host attaches to a running twin with `attach/1`, which reads
  the same lines from `GET /discovery`: one twin, one station VM per station
  receiver (14.10, ADR 0137).
  """

  defstruct [:port, :os_pid, :control, :speed, :key, :spot, receivers: [], log: []]

  @default_cmd "cargo run -q --release --manifest-path ../rust/Cargo.toml -p beacon-sim --bin sim --"

  @doc """
  Starts the twin and waits for `ready`.

  Options: `:scenario` (path), `:speed` (default 20), `:cmd` (shell command
  prefix, default `#{@default_cmd}` or `BEACON_SIM_CMD`), `:args` (extra
  arguments), `:timeout` (ms, default 600_000 to allow a first cargo build).
  """
  def start(opts) do
    cmd = Keyword.get(opts, :cmd) || System.get_env("BEACON_SIM_CMD") || @default_cmd
    scenario = Keyword.fetch!(opts, :scenario)
    speed = Keyword.get(opts, :speed, 20)
    extra = Keyword.get(opts, :args, [])

    # --exit-on-eof: the port's pipe closes however this VM ends, Ctrl-C and
    # kill -9 included, so the simulator never outlives the station.
    line =
      Enum.join(
        [
          cmd,
          "twin",
          shell_quote(scenario),
          "--speed",
          to_string(speed),
          "--exit-on-eof" | extra
        ],
        " "
      )

    sh = System.find_executable("sh")

    port =
      Port.open({:spawn_executable, sh}, [
        :binary,
        :exit_status,
        :use_stdio,
        :stderr_to_stdout,
        {:line, 65_536},
        args: ["-c", "exec " <> line],
        cd: Keyword.get(opts, :cd, File.cwd!())
      ])

    {:os_pid, os_pid} = Port.info(port, :os_pid)
    await_ready(%__MODULE__{port: port, os_pid: os_pid}, Keyword.get(opts, :timeout, 600_000))
  end

  defp shell_quote(s), do: "'" <> String.replace(s, "'", "'\\''") <> "'"

  defp await_ready(twin, timeout) do
    deadline = System.monotonic_time(:millisecond) + timeout
    loop(twin, deadline)
  end

  # p10: allow R1 -- tail recursion that ends at the deadline, the ready line or the twin's exit (ADR 0075).
  defp loop(twin, deadline) do
    remaining = max(0, deadline - System.monotonic_time(:millisecond))
    port = twin.port

    receive do
      {^port, {:data, {:eol, line}}} ->
        case parse_line(line) do
          {:receiver, r} ->
            loop(%{twin | receivers: twin.receivers ++ [r]}, deadline)

          {:ready, r} ->
            {:ok, %{twin | control: r.control, speed: r.speed, key: r.key, spot: r.spot}}

          :other ->
            loop(%{twin | log: Enum.take([line | twin.log], 50)}, deadline)
        end

      {^port, {:data, {:noeol, _}}} ->
        loop(twin, deadline)

      {^port, {:exit_status, status}} ->
        {:error, {:twin_exited, status, Enum.reverse(twin.log)}}
    after
      remaining -> {:error, {:timeout, Enum.reverse(twin.log)}}
    end
  end

  @doc "Parses one stdout line of the twin."
  def parse_line(line) do
    case Jason.decode(line) do
      {:ok, m} -> parse_event(m)
      _ -> :other
    end
  end

  defp parse_event(%{"event" => "receiver"} = m) do
    slot = if m["no_position_slot"] == "deferred", do: :deferred, else: :own
    {:receiver, %{kind: m["kind"], id: m["id"], pty: m["pty"], no_position_slot: slot}}
  end

  defp parse_event(%{"event" => "ready"} = m) do
    {:ready,
     %{control: m["control"], speed: (m["speed"] || 1) * 1.0, key: m["key"], spot: m["spot"]}}
  end

  defp parse_event(_), do: :other

  @doc """
  Attaches to a twin another process started, from its control URL: no port
  of its own, so `stop/1` leaves the twin running.
  """
  def attach(control) do
    with {:ok, 200, body} <- request(:get, control <> "/discovery", nil),
         {:ok, lines} when is_list(lines) <- Jason.decode(body),
         events = Enum.map(lines, &parse_event/1),
         {:ready, r} <- List.last(events) do
      receivers = for {:receiver, x} <- events, do: x

      {:ok,
       %__MODULE__{
         control: r.control,
         speed: r.speed,
         key: r.key,
         spot: r.spot,
         receivers: receivers
       }}
    else
      err -> {:error, {:discovery, err}}
    end
  end

  @doc "The station receiver (by `id`, else the first station)."
  def station_receiver(twin, id \\ nil) do
    Enum.find(twin.receivers, &(&1.kind == "station" and (is_nil(id) or &1.id == id)))
  end

  @doc """
  Points this station at the twin: modem pty, rule-clock scale, key and
  station ID. Call before the pipeline starts (or reconnect the Radio).
  """
  def apply_station_env(twin, id \\ nil) do
    r = station_receiver(twin, id) || raise "twin has no station receiver"
    Application.put_env(:station, :modem_device, r.pty)
    Application.put_env(:station, :time_scale, twin.speed)
    Application.put_env(:station, :station_id, r.id)

    # The scenario's spot, with every station's area (14.10), and this
    # station's slot for frames in no area.
    if twin.spot, do: Application.put_env(:station, :spot_file, twin.spot)

    Application.put_env(
      :station,
      Station.Responder,
      Keyword.put(
        Application.get_env(:station, Station.Responder, []),
        :no_position_slot,
        r.no_position_slot
      )
    )

    if twin.key,
      do: Application.put_env(:station, :community_key, Base.decode16!(twin.key, case: :mixed))

    r
  end

  @doc "Sends one control command (`sos 7`, `kill 12`, …)."
  def command(twin, line) do
    case request(:post, twin.control <> "/cmd", line) do
      {:ok, 200, body} -> {:ok, Jason.decode!(body)}
      {:ok, status, body} -> {:error, {status, body}}
      err -> err
    end
  end

  @doc """
  The control line that puts the twin's station receiver `id` where the spot's
  station is (spec 11.4, ADR 0135), or `nil` when the spot station has no height.
  """
  def move_command(id, spot_station) do
    case Station.Coverage.station(spot_station) do
      %{lat: lat, lon: lon, height_m: h, above_water: w} ->
        ref = if w, do: "water", else: "surface"
        "station 0x#{Integer.to_string(id, 16)} at #{lat} #{lon} #{h} #{ref}"

      nil ->
        nil
    end
  end

  @doc "World state from `GET /state`."
  def state(twin) do
    with {:ok, 200, body} <- request(:get, twin.control <> "/state", nil),
         do: {:ok, Jason.decode!(body)}
  end

  def stop(%__MODULE__{port: nil}), do: :ok

  def stop(%__MODULE__{port: port, os_pid: os_pid}) do
    if Port.info(port), do: Port.close(port)
    # The twin may already have exited, and then kill fails: nothing to stop.
    _ = System.cmd("kill", [to_string(os_pid)], stderr_to_stdout: true)
    :ok
  end

  defp request(method, url, body) do
    {:ok, _} = Application.ensure_all_started(:inets)
    url = String.to_charlist(url)

    req =
      case method do
        :get -> {url, []}
        :post -> {url, [], ~c"text/plain", body}
      end

    case :httpc.request(method, req, [timeout: 10_000], body_format: :binary) do
      {:ok, {{_, status, _}, _headers, resp}} -> {:ok, status, resp}
      {:error, e} -> {:error, e}
    end
  end
end

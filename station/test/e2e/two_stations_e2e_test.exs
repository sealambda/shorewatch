defmodule Station.E2E.TwoStationsTest do
  @moduledoc """
  End to end (spec 14.10, 16, ADR 0137): two stations of one operator against
  one `sim twin` at 20×, each on its own simulated modem.

  Station A (0xF00001, west of 9.35° E) runs in this VM. Station B (0xF00002,
  east) is a second VM, `mix station.twin --attach` in the dev environment,
  serving its own dashboard. Who answered is read from the twin's `seen`
  log, which names the station whose SEEN the tag accepted.
  """
  use ExUnit.Case, async: false

  @moduletag :e2e
  @moduletag :capture_log
  @moduletag timeout: 600_000

  alias Station.{Events, Twin}

  @speed 20
  @scenario Path.expand("../../../scenarios/two-stations/two-stations.toml", __DIR__)
  @a 0xF00001
  @b 0xF00002
  @b_port 4142

  setup do
    {:ok, twin} =
      Twin.start(
        scenario: @scenario,
        speed: @speed,
        cd: Path.expand("../..", __DIR__),
        args: ["--log"]
      )

    on_exit(fn -> Twin.stop(twin) end)

    Station.DataCase.setup_sandbox(%{async: false, ownership_timeout: 900_000})
    env = Application.get_all_env(:station)
    on_exit(fn -> Application.put_all_env(station: env) end)
    Twin.apply_station_env(twin, @a)
    Station.Clock.init(mode: :system, time_scale: twin.speed)
    for child <- Station.Application.pipeline_children(), do: start_supervised!(child)
    assert [_, _] = Station.Config.spot().areas, "A loads the scenario's areas"

    b = start_b(twin)
    on_exit(fn -> stop_b(b) end)

    assert wait_for(fn -> Station.Radio.status().sync != nil end, 10_000)
    {:ok, 200, _} = get("http://127.0.0.1:#{@b_port}/")
    %{twin: twin}
  end

  test "each station answers in its own area, and the other holds back", %{twin: twin} do
    {west, east} = riders(twin)
    {:ok, _} = Twin.command(twin, "sos #{west}")
    {:ok, _} = Twin.command(twin, "sos #{east}")

    seen = collect_seen(twin, &(Map.has_key?(&1, west) and Map.has_key?(&1, east)), 60_000)
    assert hd(seen[west])["from"] == @a, "the west tag's first SEEN is A's"
    assert hd(seen[east])["from"] == @b, "the east tag's first SEEN is B's, from its own VM"

    # A never answered in B's area in its own slot; at most it stepped in.
    Station.Store.flush()

    for %{payload: p} <- Events.by_kind(:seen_tx) do
      want = if p["target_id"] == east, do: "deferred", else: "own"
      assert p["slot"] == want, inspect(p)
    end

    assert Station.Responder.status().rejected == %{}
  end

  test "with B deaf, A steps in after seen_defer_s, in the deferred slot", %{twin: twin} do
    {_west, east} = riders(twin)
    {:ok, _} = Twin.command(twin, "modem 0x#{Integer.to_string(@b, 16)} deaf 900")
    {:ok, %{"t_ms" => t0}} = Twin.state(twin)
    {:ok, _} = Twin.command(twin, "sos #{east}")

    [first | _] = collect_seen(twin, &Map.has_key?(&1, east), 90_000)[east]
    assert first["from"] == @a
    assert first["t_ms"] - t0 >= 10_000, "A waited for the owner first"

    Station.Store.flush()
    slots = for %{payload: %{"target_id" => ^east} = p} <- Events.by_kind(:seen_tx), do: p["slot"]
    assert slots != [] and Enum.all?(slots, &(&1 == "deferred"))
  end

  # A rider well inside each area right now; the scenario starts them on the
  # water on both sides.
  defp riders(twin) do
    {:ok, %{"tags" => tags}} = Twin.state(twin)
    riding = Enum.filter(tags, &(&1["state"] in ["RIDING", "STOPPED"]))
    west = Enum.find(riding, &(&1["lon"] < 9.345))
    east = Enum.find(riding, &(&1["lon"] > 9.36))
    assert west && east, "riders on both sides: #{inspect(Enum.map(tags, & &1["lon"]))}"
    {west["rider"], east["rider"]}
  end

  # The twin's `seen` log lines, by rider, oldest first, until `done?` holds.
  defp collect_seen(twin, done?, timeout_ms) do
    deadline = System.monotonic_time(:millisecond) + timeout_ms
    collect_seen(twin, done?, deadline, %{})
  end

  # p10: allow R1 -- tail recursion that ends at the deadline or once done (ADR 0075).
  defp collect_seen(twin, done?, deadline, acc) do
    port = twin.port
    left = max(0, deadline - System.monotonic_time(:millisecond))

    if done?.(acc) do
      acc
    else
      receive do
        {^port, {:data, {:eol, line}}} ->
          case Jason.decode(line) do
            {:ok, %{"event" => "seen", "rider" => r} = e} ->
              collect_seen(twin, done?, deadline, Map.update(acc, r, [e], &(&1 ++ [e])))

            _ ->
              collect_seen(twin, done?, deadline, acc)
          end
      after
        left -> flunk("no SEEN in time: #{inspect(acc)}")
      end
    end
  end

  # Station B: a second VM attached to the twin (dev build), ready once its
  # modem link is up.
  defp start_b(twin) do
    mix = System.find_executable("mix")
    db = Path.join(System.tmp_dir!(), "two_stations_b_#{System.unique_integer([:positive])}.db")

    port =
      Port.open({:spawn_executable, mix}, [
        :binary,
        :exit_status,
        :use_stdio,
        :stderr_to_stdout,
        {:line, 65_536},
        args: ~w(station.twin --attach #{twin.control} --station-id 0xF00002 --port #{@b_port}),
        cd: Path.expand("../..", __DIR__),
        env: [{~c"MIX_ENV", ~c"dev"}, {~c"BEACON_DB", String.to_charlist(db)}]
      ])

    {:os_pid, os_pid} = Port.info(port, :os_pid)
    await_b(port, System.monotonic_time(:millisecond) + 300_000, [])
    {port, os_pid, db}
  end

  # p10: allow R1 -- tail recursion that ends at B's ready line, its exit or the deadline (ADR 0075).
  defp await_b(port, deadline, log) do
    left = max(0, deadline - System.monotonic_time(:millisecond))

    receive do
      {^port, {:data, {:eol, line}}} ->
        if line =~ "Station F00002 ready",
          do: :ok,
          else: await_b(port, deadline, Enum.take([line | log], 40))

      {^port, {:data, {:noeol, _}}} ->
        await_b(port, deadline, log)

      {^port, {:exit_status, s}} ->
        flunk("station B exited #{s}:\n" <> Enum.join(Enum.reverse(log), "\n"))
    after
      left -> flunk("station B not ready:\n" <> Enum.join(Enum.reverse(log), "\n"))
    end
  end

  defp stop_b({port, os_pid, db}) do
    # Closing its stdin ends it (`--attach`); kill in case it hangs.
    if Port.info(port), do: Port.close(port)
    _ = System.cmd("kill", [to_string(os_pid)], stderr_to_stdout: true)
    Enum.each([db, db <> "-wal", db <> "-shm"], &File.rm/1)
  end

  defp get(url) do
    {:ok, _} = Application.ensure_all_started(:inets)

    case :httpc.request(:get, {String.to_charlist(url), []}, [timeout: 10_000],
           body_format: :binary
         ) do
      {:ok, {{_, status, _}, _, body}} -> {:ok, status, body}
      err -> err
    end
  end

  defp wait_for(fun, timeout_ms) do
    deadline = System.monotonic_time(:millisecond) + timeout_ms
    do_wait(fun, deadline)
  end

  # p10: allow R1 -- polls until the condition holds or the deadline passes (ADR 0075).
  defp do_wait(fun, deadline) do
    cond do
      fun.() -> true
      System.monotonic_time(:millisecond) > deadline -> false
      true -> Process.sleep(100) && do_wait(fun, deadline)
    end
  end
end

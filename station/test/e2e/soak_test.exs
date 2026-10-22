defmodule Station.E2E.SoakTest do
  @moduledoc """
  Soak (spec 16): a school day of twin time against the station, with a fault
  each hour, watching what short e2e tests cannot see: memory that keeps
  growing, a mailbox that keeps filling, a pipeline process that restarts.

  Run with `just soak` (`mix test --only soak`); it stays out of CI. Wall time
  is `BEACON_SOAK_HOURS` (default 8) × 3600 / `BEACON_SOAK_SPEED` (default
  20) seconds: 24 minutes by default.

  The database runs in the test sandbox, one transaction for the whole day,
  so the soak says nothing about the database's size or speed.
  """
  use ExUnit.Case, async: false

  # Not :capture_log: it would hold a whole day of log lines in memory, and
  # count them against the station.
  @moduletag :soak
  @moduletag timeout: :infinity

  alias Station.{Tracker, Twin}

  # No scheduled events: the fleet rides all day, and the faults below are
  # the only incidents.
  @scenario Path.expand("../../../scenarios/e2e/upper-como-30-riders-no-rib.toml", __DIR__)
  @hour_ms 3_600_000

  # One fault per simulated hour, cycling: rider events, tag faults (11.2)
  # and modem faults (11.8).
  @faults [
    "sos 3",
    "crash 5",
    "modem 0xF00001 reboot",
    "babble 7",
    "reset 9",
    "kill 11",
    "modem 0xF00001 deaf 60",
    "flash_fail 13"
  ]

  # Initial guesses: a mailbox this long is a process falling behind, and
  # memory past this multiple of the first hour's is a leak.
  @max_queue 1_000
  @max_growth 2.0

  setup do
    level = Logger.level()
    Logger.configure(level: :error)
    on_exit(fn -> Logger.configure(level: level) end)
    hours = env_int("BEACON_SOAK_HOURS", 8)
    speed = env_int("BEACON_SOAK_SPEED", 20)

    {:ok, twin} =
      Twin.start(scenario: @scenario, speed: speed, cd: Path.expand("../..", __DIR__))

    on_exit(fn -> Twin.stop(twin) end)

    Station.DataCase.setup_sandbox(%{async: false, ownership_timeout: :infinity})
    env = Application.get_all_env(:station)
    on_exit(fn -> Application.put_all_env(station: env) end)
    Twin.apply_station_env(twin)
    Station.Clock.init(mode: :system, time_scale: twin.speed)
    for child <- Station.Application.pipeline_children(), do: start_supervised!(child)

    %{twin: twin, hours: hours, wall_hour_ms: div(@hour_ms, speed)}
  end

  test "a school day keeps memory, mailboxes and the pipeline steady", ctx do
    pids = pipeline_pids()
    assert map_size(pids) > 0

    samples =
      for hour <- 1..ctx.hours do
        Process.sleep(ctx.wall_hour_ms)
        fault = Enum.at(@faults, rem(hour - 1, length(@faults)))
        {:ok, _} = Twin.command(ctx.twin, fault)
        sample(hour, fault)
      end

    IO.puts(report(samples))

    for s <- samples do
      assert s.max_queue < @max_queue, "hour #{s.hour}: #{inspect(s.queue_owner)} fell behind"
    end

    first = hd(samples).memory
    last = List.last(samples).memory

    assert last <= first * @max_growth,
           "memory grew from #{mb(first)} to #{mb(last)} MB"

    assert pipeline_pids() == pids, "a pipeline process restarted"

    # Still hearing the fleet at the end of the day.
    assert Enum.count(Tracker.all(), &recent?/1) >= 10
  end

  defp sample(hour, fault) do
    {owner, queue} =
      Process.list()
      |> Enum.map(&{&1, Process.info(&1, :message_queue_len)})
      |> Enum.flat_map(fn
        {pid, {:message_queue_len, n}} -> [{pid, n}]
        _ -> []
      end)
      |> Enum.max_by(&elem(&1, 1))

    # Garbage first, so the figures are what is held, not what is pending.
    Enum.each(Process.list(), &:erlang.garbage_collect/1)

    %{
      hour: hour,
      fault: fault,
      memory: :erlang.memory(:total),
      by_kind: Map.new([:processes, :binary, :ets, :system], &{&1, :erlang.memory(&1)}),
      top: top_processes(3),
      processes: length(Process.list()),
      max_queue: queue,
      queue_owner: Process.info(owner, :registered_name),
      tags: length(Tracker.all()),
      riding: Enum.count(Tracker.all(), &(&1.frame.state == :riding))
    }
  end

  defp report(samples) do
    header = "hour  memory MB  processes  max queue  tags  riding  fault injected"

    rows =
      for s <- samples do
        :io_lib.format("~4w  ~9.1f  ~9w  ~9w  ~4w  ~6w  ~s", [
          s.hour,
          s.memory / 1_048_576,
          s.processes,
          s.max_queue,
          s.tags,
          s.riding,
          s.fault
        ])
      end

    last = List.last(samples)
    kinds = fn s -> Enum.map_join(s.by_kind, ", ", fn {k, v} -> "#{k} #{mb(v)} MB" end) end

    top =
      Enum.map_join(last.top, ", ", fn {name, bytes} -> "#{inspect(name)} #{mb(bytes)} MB" end)

    Enum.join(
      [header | rows] ++
        [
          "hour 1: #{kinds.(hd(samples))}",
          "at the end: #{kinds.(last)}",
          "largest processes: #{top}"
        ],
      "\n"
    )
  end

  defp top_processes(n) do
    Process.list()
    |> Enum.flat_map(fn pid ->
      case Process.info(pid, [:memory, :registered_name, :initial_call]) do
        [memory: m, registered_name: [], initial_call: c] -> [{c, m}]
        [memory: m, registered_name: name, initial_call: _] -> [{name, m}]
        nil -> []
      end
    end)
    |> Enum.sort_by(&elem(&1, 1), :desc)
    |> Enum.take(n)
  end

  defp pipeline_pids do
    for m <- Station.Application.pipeline_children(),
        pid = Process.whereis(m),
        into: %{},
        do: {m, pid}
  end

  defp recent?(tag) do
    Station.Clock.now_ms() - tag.last_seen_ms < 120_000
  end

  defp mb(bytes), do: Float.round(bytes / 1_048_576, 1)

  defp env_int(name, default) do
    case System.get_env(name) do
      nil -> default
      v -> String.to_integer(v)
    end
  end
end

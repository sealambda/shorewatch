defmodule Station.PipelineTest do
  @moduledoc """
  The receive pipeline's own supervisor (spec 14.7 "Restart recovery",
  ADR 0024): `rest_for_one` in start order, so a crashed process restarts
  every process after it and the pipeline comes back consistent.
  """
  use ExUnit.Case, async: false

  import Station.PipelineCase
  alias Station.{Alerts, Clock, FakeModem, Radio, Tracker}

  @moduletag :capture_log

  @a 0x000091
  @b 0x000092
  @on_water [lat: 46.15, lon: 9.35]

  setup do
    Station.DataCase.setup_sandbox(%{async: false})
    Clock.init(mode: :manual)
    Clock.set(1_000_000)

    fake = start_supervised!({FakeModem, []})
    # Every restarted Radio opens the configured modem by itself.
    Application.put_env(:station, :modem_device, {:fake, fake})
    on_exit(fn -> Application.put_env(:station, :modem_device, nil) end)

    Station.Roster.refresh_names()
    start_supervised!(Station.Pipeline)
    settle()
    %{fake: fake}
  end

  defp pids do
    Station.Pipeline
    |> Supervisor.which_children()
    |> Map.new(fn {id, pid, _, _} -> {id, pid} end)
  end

  defp crash(child) do
    before = pids()
    Process.exit(Process.whereis(child), :kill)

    # The last child is started last: once it is back, all of them are.
    assert eventually(fn ->
             pid = Process.whereis(Station.Janitor)
             pid != nil and pid != before[Station.Janitor]
           end)

    settle()
    {before, pids()}
  end

  defp new_txs(fake, n), do: Enum.drop(seen_txs(fake), n)

  # A in SOS with an operator Responding (acknowledged), B in tag ALERT (not).
  defp two_emergencies(fake) do
    receive_frame(fake, position_frame(@a, 1, [state: :sos] ++ @on_water), 1_000_000)
    receive_frame(fake, position_frame(@b, 1, [state: :alert] ++ @on_water), 1_100_000)
    [sos] = Alerts.open_for(@a)
    {:ok, _} = Alerts.responding(sos.id, "anna")
    settle()
    assert Station.Alarm.current() == :alert
    Alerts.list_open() |> Enum.map(& &1.id) |> Enum.sort()
  end

  test "the pipeline starts connected to the configured modem", %{fake: fake} do
    assert %{status: :connected} = Radio.status()
    assert Enum.any?(FakeModem.received(fake), &match?({:config, _}, &1))
    assert Supervisor.count_children(Station.Pipeline).active == 11
  end

  test "a crashed Tracker restarts every later process; state comes back consistent", %{
    fake: fake
  } do
    open = two_emergencies(fake)
    # More than one batch interval later (ADR 0023).
    Station.Store.flush()

    {before, now} = crash(Station.Tracker)

    for child <- [Station.Config, Station.Store],
        do: assert(now[child] == before[child], "#{inspect(child)} keeps running")

    for child <-
          ~w(Tracker Alarm Responder Alerts Rules Ingest Radio Janitor Shore)a
          |> Enum.map(&Module.concat(Station, &1)),
        do: assert(now[child] != before[child], "#{inspect(child)} restarts")

    # Tags, alerts and the alarm are back; the Radio reopened the modem.
    assert Tracker.get(@a).frame.state == :sos
    assert Alerts.list_open() |> Enum.map(& &1.id) |> Enum.sort() == open
    assert Station.Alarm.current() == :alert
    assert %{status: :connected} = Radio.status()

    # A acknowledged level 1, so only the operator's level 2 is still owed.
    n = length(seen_txs(fake))
    acked = [fix_valid: true, seen_received: true]

    receive_frame(
      fake,
      position_frame(@a, 2, [state: :sos, flags: acked] ++ @on_water),
      6_000_000
    )

    assert [%{seen: %{target_id: @a, target_seq: 2, level: 2}}] = new_txs(fake, n)

    # The replay window survived: an old frame is still a duplicate.
    receive_frame(fake, position_frame(@b, 1, [state: :alert] ++ @on_water), 7_000_000)
    assert Station.Ingest.stats().duplicates == 1
    assert length(new_txs(fake, n)) == 1
  end

  test "replay windows not yet flushed by Store survive a Tracker crash (ADR 0023, 0024)", %{
    fake: fake
  } do
    # No explicit Store.flush: the windows are still only in Store's buffer.
    receive_frame(fake, position_frame(@b, 1, [state: :alert] ++ @on_water), 1_000_000)
    n = length(seen_txs(fake))

    crash(Station.Tracker)

    receive_frame(fake, position_frame(@b, 1, [state: :alert] ++ @on_water), 2_000_000)
    assert Station.Ingest.stats().duplicates == 1, "the replayed frame is a duplicate"
    assert new_txs(fake, n) == [], "and is not answered"
  end

  test "a crash of a later process leaves the earlier ones and their state alone", %{fake: fake} do
    open = two_emergencies(fake)
    received = Tracker.get(@a).received

    {before, now} = crash(Station.Alerts)

    for child <- [
          Station.Config,
          Station.Store,
          Station.Tracker,
          Station.Alarm,
          Station.Responder
        ],
        do: assert(now[child] == before[child], "#{inspect(child)} keeps running")

    for child <- [Station.Alerts, Station.Rules, Station.Ingest, Station.Radio, Station.Janitor],
        do: assert(now[child] != before[child], "#{inspect(child)} restarts")

    assert Tracker.get(@a).received == received, "the Tracker's live state is untouched"
    assert Alerts.list_open() |> Enum.map(& &1.id) |> Enum.sort() == open
    assert Station.Alarm.current() == :alert

    # Frames flow end to end again.
    receive_frame(fake, position_frame(0x93, 1, [state: :sos] ++ @on_water), 8_000_000)
    assert [%{rule: "sos"}] = Alerts.open_for(0x93)
    assert List.last(seen_txs(fake)).seen.target_id == 0x93
  end
end

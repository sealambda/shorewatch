defmodule Station.RestartTest do
  @moduledoc """
  Restart recovery (spec 14.7, ADR 0024) and radio-down (14.2, ADR 0025).

  A restart stops every pipeline process and starts it again on the same
  database, as a reboot or a crash of `Station.Pipeline` would. Open alerts,
  the alarm, an operator's Responding and the lost-contact clocks must all
  survive it, and time the station was down must not count as silence.
  """
  use Station.PipelineCase

  @a 0x000051
  @b 0x000052
  @c 0x000053
  @on_water [lat: 46.15, lon: 9.35]

  @no_modem "/dev/rescue-beacon-test-no-such-modem"

  defp restart_pipeline(fake, gap_ms \\ 0, opts \\ []) do
    Station.Store.flush()

    for child <- Enum.reverse(Station.Application.pipeline_children()) do
      :ok = stop_supervised(child)
    end

    # Time passes while the station is down; it must not count as silence.
    Clock.advance(gap_ms)

    for child <- Station.Application.pipeline_children(), do: start_supervised!(child)
    connect(Keyword.get(opts, :modem, {:fake, fake}))
  end

  # A crash of `child` under `Station.Pipeline` (rest_for_one): it and every
  # process started after it restart; the earlier ones keep their state.
  defp crash_restart(child, fake, opts) do
    after_it = Enum.drop_while(Station.Application.pipeline_children(), &(&1 != child))
    for c <- Enum.reverse(after_it), do: :ok = stop_supervised(c)
    for c <- after_it, do: start_supervised!(c)
    connect(Keyword.get(opts, :modem, {:fake, fake}))
  end

  # The configured modem device, opened at start; a missing one keeps failing.
  defp connect(@no_modem) do
    ExUnit.CaptureLog.capture_log(fn -> assert {:error, _} = Radio.connect(@no_modem) end)
    settle()
  end

  defp connect(device) do
    :ok = Radio.connect(device)
    settle()
  end

  defp station_id, do: Station.Config.station_id()

  # A in SOS keeps transmitting every 5 s; B rides off and goes silent.
  defp sos_and_silent_rider(fake) do
    receive_frame(fake, position_frame(@a, 1, [state: :sos] ++ @on_water), 1_000_000)
    receive_frame(fake, position_frame(@b, 1, state: :riding, lat: 46.145, lon: 9.345), 1_100_000)

    for k <- 2..27 do
      advance(5_000)
      flags = [fix_valid: true, seen_received: true]

      receive_frame(
        fake,
        position_frame(@a, k, [state: :sos, flags: flags] ++ @on_water),
        k * 5_000_000
      )
    end

    # B has been silent for 130 s.
    open = Alerts.list_open()
    assert %{level: "sos"} = Enum.find(open, &(&1.device_id == @a))
    assert %{rule: "lost_contact", level: "watch"} = Enum.find(open, &(&1.device_id == @b))
    open
  end

  test "open alerts, the alarm and lost contact survive a restart", %{fake: fake} do
    before = sos_and_silent_rider(fake) |> Enum.map(& &1.id) |> Enum.sort()
    assert Station.Alarm.current() == :sos

    restart_pipeline(fake)
    advance(1_000)

    assert Alerts.list_open() |> Enum.map(& &1.id) |> Enum.sort() == before,
           "a restart must not close or re-raise alerts"

    assert Station.Alarm.current() == :sos, "the alarm sounds again after a restart"
    assert Tracker.get(@b).frame.state == :riding, "the silent tag's last frame is restored"

    # B keeps counting listening time from 131 s: ALERT once it reaches 300 s.
    advance(160_000)
    assert %{level: "watch"} = Enum.find(Alerts.list_open(), &(&1.device_id == @b))
    advance(10_000)
    assert %{level: "alert"} = Enum.find(Alerts.list_open(), &(&1.device_id == @b))
  end

  test "time the station was down does not count as silence", %{fake: fake} do
    sos_and_silent_rider(fake)

    # Ten minutes down: without the rule, B would be at 730 s, far past ALERT.
    restart_pipeline(fake, 600_000)
    advance(1_000)

    assert %{rule: "lost_contact", level: "watch"} =
             Enum.find(Alerts.list_open(), &(&1.device_id == @b))
  end

  test "an operator's Responding is re-sent after a restart", %{fake: fake} do
    receive_frame(fake, position_frame(@a, 1, [state: :sos] ++ @on_water), 1_000_000)
    [alert] = Alerts.open_for(@a)
    {:ok, _} = Alerts.responding(alert.id, "anna")
    settle()

    restart_pipeline(fake)
    n = length(seen_txs(fake))

    # The tag heard level 1 but not level 2 yet: it must get level 2.
    flags = [fix_valid: true, seen_received: true]

    receive_frame(
      fake,
      position_frame(@a, 2, [state: :sos, flags: flags] ++ @on_water),
      6_000_000
    )

    assert [%{seen: %{level: 2, target_seq: 2}}] = Enum.drop(seen_txs(fake), n)
  end

  # ADR 0075 #1: the Tracker survives a Responder crash with the tag's episode
  # at 1; the restarted Responder must store Responding under that episode.
  test "an operator's Responding survives a crash of the Responder alone", %{fake: fake} do
    receive_frame(fake, position_frame(@a, 1, [state: :sos] ++ @on_water), 1_000_000)
    [alert] = Alerts.open_for(@a)
    {:ok, _} = Alerts.responding(alert.id, "anna")
    settle()

    crash_restart(Station.Responder, fake, [])
    n = length(seen_txs(fake))

    flags = [fix_valid: true, seen_received: true]

    receive_frame(
      fake,
      position_frame(@a, 2, [state: :sos, flags: flags] ++ @on_water),
      6_000_000
    )

    assert [%{seen: %{level: 2, target_seq: 2}}] = Enum.drop(seen_txs(fake), n)
  end

  test "the last known battery outlives an unknown reading and a restart (ADR 0090)", %{
    fake: fake
  } do
    low = [state: :riding, battery: 3, flags: [fix_valid: true, low_battery: true]] ++ @on_water
    receive_frame(fake, position_frame(@a, 1, low), 1_000_000, snr_x10: 40)

    receive_frame(
      fake,
      position_frame(@a, 2, [state: :riding, battery: 255] ++ @on_water),
      2_000_000,
      snr_x10: -60
    )

    assert Tracker.get(@a).last_battery == {3, true}
    # The link history keeps every frame, newest first (ADR 0091).
    assert Enum.map(Tracker.get(@a).link, & &1.snr) == [-6.0, 4.0]

    restart_pipeline(fake)
    assert Tracker.get(@a).last_battery == {3, true}
    assert Enum.map(Tracker.get(@a).link, & &1.snr) == [-6.0, 4.0]
  end

  test "when a state started survives a restart, with no new tag_state event (ADR 0136)", %{
    fake: fake
  } do
    stopped = [state: :stopped] ++ @on_water
    receive_frame(fake, position_frame(@a, 1, [state_age_s: 400] ++ stopped), 1_000_000)
    Clock.advance(20_000)
    receive_frame(fake, position_frame(@a, 2, [state_age_s: 420] ++ stopped), 2_000_000)
    since = Tracker.get(@a).state_since

    restart_pipeline(fake, 60_000)
    assert Tracker.get(@a).state_since == since
    refute Tracker.get(@a).state_since_capped

    Clock.advance(10_000)
    receive_frame(fake, position_frame(@a, 3, [state_age_s: 490] ++ stopped), 3_000_000)
    assert Tracker.get(@a).state_since == since
    Station.Store.flush()
    assert length(Station.Events.by_kind("tag_state")) == 1
  end

  test "a seq jump after a reboot is not counted as lost frames (ADR 0092)", %{fake: fake} do
    riding = [state: :riding] ++ @on_water
    receive_frame(fake, position_frame(@b, 1, riding), 1_000_000, snr_x10: 40)
    # Two beacons lost: 45 s later at 15 s beacons.
    Clock.advance(45_000)
    receive_frame(fake, position_frame(@b, 4, riding), 46_000_000, snr_x10: 40)
    # A reboot 15 s later jumps to the next reserved block.
    Clock.advance(15_000)
    receive_frame(fake, position_frame(@b, 1028, riding), 61_000_000, snr_x10: 40)
    assert Enum.map(Tracker.get(@b).link, & &1.missed) == [0, 2, 0]
  end

  test "a tag with no restored frame keeps its alerts", %{fake: fake} do
    receive_frame(fake, position_frame(@a, 1, [state: :sos] ++ @on_water), 1_000_000)
    [alert] = Alerts.open_for(@a)
    Station.Store.flush()
    # Frames older than the retention period are gone; only the window is left.
    Station.Repo.delete_all(Station.Schema.FrameRow)

    restart_pipeline(fake)
    advance(5_000)

    assert [%{id: id}] = Alerts.open_for(@a)
    assert id == alert.id
  end

  test "listening time after a tag's last frame still counts as silence across a restart", %{
    fake: fake
  } do
    receive_frame(fake, position_frame(@b, 1, state: :riding, lat: 46.145, lon: 9.345), 1_000_000)

    # The station kept listening for 100 s after B's last frame, with no other traffic.
    advance(100_000)
    restart_pipeline(fake)

    advance(19_000)
    assert Alerts.open_for(@b) == []
    advance(2_000)
    assert [%{rule: "lost_contact", level: "watch"}] = Alerts.open_for(@b)
  end

  describe "radio down (ADR 0025)" do
    test "a closed modem link raises one station ALERT and holds lost contact", %{fake: fake} do
      receive_frame(
        fake,
        position_frame(@b, 1, state: :riding, lat: 46.145, lon: 9.345),
        1_000_000
      )

      advance(100_000)
      :ok = Radio.disconnect()

      advance(29_000)
      assert Alerts.open_for(Station.Config.station_id()) == []
      advance(2_000)

      assert [%{rule: "radio_down", level: "alert"}] =
               Alerts.open_for(Station.Config.station_id())

      assert Station.Alarm.current() == :alert

      # Ten minutes deaf: B is not reported lost while the station cannot hear.
      advance(600_000)
      assert Alerts.open_for(@b) == []

      :ok = Radio.connect({:fake, fake})
      receive_frame(fake, position_frame(@c, 1, state: :idle), 900_000_000)
      advance(1_000)
      assert Alerts.open_for(Station.Config.station_id()) == []

      # B was silent 100 s before the outage: WATCH 20 s of listening later.
      advance(15_000)
      assert Alerts.open_for(@b) == []
      advance(6_000)
      assert [%{rule: "lost_contact", level: "watch"}] = Alerts.open_for(@b)
    end

    test "silence from 3 active tags raises radio_down, 2 do not", %{fake: fake} do
      riding = [state: :riding, lat: 46.15, lon: 9.35]
      receive_frame(fake, position_frame(@a, 1, riding), 1_000_000)
      receive_frame(fake, position_frame(@b, 1, riding), 1_100_000)
      advance(61_000)
      assert Alerts.open_for(Station.Config.station_id()) == []

      receive_frame(fake, position_frame(@a, 2, riding), 62_000_000)
      receive_frame(fake, position_frame(@b, 2, riding), 62_100_000)
      receive_frame(fake, position_frame(@c, 1, riding), 62_200_000)
      advance(59_000)
      assert Alerts.open_for(Station.Config.station_id()) == []
      advance(2_000)
      assert [%{rule: "radio_down"}] = Alerts.open_for(Station.Config.station_id())

      # Any frame ends the deaf period and resolves the alert.
      receive_frame(fake, position_frame(@a, 3, riding), 130_000_000)
      advance(1_000)
      assert Alerts.open_for(Station.Config.station_id()) == []
    end

    test "a restart with the modem still unplugged keeps radio_down and its acknowledgement",
         %{fake: fake} do
      receive_frame(
        fake,
        position_frame(@b, 1, state: :riding, lat: 46.145, lon: 9.345),
        1_000_000
      )

      :ok = Radio.disconnect()
      advance(31_000)
      [alert] = Alerts.open_for(station_id())
      {:ok, _} = Alerts.ack(alert.id, "anna")

      restart_pipeline(fake, 0, modem: @no_modem)

      # The first 30 s after the restart cannot tell a dead modem from one
      # still opening; then the station sees the link down itself.
      for _ <- 1..40 do
        advance(1_000)
        assert [%{id: id, acked_at: acked}] = Alerts.open_for(station_id())
        assert id == alert.id, "never closed as restored, never raised again"
        assert acked != nil, "the operator's acknowledgement stands"
      end

      assert Station.Alarm.current() == nil, "acknowledged: the alarm stays quiet"

      # A link fault this run saw clears on the modem's first PONG.
      connect({:fake, fake})
      advance(1_000)
      assert Alerts.open_for(station_id()) == []
      assert Alerts.get(alert.id).notes =~ "radio restored"
    end

    # ADR 0075 #7: a Radio between crash and restart has no link to vouch for.
    test "radio_down and its acknowledgement survive a restart of the Radio", %{fake: fake} do
      :ok = Radio.disconnect()
      advance(31_000)
      [alert] = Alerts.open_for(station_id())
      {:ok, _} = Alerts.ack(alert.id, "anna")

      :ok = stop_supervised(Station.Janitor)
      :ok = stop_supervised(Station.Radio)
      advance(1_000)
      assert [%{id: id, acked_at: acked}] = Alerts.open_for(station_id())
      assert id == alert.id, "not closed as restored while the Radio is gone"
      assert acked != nil
      assert Rules.deaf() != nil

      start_supervised!(Station.Radio)
      start_supervised!(Station.Janitor)
      connect({:fake, fake})
      advance(1_000)
      assert Alerts.open_for(station_id()) == []
    end

    test "after a restart an inherited radio_down clears on a frame, not on the link alone",
         %{fake: fake} do
      riding = [state: :riding, lat: 46.15, lon: 9.35]

      for {id, k} <- Enum.with_index([@a, @b, @c], 1),
          do: receive_frame(fake, position_frame(id, 1, riding), k * 100_000)

      advance(61_000)
      [alert] = Alerts.open_for(station_id())

      # This run cannot know that silence raised it: an answering modem is
      # not proof that the station hears tags.
      restart_pipeline(fake)
      advance(1_000)
      assert [%{id: id}] = Alerts.open_for(station_id())
      assert id == alert.id
      advance(30_000)
      assert [%{id: ^id}] = Alerts.open_for(station_id())

      receive_frame(fake, position_frame(@a, 2, riding), 100_000_000)
      advance(1_000)
      assert Alerts.open_for(station_id()) == []
      assert Alerts.get(alert.id).notes =~ "radio restored"
    end

    test "a link that opens but never answers PING does not clear radio_down", %{fake: fake} do
      :ok = Radio.disconnect()
      advance(31_000)
      [alert] = Alerts.open_for(station_id())

      FakeModem.mute(fake, true)
      connect({:fake, fake})
      advance(1_000)
      assert [%{id: id}] = Alerts.open_for(station_id())
      assert id == alert.id, "an opened port is not a working modem"

      # The modem wakes up and answers the next PING.
      FakeModem.mute(fake, false)
      send(Process.whereis(Station.Radio), :ping)
      settle()
      advance(1_000)
      assert Alerts.open_for(station_id()) == []
    end

    test "last seen shows the real time since the tag was heard, deaf time included", %{
      fake: fake
    } do
      receive_frame(
        fake,
        position_frame(@b, 1, state: :riding, lat: 46.145, lon: 9.345),
        1_000_000
      )

      :ok = Radio.disconnect()
      advance(600_000)
      connect({:fake, fake})
      receive_frame(fake, position_frame(@c, 1, state: :idle), 900_000_000)
      advance(1_000)
      assert Rules.deaf() == nil, "the outage has been discounted from the silence clocks"

      assert StationWeb.Present.tag_row(Tracker.get(@b), %{}).last_seen_s == 601
    end

    test "a crash of the rules process during an outage resumes the deaf period", %{fake: fake} do
      receive_frame(
        fake,
        position_frame(@b, 1, state: :riding, lat: 46.145, lon: 9.345),
        1_000_000
      )

      advance(100_000)
      :ok = Radio.disconnect()
      advance(31_000)
      [alert] = Alerts.open_for(station_id())

      # Ten minutes into the outage, Rules crashes; the Radio restarts with it.
      advance(600_000)
      crash_restart(Station.Rules, fake, modem: @no_modem)
      assert %{reason: :link} = Rules.deaf()

      advance(1_000)
      assert [%{id: id}] = Alerts.open_for(station_id())
      assert id == alert.id
      assert Alerts.open_for(@b) == [], "the outage so far is not counted as silence"

      connect({:fake, fake})
      receive_frame(fake, position_frame(@c, 1, state: :idle), 900_000_000)
      advance(1_000)
      assert Alerts.open_for(station_id()) == []

      # B was silent 100 s before the outage: WATCH 20 s of listening later.
      advance(15_000)
      assert Alerts.open_for(@b) == []
      advance(6_000)
      assert [%{rule: "lost_contact", level: "watch"}] = Alerts.open_for(@b)
    end
  end

  test "resetting a replay window accepts a rewound tag again", %{fake: fake} do
    receive_frame(
      fake,
      position_frame(@a, 5000, state: :riding, lat: 46.15, lon: 9.35),
      1_000_000
    )

    # The tag lost its sequence (ADR 0033) and starts again from 10.
    receive_frame(fake, position_frame(@a, 10, state: :sos, lat: 46.15, lon: 9.35), 2_000_000)
    assert Alerts.open_for(@a) == []
    assert Tracker.get(@a).replay_rejected == 1

    :ok = Tracker.reset_window(@a)
    receive_frame(fake, position_frame(@a, 11, state: :sos, lat: 46.15, lon: 9.35), 3_000_000)
    assert [%{rule: "sos"}] = Alerts.open_for(@a)
    Station.Store.flush()
    assert Station.Repo.get(Station.Schema.Device, @a).last_seq == 11
  end

  describe "frames without a position (ADR 0026)" do
    test "a never-fixed SOS raises the alert but is not placed at 0,0", %{fake: fake} do
      receive_frame(fake, position_frame(@a, 1, state: :riding, lat: 46.15, lon: 9.35), 1_000_000)

      never_fixed = [state: :sos, lat: 0.0, lon: 0.0, flags: [], fix_age_s: 255, h_acc_m: 255]
      receive_frame(fake, position_frame(@a, 2, never_fixed), 2_000_000)

      assert [%{rule: "sos"}] = Alerts.open_for(@a)
      tag = Tracker.get(@a)
      {lat, lon} = Tracker.Tag.position(tag)
      assert_in_delta lat, 46.15, 1.0e-4, "keeps the last known position"
      assert_in_delta lon, 9.35, 1.0e-4
      assert length(tag.track) == 1, "no track point at 0,0"
      refute Frame.position?(tag.frame)

      receive_frame(fake, position_frame(@c, 1, never_fixed), 3_000_000)
      assert Tracker.Tag.position(Tracker.get(@c)) == nil
    end
  end
end

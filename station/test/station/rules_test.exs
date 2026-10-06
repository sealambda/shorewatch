defmodule Station.RulesTest do
  @moduledoc """
  `Station.Rules` as a process (spec 14.1, 14.2): its own rule-clock tick,
  the silence trigger of radio down and deaf time (ADR 0025).
  """
  use Station.PipelineCase

  @riding [state: :riding, speed_mps: 6.0, lat: 46.15, lon: 9.35]

  defp station_id, do: Station.Config.station_id()

  # `settle/0` without `Station.Radio`, for tests that hang the Radio.
  defp settle_rules,
    do: Enum.each([Station.Rules, Station.Alerts, Station.Alarm], &:sys.get_state/1)

  test "rules also run on their own tick of the rule clock, not only on frames", %{fake: fake} do
    rules = Application.get_env(:station, Station.Rules)
    on_exit(fn -> Application.put_env(:station, Station.Rules, rules) end)
    Application.put_env(:station, Station.Rules, Keyword.put(rules, :tick_ms, 10))

    :ok = stop_supervised(Station.Rules)
    start_supervised!({Station.Rules, auto_tick: true})

    receive_frame(fake, position_frame(0x61, 1, @riding), 1_000_000)
    Clock.advance(121_000)

    assert eventually(fn -> match?([%{rule: "lost_contact"}], Alerts.open_for(0x61)) end),
           "lost contact is raised by the tick alone"
  end

  test "a frame event for a tag the tracker does not know is ignored" do
    Rules.on_frame(0x0BAD)
    settle()
    assert Alerts.list_open() == []
  end

  test "silent IDLE tags and tags in a launch zone do not count as active (spec 14.2)", %{
    fake: fake
  } do
    receive_frame(fake, position_frame(0x62, 1, @riding), 1_000_000)
    receive_frame(fake, position_frame(0x63, 1, @riding), 1_100_000)
    receive_frame(fake, position_frame(0x64, 1, state: :idle, lat: 46.15, lon: 9.35), 1_200_000)

    in_zone = [state: :stopped, lat: 46.149109, lon: 9.333255]
    receive_frame(fake, position_frame(0x65, 1, in_zone), 1_300_000)

    advance(61_000)
    assert Alerts.open_for(station_id()) == []
    assert Rules.deaf() == nil
  end

  test "a Radio process that stops answering makes the station deaf: lost contact is held",
       %{fake: fake} do
    receive_frame(fake, position_frame(0x66, 1, @riding), 1_000_000)
    advance(1_000)

    :sys.suspend(Station.Radio)

    try do
      # Each tick waits for the Radio's health answer before giving up on it.
      Clock.advance(1_000)
      Rules.run_tick()
      settle_rules()
      assert %{reason: :link} = Rules.deaf()

      Clock.advance(400_000)
      Rules.run_tick()
      settle_rules()

      refute Enum.any?(Alerts.open_for(0x66), &(&1.rule == "lost_contact")),
             "time the station cannot hear does not count as silence"
    after
      :sys.resume(Station.Radio)
    end

    # Listening again: the tag's silence clock resumes from where it was.
    advance(1_000)
    assert Rules.deaf() == nil
    assert Alerts.open_for(0x66) == []
    advance(125_000)
    assert [%{rule: "lost_contact", level: "watch"}] = Alerts.open_for(0x66)
  end

  test "a Radio process that stops answering raises radio_down after 30 s (ADR 0025)",
       %{fake: fake} do
    receive_frame(fake, position_frame(0x67, 1, @riding), 1_000_000)
    advance(1_000)

    :sys.suspend(Station.Radio)

    try do
      Clock.advance(1_000)
      Rules.run_tick()
      settle_rules()
      assert %{reason: :link} = Rules.deaf()
      assert Alerts.open_for(station_id()) == [], "not before radio_down_after_s"

      # The hung Radio never reports when its link went down: deafness
      # started at the first unanswered health check, 30 s ago.
      Clock.advance(30_000)
      Rules.run_tick()
      settle_rules()
      assert [%{rule: "radio_down", level: "alert"}] = Alerts.open_for(station_id())
    after
      :sys.resume(Station.Radio)
    end

    advance(1_000)
    assert Rules.deaf() == nil
    assert Alerts.open_for(station_id()) == [], "resolved once the Radio answers"
  end
end

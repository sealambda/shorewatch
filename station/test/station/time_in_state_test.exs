defmodule Station.TimeInStateTest do
  @moduledoc """
  Time in state and `tag_state` events (spec 14.7, ADR 0136): the tracker
  dates each state from the frame's `state_age`, keeps counting past the
  field's cap, and logs one event per new state.
  """
  use Station.PipelineCase

  alias Station.Frame
  alias StationWeb.Present

  @on_water [lat: 46.15, lon: 9.35]

  defp since_age_s(id), do: Present.seen_age_s(Tracker.get(id).state_since, Clock.utc_now())

  defp tag_states(id) do
    Station.Store.flush()

    "tag_state"
    |> Station.Events.by_kind()
    |> Enum.filter(&(&1.payload["device_id"] == id))
    |> Enum.reverse()
    |> Enum.map(&{&1.payload["from"], &1.payload["state"]})
  end

  test "the state_age scale has two steps and decodes to the start of each step" do
    for {s, v} <- [{0, 0}, {125, 12}, {1799, 179}, {1800, 180}, {7265, 198}, {24_300, 255}] do
      assert Frame.state_age_from_s(s) == v
    end

    for v <- 0..255, do: assert(Frame.state_age_from_s(Frame.state_age_to_s(v)) == v)
    assert Frame.state_age_to_s(255) == 24_300
  end

  test "a state is dated from state_age and keeps growing past the field's cap", %{fake: fake} do
    stopped = [state: :stopped] ++ @on_water
    receive_frame(fake, position_frame(0x61, 1, [state_age_s: 600] ++ stopped), 1_000_000)
    assert since_age_s(0x61) == 600

    # 7 h later the field is saturated, but the station's own start holds.
    Clock.advance(7 * 3_600_000)

    receive_frame(
      fake,
      position_frame(0x61, 2, [state_age_s: 600 + 7 * 3600] ++ stopped),
      2_000_000
    )

    assert Frame.state_age_capped?(Tracker.get(0x61).frame)
    assert since_age_s(0x61) == 600 + 7 * 3600

    row = Present.tag_row(Tracker.get(0x61), %{})
    assert row.time_in_state_s == 600 + 7 * 3600
    refute row.time_in_state_capped
    assert tag_states(0x61) == [{nil, "stopped"}]
  end

  test "a later frame of the same state only moves the start earlier", %{fake: fake} do
    # 1805 s rounds down to 1800 (the 5-minute step), so the first start is late.
    receive_frame(fake, position_frame(0x62, 1, state: :sos, state_age_s: 1805), 1_000_000)
    assert since_age_s(0x62) == 1800
    Clock.advance(10_000)
    receive_frame(fake, position_frame(0x62, 2, state: :sos, state_age_s: 1815), 2_000_000)
    assert since_age_s(0x62) == 1810
    assert length(tag_states(0x62)) == 1
  end

  test "a saturated first frame gives only a bound, shown as over", %{fake: fake} do
    receive_frame(fake, position_frame(0x63, 1, state: :stopped, state_age_s: 30_000), 1_000_000)
    row = Present.tag_row(Tracker.get(0x63), %{})
    assert row.time_in_state_capped
    assert row.time_in_state_s == 24_300
  end

  test "a state re-entered behind lost frames starts again", %{fake: fake} do
    receive_frame(fake, position_frame(0x64, 1, state: :sos, state_age_s: 20), 1_000_000)
    # 10 minutes of lost frames, then 5 minutes into a new SOS: the age is
    # higher than before, but cannot reach back to the first start.
    Clock.advance(600_000)
    receive_frame(fake, position_frame(0x64, 9, state: :sos, state_age_s: 300), 2_000_000)
    assert since_age_s(0x64) == 300
    assert tag_states(0x64) == [{nil, "sos"}, {"sos", "sos"}]
  end

  test "one tag_state event per state change, none for frames in the same state", %{fake: fake} do
    riding = [state: :riding] ++ @on_water
    receive_frame(fake, position_frame(0x65, 1, riding), 1_000_000)
    Clock.advance(15_000)
    receive_frame(fake, position_frame(0x65, 2, [state_age_s: 15] ++ riding), 2_000_000)
    Clock.advance(15_000)

    receive_frame(
      fake,
      position_frame(0x65, 3, [state: :alert, reason: :impact, state_age_s: 13] ++ @on_water),
      3_000_000
    )

    assert tag_states(0x65) == [{nil, "riding"}, {"riding", "alert"}]
    Station.Store.flush()
    [alert] = Station.Events.by_kind("tag_state", 1)
    assert alert.payload["reason"] == "impact"
    assert alert.payload["seq"] == 3
    assert_in_delta alert.payload["lat"], 46.15, 1.0e-4
    refute alert.payload["since_capped"]
    {:ok, since, _} = DateTime.from_iso8601(alert.payload["since"])
    # 13 s rounds down to its 10 s step.
    assert DateTime.diff(Clock.utc_now(), since) == 10
  end

  test "a late frame from the replay window's past changes nothing", %{fake: fake} do
    receive_frame(fake, position_frame(0x66, 5, state: :stopped, state_age_s: 60), 1_000_000)
    since = Tracker.get(0x66).state_since
    receive_frame(fake, position_frame(0x66, 3, state: :riding, state_age_s: 900), 2_000_000)
    assert Tracker.get(0x66).state_since == since
    assert tag_states(0x66) == [{nil, "stopped"}]
  end
end

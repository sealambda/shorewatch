defmodule StationWeb.PresentTest do
  @moduledoc "Map payload (spec 14.4, ADR 0074): tails, heading cue, rescue badge."
  use Station.DataCase

  alias Station.Frame
  alias Station.Schema.Alert
  alias Station.Tracker.Tag
  alias StationWeb.Present

  # A tag riding north at 6 m/s, one point every 15 s of rule time for 5 min;
  # the track is newest first, as the tracker keeps it.
  defp riding(flags \\ %{}) do
    track =
      for i <- 20..0//-1,
          do: %{t_ms: i * 15_000, lat: 46.14 + i * 0.0008, lon: 9.33}

    [p | _] = track

    frame =
      Frame.new(
        :beacon,
        7,
        1,
        Frame.position_fields(
          lat: p.lat,
          lon: p.lon,
          speed_mps: 6.0,
          flags: Map.merge(%{fix_valid: true}, flags)
        )
      )

    %Tag{id: 7, frame: frame, track: track}
  end

  defp alert(level, rule, attrs \\ []),
    do:
      struct(%Alert{device_id: 7, level: level, rule: rule, raised_at: DateTime.utc_now()}, attrs)

  test "only the last tail_s of track goes to the map, and the whole track on select" do
    vm = Present.tag_vm(riding(), %{})
    # 60 s at 15 s spacing: the newest point and four before it.
    assert length(vm.tail) == 5
    assert hd(vm.tail) == [9.33, 46.14 + 20 * 0.0008]
    assert length(Present.track_coords(riding())) == 21
  end

  test "a tag with an open drifting alert gets an arrow as long as the last drift window" do
    refute Present.tag_vm(riding(), %{}).drift

    %{to: [_lon, lat], bearing: b} =
      Present.tag_vm(riding(), %{}, %{}, MapSet.new([7])).drift

    # 300 s of drift northward (the whole test track), drawn on by as much again.
    assert b in [0, 360]
    assert_in_delta lat, 46.14 + 40 * 0.0008, 1.0e-5
  end

  test "a rider moving above heading_min_mps gets a heading; a slow one does not" do
    assert Present.tag_vm(riding(), %{}).heading in [0, 360]

    slow = put_in(riding().frame.speed_mps, 0.5)
    assert Present.tag_vm(slow, %{}).heading == nil
  end

  test "the rescue badge needs an open alert, and pulsing stops once seen" do
    tag = riding(%{responder_coming: true})
    refute Present.tag_vm(tag, %{}).rescue

    sos = alert("sos", "sos")
    vm = Present.tag_vm(tag, %{7 => :sos}, %{7 => sos})
    assert vm.rescue and vm.pulse and vm.glyph == "sos"

    seen = %{sos | acked_at: DateTime.utc_now()}
    refute Present.tag_vm(tag, %{7 => :sos}, %{7 => seen}).pulse

    # Old answers in seen_by do not make a WATCH a rescue; Responding does.
    old = %{riding() | seen_by: %{0xF10001 => %{level: 2}}}
    watch = alert("watch", "lost_contact")
    refute Present.tag_vm(old, %{7 => :watch}, %{7 => watch}).rescue

    responding = %{watch | responding_at: DateTime.utc_now()}
    assert Present.tag_vm(old, %{7 => :watch}, %{7 => responding}).rescue
  end
end

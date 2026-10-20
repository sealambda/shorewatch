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
          do: %{t_ms: i * 15_000, lat: 46.14 + i * 0.0008, lon: 9.33, speed_mps: 6.0}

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
      Present.tag_vm(riding(), %{}, %{}, %{7 => MapSet.new(["drifting"])}).drift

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

  defp silent(tag, s, now), do: %{tag | last_seen_at: DateTime.add(now, -s, :second)}

  test "a tag is stale after 2 missed beacons, IDLE never (ADR 0091)" do
    now = DateTime.utc_now()
    refute Present.tag_vm(silent(riding(), 29, now), %{}, %{}, %{}, now).stale

    vm = Present.tag_vm(silent(riding(), 30, now), %{}, %{}, %{}, now)
    assert vm.stale and vm.ago == "30 s"
    refute vm.search, "no open lost contact, no emergency"

    idle = put_in(riding().frame.state, :idle)
    refute Present.tag_vm(silent(idle, 600, now), %{}, %{}, %{}, now).stale
  end

  test "lost contact draws where to look: kept riding and the drift circle (ADR 0091)" do
    now = DateTime.utc_now()
    lost = %{7 => MapSet.new(["lost_contact"])}
    last = 46.14 + 20 * 0.0008

    %{search: %{riding: r, drift: d}} =
      Present.tag_vm(silent(riding(), 100, now), %{}, %{}, lost, now)

    # North at 6 m/s for 100 s, cut wherever the spot's shore is.
    assert r.m ==
             round(Present.water_reach_m({last, 9.33}, 0.0, 600.0, Station.Config.spot().water))

    assert_in_delta Enum.at(r.to, 1), last + r.m / 111_195, 1.0e-4
    # Not drifting: the circle stays on the last fix and grows at 1 m/s.
    assert d == %{at: [9.33, last], r: 100}

    # Capped at search_max_s.
    %{search: %{drift: %{r: 600}}} =
      Present.tag_vm(silent(riding(), 7200, now), %{}, %{}, lost, now)

    # A stopped tag only drifts.
    stopped = put_in(riding().frame.state, :stopped)
    assert %{riding: nil} = Present.tag_vm(silent(stopped, 100, now), %{}, %{}, lost, now).search
  end

  test "kept riding uses the speed they were riding at, not a slow launch (ADR 0091)" do
    now = DateTime.utc_now()
    lost = %{7 => MapSet.new(["lost_contact"])}

    # 45 s slow off the beach, then 15 s riding north at 8 m/s.
    track =
      for i <- 4..0//-1 do
        state = if i == 0, do: :riding, else: :stopped

        %{
          t_ms: i * 15_000,
          lat: 46.14 + i * 0.001,
          lon: 9.33,
          speed_mps: if(i == 0, do: 8.0, else: 0.8),
          state: state
        }
      end

    tag = %{silent(riding(), 100, now) | track: Enum.reverse(track)}
    [last | _] = tag.track
    %{search: %{riding: r}} = Present.tag_vm(tag, %{}, %{}, lost, now)

    assert r.m ==
             round(
               Present.water_reach_m({last.lat, 9.33}, 0.0, 800.0, Station.Config.spot().water)
             )
  end

  test "kept riding still has a bearing when the last fixes are far apart (ADR 0091)" do
    now = DateTime.utc_now()
    lost = %{7 => MapSet.new(["lost_contact"])}
    # At the edge of range only every fourth frame arrives: fixes 60 s apart.
    sparse = %{riding() | track: Enum.take_every(riding().track, 4)}

    assert %{riding: %{m: m}} =
             Present.tag_vm(silent(sparse, 100, now), %{}, %{}, lost, now).search

    # The fixture ends ashore in the placeholder spot: no shore ahead to cut at.
    assert m == 600
  end

  test "the kept-riding line stops at the shore (ADR 0091)" do
    # Water from 46.10 to 46.11 N; the start is 1001 m south of its northern shore.
    water = %{
      "type" => "Polygon",
      "coordinates" => [[[9.0, 46.10], [9.1, 46.10], [9.1, 46.11], [9.0, 46.11], [9.0, 46.10]]]
    }

    from = {46.101, 9.05}
    assert Present.water_reach_m(from, 0.0, 600.0, water) == 600.0
    assert Present.water_reach_m(from, 0.0, 3000.0, water) == 1000
    assert Present.water_reach_m(from, 0.0, 3000.0, nil) == 3000.0
    assert Present.water_reach_m({46.2, 9.05}, 0.0, 3000.0, water) == 3000.0, "from ashore"
  end

  test "a stale SOS gets where to look before lost contact (ADR 0091)" do
    now = DateTime.utc_now()
    sos = put_in(riding().frame.state, :sos)
    assert Present.tag_vm(silent(sos, 11, now), %{7 => :sos}, %{}, %{}, now).search
  end

  test "lost-contact evidence: battery, link trend, last state (ADR 0091)" do
    fading = [%{t_ms: 120_000, snr: -6.0, rssi: -120}, %{t_ms: 0, snr: 4.0, rssi: -110}]
    tag = %{riding(%{impact_detected: true}) | last_battery: {3, true}, link: fading}

    assert Present.evidence(tag) == [
             "Battery 3%",
             "Link fading: 1.5 dB margin, down 10.0 dB",
             "Last riding, 6.0 m/s, impact"
           ]

    # Strong at the end, however far it fell: not a fade.
    strong = %{
      riding()
      | link: [%{t_ms: 60_000, snr: 5.0, rssi: -90}, %{t_ms: 0, snr: 25.0, rssi: -70}]
    }

    assert ["Battery unknown", "Link strong until silent: 12.5 dB margin", _] =
             Present.evidence(strong)

    assert [_, "Last riding, 6.0 m/s"] = Present.evidence(riding())
  end

  test "rows hold still: level, then not heard lately, then name (ADR 0128)" do
    row = fn id, name, level, stale -> %{id: id, name: name, level: level, stale: stale} end

    rows = [
      row.(1, "zeno", :ok, false),
      row.(2, "Alba", :ok, false),
      row.(3, "Bea", :ok, true),
      row.(4, "Yara", :watch, false),
      row.(5, "Cyril", :idle, false)
    ]

    assert Enum.map(Present.sort_rows(rows), & &1.id) == [4, 3, 2, 5, 1]
  end

  test "a log line's fields are text, by key, without empty ones" do
    assert Present.event_fields(%{"rule" => "sos", "level" => "sos", "notes" => nil, "id" => 7}) ==
             [{"id", "7"}, {"level", "sos"}, {"rule", "sos"}]

    assert Present.event_fields(%{"cfg" => %{"sf" => 7}}) == [{"cfg", ~s({"sf":7})}]
  end

  describe "alert reason (spec 14.2, 14.4, ADR 0114)" do
    test "tag alert and pre-alert cards name the reason" do
      assert Present.reason_name("tag_alert", :impact) == "Impact, no response"
      assert Present.reason_name("tag_pre_alert", :capsize) == "Capsized, rider warned"
      assert Present.reason_name("tag_alert", :submersion) == "Under water, no response"
      # The stop timer, no reason and an unknown frame keep the rule's name.
      assert Present.reason_name("tag_alert", :stopped_timeout) == "Stopped, no response"
      assert Present.reason_name("tag_pre_alert", :none) == "Stopped, rider warned"
      assert Present.reason_name("tag_alert", nil) == "Stopped, no response"
      assert Present.reason_name("tag_alert", 9) == "Stopped, no response, reason 9"
      assert Present.reason_name("drifting", :impact) == "Drifting"
    end

    test "the marker glyph follows the reason, a reserved one keeps the rule's" do
      assert Present.reason_glyph("tag_alert", :impact) == "impact"
      assert Present.reason_glyph("tag_pre_alert", :capsize) == "capsize"
      assert Present.reason_glyph("tag_alert", :submersion) == "submersion"
      assert Present.reason_glyph("tag_pre_alert", :stopped_timeout) == "clock"
      assert Present.reason_glyph("tag_alert", 12) == Present.glyph("tag_alert")
      assert Present.reason_glyph("lost_contact", :impact) == Present.glyph("lost_contact")
      for g <- ~w(impact capsize submersion), do: assert(Present.glyph_path(g))

      frame =
        Frame.new(
          :beacon,
          7,
          1,
          Frame.position_fields(state: :alert, reason: :impact, lat: 46.1, lon: 9.3)
        )

      tag = %Tag{id: 7, frame: frame}
      top = alert("alert", "tag_alert")
      assert Present.tag_vm(tag, %{7 => :alert}, %{7 => top}).glyph == "impact"
    end
  end
end

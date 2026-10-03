defmodule Station.Rules.EngineTest do
  @moduledoc "Every station-side rule of spec 14.2, on synthetic tag snapshots."
  use ExUnit.Case, async: true

  alias Station.{Frame, Geo}
  alias Station.Rules.Engine
  alias Station.Tracker.Tag

  @zone %{lat: 46.152, lon: 9.330, radius_m: 120.0, name: "beach"}
  @water %{
    "type" => "Polygon",
    "coordinates" => [
      [
        [9.28, 46.10],
        [9.29, 46.13],
        [9.305, 46.143],
        [9.33, 46.15],
        [9.35, 46.16],
        [9.375, 46.168],
        [9.385, 46.165],
        [9.38, 46.15],
        [9.37, 46.14],
        [9.345, 46.13],
        [9.33, 46.115],
        [9.31, 46.095],
        [9.28, 46.10]
      ]
    ]
  }
  @spot %{launch_zones: [@zone], boundary: @water, water: @water}
  @on_water {46.13, 9.33}
  @ashore {46.1521, 9.3301}
  @on_land {46.20, 9.20}

  defp frame(type, opts) do
    {:ok, b} = Station.Codec.encode(type, 9, 1, Frame.position_fields(opts))
    {:ok, f} = Station.Codec.decode(b)
    f
  end

  # Builds a tag whose track has one point per `step_s` over `secs`, newest first.
  defp tag(opts) do
    now = Keyword.get(opts, :now, 1_000_000)
    {lat, lon} = Keyword.get(opts, :pos, @on_water)
    state = Keyword.get(opts, :state, :stopped)
    speed = Keyword.get(opts, :speed, 0.0)
    course = Keyword.get(opts, :course, 0.0)
    secs = Keyword.get(opts, :secs, 60)
    step = Keyword.get(opts, :step_s, 10)
    flags = Keyword.get(opts, :flags, fix_valid: true)
    type = if state == :sos, do: :sos, else: :beacon
    course0 = if is_function(course), do: course.(0), else: course

    f =
      frame(type,
        lat: lat,
        lon: lon,
        state: state,
        speed_mps: speed,
        course_deg: course0,
        flags: flags
      )

    track =
      for t <- 0..secs//step do
        course_t = if is_function(course), do: course.(t), else: course

        %{
          t_ms: now - t * 1000,
          lat: lat,
          lon: lon,
          speed_mps: speed,
          course_deg: course_t,
          state: state,
          fix_valid: true
        }
      end

    %Tag{
      id: 9,
      frame: f,
      last_seen_ms: now - Keyword.get(opts, :silent_s, 0) * 1000,
      track: track
    }
  end

  defp eval(tag, now \\ 1_000_000), do: Engine.evaluate(tag, now, Station.Rules.config(), @spot)

  test "SOS frame → SOS" do
    assert %{sos: :sos} = eval(tag(state: :sos))
  end

  test "tag ALERT → ALERT, tag PRE_ALERT → WATCH" do
    assert eval(tag(state: :alert)) |> Map.take([:tag_alert]) == %{tag_alert: :alert}
    assert eval(tag(state: :pre_alert)) |> Map.take([:tag_pre_alert]) == %{tag_pre_alert: :watch}
  end

  test "lost contact: WATCH at 120 s, ALERT at 300 s" do
    assert eval(tag(state: :riding, speed: 8.0, silent_s: 119))[:lost_contact] == nil
    assert eval(tag(state: :riding, speed: 8.0, silent_s: 120))[:lost_contact] == :watch
    assert eval(tag(state: :riding, speed: 8.0, silent_s: 300))[:lost_contact] == :alert
  end

  test "lost contact ignores IDLE tags and tags last seen in a launch zone" do
    assert eval(tag(state: :idle, silent_s: 600))[:lost_contact] == nil

    assert eval(tag(state: :riding, speed: 5.0, pos: @ashore, silent_s: 600))[:lost_contact] ==
             nil
  end

  test "drifting: slow, steady heading, not riding, over 5 min → WATCH" do
    t = tag(state: :stopped, speed: 0.5, course: 30.0, secs: 300)
    assert eval(t)[:drifting] == :watch
  end

  test "drifting needs the speed band, a steady heading, enough history and no RIDING" do
    refute eval(tag(state: :stopped, speed: 0.1, course: 30.0, secs: 300))[:drifting]
    refute eval(tag(state: :stopped, speed: 1.5, course: 30.0, secs: 300))[:drifting]
    refute eval(tag(state: :riding, speed: 0.5, course: 30.0, secs: 300))[:drifting]
    refute eval(tag(state: :stopped, speed: 0.5, course: 30.0, secs: 120))[:drifting]
    wobbly = fn t -> if rem(div(t, 10), 2) == 0, do: 0.0, else: 90.0 end
    refute eval(tag(state: :stopped, speed: 0.5, course: wobbly, secs: 300))[:drifting]
    # ±30° holds across north (350°..20°).
    north = fn t -> if rem(div(t, 10), 2) == 0, do: 350.0, else: 15.0 end
    assert eval(tag(state: :stopped, speed: 0.5, course: north, secs: 300))[:drifting] == :watch
  end

  test "outside boundary for 60 s → WATCH" do
    assert eval(tag(state: :riding, speed: 6.0, pos: @on_land, secs: 60))[:outside_boundary] ==
             :watch

    refute eval(tag(state: :riding, speed: 6.0, pos: @on_land, secs: 50))[:outside_boundary]
    refute eval(tag(state: :riding, speed: 6.0, secs: 600))[:outside_boundary]
  end

  test "low battery flag on the water → INFO" do
    assert eval(tag(state: :riding, speed: 6.0, flags: [fix_valid: true, low_battery: true]))[
             :low_battery
           ] == :info
  end

  test "ashore: in a launch zone and slow for 2 min → INFO, suppressing the automatic rules" do
    t =
      tag(
        state: :stopped,
        pos: @ashore,
        speed: 0.2,
        secs: 120,
        silent_s: 600,
        flags: [fix_valid: true, low_battery: true]
      )

    c = eval(t)
    assert c[:ashore] == :info
    refute c[:lost_contact] || c[:low_battery] || c[:drifting] || c[:outside_boundary]
    refute eval(tag(state: :stopped, pos: @ashore, speed: 0.2, secs: 100))[:ashore]
  end

  test "ashore never suppresses SOS or the tag's own alerts" do
    assert %{sos: :sos, ashore: :info} =
             eval(tag(state: :sos, pos: @ashore, speed: 0.0, secs: 180))

    assert %{tag_alert: :alert} = eval(tag(state: :alert, pos: @ashore, speed: 0.0, secs: 180))
  end

  test "levels are ordered INFO < WATCH < ALERT < SOS" do
    assert Engine.max_level([:watch, :info, :sos, :alert]) == :sos
    assert Engine.level_rank(:info) < Engine.level_rank(:watch)
  end

  test "geo helpers" do
    assert Geo.in_geometry?(@on_water, @water)
    refute Geo.in_geometry?(@on_land, @water)

    assert_in_delta Geo.distance_m({46.0, 9.0}, Geo.destination({46.0, 9.0}, 90, 1000)),
                    1000,
                    0.01

    assert_in_delta Geo.bearing_deg({46.0, 9.0}, Geo.destination({46.0, 9.0}, 45, 500)), 45, 0.1
    assert Geo.angle_diff(Geo.circular_mean([350, 10]), 0) < 1.0e-6
  end
end

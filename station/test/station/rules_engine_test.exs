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
        flags: flags,
        battery: Keyword.get(opts, :battery, 80)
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
      track: track,
      last_battery: f.battery && {f.battery, f.flags.low_battery}
    }
  end

  defp eval(tag, now \\ 1_000_000), do: Engine.evaluate(tag, now, Station.Rules.config(), @spot)

  defp cfg, do: Station.Rules.config()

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

  # A track that moves `speed` m/s along `heading` (degrees, or a function of
  # the age in seconds) with GNSS position jitter, one point per 15 s, newest
  # first. The reported course is random noise: the rule must not use it.
  defp drift_tag(opts) do
    :rand.seed(:exsss, {7, 7, 7})
    now = 1_000_000
    speed = Keyword.get(opts, :speed, 0.5)
    heading = Keyword.get(opts, :heading, 30.0)
    secs = Keyword.get(opts, :secs, 300)
    jitter = Keyword.get(opts, :jitter_m, 3.0)
    state = Keyword.get(opts, :state, :stopped)
    t = tag(state: state, speed: speed, course: 0.0, secs: 0, now: now)

    {track, _} =
      Enum.map_reduce(secs..0//-15, @on_water, fn age, here ->
        h = if is_function(heading), do: heading.(age), else: heading
        next = Geo.destination(here, h, speed * 15)
        {lat, lon} = Geo.destination(here, :rand.uniform() * 360, abs(:rand.normal()) * jitter)

        point = %{
          t_ms: now - age * 1000,
          lat: lat,
          lon: lon,
          speed_mps: speed + :rand.normal() * 0.3,
          course_deg: :rand.uniform() * 360,
          state: state,
          fix_valid: true
        }

        {point, next}
      end)

    %{t | track: Enum.reverse(track)}
  end

  test "drifting from positions: a steady 0.3–0.8 m/s drift with noisy GNSS → WATCH" do
    for v <- [0.3, 0.5, 0.8] do
      assert eval(drift_tag(speed: v))[:drifting] == :watch, "#{v} m/s"
    end

    # ±30° holds across north.
    assert eval(drift_tag(heading: 355.0))[:drifting] == :watch
  end

  test "drifting needs the speed band, a straight track, enough history and no RIDING" do
    refute eval(drift_tag(speed: 0.0))[:drifting], "at rest, GNSS jitter only"
    refute eval(drift_tag(speed: 1.5))[:drifting], "too fast"
    refute eval(drift_tag(speed: 0.5, state: :riding))[:drifting]
    refute eval(drift_tag(speed: 0.5, secs: 120))[:drifting], "not enough history"
    # Paddling a square: each minute a new leg, net movement not one way.
    square = fn age -> div(age, 60) * 90.0 end
    refute eval(drift_tag(speed: 0.5, heading: square))[:drifting]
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

  test "low battery escalates to WATCH below critical, from the last known reading (ADR 0090)" do
    low = [fix_valid: true, low_battery: true]
    assert eval(tag(state: :riding, speed: 6.0, battery: 5, flags: low))[:low_battery] == :info
    assert eval(tag(state: :riding, speed: 6.0, battery: 4, flags: low))[:low_battery] == :watch

    # A frame with an unknown battery (255) leaves the last known reading in force.
    t = tag(state: :riding, speed: 6.0, battery: 255)
    assert eval(%{t | last_battery: {3, true}})[:low_battery] == :watch
    refute eval(t)[:low_battery]
  end

  test "expected interval mirrors the tag's scheduler (spec 7.1, ADR 0090)" do
    iv = fn opts -> Engine.expected_interval_s(tag(opts).frame, cfg()) end
    assert iv.(state: :riding) == 15
    assert iv.(state: :idle) == 30
    assert iv.(state: :sos) == 5
    assert iv.(state: :riding, flags: [fix_valid: true, test_mode: true]) == 2
    assert iv.(state: :riding, battery: 4) == 60
    assert iv.(state: :alert, battery: 4) == 60
    assert iv.(state: :sos, battery: 4) == 10
    assert iv.(state: :riding, battery: 5) == 15
    assert iv.(state: :riding, battery: 255) == 15
  end

  test "lost contact waits 3 expected beacons for a critical-battery tag (ADR 0090)" do
    assert eval(tag(state: :riding, speed: 8.0, battery: 4, silent_s: 179))[:lost_contact] == nil

    assert eval(tag(state: :riding, speed: 8.0, battery: 4, silent_s: 180))[:lost_contact] ==
             :watch

    assert eval(tag(state: :riding, speed: 8.0, battery: 4, silent_s: 300))[:lost_contact] ==
             :alert
  end

  # One link sample every 15 s over the last `secs`, newest first.
  defp link(snr, missed \\ 0, secs \\ 120, now \\ 1_000_000),
    do: for(t <- 0..secs//15, do: %{t_ms: now - t * 1000, snr: snr, rssi: -110, missed: missed})

  defp weak(tag), do: Engine.evaluate(tag, 1_000_000, Map.put(cfg(), :sf, 7), @spot)[:weak_link]

  test "weak link: low margin or half the frames lost → INFO (ADR 0092)" do
    riding = tag(state: :riding, speed: 8.0)
    # SF7: margin = SNR + 7.5 dB.
    assert weak(%{riding | link: link(-5.0)}) == :info
    refute weak(%{riding | link: link(-4.0)})
    # Two frames missed before each one heard: a third arrived, all weak.
    assert weak(%{riding | link: link(-3.0, 2)}) == :info
    refute weak(%{riding | link: link(-3.0, 1)}), "half arrived is not fewer than half"
    # The same losses with a strong link are a fall near the station.
    refute weak(%{riding | link: link(5.0, 2)})
    # Too few frames for a median; none at all says nothing.
    refute weak(%{riding | link: link(-5.0, 0, 15)})
    refute weak(riding)
  end

  test "weak link never fires for IDLE or in a launch zone (ADR 0092)" do
    refute weak(%{tag(state: :idle) | link: link(-5.0, 3)})
    refute weak(%{tag(state: :riding, speed: 4.0, pos: @ashore) | link: link(-5.0, 3)})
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

  test "ashore: an IDLE tag on the beach is suppressed but raises nothing" do
    c = eval(tag(state: :idle, pos: @ashore, speed: 0.0, secs: 180, silent_s: 600))
    assert c == %{}
  end

  test "ashore never suppresses SOS or the tag's own alerts" do
    assert %{sos: :sos, ashore: :info} =
             eval(tag(state: :sos, pos: @ashore, speed: 0.0, secs: 180))

    assert %{tag_alert: :alert} = eval(tag(state: :alert, pos: @ashore, speed: 0.0, secs: 180))
  end

  test "levels are ordered INFO < WATCH < ALERT < SOS" do
    assert Engine.levels() == [:info, :watch, :alert, :sos]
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
    assert Geo.circular_mean([]) == nil
    refute Geo.in_geometry?(@on_water, %{"type" => "Polygon", "coordinates" => []})
    refute Geo.in_geometry?(@on_water, %{"type" => "LineString", "coordinates" => []})
  end

  test "no frame, no verdict: a tag not heard since a restart gets no conditions (ADR 0024)" do
    assert Engine.evaluate(%Tag{id: 9, frame: nil, last_seen_ms: 0}, 10_000_000, cfg(), @spot) ==
             %{}
  end

  test "lost contact is frozen at the start of a deaf period (ADR 0025)" do
    now = 1_000_000
    deaf = Map.put(cfg(), :deaf_since_ms, now - 600_000)

    # Silent 100 s when the station went deaf, ten minutes ago: still nothing.
    t = tag(state: :riding, speed: 6.0, silent_s: 700)
    assert Engine.evaluate(t, now, deaf, @spot)[:lost_contact] == nil

    # Silent 130 s when it went deaf: WATCH, but no escalation while deaf.
    t = tag(state: :riding, speed: 6.0, silent_s: 730)
    assert Engine.evaluate(t, now, deaf, @spot)[:lost_contact] == :watch
  end

  test "outside boundary uses only frames with fix_valid (spec 14.7)" do
    t = tag(state: :riding, speed: 6.0, pos: @on_land, secs: 120)
    stale = %{t | track: Enum.map(t.track, &%{&1 | fix_valid: false})}
    refute eval(stale)[:outside_boundary]
  end

  test "a spot without boundary or water has no outside-boundary rule" do
    t = tag(state: :riding, speed: 6.0, pos: @on_land, secs: 120)
    spot = %{@spot | boundary: nil, water: nil}
    refute Engine.evaluate(t, 1_000_000, cfg(), spot)[:outside_boundary]
  end

  test "a MultiPolygon boundary counts every polygon and respects holes" do
    {lat, lon} = @on_water

    ring = fn {la, lo}, d ->
      [[lo - d, la - d], [lo + d, la - d], [lo + d, la + d], [lo - d, la + d], [lo - d, la - d]]
    end

    far = ring.({45.0, 8.0}, 0.01)
    with_hole = [ring.({lat, lon}, 0.01), ring.({lat, lon}, 0.001)]
    multi = %{"type" => "MultiPolygon", "coordinates" => [[far], with_hole]}

    assert Geo.in_geometry?({lat + 0.005, lon}, multi)
    refute Geo.in_geometry?({lat, lon}, multi), "inside the hole"
    assert Geo.in_geometry?({45.0, 8.0}, %{"type" => "Feature", "geometry" => multi})
    refute Geo.in_geometry?({lat, lon}, nil)

    spot = %{@spot | boundary: multi}
    in_hole = tag(state: :riding, speed: 6.0, secs: 120)
    assert Engine.evaluate(in_hole, 1_000_000, cfg(), spot)[:outside_boundary] == :watch
  end

  test "low battery is reported only on the water, not in a launch zone" do
    low = [fix_valid: true, low_battery: true]
    refute eval(tag(state: :riding, speed: 4.0, pos: @ashore, flags: low))[:low_battery]
  end

  test "a tag with no position at all counts as outside launch zones (ADR 0026)" do
    never_fixed = [lat: 0.0, lon: 0.0, flags: [], fix_age_s: 255, h_acc_m: 255]
    f = frame(:beacon, [state: :stopped] ++ never_fixed)
    t = %Tag{id: 9, frame: f, last_seen_ms: 1_000_000 - 120_000, track: []}
    assert eval(t)[:lost_contact] == :watch

    # With an earlier fix in a launch zone, that last known position counts.
    {lat, lon} = @ashore

    point = %{
      t_ms: 0,
      lat: lat,
      lon: lon,
      speed_mps: 0.0,
      course_deg: 0.0,
      state: :stopped,
      fix_valid: true
    }

    assert eval(%{t | track: [point]})[:lost_contact] == nil
  end

  test "drifting uses valid fixes only" do
    t = drift_tag(speed: 0.5)
    refute eval(%{t | track: Enum.map(t.track, &%{&1 | fix_valid: false})})[:drifting]
  end

  test "ashore needs a slow speed, not only a launch-zone position" do
    refute eval(tag(state: :stopped, pos: @ashore, speed: 3.0, secs: 180))[:ashore]
  end

  test "a launch zone counts as inside the boundary, waiting on the beach or leaving it (ADR 0076)" do
    refute Geo.in_geometry?(@ashore, @water), "the beach is land"
    refute eval(tag(state: :idle, pos: @ashore, speed: 0.0, secs: 90))[:outside_boundary]
    # Launching: faster than ashore allows, with minutes of beach behind.
    refute eval(tag(state: :riding, pos: @ashore, speed: 4.0, secs: 300))[:outside_boundary]
  end

  # 10 m and 200 m into the water from the middle of the north shore edge.
  @near_shore Geo.destination({46.155, 9.34}, 180.0, 10.0)
  @off_shore Geo.destination({46.155, 9.34}, 180.0, 200.0)

  test "ashore away from launch: slow on land or at the water's edge for 2 min → WATCH (ADR 0076)" do
    assert Geo.in_geometry?(@near_shore, @water)
    assert Geo.edge_distance_m(@near_shore, @water) < 10.0

    on_land = eval(tag(state: :stopped, pos: @on_land, speed: 0.2, secs: 120))
    assert on_land[:ashore_away] == :watch
    refute on_land[:outside_boundary], "replaced while ashore away"

    assert eval(tag(state: :pre_alert, pos: @near_shore, speed: 0.0, secs: 120))[:ashore_away] ==
             :watch

    refute eval(tag(state: :stopped, pos: @on_land, speed: 0.2, secs: 100))[:ashore_away]
    refute eval(tag(state: :stopped, pos: @on_land, speed: 1.5, secs: 180))[:ashore_away]
    refute eval(tag(state: :idle, pos: @on_land, speed: 0.0, secs: 180))[:ashore_away]
    refute eval(tag(state: :stopped, pos: @off_shore, speed: 0.0, secs: 180))[:ashore_away]
    refute eval(tag(state: :stopped, pos: @ashore, speed: 0.0, secs: 180))[:ashore_away]

    refute Engine.evaluate(tag(state: :stopped, pos: @on_land, secs: 180), 1_000_000, cfg(), %{
             @spot
             | water: nil
           })[:ashore_away]
  end

  test "sensor fault → WATCH, on the water and on the beach alike (ADR 0129)" do
    flags = [fix_valid: true, sensor_fault: true]
    assert eval(tag(state: :riding, speed: 8.0, flags: flags))[:sensor_fault] == :watch
    assert eval(tag(state: :idle, pos: @ashore, flags: flags))[:sensor_fault] == :watch
    assert eval(tag(state: :riding, speed: 8.0))[:sensor_fault] == nil
  end

  test "flooding: enough duplicates inside the window → WATCH, also ashore (ADR 0129)" do
    now = 1_000_000
    n = cfg().flood_duplicates
    window_ms = cfg().flood_window_s * 1000
    recent = for i <- 1..n, do: now - i * 1000
    flooded = %{tag(state: :idle, pos: @ashore) | dup_ms: recent}
    assert eval(flooded, now)[:flooding] == :watch
    assert eval(%{flooded | dup_ms: Enum.drop(recent, 1)}, now)[:flooding] == nil
    assert eval(flooded, now + window_ms)[:flooding] == nil, "old duplicates age out"
  end

  test "no fix: frames without a fix for no_fix_watch_s → WATCH, also ashore (ADR 0129)" do
    watch_ms = cfg().no_fix_watch_s * 1000
    no_fix = tag(state: :idle, pos: @ashore, flags: [fix_valid: false])
    assert eval(%{no_fix | fix_ms: no_fix.last_seen_ms - watch_ms})[:no_fix] == :watch
    assert eval(%{no_fix | fix_ms: no_fix.last_seen_ms - watch_ms + 1})[:no_fix] == nil

    # Timed between frames: a tag gone silent after its last fix raises nothing.
    assert eval(%{no_fix | fix_ms: no_fix.last_seen_ms}, 1_000_000 + 2 * watch_ms)[:no_fix] ==
             nil

    fixed = tag(state: :riding, speed: 8.0)
    assert eval(%{fixed | fix_ms: fixed.last_seen_ms - watch_ms})[:no_fix] == nil
  end
end

defmodule Station.Rules.Engine do
  @moduledoc """
  Station-side detection (spec 14.2) as a pure function of a tag snapshot,
  the rule clock and the spot. Thresholds come from config (initial guesses).

  | Rule              | Condition                                                   | Level        |
  | ----------------- | ----------------------------------------------------------- | ------------ |
  | `:sos`            | frame type SOS (or state SOS)                               | SOS          |
  | `:tag_alert`      | state ALERT                                                 | ALERT        |
  | `:tag_pre_alert`  | state PRE_ALERT                                             | WATCH        |
  | `:lost_contact`   | silent ≥ 120 s, last state ≠ IDLE, outside launch zones     | WATCH → ALERT at 300 s |
  | `:drifting`       | over 5 min: mean speed 0.2–1.0 m/s, heading ±30°, not RIDING | WATCH        |
  | `:outside_boundary` | outside the boundary polygon for 60 s                    | WATCH        |
  | `:low_battery`    | `low_battery` flag while on the water                       | INFO         |
  | `:ashore`         | in a launch zone, speed < 1 m/s for 2 min                   | INFO, suppresses lost contact, drifting, boundary, low battery |

  The station-level `:radio_down` rule (ALERT) lives in `Station.Rules`, which
  owns the radio health and deaf time (ADR 0025).

  Ashore never suppresses SOS or the tag's own ALERT / PRE_ALERT (spec 14.2
  clarification, ADR 0021).
  """

  alias Station.Geo
  alias Station.Tracker.Tag

  @levels [:info, :watch, :alert, :sos]

  def levels, do: @levels
  def level_rank(level), do: Enum.find_index(@levels, &(&1 == level)) || -1

  def max_level(levels) do
    Enum.max_by(levels, &level_rank/1, fn -> nil end)
  end

  @doc "Conditions currently true for `tag`: `%{rule => level}`."
  def evaluate(%Tag{frame: nil}, _now_ms, _cfg, _spot), do: %{}

  def evaluate(%Tag{frame: f} = tag, now_ms, cfg, spot) do
    cfg = Map.new(cfg)
    # A frame without a position (spec 6.2) keeps the last known one; a tag
    # with no position at all counts as outside launch zones (ADR 0026).
    pos = Tag.position(tag)
    in_zone = pos != nil and Geo.in_circles?(pos, spot.launch_zones)
    ashore = ashore?(tag, now_ms, cfg, spot)

    tag_conditions =
      %{}
      |> put_if(f.type == :sos or f.state == :sos, :sos, :sos)
      |> put_if(f.state == :alert, :tag_alert, :alert)
      |> put_if(f.state == :pre_alert, :tag_pre_alert, :watch)

    auto =
      if ashore do
        %{ashore: :info}
      else
        %{}
        |> put_level(:lost_contact, lost_contact(tag, now_ms, in_zone, cfg))
        |> put_if(drifting?(tag, now_ms, cfg), :drifting, :watch)
        |> put_if(outside_boundary?(tag, now_ms, cfg, spot), :outside_boundary, :watch)
        |> put_if(f.flags.low_battery and not in_zone, :low_battery, :info)
      end

    Map.merge(auto, tag_conditions)
  end

  defp put_if(map, true, rule, level), do: Map.put(map, rule, level)
  defp put_if(map, _, _rule, _level), do: map

  defp put_level(map, _rule, nil), do: map
  defp put_level(map, rule, level), do: Map.put(map, rule, level)

  @doc """
  Lost contact level, or nil. Silence counts only listening time: while the
  station is deaf (`cfg.deaf_since_ms`, ADR 0025) it is frozen at the start of
  the deaf period.
  """
  def lost_contact(%Tag{frame: f, last_seen_ms: seen}, now_ms, in_zone, cfg) do
    heard_until = min(now_ms, Map.get(cfg, :deaf_since_ms) || now_ms)
    silent_s = (heard_until - seen) / 1000

    cond do
      f.state == :idle or in_zone -> nil
      silent_s >= cfg.lost_contact_alert_s -> :alert
      silent_s >= cfg.lost_contact_watch_s -> :watch
      true -> nil
    end
  end

  @doc "Inside a launch zone and slower than `ashore_max_mps` for `ashore_s`."
  def ashore?(%Tag{track: track}, now_ms, cfg, spot) do
    since =
      since(track, fn p ->
        p.speed_mps < cfg.ashore_max_mps and Geo.in_circles?({p.lat, p.lon}, spot.launch_zones)
      end)

    since != nil and now_ms - since >= cfg.ashore_s * 1000
  end

  @doc "Outside the boundary polygon (valid fixes only) for `outside_boundary_s`."
  def outside_boundary?(_tag, _now, _cfg, %{boundary: nil}), do: false

  def outside_boundary?(%Tag{track: track}, now_ms, cfg, spot) do
    fixes = Enum.filter(track, & &1.fix_valid)
    since = since(fixes, fn p -> not Geo.in_geometry?({p.lat, p.lon}, spot.boundary) end)
    since != nil and now_ms - since >= cfg.outside_boundary_s * 1000
  end

  @doc """
  Drifting (spec 14.2): over the last `drift_window_s`, mean speed within
  [drift_min_mps, drift_max_mps], every course within ±`drift_heading_tol_deg`
  of the circular mean, latest state not RIDING, and enough samples to span
  most of the window.
  """
  def drifting?(%Tag{frame: f, track: track}, now_ms, cfg) do
    window_ms = cfg.drift_window_s * 1000
    pts = Enum.take_while(track, &(now_ms - &1.t_ms <= window_ms))

    with false <- f.state == :riding,
         true <- length(pts) >= cfg.drift_min_samples,
         oldest = List.last(pts),
         true <- now_ms - oldest.t_ms >= 0.8 * window_ms do
      mean_speed = Enum.sum_by(pts, & &1.speed_mps) / length(pts)
      courses = Enum.map(pts, & &1.course_deg)
      mean_course = Geo.circular_mean(courses)

      mean_speed >= cfg.drift_min_mps and mean_speed <= cfg.drift_max_mps and
        Enum.all?(courses, &(Geo.angle_diff(&1, mean_course) <= cfg.drift_heading_tol_deg))
    else
      _ -> false
    end
  end

  # Timestamp of the oldest point in the newest-first run satisfying `pred`.
  defp since(track, pred) do
    track
    |> Enum.take_while(pred)
    |> List.last()
    |> case do
      nil -> nil
      p -> p.t_ms
    end
  end
end

defmodule Station.Rules.Engine do
  @moduledoc """
  Station-side detection (spec 14.2) as a pure function of a tag snapshot,
  the rule clock and the spot. Thresholds come from config (initial guesses).

  | Rule              | Condition                                                   | Level        |
  | ----------------- | ----------------------------------------------------------- | ------------ |
  | `:sos`            | frame type SOS (or state SOS)                               | SOS          |
  | `:tag_alert`      | state ALERT                                                 | ALERT        |
  | `:tag_pre_alert`  | state PRE_ALERT                                             | WATCH        |
  | `:lost_contact`   | silent ≥ 120 s (or 3 expected beacons), last state ≠ IDLE, outside launch zones | WATCH → ALERT at 300 s |
  | `:drifting`       | over 5 min, from positions: 0.2–1.0 m/s, heading ±30°, not RIDING | WATCH  |
  | `:outside_boundary` | outside the boundary polygon and launch zones for 60 s   | WATCH        |
  | `:low_battery`    | last known reading low while on the water; below critical  | INFO → WATCH |
  | `:weak_link`      | not IDLE, outside launch zones: median margin low, or half the frames lost | INFO |
  | `:ashore`         | not IDLE; in a launch zone, speed < 1 m/s for 2 min         | INFO, suppresses lost contact, drifting, boundary, low battery |
  | `:ashore_away`    | not IDLE; outside launch zones, speed < 1 m/s, on land or within 20 m of the water's edge, for 2 min | WATCH, replaces outside boundary (ADR 0076) |
  | `:remote_resolution` | another device ended the emergency episode with SEEN level 3; latched by the Tracker until a new episode (ADR 0122) | ALERT |
  | `:sensor_fault`   | the newest frame carries `sensor_fault`; also ashore (ADR 0129) | WATCH |
  | `:flooding`       | ≥ `flood_duplicates` duplicate frames within `flood_window_s`, relayed copies not counted; also ashore (ADR 0129) | WATCH |
  | `:no_fix`         | frames without `fix_valid` for `no_fix_watch_s`, timed between frames; also ashore (ADR 0129) | WATCH |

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
      |> put_if(tag.remote_resolution, :remote_resolution, :alert)
      |> put_if(f.flags[:sensor_fault] == true, :sensor_fault, :watch)
      |> put_if(flooding?(tag, now_ms, cfg), :flooding, :watch)
      |> put_if(no_fix?(tag, cfg), :no_fix, :watch)

    auto =
      cond do
        # Never left the beach: suppressed alike, but nothing to report (spec 14.2).
        ashore and f.state == :idle ->
          %{}

        ashore ->
          %{ashore: :info}

        true ->
          %{}
          |> put_level(:lost_contact, lost_contact(tag, now_ms, in_zone, cfg))
          |> put_if(drifting?(tag, now_ms, cfg), :drifting, :watch)
          |> shore_or_boundary(tag, now_ms, cfg, spot)
          |> put_level(:low_battery, if(not in_zone, do: low_battery(tag, cfg)))
          |> put_if(weak_link?(tag, now_ms, in_zone, cfg), :weak_link, :info)
      end

    Map.merge(auto, tag_conditions)
  end

  # Ashore away from launch replaces outside boundary: on land the fixes
  # straddle the water's edge, and the boundary run keeps restarting (ADR 0076).
  defp shore_or_boundary(map, tag, now_ms, cfg, spot) do
    if ashore_away?(tag, now_ms, cfg, spot),
      do: Map.put(map, :ashore_away, :watch),
      else: put_if(map, outside_boundary?(tag, now_ms, cfg, spot), :outside_boundary, :watch)
  end

  defp flooding?(%Tag{dup_ms: dups}, now_ms, cfg) do
    Enum.count(dups, &(now_ms - &1 <= cfg.flood_window_s * 1000)) >= cfg.flood_duplicates
  end

  # Timed between frames, so neither the tag's silence nor deaf time counts.
  defp no_fix?(%Tag{frame: f, fix_ms: fix_ms, last_seen_ms: seen}, cfg) do
    not f.flags.fix_valid and fix_ms != nil and seen - fix_ms >= cfg.no_fix_watch_s * 1000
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

    watch_s =
      max(cfg.lost_contact_watch_s, cfg.lost_contact_min_missed * expected_interval_s(f, cfg))

    cond do
      f.state == :idle or in_zone -> nil
      silent_s >= cfg.lost_contact_alert_s -> :alert
      silent_s >= watch_s -> :watch
      true -> nil
    end
  end

  @doc """
  The beacon interval the tag announced with `frame` (spec 7.1, ADR 0090), as
  `beacon_core::sched::base_interval` computes it: per state, test mode, and
  the critical-battery floors. An unknown battery is never critical; an
  unknown state takes the critical floor, as the core does.
  """
  def expected_interval_s(%{state: state, battery: battery, flags: flags}, cfg) do
    base =
      if flags.test_mode,
        do: cfg.test_mode_interval_s,
        else: Map.get(cfg.beacon_interval_s, state, cfg.critical_min_interval_s)

    cond do
      battery == nil or battery >= cfg.critical_battery_pct -> base
      state == :sos -> max(base, cfg.critical_min_interval_sos_s)
      true -> max(base, cfg.critical_min_interval_s)
    end
  end

  @doc """
  Weak link (spec 14.7, ADR 0092): not IDLE, outside launch zones, and over
  listening time (deaf time excluded, as for lost contact) either the median
  link margin of the last `weak_link_window_s` (at least
  `weak_link_min_frames` frames) is below `weak_link_margin_db`, or fewer than
  `weak_link_min_delivery` of the frames sent over `weak_link_loss_window_s`
  arrived while the median margin of those that did is below
  `weak_link_loss_margin_db`. Losses are counted from seq gaps, which hold
  across a change of beacon interval.
  """
  def weak_link?(%Tag{frame: %{state: :idle}}, _now_ms, _in_zone, _cfg), do: false
  def weak_link?(_tag, _now_ms, true, _cfg), do: false

  def weak_link?(%Tag{link: link}, now_ms, _in_zone, cfg) do
    heard_until = min(now_ms, Map.get(cfg, :deaf_since_ms) || now_ms)
    since = fn s -> Enum.take_while(link, &(heard_until - &1.t_ms <= s * 1000)) end

    margins =
      cfg.weak_link_window_s |> since.() |> Enum.map(&margin_db(&1.snr, cfg.sf)) |> Enum.sort()

    low_margin =
      length(margins) >= cfg.weak_link_min_frames and
        Enum.at(margins, div(length(margins), 2)) < cfg.weak_link_margin_db

    recent = since.(cfg.weak_link_loss_window_s)
    arrived = length(recent)
    lost = Enum.sum_by(recent, &Map.get(&1, :missed, 0))
    kept = recent |> Enum.map(&margin_db(&1.snr, cfg.sf)) |> Enum.sort()

    # Frames lost near the station are a fall or a dunking, not range: the
    # loss half counts only while the frames that arrive are weak too.
    lossy =
      arrived > 0 and arrived < cfg.weak_link_min_delivery * (arrived + lost) and
        Enum.at(kept, div(arrived, 2)) < cfg.weak_link_loss_margin_db

    low_margin or lossy
  end

  @doc """
  Link margin: SNR above the decode threshold of spreading factor `sf`
  (spec 11.1: SF7 −7.5 dB, 2.5 dB lower per step).
  """
  def margin_db(snr, sf), do: snr + 7.5 + 2.5 * (sf - 7)

  # Low battery (ADR 0090): INFO from the tag's own flag, WATCH below the
  # critical level where the tag stretches its beacons. Read from the last
  # known reading, so an unknown one cannot clear it.
  defp low_battery(%Tag{last_battery: {pct, _low}}, cfg) when pct < cfg.critical_battery_pct,
    do: :watch

  defp low_battery(%Tag{last_battery: {_pct, true}}, _cfg), do: :info
  defp low_battery(_tag, _cfg), do: nil

  @doc "Inside a launch zone and slower than `ashore_max_mps` for `ashore_s`."
  def ashore?(%Tag{track: track}, now_ms, cfg, spot) do
    since =
      since(track, fn p ->
        p.speed_mps < cfg.ashore_max_mps and Geo.in_circles?({p.lat, p.lon}, spot.launch_zones)
      end)

    since != nil and now_ms - since >= cfg.ashore_s * 1000
  end

  @doc """
  Outside the boundary polygon (valid fixes only) for `outside_boundary_s`.
  A launch zone counts as inside: the beach is land, outside a water boundary,
  and riders reach the water from there (ADR 0076).
  """
  def outside_boundary?(_tag, _now, _cfg, %{boundary: nil}), do: false

  def outside_boundary?(%Tag{track: track}, now_ms, cfg, spot) do
    fixes = Enum.filter(track, & &1.fix_valid)

    since =
      since(fixes, fn p ->
        pos = {p.lat, p.lon}
        not Geo.in_geometry?(pos, spot.boundary) and not Geo.in_circles?(pos, spot.launch_zones)
      end)

    since != nil and now_ms - since >= cfg.outside_boundary_s * 1000
  end

  @doc """
  Ashore away from launch (ADR 0076): latest state not IDLE, and for
  `ashore_s` every valid fix is outside launch zones, slower than
  `ashore_max_mps`, and on land or within `shore_margin_m` of the water's edge.
  """
  def ashore_away?(_tag, _now, _cfg, %{water: nil}), do: false
  def ashore_away?(%Tag{frame: %{state: :idle}}, _now, _cfg, _spot), do: false

  def ashore_away?(%Tag{track: track}, now_ms, cfg, spot) do
    margin = Map.get(cfg, :shore_margin_m, 20)

    since =
      track
      |> Enum.filter(& &1.fix_valid)
      |> since(fn p ->
        pos = {p.lat, p.lon}

        p.speed_mps < cfg.ashore_max_mps and not Geo.in_circles?(pos, spot.launch_zones) and
          (not Geo.in_geometry?(pos, spot.water) or
             (Geo.edge_distance_m(pos, spot.water) || margin + 1) <= margin)
      end)

    since != nil and now_ms - since >= cfg.ashore_s * 1000
  end

  @doc """
  Drifting (spec 14.2, 14.7, ADR 0027), computed from positions: over the
  last `drift_window_s`, the net displacement speed lies within
  [drift_min_mps, drift_max_mps] and every `drift_segment_s` segment of the
  track heads within ±`drift_heading_tol_deg` of the net bearing. Valid fixes
  only, latest state not RIDING, and enough samples to span most of the window.

  Reported speed and course are not used: at drift speeds GNSS heading of
  motion scatters by tens of degrees, and wave motion swamps it, while a few
  metres of position noise vanish against 60–240 m of drift.
  """
  def drifting?(%Tag{frame: f, track: track}, now_ms, cfg) do
    window_ms = cfg.drift_window_s * 1000

    pts =
      track
      |> Enum.take_while(&(now_ms - &1.t_ms <= window_ms))
      |> Enum.filter(& &1.fix_valid)
      |> Enum.reverse()

    with false <- f.state == :riding,
         true <- length(pts) >= cfg.drift_min_samples,
         [first | _] = pts,
         last = List.last(pts),
         span_ms = last.t_ms - first.t_ms,
         true <- span_ms >= 0.8 * window_ms do
      a = {first.lat, first.lon}
      b = {last.lat, last.lon}
      net_mps = Geo.distance_m(a, b) / (span_ms / 1000)
      net_bearing = Geo.bearing_deg(a, b)
      segs = segments(pts, Map.get(cfg, :drift_segment_s, 60) * 1000)

      net_mps >= cfg.drift_min_mps and net_mps <= cfg.drift_max_mps and segs != [] and
        Enum.all?(segs, fn {p, q} ->
          Geo.angle_diff(Geo.bearing_deg({p.lat, p.lon}, {q.lat, q.lon}), net_bearing) <=
            cfg.drift_heading_tol_deg
        end)
    else
      _ -> false
    end
  end

  # Consecutive track segments at least `min_ms` long, oldest first. A loop
  # over the track, not body recursion over runtime data (ADR 0075, R1).
  defp segments(track, min_ms) do
    track
    |> Stream.unfold(fn
      [p | rest] ->
        case Enum.drop_while(rest, &(&1.t_ms - p.t_ms < min_ms)) do
          [q | _] = tail -> {{p, q}, tail}
          [] -> nil
        end

      [] ->
        nil
    end)
    |> Enum.to_list()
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

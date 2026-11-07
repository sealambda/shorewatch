defmodule StationWeb.Present do
  @moduledoc "View models and formatting shared by the LiveViews."

  alias Station.{Alerts, Clock, Config, Geo, Roster, Tracker}
  alias Station.Rules.Engine
  alias Station.Tracker.Tag

  @doc "Highest open alert level per device: `%{device_id => level_atom}`."
  def levels_by_device(open_alerts) do
    open_alerts
    |> Enum.group_by(& &1.device_id, &Alerts.level_atom/1)
    |> Map.new(fn {id, levels} -> {id, Engine.max_level(levels)} end)
  end

  @doc """
  The alert that speaks for each device on the map: its highest open alert,
  the oldest within a level (`Alerts.list_open/0` order). `%{device_id => alert}`.
  """
  def top_alerts(open_alerts) do
    open_alerts
    |> Enum.group_by(& &1.device_id)
    |> Map.new(fn {id, [top | _]} -> {id, top} end)
  end

  @doc """
  Open alert rules per device, `%{device_id => MapSet of rule}`: a drifting
  alert gets the drift arrow, a lost-contact alert the search hypotheses.
  """
  def rules_by_device(open_alerts) do
    open_alerts
    |> Enum.group_by(& &1.device_id, & &1.rule)
    |> Map.new(fn {id, rules} -> {id, MapSet.new(rules)} end)
  end

  @doc "Marker level: open alert level, else `:idle` / `:ok`."
  def tag_level(%Tag{} = tag, levels) do
    Map.get(levels, tag.id) || if(tag.frame && tag.frame.state == :idle, do: :idle, else: :ok)
  end

  @doc """
  Map payload for one tag (spec 14.4, ADR 0074): level, the open alert's
  glyph, a heading above `heading_min_mps`, whether it pulses (unacknowledged
  ALERT or SOS), the rescue badge, only the last `tail_s` of track, for a
  drifting tag where the last drift window's drift would take it next, and
  for a silent tag its age and where to look (ADR 0091).
  """
  def tag_vm(%Tag{} = tag, levels, tops \\ %{}, rules \\ %{}, now \\ Clock.utc_now()) do
    {lat, lon} = Tag.position(tag) || {nil, nil}
    level = tag_level(tag, levels)
    top = Map.get(tops, tag.id)
    tail = tail(tag.track, cfg(:tail_s) * 1000)
    open = Map.get(rules, tag.id, MapSet.new())
    age_s = seen_age_s(tag.last_seen_at, now)
    stale = stale?(tag, age_s)

    %{
      id: tag.id,
      name: Roster.display_name(tag.id),
      lat: lat,
      lon: lon,
      level: level,
      glyph: top && reason_glyph(top.rule, tag.frame && tag.frame.reason),
      heading: heading(tag.frame, tail),
      pulse: top != nil and level in [:alert, :sos] and is_nil(top.acked_at),
      rescue: rescue?(tag, top, level),
      tail: Enum.map(tail, &[&1.lon, &1.lat]),
      drift: MapSet.member?(open, "drifting") && drift(tag.track),
      stale: stale,
      ago: stale && fmt_age_short(age_s),
      search:
        (MapSet.member?(open, "lost_contact") or (stale and level in [:alert, :sos])) &&
          search(tag, age_s, MapSet.member?(open, "drifting")),
      via: via_vm(tag)
    }
  end

  # The relayer's last position, for the dotted line to the tag (spec 14.9).
  defp via_vm(%Tag{via: %{id: id}}) do
    with %Tag{} = relayer <- Tracker.get(id), {lat, lon} <- Tag.position(relayer) do
      %{at: [lon, lat], name: Roster.display_name(id)}
    else
      _ -> nil
    end
  end

  defp via_vm(_tag), do: nil

  @doc """
  Stale (ADR 0091): not IDLE, and silent for `stale_after_missed` of the
  beacon intervals its last frame announced, in real time (ADR 0073).
  """
  def stale?(%Tag{frame: %{state: state} = f}, age_s) when state != :idle and is_number(age_s),
    do: age_s >= cfg(:stale_after_missed) * Engine.expected_interval_s(f, Station.Rules.config())

  def stale?(_tag, _age_s), do: false

  # Where to look for a silent tag (ADR 0091), grown with its real silence
  # time up to `search_max_s`: the line it would have ridden if still riding,
  # and the circle it could have drifted to.
  defp search(%Tag{track: track} = tag, age_s, drifting) do
    fixes = Enum.filter(track, &Map.get(&1, :fix_valid, true))

    case fixes do
      [last | _] ->
        t = min(age_s || 0, cfg(:search_max_s))
        rules = Station.Rules.config()

        %{
          riding: riding(tag.frame, fixes, t),
          drift: drift_circle(last, drifting && track, t, rules)
        }

      [] ->
        nil
    end
  end

  defp riding(%{state: :riding} = frame, [last | _] = fixes, t) do
    # At the edge of range fixes are sparse: the bearing takes at least the
    # last two, however far apart.
    heading =
      case Enum.take_while(fixes, &(last.t_ms - &1.t_ms <= cfg(:search_heading_s) * 1000)) do
        [_] -> Enum.take(fixes, 2)
        within -> within
      end

    first = List.last(heading)
    from = {last.lat, last.lon}

    # The speed they were riding at: points from a launch or a fall before
    # the last RIDING frame would pull the median down.
    speeds =
      fixes
      |> Enum.take_while(&(last.t_ms - &1.t_ms <= cfg(:search_speed_s) * 1000))
      |> Enum.filter(
        &(Map.get(&1, :state, :riding) == :riding and is_number(Map.get(&1, :speed_mps)))
      )
      |> Enum.map(& &1.speed_mps)

    speed = if speeds == [], do: frame.speed_mps, else: median(speeds)

    if Geo.distance_m({first.lat, first.lon}, from) > 3 and is_number(speed) do
      bearing = Geo.bearing_deg({first.lat, first.lon}, from)
      dist = water_reach_m(from, bearing, speed * t, Config.spot().water)
      {lat, lon} = Geo.destination(from, bearing, dist)
      %{to: [lon, lat], m: round(dist)}
    end
  end

  defp riding(_frame, _fixes, _t), do: nil

  # The drift arrow's measure, scaled to the silence: the centre moves by the
  # tag's own drift while its drifting alert is open; the radius allows the
  # fastest drift.
  defp drift_circle(last, track, t, rules) do
    {lat, lon} =
      case drift_vector(track) do
        {dist, bearing} ->
          Geo.destination({last.lat, last.lon}, bearing, dist * t / rules.drift_window_s)

        nil ->
          {last.lat, last.lon}
      end

    %{at: [lon, lat], r: round(rules.drift_max_mps * t)}
  end

  @doc """
  How far along `bearing` from `from` stays on the water, up to `dist`, in
  100 m steps; all of it without a water polygon or from a point off the
  water, where there is no shore ahead to stop at.
  """
  # ponytail: 100 m steps over the water polygon; bisect if spots get large.
  def water_reach_m(_from, _bearing, dist, nil), do: dist

  def water_reach_m(from, bearing, dist, water) do
    if Geo.in_geometry?(from, water), do: reach(from, bearing, dist, water), else: dist
  end

  defp reach(from, bearing, dist, water) do
    0
    |> Stream.iterate(&(&1 + 100))
    |> Stream.take_while(&(&1 < dist))
    |> Enum.find(fn d -> not Geo.in_geometry?(Geo.destination(from, bearing, d + 100), water) end)
    |> case do
      nil -> dist
      d -> d
    end
  end

  defp median(xs) do
    sorted = Enum.sort(xs)
    Enum.at(sorted, div(length(sorted), 2))
  end

  @doc """
  What the station knew when it last heard a silent tag (ADR 0091), as
  facts, not a verdict: battery, link margin and its trend, last state.
  """
  def evidence(%Tag{frame: f} = tag) do
    [
      case tag.last_battery do
        {pct, _} -> "Battery #{pct}%"
        nil -> "Battery unknown"
      end,
      link_evidence(tag.link),
      f &&
        "Last #{String.downcase(fmt_state(f.state))}" <>
          if(is_number(f.speed_mps), do: ", #{Float.round(f.speed_mps * 1.0, 1)} m/s", else: "") <>
          if(f.flags.impact_detected, do: ", impact", else: "")
    ]
    |> Enum.filter(& &1)
  end

  defp link_evidence([newest | _] = link) do
    sf = Config.radio().sf
    now_db = Engine.margin_db(newest.snr, sf)
    trend_ms = cfg(:evidence_trend_s) * 1000
    oldest = link |> Enum.take_while(&(newest.t_ms - &1.t_ms <= trend_ms)) |> List.last()
    drop = Engine.margin_db(oldest.snr, sf) - now_db

    # A drop far above the floor is not a fade: strong is checked first.
    cond do
      now_db >= cfg(:evidence_strong_db) ->
        "Link strong until silent: #{fmt_db(now_db)} dB margin"

      drop >= cfg(:evidence_fade_db) ->
        "Link fading: #{fmt_db(now_db)} dB margin, down #{fmt_db(drop)} dB"

      true ->
        "Link margin #{fmt_db(now_db)} dB"
    end
  end

  defp link_evidence(_), do: nil

  # The drifting rule's own measure (ADR 0027): net displacement over the
  # drift window, drawn forward by the same time, so the arrow shows where
  # the rider will be if nothing changes.
  defp drift([newest | _] = track) do
    with {dist, bearing} <- drift_vector(track) do
      {tlat, tlon} = Geo.destination({newest.lat, newest.lon}, bearing, dist)
      %{to: [tlon, tlat], bearing: round(bearing)}
    end
  end

  defp drift(_track), do: nil

  # Net displacement over the drift window, `{metres, bearing}`, or nil
  # below 5 m.
  defp drift_vector([newest | _] = track) do
    window_ms = Station.Rules.config().drift_window_s * 1000

    case Enum.take_while(track, &(newest.t_ms - &1.t_ms <= window_ms)) |> List.last() do
      %{lat: lat, lon: lon} = oldest when oldest != newest ->
        from = {newest.lat, newest.lon}
        dist = Geo.distance_m({lat, lon}, from)
        if dist > 5, do: {dist, Geo.bearing_deg({lat, lon}, from)}

      _ ->
        nil
    end
  end

  defp drift_vector(_track), do: nil

  @doc "The whole track window of one tag, newest first, for the selected tag."
  def track_coords(%Tag{track: track}), do: Enum.map(track, &[&1.lon, &1.lat])

  # Track points are stamped on the rule clock, so the tail spans the same
  # simulated time when the twin runs faster than real time.
  defp tail([], _window_ms), do: []

  defp tail([newest | _] = track, window_ms),
    do: Enum.take_while(track, &(newest.t_ms - &1.t_ms <= window_ms))

  # From positions, not the GNSS course, which scatters at low speed (ADR 0027).
  defp heading(%{speed_mps: v}, [a, b | _]) when is_number(v) do
    if v >= cfg(:heading_min_mps) and Geo.distance_m({b.lat, b.lon}, {a.lat, a.lon}) > 3,
      do: round(Geo.bearing_deg({b.lat, b.lon}, {a.lat, a.lon}))
  end

  defp heading(_frame, _tail), do: nil

  # Help is on its way to a tag that still has an open alert: the operator
  # pressed Responding, or in an emergency the tag confirms a responder's
  # level 2 reached it (`responder_coming`, which clears when the emergency
  # ends, spec 7.8). Not `seen_by`: it keeps answers from earlier emergencies.
  defp rescue?(_tag, nil, _level), do: false
  defp rescue?(_tag, %{responding_at: %DateTime{}}, _level), do: true

  defp rescue?(%Tag{frame: %{flags: %{responder_coming: true}}}, _top, level)
       when level in [:alert, :sos],
       do: true

  defp rescue?(_tag, _top, _level), do: false

  defp cfg(key), do: Application.fetch_env!(:station, __MODULE__)[key]

  # Who answers this distress (14.10): nil without areas or emergency, else
  # `:own`, `:none` (in no area) or the owning station's hex ID.
  defp area(f) do
    areas = Config.spot().areas

    if f && areas != [] && Station.Frame.emergency?(f),
      do: area_label(Station.Areas.owner(areas, f))
  end

  defp area_label(nil), do: :none

  defp area_label(id),
    do: if(id == Config.station_id(), do: :own, else: Roster.format_id(id))

  @doc "Row data for roster and drawer."
  # A flat field map: each `f && f.x` counts as a branch.
  # credo:disable-for-next-line Credo.Check.Refactor.CyclomaticComplexity
  def tag_row(%Tag{} = tag, levels, now \\ Clock.utc_now()) do
    f = tag.frame
    pos = Tag.position(tag)
    age_s = seen_age_s(tag.last_seen_at, now)
    stale = stale?(tag, age_s)
    station = Config.station_position()

    {dist, bearing} =
      if pos && station do
        s = {station.lat, station.lon}
        {Geo.distance_m(s, pos), Geo.bearing_deg(s, pos)}
      else
        {nil, nil}
      end

    %{
      id: tag.id,
      hex: Roster.format_id(tag.id),
      name: Roster.display_name(tag.id),
      rider: Roster.rider_name(tag.id),
      level: tag_level(tag, levels),
      state: f && f.state,
      # Counted from when the state started (spec 14.7, ADR 0136), so it
      # grows between frames and past the frame field's cap.
      time_in_state_s: seen_age_s(tag.state_since, now),
      time_in_state_capped: tag.state_since_capped,
      # The last known reading (ADR 0090): a frame's unknown 255 does not hide it.
      battery: tag.last_battery && elem(tag.last_battery, 0),
      low_battery: tag.last_battery && elem(tag.last_battery, 1),
      fix_valid: f && f.flags.fix_valid,
      has_position: f != nil and Station.Frame.position?(f),
      replay_rejected: tag.replay_rejected,
      fix_age_s: f && f.fix_age_s,
      speed_mps: f && f.speed_mps,
      seen_received: f && f.flags.seen_received,
      responder_coming: f && f.flags.responder_coming,
      impact: f && f.flags.impact_detected,
      test_mode: f && f.flags.test_mode,
      last_seen_s: age_s,
      rssi: tag.rssi,
      snr: tag.snr,
      delivery: Tag.delivery_ratio(tag),
      distance_m: dist,
      bearing_deg: bearing,
      lat: pos && elem(pos, 0),
      lon: pos && elem(pos, 1),
      seen_by: tag.seen_by,
      seen_sent: tag.seen_sent,
      reason: f && f.reason,
      # The newest frame came inside a RELAY: who passed it on, and how well
      # they heard the tag (spec 14.9).
      via: tag.via && Map.put(tag.via, :name, Roster.display_name(tag.via.id)),
      area: area(f),
      stale: stale,
      evidence: stale && evidence(tag),
      # The board's mark points where the map's does.
      heading: heading(f, tail(tag.track, cfg(:tail_s) * 1000))
    }
  end

  @doc "Link margin in dB above the decode threshold of the station's SF (ADR 0091)."
  def link_margin(nil), do: nil
  def link_margin(snr), do: Engine.margin_db(snr, Config.radio().sf)

  @doc """
  Real time since the station last heard the tag, in rule-clock seconds (the
  twin's simulated seconds). Not `last_seen_ms`: deaf time and restarts move
  that forward so they do not count as silence (ADR 0024, 0025), which is
  right for lost contact but would tell an operator a tag was heard more
  recently than it was.
  """
  def seen_age_s(nil, _now), do: nil

  def seen_age_s(%DateTime{} = at, now) do
    max(0, trunc(DateTime.diff(now, at, :millisecond) * Clock.time_scale() / 1000))
  end

  @doc """
  Tags by level (highest first), then those not heard lately, then by name
  (spec 14.4, ADR 0128): a list that holds still while tags beacon, with
  silence and trouble on top.
  """
  def sort_rows(rows) do
    Enum.sort_by(rows, fn r ->
      {-Engine.level_rank(row_rank_level(r.level)), not r.stale, String.downcase(r.name), r.id}
    end)
  end

  defp row_rank_level(level) when level in [:info, :watch, :alert, :sos], do: level
  defp row_rank_level(_), do: nil

  @doc "A log event's payload as `{key, value}` text pairs, by key, without empty ones."
  def event_fields(payload) when is_map(payload) do
    for {k, v} <- Enum.sort_by(payload, &to_string(elem(&1, 0))), v not in [nil, ""] do
      {to_string(k),
       if(is_binary(v) or is_number(v) or is_atom(v), do: to_string(v), else: Jason.encode!(v))}
    end
  end

  def event_fields(_payload), do: []

  @doc ~s(A tag state as a word in a sentence: "Riding", "Pre-alert".)
  def state_word(nil), do: "No frame yet"
  def state_word(:pre_alert), do: "Pre-alert"
  def state_word(:sos), do: "SOS"
  def state_word(s), do: s |> Atom.to_string() |> String.capitalize()

  def fmt_age(nil), do: "never"
  def fmt_age(s) when s < 60, do: "#{s} s"
  def fmt_age(s) when s < 3600, do: "#{div(s, 60)} min #{rem(s, 60)} s"
  def fmt_age(s), do: "#{div(s, 3600)} h #{div(rem(s, 3600), 60)} min"

  @doc "Age for a narrow column: seconds, then whole minutes, then hours."
  def fmt_age_short(nil), do: "–"
  def fmt_age_short(s) when s < 60, do: "#{s} s"
  def fmt_age_short(s) when s < 3600, do: "#{div(s, 60)} min"
  def fmt_age_short(s), do: "#{div(s, 3600)} h"

  def fmt_distance(nil), do: "–"
  def fmt_distance(m) when m < 1000, do: "#{round(m)} m"
  def fmt_distance(m), do: "#{Float.round(m / 1000, 2)} km"

  def fmt_bearing(nil), do: "–"
  def fmt_bearing(b), do: "#{round(b)}° #{Geo.compass(b)}"

  def fmt_state(nil), do: "–"
  def fmt_state(s), do: s |> Atom.to_string() |> String.upcase() |> String.replace("_", " ")

  def fmt_pct(nil), do: "–"
  def fmt_pct(x), do: "#{round(x * 100)}%"

  def fmt_battery(nil), do: "?"
  def fmt_battery(b), do: "#{b}%"

  @doc "\"via Ben · −97 dBm / −4.5 dB\": the relayer and how it heard the tag (spec 14.9)."
  def fmt_via(%{name: name, rssi: rssi, snr: snr}),
    do: "via #{name} · #{fmt_db(rssi)} dBm / #{fmt_db(snr)} dB"

  @doc "Who answers this distress over the air (spec 14.10)."
  def fmt_area(:own), do: "In this station's area: this station answers."
  def fmt_area(:none), do: "In no station's area: every station answers."

  def fmt_area(owner) do
    s = Keyword.get(Application.get_env(:station, Station.Responder, []), :seen_defer_s, 10)
    "In station #{owner}'s area: this station answers only if no SEEN gets through for #{s} s."
  end

  def fmt_db(nil), do: "–"
  def fmt_db(x), do: :erlang.float_to_binary(x * 1.0, decimals: 1)

  def fmt_time(nil), do: ""
  def fmt_time(%DateTime{} = t), do: Calendar.strftime(t, "%H:%M:%S")

  @doc "How long ago `t` was, for an alert or log time (ADR 0109)."
  def fmt_ago(%DateTime{} = t, %DateTime{} = now),
    do: "#{fmt_age_short(max(DateTime.diff(now, t), 0))} ago"

  @rule_names %{
    "sos" => "SOS button",
    "tag_alert" => "Stopped, no response",
    "tag_pre_alert" => "Stopped, rider warned",
    "lost_contact" => "Lost contact",
    "weak_link" => "Weak link",
    "drifting" => "Drifting",
    "outside_boundary" => "Outside boundary",
    "low_battery" => "Low battery",
    "ashore" => "Ashore",
    "ashore_away" => "Ashore away from launch",
    "remote_resolution" => "Resolved by another device: confirm",
    "sensor_fault" => "Sensor fault: impact or motion detection off",
    "no_fix" => "No GNSS fix: position not updating",
    "flooding" => "Flooding the channel: call the rider in",
    "radio_down" => "Radio down: the station cannot hear",
    "storage_down" => "Storage down: the station cannot save"
  }

  def rule_name(rule), do: Map.get(@rule_names, rule, rule)

  # A tag alert or pre-alert names what started it (spec 14.2, ADR 0114).
  @tag_rules ~w(tag_alert tag_pre_alert)
  @reason_names %{impact: "Impact", capsize: "Capsized", submersion: "Under water"}
  @reason_glyphs %{
    stopped_timeout: "clock",
    impact: "impact",
    capsize: "capsize",
    submersion: "submersion"
  }

  @doc "The alert reason of the tag an open alert is about, or nil."
  def alert_reason(%{rule: rule, device_id: id}) when rule in @tag_rules do
    case Tracker.get(id) do
      %Tag{frame: %Station.Frame{reason: reason}} -> reason
      _ -> nil
    end
  end

  def alert_reason(_alert), do: nil

  @doc """
  An alert's name: a tag alert or pre-alert names its reason ("Impact, no
  response"); a reserved reason shows as "reason n" (ADR 0114).
  """
  def alert_name(alert), do: reason_name(alert.rule, alert_reason(alert))

  def reason_name(rule, _reason) when rule not in @tag_rules, do: rule_name(rule)
  def reason_name(rule, n) when is_integer(n), do: "#{rule_name(rule)}, reason #{n}"

  def reason_name(rule, reason) do
    case @reason_names[reason] do
      nil -> rule_name(rule)
      name -> "#{name}, " <> if(rule == "tag_alert", do: "no response", else: "rider warned")
    end
  end

  @doc "The glyph of an alert: a tag alert's reason, else its rule's."
  def alert_glyph(alert), do: reason_glyph(alert.rule, alert_reason(alert))

  def reason_glyph(rule, reason) when rule in @tag_rules,
    do: Map.get(@reason_glyphs, reason, glyph(rule))

  def reason_glyph(rule, _reason), do: glyph(rule)

  @doc "Plate colours for a level: background and the text that reads on it."
  def level_class(level) do
    case to_string(level) do
      "sos" -> "bg-lvl-sos text-paper"
      "alert" -> "bg-lvl-alert text-ink"
      "watch" -> "bg-lvl-watch text-ink"
      "info" -> "bg-lvl-info text-paper"
      "idle" -> "bg-shell text-muted"
      _ -> "bg-paper text-ink"
    end
  end

  @doc "SVG fill and glyph stroke for a level's mark."
  def level_mark_class(level) do
    case to_string(level) do
      "sos" -> {"fill-lvl-sos stroke-ink", "stroke-paper"}
      "alert" -> {"fill-lvl-alert stroke-ink", "stroke-ink"}
      "watch" -> {"fill-lvl-watch stroke-ink", "stroke-ink"}
      "info" -> {"fill-lvl-info stroke-ink", "stroke-paper"}
      "idle" -> {"fill-paper stroke-muted", "stroke-muted"}
      _ -> {"fill-ink stroke-paper", "stroke-paper"}
    end
  end

  def fmt_level(level) do
    case to_string(level) do
      "sos" -> "SOS"
      "ok" -> "OK"
      other -> String.capitalize(other)
    end
  end

  # Marks (ADR 0074): one drawn set for the map hook (as JSON) and the HTML.
  # Shapes sit on a 32-unit grid and carry the level; glyphs sit on a 24-unit
  # grid, are stroked, and name the open alert's rule.
  @shapes %{
    "circle" => "M16 2.5a13.5 13.5 0 1 0 0 27a13.5 13.5 0 1 0 0-27z",
    "diamond" => "M16 1.5 30.5 16 16 30.5 1.5 16z",
    "triangle" => "M16 2.5 30.5 28.5H1.5z",
    "square" => "M8 4h16a4 4 0 0 1 4 4v16a4 4 0 0 1-4 4H8a4 4 0 0 1-4-4V8a4 4 0 0 1 4-4z",
    "chevron" => "M16 2 27 28 16 21.5 5 28z",
    "dot" => "M16 9a7 7 0 1 0 0 14a7 7 0 1 0 0-14z",
    "ring" => "M16 10a6 6 0 1 0 0 12a6 6 0 1 0 0-12z"
  }

  @glyphs %{
    "exclaim" => "M12 5.5v8.5M12 18.5v.01",
    "clock" => "M12 4.5a7.5 7.5 0 1 0 0 15a7.5 7.5 0 1 0 0-15zM12 8v4.25l2.75 1.75",
    "signal_off" => "M4 10a11 11 0 0 1 16 0M7.5 13.75a6 6 0 0 1 9 0M12 18v.01M4 4l16 16",
    # The two lower arcs of the signal: the link is near its floor (ADR 0092).
    "signal_weak" => "M7.5 13.75a6 6 0 0 1 9 0M12 18v.01",
    "drift" =>
      "M3.5 9c2.8-2.2 5.7-2.2 8.5 0s5.7 2.2 8.5 0M3.5 15c2.8-2.2 5.7-2.2 8.5 0s5.7 2.2 8.5 0",
    "boundary" => "M14 4h6v6M20 4l-8 8M10 5H6a2 2 0 0 0-2 2v11a2 2 0 0 0 2 2h11a2 2 0 0 0 2-2v-4",
    "battery" =>
      "M4.5 8h12a1.5 1.5 0 0 1 1.5 1.5v5a1.5 1.5 0 0 1-1.5 1.5h-12A1.5 1.5 0 0 1 3 14.5v-5A1.5 1.5 0 0 1 4.5 8zM21 11v2M6.5 11v2",
    "pin" => "M12 20.5s-6.5-5.6-6.5-10.5a6.5 6.5 0 0 1 13 0c0 4.9-6.5 10.5-6.5 10.5zM12 10v.01",
    "info" => "M12 11v6.5M12 6.5v.01",
    "lifebuoy" =>
      "M12 3.5a8.5 8.5 0 1 0 0 17a8.5 8.5 0 1 0 0-17zM12 8.25a3.75 3.75 0 1 0 0 7.5a3.75 3.75 0 1 0 0-7.5zM6 6l3.35 3.35M14.65 14.65 18 18M18 6l-3.35 3.35M9.35 14.65 6 18",
    "tower" => "M4.5 8.5 12 4l7.5 4.5M6.5 8.5v4.5h11V8.5M8 13l-2.5 7.5M16 13l2.5 7.5M7 17.5h10",
    "check" => "M5 12.5l4.5 4.5L19 7.5",
    # Alert reasons (ADR 0114): a burst, an upturned hull, sinking below a wave.
    "impact" =>
      "M12 3.5l1.8 5.2 5.2-1.8-2.8 4.6 4.3 2.5-5.3.8.6 5.4L12 16.3l-3.8 3.9.6-5.4-5.3-.8 4.3-2.5-2.8-4.6 5.2 1.8z",
    "capsize" => "M5 6.5h14l-2.5 5h-9zM12 11.5v4M3.5 18c2.8-2.2 5.7-2.2 8.5 0s5.7 2.2 8.5 0",
    "submersion" => "M3.5 7c2.8-2.2 5.7-2.2 8.5 0s5.7 2.2 8.5 0M12 10.5v9M8.5 16 12 19.5l3.5-3.5",
    # Shore places (ADR 0086).
    "anchor" =>
      "M12 3.5a2 2 0 1 0 0 4a2 2 0 1 0 0-4zM12 7.5v13M8.5 10.5h7M5 14a7 6.5 0 0 0 14 0M3.5 15.5 5 14l1.5 1.5M17.5 15.5 19 14l1.5 1.5",
    "slipway" => "M3 7.5h3.5l10 8.5M12 19.5c1.5-1 3-1 4.5 0s3 1 4.5 0M3 19.5c1.5-1 3-1 4.5 0",
    "ferry" => "M3.5 14h17l-2.5 5h-12zM7 14v-4h10v4M12 10V6.5"
  }

  @level_shapes %{
    sos: "circle",
    alert: "diamond",
    watch: "triangle",
    info: "square",
    ok: "chevron",
    idle: "ring"
  }

  @rule_glyphs %{
    "sos" => "sos",
    "tag_alert" => "exclaim",
    "tag_pre_alert" => "clock",
    "lost_contact" => "signal_off",
    "weak_link" => "signal_weak",
    "drifting" => "drift",
    "outside_boundary" => "boundary",
    "low_battery" => "battery",
    "ashore" => "pin",
    "ashore_away" => "pin",
    "remote_resolution" => "exclaim",
    "sensor_fault" => "exclaim",
    "no_fix" => "signal_off",
    "flooding" => "signal_weak",
    "radio_down" => "signal_off"
  }

  @doc "Shapes, glyphs and the level-to-shape table, for the map hook."
  def marks, do: %{shapes: @shapes, glyphs: @glyphs, levels: @level_shapes}

  def shape_path(level),
    do: @shapes[Map.get(@level_shapes, level_atom(level), "chevron")]

  def glyph(rule), do: Map.get(@rule_glyphs, rule, "exclaim")
  def glyph_path(name), do: @glyphs[name]

  defp level_atom(l) when is_atom(l), do: l
  defp level_atom(l) when is_binary(l), do: String.to_existing_atom(l)

  @doc """
  Spot features for the map: water (drawn only without a basemap), launch
  zones as polygons, station, shore places.
  """
  def spot_for_map(spot) do
    zones =
      for z <- spot.launch_zones do
        ring =
          for i <- 0..64 do
            {lat, lon} = Geo.destination({z.lat, z.lon}, i * 360 / 64, z.radius_m)
            [lon, lat]
          end

        feature(%{"type" => "Polygon", "coordinates" => [ring]}, "launch_zone", z.name)
      end

    station =
      if s = spot.station,
        do: [feature(%{"type" => "Point", "coordinates" => [s.lon, s.lat]}, "station", s.name)],
        else: []

    rings =
      if s = spot.station do
        for r <- cfg(:range_rings_m), feature <- ring(s, r), do: feature
      else
        []
      end

    places =
      for pl <- Map.get(spot, :places, []),
          do: feature(%{"type" => "Point", "coordinates" => [pl.lon, pl.lat]}, pl.role, pl.name)

    features =
      if(spot.water, do: [feature(spot.water, "water", "water")], else: []) ++
        zones ++ rings ++ places ++ station

    center =
      cond do
        spot.station -> [spot.station.lon, spot.station.lat]
        z = List.first(spot.launch_zones) -> [z.lon, z.lat]
        true -> [9.35, 46.15]
      end

    %{
      center: center,
      zoom: 13,
      features: %{"type" => "FeatureCollection", "features" => features}
    }
  end

  defp ring(s, r) do
    coords =
      for i <- 0..96 do
        {lat, lon} = Geo.destination({s.lat, s.lon}, i * 360 / 96, r)
        [lon, lat]
      end

    [feature(%{"type" => "LineString", "coordinates" => coords}, "ring", ring_label(r))]
  end

  defp ring_label(r) when rem(r, 1000) == 0, do: "#{div(r, 1000)} km"
  defp ring_label(r), do: fmt_distance(r)

  defp feature(geometry, role, name),
    do: %{
      "type" => "Feature",
      "geometry" => geometry,
      "properties" => %{"role" => role, "name" => name}
    }
end

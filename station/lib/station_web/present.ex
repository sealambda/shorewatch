defmodule StationWeb.Present do
  @moduledoc "View models and formatting shared by the LiveViews."

  alias Station.{Alerts, Clock, Config, Geo, Roster}
  alias Station.Rules.Engine
  alias Station.Tracker.Tag

  @tail_points 60

  @doc "Highest open alert level per device: `%{device_id => level_atom}`."
  def levels_by_device(open_alerts) do
    open_alerts
    |> Enum.group_by(& &1.device_id, &Alerts.level_atom/1)
    |> Map.new(fn {id, levels} -> {id, Engine.max_level(levels)} end)
  end

  @doc "Marker level: open alert level, else `:idle` / `:ok`."
  def tag_level(%Tag{} = tag, levels) do
    Map.get(levels, tag.id) || if(tag.frame && tag.frame.state == :idle, do: :idle, else: :ok)
  end

  @doc "Map payload for one tag."
  def tag_vm(%Tag{} = tag, levels) do
    {lat, lon} = Tag.position(tag) || {nil, nil}

    %{
      id: tag.id,
      name: Roster.display_name(tag.id),
      lat: lat,
      lon: lon,
      level: tag_level(tag, levels),
      state: tag.frame && tag.frame.state,
      track: tag.track |> Enum.take(@tail_points) |> Enum.map(&[&1.lon, &1.lat])
    }
  end

  @doc "Row data for roster and drawer."
  def tag_row(%Tag{} = tag, levels, now \\ Clock.utc_now()) do
    f = tag.frame
    pos = Tag.position(tag)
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
      time_in_state_s: f && f.state_age_s,
      battery: f && f.battery,
      low_battery: f && f.flags.low_battery,
      fix_valid: f && f.flags.fix_valid,
      has_position: f != nil and Station.Frame.position?(f),
      replay_rejected: tag.replay_rejected,
      fix_age_s: f && f.fix_age_s,
      speed_mps: f && f.speed_mps,
      seen_received: f && f.flags.seen_received,
      responder_coming: f && f.flags.responder_coming,
      impact: f && f.flags.impact_detected,
      test_mode: f && f.flags.test_mode,
      last_seen_s: seen_age_s(tag.last_seen_at, now),
      rssi: tag.rssi,
      snr: tag.snr,
      delivery: Tag.delivery_ratio(tag),
      distance_m: dist,
      bearing_deg: bearing,
      lat: pos && elem(pos, 0),
      lon: pos && elem(pos, 1),
      seen_by: tag.seen_by,
      seen_sent: tag.seen_sent
    }
  end

  # Real time since the station last heard the tag, in rule-clock seconds (the
  # twin's simulated seconds). Not `last_seen_ms`: deaf time and restarts move
  # that forward so they do not count as silence (ADR 0024, 0025), which is
  # right for lost contact but would tell an operator a tag was heard more
  # recently than it was.
  defp seen_age_s(nil, _now), do: nil

  defp seen_age_s(%DateTime{} = at, now) do
    max(0, trunc(DateTime.diff(now, at, :millisecond) * Clock.time_scale() / 1000))
  end

  @doc "Tags sorted by level (highest first), then most recently seen."
  def sort_rows(rows) do
    Enum.sort_by(rows, fn r ->
      {-Engine.level_rank(row_rank_level(r.level)), r.last_seen_s || 1_000_000_000}
    end)
  end

  defp row_rank_level(level) when level in [:info, :watch, :alert, :sos], do: level
  defp row_rank_level(_), do: nil

  def fmt_age(nil), do: "never"
  def fmt_age(s) when s < 60, do: "#{s} s"
  def fmt_age(s) when s < 3600, do: "#{div(s, 60)} min #{rem(s, 60)} s"
  def fmt_age(s), do: "#{div(s, 3600)} h #{div(rem(s, 3600), 60)} min"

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

  def fmt_db(nil), do: "–"
  def fmt_db(x), do: :erlang.float_to_binary(x * 1.0, decimals: 1)

  def fmt_time(nil), do: ""
  def fmt_time(%DateTime{} = t), do: Calendar.strftime(t, "%H:%M:%S")

  @rule_names %{
    "sos" => "SOS",
    "tag_alert" => "Tag ALERT",
    "tag_pre_alert" => "Pre-alert",
    "lost_contact" => "Lost contact",
    "drifting" => "Drifting",
    "outside_boundary" => "Outside boundary",
    "low_battery" => "Low battery",
    "ashore" => "Ashore",
    "radio_down" => "Radio down: the station cannot hear"
  }

  def rule_name(rule), do: Map.get(@rule_names, rule, rule)

  def level_class(level) do
    case to_string(level) do
      "sos" -> "bg-red-600 text-white"
      "alert" -> "bg-orange-500 text-black"
      "watch" -> "bg-yellow-300 text-black"
      "info" -> "bg-sky-400 text-black"
      "idle" -> "bg-neutral-500 text-black"
      _ -> "bg-green-400 text-black"
    end
  end

  @doc """
  Spot features for the map: water (drawn only without a basemap), launch
  zones as polygons, station.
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

    features =
      if(spot.water, do: [feature(spot.water, "water", "water")], else: []) ++ zones ++ station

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

  defp feature(geometry, role, name),
    do: %{
      "type" => "Feature",
      "geometry" => geometry,
      "properties" => %{"role" => role, "name" => name}
    }
end

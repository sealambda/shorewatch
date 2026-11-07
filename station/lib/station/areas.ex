defmodule Station.Areas do
  @moduledoc """
  Areas of responsibility (spec 14.10, ADR 0137): which of one operator's
  stations answers a distress frame, and in which slot.

  The rule reads only the frame and the spot's areas, never this station's
  history, so stations that cannot reach each other decide the same way. It
  is the same rule as `beacon_core::areas`; both pass
  `spec/test-vectors/areas-v0.json`.

  An area is `%{station_id: integer, geometry: GeoJSON Polygon | MultiPolygon}`.
  """

  alias Station.{Frame, Geo}

  @eps 1.0e-16

  @doc "A spot `station_id` property as an integer in 0xF00000–0xF0FFFF, else nil."
  def station_id(id) when is_integer(id) and id in 0xF00000..0xF0FFFF, do: id

  def station_id("0" <> <<x, hex::binary>>) when x in [?x, ?X] do
    case Integer.parse(hex, 16) do
      {id, ""} -> station_id(id)
      _ -> nil
    end
  end

  def station_id(_), do: nil

  @doc """
  Checks a spot's areas for station `own_id` (14.10): none at all, or one per
  station with this station among them and no two overlapping. A shared edge
  is not an overlap.
  """
  def check([], _own_id), do: :ok

  def check(areas, own_id) do
    ids = Enum.map(areas, & &1.station_id)
    hex = &("0x" <> Integer.to_string(&1, 16))

    cond do
      length(Enum.uniq(ids)) != length(ids) ->
        {:error, "two areas for station #{hex.(hd(ids -- Enum.uniq(ids)))}"}

      own_id not in ids ->
        {:error,
         "areas are given, but none for this station (#{hex.(own_id)}): it would answer in its own slot inside another station's area"}

      pair = overlapping(areas) ->
        {a, b} = pair
        {:error, "the areas of #{hex.(a.station_id)} and #{hex.(b.station_id)} overlap"}

      true ->
        :ok
    end
  end

  defp overlapping(areas) do
    pairs = for {a, i} <- Enum.with_index(areas), b <- Enum.drop(areas, i + 1), do: {a, b}
    Enum.find(pairs, fn {a, b} -> overlap?(a.geometry, b.geometry) end)
  end

  @doc "The station whose area holds the frame's position, or nil (no position, or in no area)."
  def owner(areas, %Frame{} = f) do
    if Frame.position?(f) do
      Enum.find_value(areas, &(Geo.in_geometry?({f.lat, f.lon}, &1.geometry) && &1.station_id))
    end
  end

  @doc """
  Whether, and in which slot, station `own_id` answers this SOS or ALERT frame
  with SEEN `level`: `:own` (+ 400 ms), `:deferred` (+ 650 ms) or nil (hold
  back for the area's owner).
  """
  def slot(own_id, areas, %Frame{} = f, level, no_position_slot, seen_defer_s) do
    case owner(areas, f) do
      nil -> no_position_slot
      ^own_id -> :own
      # Operator levels are never held back (Giorgio, 2026-11-07).
      _ when level >= 2 -> :deferred
      _ -> if not f.flags.seen_received and f.state_age_s >= seen_defer_s, do: :deferred
    end
  end

  # ------------------------------------------------------------- overlap

  @doc """
  True when two Polygon or MultiPolygon geometries overlap in their interiors.
  Outer rings only.
  """
  # shortcut: holes are ignored, so an area inside another's hole is refused
  # as overlapping; handle holes if an operator ever draws one.
  def overlap?(a, b) do
    for ra <- outer_rings(a), rb <- outer_rings(b), reduce: false do
      acc -> acc or rings_overlap?(ra, rb)
    end
  end

  defp outer_rings(%{"type" => "Polygon", "coordinates" => [outer | _]}), do: [points(outer)]

  defp outer_rings(%{"type" => "MultiPolygon", "coordinates" => polys}),
    do: for([outer | _] <- polys, do: points(outer))

  defp outer_rings(_), do: []

  defp points(ring), do: for([x, y | _] <- ring, do: {x * 1.0, y * 1.0})

  defp rings_overlap?(a, b) do
    crossing = Enum.any?(edges(a), fn ea -> Enum.any?(edges(b), &cross?(ea, &1)) end)
    # shortcut: two outlines lying wholly on each other's boundary count as
    # overlapping (the same area drawn twice); rarer degenerate shapes pass.
    same =
      Enum.all?(a, &on_boundary?(b, &1)) and Enum.all?(b, &on_boundary?(a, &1))

    crossing or pokes?(a, b) or pokes?(b, a) or same
  end

  # A vertex or an edge midpoint of `x` strictly inside `y`.
  defp pokes?(x, y) do
    Enum.any?(edges(x), fn {p, q} -> inside?(y, p) or inside?(y, mid(p, q)) end)
  end

  defp edges(ring), do: Enum.zip(ring, tl(ring) ++ [hd(ring)])

  defp mid({x1, y1}, {x2, y2}), do: {(x1 + x2) / 2, (y1 + y2) / 2}

  defp orient({ax, ay}, {bx, by}, {cx, cy}), do: (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)

  defp cross?({a0, a1}, {b0, b1}) do
    orient(b0, b1, a0) * orient(b0, b1, a1) < -@eps and
      orient(a0, a1, b0) * orient(a0, a1, b1) < -@eps
  end

  defp on_segment?({a, b}, {px, py} = p) do
    {ax, ay} = a
    {bx, by} = b

    abs(orient(a, b, p)) <= @eps and px >= min(ax, bx) and px <= max(ax, bx) and
      py >= min(ay, by) and py <= max(ay, by)
  end

  defp on_boundary?(ring, p), do: Enum.any?(edges(ring), &on_segment?(&1, p))

  defp inside?(ring, {x, y} = p) do
    not on_boundary?(ring, p) and
      Geo.in_geometry?({y, x}, %{
        "type" => "Polygon",
        "coordinates" => [Enum.map(ring, fn {rx, ry} -> [rx, ry] end)]
      })
  end
end

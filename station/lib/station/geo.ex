defmodule Station.Geo do
  @moduledoc """
  Geodesy helpers mirroring `beacon_core::geo`: the i24 lat/lon codec (spec 6.2),
  great-circle distance and bearing, launch-zone circles and polygons (GeoJSON
  order: `[lon, lat]`).
  """

  @earth_radius_m 6_371_008.8
  @scale 8_388_608
  @i24_min -8_388_608
  @i24_max 8_388_607

  # Float maths keeps the same operation order as beacon-core so results are
  # bit-identical: (deg × 2^23) / 90, rounded half away from zero.
  def lat_to_i24(lat), do: clamp24(round_half_away(lat * @scale / 90))
  def lon_to_i24(lon), do: clamp24(round_half_away(lon * @scale / 180))
  def i24_to_lat(v), do: v * 90 / @scale
  def i24_to_lon(v), do: v * 180 / @scale

  defp clamp24(v), do: v |> max(@i24_min) |> min(@i24_max)

  # Kernel.round/1 already rounds half away from zero for floats.
  defp round_half_away(x), do: round(x)

  def speed_to_wire(mps), do: (mps * 10.0) |> round_half_away() |> max(0) |> min(255)

  def course_to_wire(deg) do
    d = normalize_deg(deg)
    rem(round_half_away(d * 256.0 / 360.0), 256)
  end

  def normalize_deg(d) do
    r = :math.fmod(d * 1.0, 360.0)
    if r < 0, do: r + 360.0, else: r
  end

  @doc "Haversine distance in metres between `{lat, lon}` pairs."
  def distance_m({lat1, lon1}, {lat2, lon2}) do
    p1 = rad(lat1)
    p2 = rad(lat2)
    dp = p2 - p1
    dl = rad(lon2 - lon1)

    h =
      :math.pow(:math.sin(dp / 2), 2) +
        :math.cos(p1) * :math.cos(p2) * :math.pow(:math.sin(dl / 2), 2)

    2 * @earth_radius_m * :math.asin(:math.sqrt(min(max(h, 0.0), 1.0)))
  end

  @doc "Initial bearing in degrees [0, 360) from the first point to the second."
  def bearing_deg({lat1, lon1}, {lat2, lon2}) do
    p1 = rad(lat1)
    p2 = rad(lat2)
    dl = rad(lon2 - lon1)
    y = :math.sin(dl) * :math.cos(p2)
    x = :math.cos(p1) * :math.sin(p2) - :math.sin(p1) * :math.cos(p2) * :math.cos(dl)
    normalize_deg(:math.atan2(y, x) * 180 / :math.pi())
  end

  @doc "Point reached from `{lat, lon}` after `dist_m` along `bearing` degrees."
  def destination({lat, lon}, bearing, dist_m) do
    d = dist_m / @earth_radius_m
    th = rad(bearing)
    p1 = rad(lat)
    l1 = rad(lon)
    p2 = :math.asin(:math.sin(p1) * :math.cos(d) + :math.cos(p1) * :math.sin(d) * :math.cos(th))

    l2 =
      l1 +
        :math.atan2(
          :math.sin(th) * :math.sin(d) * :math.cos(p1),
          :math.cos(d) - :math.sin(p1) * :math.sin(p2)
        )

    {p2 * 180 / :math.pi(), l2 * 180 / :math.pi()}
  end

  defp rad(d), do: d * :math.pi() / 180

  @doc "Compass point name for a bearing."
  def compass(deg) do
    names = ~w(N NNE NE ENE E ESE SE SSE S SSW SW WSW W WNW NW NNW)
    Enum.at(names, rem(round(normalize_deg(deg) / 22.5), 16))
  end

  @doc "True if `{lat, lon}` lies within any `%{lat, lon, radius_m}` circle."
  def in_circles?(point, circles) do
    Enum.any?(circles, fn c -> distance_m(point, {c.lat, c.lon}) <= c.radius_m end)
  end

  @doc """
  Point-in-polygon for a GeoJSON Polygon or MultiPolygon geometry (ray casting;
  holes respected).
  """
  def in_geometry?(_point, nil), do: false

  def in_geometry?(point, %{"type" => "Polygon", "coordinates" => rings}),
    do: in_polygon?(point, rings)

  def in_geometry?(point, %{"type" => "MultiPolygon", "coordinates" => polys}),
    do: Enum.any?(polys, &in_polygon?(point, &1))

  # p10: allow R1 -- one re-dispatch, from a Feature to its geometry (ADR 0075).
  def in_geometry?(point, %{"type" => "Feature", "geometry" => g}), do: in_geometry?(point, g)
  def in_geometry?(_point, _), do: false

  defp in_polygon?(point, [outer | holes]) do
    in_ring?(point, outer) and not Enum.any?(holes, &in_ring?(point, &1))
  end

  defp in_polygon?(_point, []), do: false

  defp in_ring?({lat, lon}, ring) do
    ring
    |> Enum.zip(tl(ring) ++ [hd(ring)])
    |> Enum.reduce(false, fn {[x1, y1 | _], [x2, y2 | _]}, inside ->
      if y1 > lat != y2 > lat and lon < (x2 - x1) * (lat - y1) / (y2 - y1) + x1,
        do: not inside,
        else: inside
    end)
  end

  @doc """
  Distance in metres from `{lat, lon}` to the nearest edge of a GeoJSON
  Polygon or MultiPolygon (every ring, holes included), or nil without one.
  Flat projection around the point: fine at the scale of a spot.
  """
  def edge_distance_m(point, %{"type" => "Feature", "geometry" => g}),
    do: edge_distance_m(point, g)

  def edge_distance_m(point, %{"type" => "Polygon", "coordinates" => rings}),
    do: rings_distance(point, rings)

  def edge_distance_m(point, %{"type" => "MultiPolygon", "coordinates" => polys}),
    do: polys |> Enum.map(&rings_distance(point, &1)) |> Enum.min(fn -> nil end)

  def edge_distance_m(_point, _), do: nil

  defp rings_distance({lat, lon}, rings) do
    ky = 111_320.0
    kx = ky * :math.cos(rad(lat))
    xy = fn [x, y | _] -> {(x - lon) * kx, (y - lat) * ky} end

    rings
    |> Enum.flat_map(fn ring ->
      pts = Enum.map(ring, xy)
      Enum.zip(pts, tl(pts))
    end)
    |> Enum.map(fn {a, b} -> origin_to_segment(a, b) end)
    |> Enum.min(fn -> nil end)
  end

  # Distance from the origin to segment a–b.
  defp origin_to_segment({ax, ay}, {bx, by}) do
    dx = bx - ax
    dy = by - ay
    len2 = dx * dx + dy * dy
    t = if len2 == 0, do: 0.0, else: max(0.0, min(1.0, -(ax * dx + ay * dy) / len2))
    :math.sqrt(:math.pow(ax + t * dx, 2) + :math.pow(ay + t * dy, 2))
  end

  @doc "Circular mean of angles in degrees, or nil for an empty list."
  def circular_mean([]), do: nil

  def circular_mean(degs) do
    {s, c} =
      Enum.reduce(degs, {0.0, 0.0}, fn d, {s, c} ->
        {s + :math.sin(rad(d)), c + :math.cos(rad(d))}
      end)

    normalize_deg(:math.atan2(s, c) * 180 / :math.pi())
  end

  @doc "Smallest absolute difference between two angles, degrees."
  def angle_diff(a, b) do
    d = abs(normalize_deg(a) - normalize_deg(b))
    if d > 180, do: 360 - d, else: d
  end
end

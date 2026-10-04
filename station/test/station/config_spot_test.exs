defmodule Station.ConfigSpotTest do
  @moduledoc "Spot GeoJSON validation (spec 14.7): bad geometry never reaches the rules."
  use ExUnit.Case, async: true

  alias Station.Config

  defp fc(features), do: %{"type" => "FeatureCollection", "features" => features}

  defp feature(role, geometry, props \\ %{}),
    do: %{
      "type" => "Feature",
      "properties" => Map.put(props, "role", role),
      "geometry" => geometry
    }

  @ring [[9.3, 46.1], [9.4, 46.1], [9.4, 46.2], [9.3, 46.1]]

  test "a valid polygon and launch zone parse" do
    assert {:ok, spot} =
             Config.parse_spot(
               fc([
                 feature("water", %{"type" => "Polygon", "coordinates" => [@ring]}),
                 feature("launch_zone", %{"type" => "Point", "coordinates" => [9.33, 46.15]}, %{
                   "radius_m" => 120
                 })
               ])
             )

    assert spot.water["type"] == "Polygon"
    assert [%{radius_m: 120.0}] = spot.launch_zones
  end

  test "a polygon missing one nesting level is rejected on upload" do
    bad = feature("boundary", %{"type" => "Polygon", "coordinates" => @ring})
    assert {:error, msg} = Config.parse_spot(fc([bad]))
    assert msg =~ "boundary"
  end

  test "degenerate rings, empty polygons and bad points are rejected" do
    for g <- [
          %{"type" => "Polygon", "coordinates" => [[[9.3, 46.1]]]},
          %{"type" => "Polygon", "coordinates" => []},
          %{"type" => "MultiPolygon", "coordinates" => [[]]},
          %{"type" => "Point", "coordinates" => [9.3, 46.1]}
        ] do
      assert {:error, _} = Config.parse_spot(fc([feature("water", g)])), inspect(g)
    end

    assert {:error, _} =
             Config.parse_spot(
               fc([feature("launch_zone", %{"type" => "Point", "coordinates" => ["x", 1]})])
             )

    assert {:error, _} =
             Config.parse_spot(
               fc([
                 feature("launch_zone", %{"type" => "Point", "coordinates" => [9.3, 46.1]}, %{
                   "radius_m" => -5
                 })
               ])
             )
  end

  test "a stored spot with bad geometry loads with that feature dropped" do
    good_zone =
      feature("launch_zone", %{"type" => "Point", "coordinates" => [9.33, 46.15]}, %{
        "radius_m" => 100
      })

    bad = feature("boundary", %{"type" => "Polygon", "coordinates" => @ring})
    assert {:ok, spot} = Config.parse_spot_lenient(fc([good_zone, bad]))
    assert spot.boundary == nil
    assert [_] = spot.launch_zones
  end
end

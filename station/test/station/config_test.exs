defmodule Station.ConfigTest do
  @moduledoc """
  Spot upload and boot loading (spec 14.7 "Spot validation") and the
  operator PIN (spec 14.4), against the running pipeline.
  """
  use Station.PipelineCase

  alias Station.Config

  @ring [[9.3, 46.1], [9.4, 46.1], [9.4, 46.2], [9.3, 46.1]]
  @water %{
    "type" => "Polygon",
    "coordinates" => [[[9.28, 46.10], [9.40, 46.10], [9.40, 46.20], [9.28, 46.20], [9.28, 46.10]]]
  }

  defp fc(features),
    do: %{"type" => "FeatureCollection", "name" => "test spot", "features" => features}

  defp feature(role, geometry, props \\ %{}),
    do: %{
      "type" => "Feature",
      "properties" => Map.put(props, "role", role),
      "geometry" => geometry
    }

  defp restart_config do
    :ok = stop_supervised(Station.Config)
    start_supervised!(Station.Config)
  end

  test "an upload with malformed geometry is rejected and the current spot stays" do
    before = Config.spot()
    bad = fc([feature("boundary", %{"type" => "Polygon", "coordinates" => @ring})])

    assert {:error, msg} = Config.put_spot(bad)
    assert msg =~ "boundary"
    assert {:error, "invalid JSON" <> _} = Config.put_spot("{not json")
    assert Config.spot() == before
    assert Config.get("spot") == nil
  end

  test "a valid upload is stored, announced and used by the rules at once", %{fake: fake} do
    Phoenix.PubSub.subscribe(Station.PubSub, "config")

    zone =
      feature("launch_zone", %{"type" => "Point", "coordinates" => [9.33, 46.13]}, %{
        "radius_m" => 200
      })

    geojson = fc([feature("water", @water), zone])

    assert {:ok, spot} = Config.put_spot(Jason.encode!(geojson))
    assert_received {:spot_changed, ^spot}
    assert Config.spot() == spot
    assert Config.get("spot") == geojson
    assert [_] = Station.Events.by_kind(:spot_updated)

    # A low-battery tag inside the new launch zone is not on the water.
    low = [fix_valid: true, low_battery: true]

    receive_frame(
      fake,
      position_frame(0xA1, 1, state: :riding, speed_mps: 4.0, lat: 46.13, lon: 9.33, flags: low),
      1_000_000
    )

    assert Alerts.open_for(0xA1) == []
  end

  test "a stored spot with a bad feature loads at boot without that feature" do
    zone = feature("launch_zone", %{"type" => "Point", "coordinates" => [9.33, 46.15]})
    bad_boundary = feature("boundary", %{"type" => "Polygon", "coordinates" => @ring})
    Config.put("spot", fc([feature("water", @water), zone, bad_boundary]))

    restart_config()
    spot = Config.spot()
    assert spot.name == "test spot"
    assert [%{radius_m: 100.0}] = spot.launch_zones
    assert spot.boundary == @water, "the water polygon stands in for the dropped boundary"
  end

  test "a stored spot that is not a FeatureCollection falls back to the default spot" do
    default = Config.spot()
    Config.put("spot", %{"type" => "Point"})
    restart_config()
    assert Config.spot().name == default.name
  end

  test "the operator PIN is 4–6 digits; an empty PIN opens the actions again" do
    assert {:error, _} = Config.put_operator_pin("12")
    assert {:error, _} = Config.put_operator_pin("12ab")
    assert Config.operator_pin() == nil

    assert :ok = Config.put_operator_pin("123456")
    assert Config.operator_pin() == "123456"

    assert :ok = Config.put_operator_pin(nil)
    assert Config.operator_pin() == nil
    assert :ok = Config.put_operator_pin("4321")
    assert :ok = Config.put_operator_pin("")
    assert Config.operator_pin() == nil
  end
end

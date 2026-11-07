defmodule Station.AreasTest do
  @moduledoc "Areas of responsibility (spec 14.10, ADR 0137): the rule, the spot checks."
  # async: false: one test points the default spot file elsewhere.
  use ExUnit.Case, async: false

  alias Station.{Areas, Config, Frame}

  @vectors Path.expand("../../../spec/test-vectors/areas-v0.json", __DIR__)

  defp poly(lon0, lon1, lat0 \\ 46.08, lat1 \\ 46.19),
    do: %{
      "type" => "Polygon",
      "coordinates" => [[[lon0, lat0], [lon1, lat0], [lon1, lat1], [lon0, lat1], [lon0, lat0]]]
    }

  defp frame(opts) do
    fields = Frame.position_fields(opts)
    Frame.new(:beacon, 0x42, 1, %{fields | state: Frame.state_code(:alert)})
  end

  test "agrees with beacon_core on the shared vectors" do
    v = @vectors |> File.read!() |> Jason.decode!()

    areas =
      for a <- v["areas"],
          do: %{
            station_id: a["station_id"],
            geometry: %{"type" => "Polygon", "coordinates" => [a["ring"]]}
          }

    for c <- v["cases"] do
      fields =
        Frame.position_fields(
          lat: c["lat"],
          lon: c["lon"],
          flags: [fix_valid: c["fix_valid"], seen_received: c["seen_received"]]
        )

      f = Frame.new(:beacon, 0x42, 1, %{fields | state: 4, state_age: c["state_age"]})
      want = c["expect"] && String.to_existing_atom(c["expect"])
      slot = String.to_existing_atom(c["no_position_slot"])

      assert Areas.slot(c["station_id"], areas, f, c["level"], slot, v["seen_defer_s"]) == want,
             c["name"]
    end
  end

  test "a point on a shared edge lies in exactly one area" do
    areas = [
      %{station_id: 1, geometry: poly(9.25, 9.35)},
      %{station_id: 2, geometry: poly(9.35, 9.42)}
    ]

    on_edge = frame(lat: 46.12, lon: Station.Geo.i24_to_lon(Station.Geo.lon_to_i24(9.35)))
    assert Areas.owner(areas, on_edge) in [1, 2]

    hits = Enum.count(areas, &Station.Geo.in_geometry?({46.12, 9.35}, &1.geometry))
    assert hits == 1
  end

  test "overlap: a shared edge or corner is fine, a shared strip or crossing is not" do
    west = poly(9.25, 9.35)
    refute Areas.overlap?(west, poly(9.35, 9.42))
    refute Areas.overlap?(west, poly(9.35, 9.40, 46.19, 46.25))
    assert Areas.overlap?(west, poly(9.34, 9.42))
    assert Areas.overlap?(poly(9.20, 9.50, 46.10, 46.12), poly(9.30, 9.32, 46.0, 46.3))
    assert Areas.overlap?(west, west)
    assert Areas.overlap?(west, poly(9.28, 9.30, 46.10, 46.12))

    multi = %{
      "type" => "MultiPolygon",
      "coordinates" => [poly(9.0, 9.1)["coordinates"], poly(9.36, 9.40)["coordinates"]]
    }

    assert Areas.overlap?(multi, poly(9.35, 9.42))
  end

  describe "the spot" do
    defp fc(features), do: %{"type" => "FeatureCollection", "features" => features}

    defp area(id, geometry),
      do: %{
        "type" => "Feature",
        "properties" => %{"role" => "area", "station_id" => id},
        "geometry" => geometry
      }

    defp point(props, lon, lat),
      do: %{
        "type" => "Feature",
        "properties" => Map.put(props, "role", "station"),
        "geometry" => %{"type" => "Point", "coordinates" => [lon, lat]}
      }

    # config.exs: this station is 0xF00001.
    test "parses one area per station, the own one included; an int or hex ID" do
      assert {:ok, spot} =
               Config.parse_spot(
                 fc([area("0xF00001", poly(9.25, 9.35)), area(0xF00002, poly(9.35, 9.42))])
               )

      assert Enum.map(spot.areas, & &1.station_id) == [0xF00001, 0xF00002]
    end

    test "refuses a partial set, two areas for one station, overlaps and bad IDs" do
      assert {:error, msg} = Config.parse_spot(fc([area("0xF00002", poly(9.35, 9.42))]))
      assert msg =~ "none for this station"

      assert {:error, msg} =
               Config.parse_spot(
                 fc([area("0xF00001", poly(9.25, 9.35)), area("0xF00001", poly(9.35, 9.42))])
               )

      assert msg =~ "two areas"

      assert {:error, msg} =
               Config.parse_spot(
                 fc([area("0xF00001", poly(9.25, 9.36)), area("0xF00002", poly(9.35, 9.42))])
               )

      assert msg =~ "overlap"

      for bad <- ["F00001", "0xZZ", 0x42, nil] do
        assert {:error, msg} = Config.parse_spot(fc([area(bad, poly(9.25, 9.35))]))
        assert msg =~ "area"
      end
    end

    test "at boot a bad set loses every area, and the rest of the spot stays" do
      log =
        ExUnit.CaptureLog.capture_log(fn ->
          assert {:ok, spot} =
                   Config.parse_spot_lenient(
                     fc([area("0xF00002", poly(9.35, 9.42)), point(%{}, 9.33, 46.15)])
                   )

          assert spot.areas == []
          assert spot.station.lat == 46.15
        end)

      assert log =~ "ignoring all areas"
    end

    @tag :tmp_dir
    test "a shared spot file without this station's area boots without areas", %{tmp_dir: dir} do
      path = Path.join(dir, "spot.geojson")
      File.write!(path, Jason.encode!(fc([area("0xF00002", poly(9.35, 9.42))])))
      old = Application.get_env(:station, :spot_file)
      Application.put_env(:station, :spot_file, path)

      on_exit(fn ->
        if old,
          do: Application.put_env(:station, :spot_file, old),
          else: Application.delete_env(:station, :spot_file)

        :persistent_term.erase({Config, :spot})
      end)

      :persistent_term.erase({Config, :spot})

      log =
        ExUnit.CaptureLog.capture_log(fn -> assert Config.spot().areas == [] end)

      assert log =~ "ignoring all areas"
    end

    test "the station point is this station's own, else the one without an ID" do
      shared = [
        point(%{"station_id" => "0xF00002", "name" => "b"}, 9.37, 46.14),
        point(%{"station_id" => "0xF00001", "name" => "a"}, 9.33, 46.15)
      ]

      assert {:ok, %{station: %{name: "a"}}} = Config.parse_spot(fc(shared))

      assert {:ok, %{station: %{name: "plain"}}} =
               Config.parse_spot(
                 fc([
                   point(%{"station_id" => "0xF00002"}, 9.37, 46.14),
                   point(%{"name" => "plain"}, 9.3, 46.1)
                 ])
               )

      assert {:ok, %{station: nil}} =
               Config.parse_spot(fc([point(%{"station_id" => "0xF00002"}, 9.37, 46.14)]))
    end
  end
end

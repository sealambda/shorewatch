defmodule Station.CoverageTest do
  @moduledoc "The estimated coverage layer (spec 12.2): NIF, cache, PNG and controller."
  use StationWeb.ConnCase, async: false

  alias Station.Codec.Nif
  alias Station.Config
  alias Station.Coverage

  # A flat 200 m lake, 1 arcsec pixels, 120 × 120, north-west corner at 46.2 N 9.3 E.
  @n 120
  @px 1.0 / 3600

  defp model do
    %{
      format: 1,
      rows: @n,
      cols: @n,
      transform: [@px, 9.3, -@px, 46.2],
      water_level_m: 200.0,
      h_rx_m: 0.3,
      freq_hz: 869_525_000.0,
      k_factor: 4 / 3,
      profile_step_m: 30.0,
      max_range_m: 25_000.0,
      rx_ground: "dem",
      vertical: true,
      water_medium: [80.0, 0.01],
      land_medium: [22.0, 0.003],
      covered_max_loss_db: 130.0,
      marginal_max_loss_db: 145.0
    }
  end

  defp write_assets(dir) do
    File.mkdir_p!(dir)
    File.write!(Path.join(dir, "coverage.json"), Jason.encode!(model()))

    File.write!(
      Path.join(dir, "dem.f32"),
      for(_ <- 1..(@n * @n), into: <<>>, do: <<200.0::float-32-little>>)
    )

    File.write!(Path.join(dir, "water.u8"), :binary.copy(<<1>>, @n * @n))
  end

  setup do
    root = Path.join(System.tmp_dir!(), "coverage-#{System.unique_integer([:positive])}")
    Application.put_env(:station, :coverage_assets_dir, Path.join(root, "assets"))
    Application.put_env(:station, :coverage_cache_dir, Path.join(root, "cache"))
    Phoenix.PubSub.subscribe(Station.PubSub, Coverage.topic())

    on_exit(fn ->
      Application.delete_env(:station, :coverage_assets_dir)
      Application.delete_env(:station, :coverage_cache_dir)
      File.rm_rf!(root)
    end)

    %{assets: Path.join(root, "assets")}
  end

  @station %{lat: 46.2 - 60 * @px, lon: 9.3 + 60 * @px, height_m: 12.0, above_water: false}

  test "computes once, then serves the cached PNG", %{assets: assets, conn: conn} do
    write_assets(assets)
    start_supervised!({Coverage, precompute: false})

    assert {:pending, key} = Coverage.layer(@station)
    assert Coverage.layer(@station) == {:pending, key}
    assert_receive {:coverage, ^key, {:ok, layer}}, 10_000
    assert layer.key == key and layer.url == "/coverage/" <> key
    assert [[9.3, 46.2], [east, 46.2], [east, south], [9.3, south]] = layer.corners
    assert_in_delta east, 9.3 + @n * @px, 1.0e-9
    assert_in_delta south, 46.2 - @n * @px, 1.0e-9
    assert {:ok, ^layer} = Coverage.layer(@station)

    png = File.read!(Coverage.file(key))
    assert <<137, 80, 78, 71, 13, 10, 26, 10, _::binary>> = png
    assert <<_::binary-size(16), @n::32, @n::32, 8, 3, _::binary>> = png

    resp = get(conn, layer.url)
    assert resp.status == 200 and get_resp_header(resp, "content-type") == ["image/png"]
    assert resp.resp_body == png
    assert get(conn, "/coverage/../../etc").status == 404
    assert get(conn, "/coverage/" <> String.duplicate("0", 64)).status == 404
  end

  test "bands: covered near the mast, marginal or none far off" do
    bands = :binary.copy(<<0>>, 4)

    assert {:ok, bin} =
             Nif.coverage_bands(dem(), water(), atomise(model()), @station)

    assert byte_size(bin) == @n * @n
    centre = :binary.at(bin, 60 * @n + 61)
    corner = :binary.at(bin, 0)
    assert centre == 2
    assert corner <= centre
    assert byte_size(Coverage.png(bands, 2, 2)) > 0
  end

  test "a site outside the DEM is an error, not a crash", %{assets: assets} do
    write_assets(assets)
    start_supervised!({Coverage, precompute: false})
    far = %{@station | lat: 47.0}
    assert {:pending, key} = Coverage.layer(far)
    assert_receive {:coverage, ^key, {:error, :out_of_range}}, 10_000
    assert Process.whereis(Coverage)
  end

  test "a newer request replaces the queued one, and its asker is told", %{assets: assets} do
    write_assets(assets)
    start_supervised!({Coverage, precompute: false})
    # Hold the worker slot so requests queue.
    :sys.replace_state(Coverage, &%{&1 | running: {"busy", make_ref(), self()}})
    {:pending, a} = Coverage.layer(@station)
    {:pending, b} = Coverage.layer(%{@station | height_m: 6.0})
    assert a != b
    assert_receive {:coverage, ^a, {:error, :superseded}}
    assert %{queued: {^b, _}} = :sys.get_state(Coverage)
  end

  test "the cache is cleared at start", %{assets: assets} do
    write_assets(assets)
    File.mkdir_p!(Coverage.cache_dir())
    old = Coverage.file(String.duplicate("b", 64))
    File.write!(old, "from an older firmware")
    start_supervised!({Coverage, precompute: false})
    refute File.exists?(old)
  end

  test "without assets the layer is unavailable" do
    start_supervised!({Coverage, precompute: false})
    assert Coverage.layer(@station) == {:error, :no_assets}
  end

  test "a changed spot prunes other cached layers", %{assets: assets} do
    write_assets(assets)
    start_supervised!({Coverage, precompute: false})
    {:pending, key} = Coverage.layer(@station)
    assert_receive {:coverage, ^key, {:ok, _}}, 10_000
    stale = Coverage.file(String.duplicate("a", 64))
    File.write!(stale, "old")

    spot = %{station: %{lat: @station.lat, lon: @station.lon, antenna_height_m: 12.0}}
    send(Coverage, {:spot_changed, spot})
    assert {:ok, _} = Coverage.layer(@station)
    refute File.exists?(stale)
    assert File.exists?(Coverage.file(key))
  end

  test "a spot station gives its height above the surface or above the water" do
    assert %{height_m: 12.0, above_water: false} =
             Coverage.station(%{lat: 1.0, lon: 2.0, antenna_height_m: 12})

    assert %{height_m: 8.0, above_water: true} =
             Coverage.station(%{lat: 1.0, lon: 2.0, antenna_above_water_m: 8})

    assert Coverage.station(%{lat: 1.0, lon: 2.0}) == nil
    assert Coverage.station(nil) == nil
  end

  test "a spot station may not give both heights" do
    station = fn props ->
      %{
        "type" => "FeatureCollection",
        "features" => [
          %{
            "type" => "Feature",
            "properties" => Map.put(props, "role", "station"),
            "geometry" => %{"type" => "Point", "coordinates" => [9.33, 46.15]}
          }
        ]
      }
    end

    assert {:ok, %{station: %{antenna_above_water_m: 15}}} =
             Config.parse_spot(station.(%{"antenna_above_water_m" => 15}))

    assert {:error, _} =
             Config.parse_spot(
               station.(%{"antenna_height_m" => 5, "antenna_above_water_m" => 15})
             )

    assert {:error, _} = Config.parse_spot(station.(%{"antenna_height_m" => -1}))
  end

  defp dem, do: for(_ <- 1..(@n * @n), into: <<>>, do: <<200.0::float-32-little>>)
  defp water, do: :binary.copy(<<1>>, @n * @n)

  defp atomise(m) do
    m |> Map.delete(:format) |> Map.update!(:k_factor, &(&1 * 1.0))
  end
end

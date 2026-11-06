defmodule StationWeb.SetupCoverageLiveTest do
  @moduledoc "Setup's station position and estimated coverage (spec 12.2)."
  use Station.PipelineCase

  import Phoenix.ConnTest
  import Phoenix.LiveViewTest
  use StationWeb, :verified_routes

  alias Station.Config

  @endpoint StationWeb.Endpoint
  @n 120
  @px 1.0 / 3600

  setup do
    root = Path.join(System.tmp_dir!(), "setup-coverage-#{System.unique_integer([:positive])}")
    Application.put_env(:station, :basemap_path, Path.join(root, "spot.pmtiles"))
    Application.put_env(:station, :coverage_assets_dir, Path.join(root, "assets"))
    Application.put_env(:station, :coverage_cache_dir, Path.join(root, "cache"))

    on_exit(fn ->
      for k <- [:basemap_path, :coverage_assets_dir, :coverage_cache_dir],
          do: Application.delete_env(:station, k)

      File.rm_rf(root)
    end)

    %{conn: build_conn(), assets: Path.join(root, "assets")}
  end

  # A flat 200 m lake, 120 × 120 pixels of 1 arcsec, north-west corner at 46.2 N 9.3 E.
  defp write_assets(dir) do
    model = %{
      format: 1,
      rows: @n,
      cols: @n,
      transform: [@px, 9.3, -@px, 46.2],
      water_level_m: 200.0,
      h_rx_m: 0.3,
      freq_hz: 869_525_000.0,
      k_factor: 1.3333,
      profile_step_m: 30.0,
      max_range_m: 25_000.0,
      rx_ground: "dem",
      vertical: true,
      water_medium: [80.0, 0.01],
      land_medium: [22.0, 0.003],
      covered_max_loss_db: 130.0,
      marginal_max_loss_db: 145.0
    }

    File.mkdir_p!(dir)
    File.write!(Path.join(dir, "coverage.json"), Jason.encode!(model))
    dem = for _ <- 1..(@n * @n), into: <<>>, do: <<200.0::float-32-little>>
    File.write!(Path.join(dir, "dem.f32"), dem)
    File.write!(Path.join(dir, "water.u8"), :binary.copy(<<1>>, @n * @n))
  end

  test "without the engine the page says so; a bad height is refused", %{conn: conn} do
    {:ok, view, html} = live(conn, ~p"/setup")
    assert html =~ "Estimated from terrain, not measured"
    assert html =~ "Produced using Copernicus WorldDEM-30"
    assert view |> element("#coverage-status") |> render() =~ "not running"

    html =
      view
      |> form("#coverage-form", cov: %{height: "abc", reference: "surface"})
      |> render_change()

    assert html =~ "0–200 m"
  end

  test "saving writes the position and one height key", %{conn: conn} do
    {:ok, view, _html} = live(conn, ~p"/setup")
    render_hook(view, "coverage_move", %{"lat" => 46.17, "lon" => 9.31})
    view |> form("#coverage-form", cov: %{height: "15", reference: "water"}) |> render_change()
    view |> form("#coverage-form") |> render_submit()

    station = Config.spot().station
    assert {station.lat, station.lon} == {46.17, 9.31}
    assert station.antenna_above_water_m == 15.0 and station.antenna_height_m == nil

    stations =
      for f <- Config.spot().geojson["features"], f["properties"]["role"] == "station", do: f

    assert length(stations) == 1
  end

  test "a dropped pin brings the computed layer to the map", %{conn: conn, assets: assets} do
    write_assets(assets)
    start_supervised!({Station.Coverage, precompute: false})
    {:ok, view, _html} = live(conn, ~p"/setup")

    render_hook(view, "coverage_move", %{"lat" => 46.2 - 60 * @px, "lon" => 9.3 + 60 * @px})
    # The old bands go first, then the new ones arrive.
    assert_push_event(view, "coverage_layer", %{url: nil})

    assert_push_event(
      view,
      "coverage_layer",
      %{url: "/coverage/" <> _, corners: [_, _, _, _]},
      10_000
    )

    assert view |> element("#coverage-status") |> render() =~ "Estimated coverage shown"

    render_hook(view, "coverage_move", %{"lat" => 47.5, "lon" => 9.3})
    assert_push_event(view, "coverage_layer", %{url: nil})
    assert_push_event(view, "coverage_layer", %{url: nil}, 10_000)
    assert view |> element("#coverage-status") |> render() =~ "outside the elevation data"
  end
end

defmodule StationWeb.LiveTest do
  @moduledoc "LiveView pages (spec 14.4) against the running pipeline and fake modem."
  use Station.PipelineCase

  import Plug.Conn
  import Phoenix.ConnTest
  import Phoenix.LiveViewTest
  use StationWeb, :verified_routes

  @endpoint StationWeb.Endpoint

  setup do
    # Point at an empty directory so a local `just basemap` cannot leak in.
    dir = Path.join(System.tmp_dir!(), "basemap-#{System.unique_integer([:positive])}")
    Application.put_env(:station, :basemap_path, Path.join(dir, "spot.pmtiles"))

    on_exit(fn ->
      Application.delete_env(:station, :basemap_path)
      File.rm_rf(dir)
    end)

    %{conn: build_conn(), basemap_dir: dir}
  end

  test "low battery escalating from INFO to WATCH chimes (ADR 0090)", %{conn: conn, fake: fake} do
    {:ok, view, _html} = live(conn, ~p"/")

    low = fn battery ->
      [
        state: :riding,
        battery: battery,
        flags: [fix_valid: true, low_battery: true],
        lat: 46.14,
        lon: 9.34
      ]
    end

    receive_frame(fake, position_frame(0x08, 1, low.(12)), 1_000_000)
    assert [%{rule: "low_battery", level: "info"}] = Alerts.list_open()
    refute_push_event(view, "chime", %{})

    receive_frame(fake, position_frame(0x08, 2, low.(4)), 2_000_000)
    assert [%{rule: "low_battery", level: "watch"}] = Alerts.list_open()
    assert_push_event(view, "chime", %{level: "watch"})

    # A reading back at the critical line does not lower it or chime again.
    receive_frame(fake, position_frame(0x08, 3, low.(5)), 3_000_000)
    assert [%{rule: "low_battery", level: "watch"}] = Alerts.list_open()
    refute_push_event(view, "chime", %{})
  end

  test "map shows open alerts and the operator flow works from the UI", %{conn: conn, fake: fake} do
    {:ok, view, html} = live(conn, ~p"/")
    assert html =~ "No open alerts"
    assert html =~ "call 112"

    receive_frame(fake, position_frame(0x07, 1, state: :sos, lat: 46.14, lon: 9.34), 1_000_000)
    assert_push_event(view, "chime", %{level: "sos"})
    html = render(view)
    assert html =~ "SOS"
    assert html =~ "alarm-indicator"

    [alert] = Alerts.list_open()
    view |> element("#alert-#{alert.id} button", "Seen") |> render_click()
    refute render(view) =~ "alarm-indicator"
    view |> element("#alert-#{alert.id} button", "Responding") |> render_click()
    assert Alerts.get(alert.id).responding_at

    # Drawer: bearing and distance from the station.
    view |> element(~s(#tag-list button[phx-value-id="7"])) |> render_click()
    assert render(view) =~ "From station"
  end

  test "the board: trouble in the front row, everyone else in an A to Z place (ADR 0128)", %{
    conn: conn,
    fake: fake
  } do
    on_water = [lat: 46.14, lon: 9.34]
    receive_frame(fake, position_frame(0x0A, 1, [state: :riding] ++ on_water), 1_000_000)

    low = [state: :riding, battery: 12, flags: [fix_valid: true, low_battery: true]]
    receive_frame(fake, position_frame(0x0C, 1, low ++ on_water), 1_050_000)
    receive_frame(fake, position_frame(0x0B, 1, [state: :sos] ++ on_water), 1_100_000)

    {:ok, view, _html} = live(conn, ~p"/")
    [sos] = Alerts.open_for(0x0B)

    # The SOS is the plate in the front row; its A to Z place is held, so no
    # other tile moves.
    assert has_element?(view, "#open-alerts #alert-#{sos.id}")
    assert has_element?(view, "#rider-11.tile-held")
    # INFO keeps its place, in its colour; a calm rider keeps theirs.
    assert has_element?(view, "#rider-12.bg-lvl-info")
    assert has_element?(view, "#rider-10")

    # Picking a rider opens the Map view with the rider's panel.
    view |> element("#rider-10") |> render_click()
    assert_patch(view, ~p"/?view=map")
    assert has_element?(view, "#drawer")
    assert has_element?(view, ~s(nav[aria-label=Views] a[aria-current=page]), "Map")
  end

  test "map pushes tag positions on map_ready", %{conn: conn, fake: fake} do
    receive_frame(fake, position_frame(0x08, 1, lat: 46.14, lon: 9.34), 1_000_000)
    {:ok, view, _} = live(conn, ~p"/")
    render_hook(view, "map_ready", %{})
    assert_push_event(view, "tags", %{replace: true, tags: [%{id: 8, level: :ok, lat: lat}]})
    assert_in_delta lat, 46.14, 1.0e-4
  end

  test "roster lists tags by level and checks riders in and out", %{conn: conn, fake: fake} do
    receive_frame(fake, position_frame(0x09, 1, state: :riding, speed_mps: 7.0), 1_000_000)
    receive_frame(fake, position_frame(0x0A, 1, state: :pre_alert), 1_100_000)
    {:ok, view, html} = live(conn, ~p"/roster")
    # PRE_ALERT (WATCH) sorts above an OK rider.
    assert :binary.match(html, "row-10") < :binary.match(html, "row-9")

    view |> form("form", check_in: %{device: "0009", rider: "Giulia"}) |> render_submit()
    assert render(view) =~ "Giulia"
    assert Station.Roster.display_name(9) == "Giulia"
    view |> element("#row-9 button", "check out") |> render_click()
    refute Station.Roster.rider_name(9)
  end

  test "alerts page resolves and shows the log", %{conn: conn, fake: fake} do
    receive_frame(fake, position_frame(0x0B, 1, state: :alert), 1_000_000)
    {:ok, view, _} = live(conn, ~p"/alerts")
    [a] = Alerts.list_open()
    view |> element("#open-alerts #alert-#{a.id} button", "Resolved") |> render_click()
    html = render(view)
    assert html =~ "No open alerts"
    assert html =~ "alert_resolved"
    refute html =~ ~r/>\s*false\s*</, "a false assign rendered as text"
  end

  test "setup: device registry, spot upload, radio validation, alarm test", %{conn: conn} do
    {:ok, view, html} = live(conn, ~p"/setup")
    assert html =~ "Placeholder spot data"

    view
    |> form("#devices form", device: %{id: "0007", label: "Yellow tag", profile: "kite"})
    |> render_submit()

    assert %{label: "Yellow tag", profile: "kite", kind: "tag"} = Station.Roster.get_device(7)

    spot =
      ~s({"type":"FeatureCollection","name":"test-spot","features":[
      {"type":"Feature","properties":{"role":"launch_zone","radius_m":50},"geometry":{"type":"Point","coordinates":[9.0,46.0]}},
      {"type":"Feature","properties":{"role":"station"},"geometry":{"type":"Point","coordinates":[9.01,46.01]}}]})

    view |> form("#spot form", spot: %{text: spot}) |> render_submit()
    assert Station.Config.spot().name == "test-spot"
    assert [%{radius_m: 50.0}] = Station.Config.launch_zones()

    view
    |> form("#radio form",
      radio: %{
        freq_hz: "869600000",
        sf: "7",
        bw_khz: "125",
        cr: "5",
        preamble: "8",
        sync_word: "18",
        tx_power_dbm: "14"
      }
    )
    |> render_submit()

    assert render(view) =~ "sub-band"

    view
    |> form("#radio form",
      radio: %{
        freq_hz: "869525000",
        sf: "8",
        bw_khz: "125",
        cr: "5",
        preamble: "8",
        sync_word: "18",
        tx_power_dbm: "14"
      }
    )
    |> render_submit()

    assert Station.Config.radio().sf == 8

    view |> element("#alarm button") |> render_click()
    assert render(view) =~ "Alarm test pattern played"
  end

  test "operator PIN gates actions until unlocked", %{conn: conn, fake: fake} do
    :ok = Station.Config.put_operator_pin("4321")
    receive_frame(fake, position_frame(0x0C, 1, state: :sos), 1_000_000)
    [a] = Alerts.list_open()

    {:ok, view, html} = live(conn, ~p"/alerts")
    assert html =~ "Unlock actions"
    render_click(view, "ack", %{"id" => a.id})
    assert render(view) =~ "Actions are locked"
    refute Alerts.get(a.id).acked_at

    bad = post(conn, ~p"/operator", operator: %{name: "Marco", pin: "0000"})
    assert html_response(bad, 200) =~ "Wrong PIN"

    conn = post(conn, ~p"/operator", operator: %{name: "Marco", pin: "4321"})
    assert redirected_to(conn) == "/"
    {:ok, view, _} = live(recycle(conn), ~p"/alerts")
    render_click(view, "ack", %{"id" => a.id})
    assert Alerts.get(a.id).actor == "Marco"

    # Changing the PIN locks the open session at its next action (spec 14.7).
    :ok = Station.Config.put_operator_pin("9999")
    render_click(view, "responding", %{"id" => a.id})
    assert render(view) =~ "Actions are locked"
    refute Alerts.get(a.id).responding_at
  end

  test "pages carry a content security policy with no outside origin", %{conn: conn} do
    [csp] = conn |> get(~p"/") |> get_resp_header("content-security-policy-report-only")
    assert csp =~ "default-src 'self'"
    assert csp =~ "worker-src 'self' blob:"
    refute csp =~ "http"
  end

  test "basemap is served with HTTP Range support", %{conn: conn, basemap_dir: dir} do
    assert conn |> get(~p"/basemap/spot.pmtiles") |> response(404)
    path = Path.join(dir, "spot.pmtiles")
    File.mkdir_p!(dir)
    File.write!(path, "0123456789")

    r = build_conn() |> put_req_header("range", "bytes=2-5") |> get(~p"/basemap/spot.pmtiles")
    assert r.status == 206
    assert r.resp_body == "2345"
    assert get_resp_header(r, "content-range") == ["bytes 2-5/10"]

    r = build_conn() |> put_req_header("range", "bytes=-3") |> get(~p"/basemap/spot.pmtiles")
    assert r.resp_body == "789"
    r = build_conn() |> put_req_header("range", "bytes=20-30") |> get(~p"/basemap/spot.pmtiles")
    assert r.status == 416
    assert build_conn() |> get(~p"/basemap/spot.pmtiles") |> response(200) == "0123456789"
  end

  test "map assets are optional and served only from the basemap directory",
       %{conn: conn, basemap_dir: dir} do
    {:ok, _view, html} = live(conn, ~p"/")
    refute html =~ "data-basemap="
    refute html =~ "data-glyphs="
    assert build_conn() |> get("/basemap/assets/sprites/dark.json") |> response(404)

    File.mkdir_p!(Path.join(dir, "fonts/Noto Sans Regular"))
    File.write!(Path.join(dir, "fonts/Noto Sans Regular/0-255.pbf"), "glyphs")
    File.mkdir_p!(Path.join(dir, "sprites"))
    File.write!(Path.join(dir, "sprites/dark.json"), "{}")
    File.write!(Path.join(dir, "notes.txt"), "not a map asset")

    {:ok, _view, html} = live(build_conn(), ~p"/")
    refute html =~ "data-basemap="
    assert html =~ ~s(data-glyphs="/basemap/assets/fonts")
    assert html =~ ~s(data-sprite="/basemap/assets/sprites/dark")

    r = build_conn() |> get("/basemap/assets/fonts/Noto%20Sans%20Regular/0-255.pbf")
    assert r.status == 200
    assert r.resp_body == "glyphs"
    assert get_resp_header(r, "content-type") == ["application/x-protobuf"]

    r = build_conn() |> get("/basemap/assets/sprites/dark.json")
    assert get_resp_header(r, "content-type") == ["application/json"]
    assert build_conn() |> get("/basemap/assets/notes.txt") |> response(404)
    assert build_conn() |> get("/basemap/assets/..%2Fspot.pmtiles") |> response(404)
    assert build_conn() |> get("/basemap/assets/fonts/..%2F..%2Fnotes.txt") |> response(404)
  end
end

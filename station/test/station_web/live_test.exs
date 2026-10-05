defmodule StationWeb.LiveTest do
  @moduledoc "LiveView pages (spec 14.4) against the running pipeline and fake modem."
  use Station.PipelineCase

  import Plug.Conn
  import Phoenix.ConnTest
  import Phoenix.LiveViewTest
  use StationWeb, :verified_routes

  @endpoint StationWeb.Endpoint

  setup do
    on_exit(fn -> Application.delete_env(:station, :basemap_path) end)
    %{conn: build_conn()}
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

  test "basemap is served with HTTP Range support", %{conn: conn} do
    assert conn |> get(~p"/basemap/spot.pmtiles") |> response(404)
    path = Path.join(System.tmp_dir!(), "basemap-#{System.unique_integer([:positive])}.pmtiles")
    File.write!(path, "0123456789")
    Application.put_env(:station, :basemap_path, path)

    r = build_conn() |> put_req_header("range", "bytes=2-5") |> get(~p"/basemap/spot.pmtiles")
    assert r.status == 206
    assert r.resp_body == "2345"
    assert get_resp_header(r, "content-range") == ["bytes 2-5/10"]

    r = build_conn() |> put_req_header("range", "bytes=-3") |> get(~p"/basemap/spot.pmtiles")
    assert r.resp_body == "789"
    r = build_conn() |> put_req_header("range", "bytes=20-30") |> get(~p"/basemap/spot.pmtiles")
    assert r.status == 416
    assert build_conn() |> get(~p"/basemap/spot.pmtiles") |> response(200) == "0123456789"
    File.rm(path)
  end
end

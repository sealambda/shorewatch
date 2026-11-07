defmodule StationWeb.OperatorFlowLiveTest do
  @moduledoc """
  The operator's side of the safety path (spec 14.3, 14.4, 14.7): what the
  map drawer says about a tag, which alerts chime, concurrent operators,
  the Setup recovery actions and the operator PIN.
  """
  use Station.PipelineCase

  import Phoenix.ConnTest
  import Phoenix.LiveViewTest
  use StationWeb, :verified_routes

  @endpoint StationWeb.Endpoint
  @on_water [lat: 46.13, lon: 9.33]

  setup do
    # Point at an empty directory so a local `just basemap` cannot leak in.
    dir = Path.join(System.tmp_dir!(), "basemap-#{System.unique_integer([:positive])}")
    Application.put_env(:station, :basemap_path, Path.join(dir, "spot.pmtiles"))
    on_exit(fn -> Application.delete_env(:station, :basemap_path) end)
    %{conn: build_conn()}
  end

  describe "map" do
    test "the drawer tells a never-fixed tag from a lost fix (ADR 0026)", %{
      conn: conn,
      fake: fake
    } do
      never_fixed = [state: :sos, lat: 0.0, lon: 0.0, flags: [], fix_age_s: 255, h_acc_m: 255]
      receive_frame(fake, position_frame(0x0D, 1, never_fixed), 1_000_000)

      {:ok, view, html} = live(conn, ~p"/?tag=13")
      assert html =~ "no fix since boot"

      lost_fix = [state: :stopped, lat: 46.14, lon: 9.34, flags: [], fix_age_s: 40]
      receive_frame(fake, position_frame(0x0E, 1, lost_fix), 1_100_000)
      # The operator taps the marker once the map has it.
      assert_push_event(view, "tags", %{tags: [%{id: 0x0E}]}, 2_000)
      render_hook(view, "select", %{"id" => 0x0E})
      assert render(view) =~ "last known (40 s)"

      view |> element("#drawer button[aria-label=Close]") |> render_click()
      refute has_element?(view, "#drawer")
    end

    test "the drawer shows what the tag confirmed and which mobile responders answered", %{
      conn: conn,
      fake: fake
    } do
      flags = [fix_valid: true, seen_received: true, responder_coming: true]

      receive_frame(
        fake,
        position_frame(0x0F, 1, [state: :sos, flags: flags] ++ @on_water),
        1_000_000
      )

      {:ok, rib_seen} = Codec.encode_seen(0xF10001, 1, 0x0F, 1, 2, 2)
      receive_frame(fake, rib_seen, 1_900_000)

      {:ok, _view, html} = live(conn, ~p"/?tag=15")
      assert html =~ "rider knows help is coming"
      assert html =~ "Mobile #F10001 answered level 2"
    end

    test "the drawer says which station's area a distress is in (spec 14.10)", %{
      conn: conn,
      fake: fake
    } do
      area = fn id, lon0, lon1 ->
        ~s({"type":"Feature","properties":{"role":"area","station_id":"#{id}"},"geometry":{"type":"Polygon","coordinates":[[[#{lon0},46.08],[#{lon1},46.08],[#{lon1},46.19],[#{lon0},46.19],[#{lon0},46.08]]]}})
      end

      {:ok, _} =
        Station.Config.put_spot(
          ~s({"type":"FeatureCollection","features":[#{area.("0xF00001", 9.25, 9.35)},#{area.("0xF00002", 9.35, 9.42)}]})
        )

      receive_frame(fake, position_frame(0x1A, 1, state: :sos, lat: 46.14, lon: 9.30), 1_000_000)

      receive_frame(
        fake,
        position_frame(0x1B, 1, state: :alert, lat: 46.14, lon: 9.40),
        1_100_000
      )

      receive_frame(
        fake,
        position_frame(0x1C, 1, state: :riding, lat: 46.14, lon: 9.40),
        1_200_000
      )

      {:ok, _, html} = live(conn, ~p"/?tag=26")
      assert html =~ "In this station&#39;s area: this station answers."
      {:ok, _, html} = live(conn, ~p"/?tag=27")
      assert html =~ "In station #F00002&#39;s area: this station answers only if"
      {:ok, view, _} = live(conn, ~p"/?tag=28")
      refute has_element?(view, "#drawer-area"), "only a distress says who answers"
    end

    test "INFO alerts never chime; WATCH and above do (spec 14.2, 14.7)", %{
      conn: conn,
      fake: fake
    } do
      {:ok, view, _} = live(conn, ~p"/")

      low = [fix_valid: true, low_battery: true]

      receive_frame(
        fake,
        position_frame(0x10, 1, [state: :riding, speed_mps: 6.0, flags: low] ++ @on_water),
        1_000_000
      )

      assert [%{level: "info"}] = Alerts.open_for(0x10)
      render(view)
      refute_push_event(view, "chime", %{})

      receive_frame(fake, position_frame(0x11, 1, [state: :pre_alert] ++ @on_water), 1_100_000)
      assert_push_event(view, "chime", %{level: "watch"})
    end

    test "every page chimes for a new WATCH, not only the map (spec 14.2)", %{
      conn: conn,
      fake: fake
    } do
      views = for path <- ~w(/alerts /roster /setup /survey), do: elem(live(conn, path), 1)

      receive_frame(fake, position_frame(0x13, 1, [state: :pre_alert] ++ @on_water), 1_000_000)
      for view <- views, do: assert_push_event(view, "chime", %{level: "watch"})

      # Acknowledging it is not a new alert: no second chime.
      [alert] = Alerts.open_for(0x13)
      {:ok, _} = Alerts.ack(alert.id, "op")
      for view <- views, do: refute_push_event(view, "chime", %{})
    end

    test "every page carries the alarm level the browser repeats until it is acknowledged (ADR 0085)",
         %{conn: conn, fake: fake} do
      views = for path <- ~w(/ /alerts /roster /setup /survey), do: elem(live(conn, path), 1)
      for view <- views, do: assert(has_element?(view, "#alarm-sound[data-repeat-ms='5000']"))
      for view <- views, do: refute(has_element?(view, "#alarm-sound[data-level]"))

      receive_frame(fake, position_frame(0x14, 1, [state: :alert] ++ @on_water), 1_000_000)
      for view <- views, do: assert(has_element?(view, "#alarm-sound[data-level=alert]"))

      receive_frame(fake, position_frame(0x15, 1, [state: :sos] ++ @on_water), 1_100_000)
      for view <- views, do: assert(has_element?(view, "#alarm-sound[data-level=sos]"))

      # A page opened while the alarm sounds starts with it (a reconnect too).
      {:ok, late, _} = live(conn, ~p"/")
      assert has_element?(late, "#alarm-sound[data-level=sos]")

      for a <- Alerts.list_open(), do: {:ok, _} = Alerts.ack(a.id, "op")
      for view <- [late | views], do: refute(has_element?(view, "#alarm-sound[data-level]"))
    end

    test "the root layout has the sound-blocked banner, hidden until the browser blocks sound",
         %{conn: conn} do
      html = conn |> get(~p"/") |> html_response(200)
      assert html =~ ~r/<button[^>]*id="sound-banner"[^>]*hidden/
    end

    test "tag updates reach the map in batches", %{conn: conn, fake: fake} do
      {:ok, view, _} = live(conn, ~p"/")
      receive_frame(fake, position_frame(0x12, 1, [state: :riding] ++ @on_water), 1_000_000)
      assert_push_event(view, "tags", %{tags: [%{id: 0x12, level: :ok}]}, 2_000)
    end

    test "a spot change reloads the map with the new spot", %{conn: conn} do
      {:ok, view, _} = live(conn, ~p"/")

      spot =
        ~s({"type":"FeatureCollection","name":"new-spot","features":[
        {"type":"Feature","properties":{"role":"launch_zone"},"geometry":{"type":"Point","coordinates":[9.0,46.0]}}]})

      {:ok, _} = Station.Config.put_spot(spot)
      assert_redirect(view, "/")
    end
  end

  describe "alerts" do
    test "acting on an alert another operator already closed says so", %{conn: conn, fake: fake} do
      receive_frame(fake, position_frame(0x13, 1, state: :alert), 1_000_000)
      [a] = Alerts.list_open()
      {:ok, op1, _} = live(conn, ~p"/alerts")
      {:ok, op2, _} = live(build_conn(), ~p"/alerts")

      op1 |> element("#open-alerts #alert-#{a.id} button", "Resolved") |> render_click()
      # The second operator pressed Seen on the card it was still showing.
      assert render_click(op2, "ack", %{"id" => a.id}) =~ "Alert already closed"
      refute has_element?(op2, "#open-alerts #alert-#{a.id}")
    end

    test "a tag's name on an alert opens it on the map", %{conn: conn, fake: fake} do
      receive_frame(fake, position_frame(0x14, 1, [state: :sos] ++ @on_water), 1_000_000)
      [a] = Alerts.list_open()
      {:ok, view, _} = live(conn, ~p"/alerts")

      {:ok, _map, html} =
        view
        |> element("#open-alerts #alert-#{a.id} button[phx-click=focus]")
        |> render_click()
        |> follow_redirect(conn)

      assert html =~ ~s(id="drawer")
      assert html =~ "#000014"
    end
  end

  describe "roster" do
    test "registered tags that have not transmitted are listed; a new alert moves a tag up", %{
      conn: conn,
      fake: fake
    } do
      {:ok, _} = Station.Roster.upsert_device(0x20, %{label: "spare"})
      receive_frame(fake, position_frame(0x21, 1, [state: :riding] ++ @on_water), 1_000_000)
      receive_frame(fake, position_frame(0x22, 1, [state: :riding] ++ @on_water), 1_100_000)

      {:ok, view, html} = live(conn, ~p"/roster")
      assert html =~ ~s(id="row-32")

      receive_frame(fake, position_frame(0x21, 2, [state: :sos] ++ @on_water), 2_000_000)
      html = render(view)
      assert :binary.match(html, "row-33") < :binary.match(html, "row-34")
      assert html =~ "alarm-indicator"
    end
  end

  describe "setup" do
    test "replay rejections are shown per device and can be reset (spec 14.7, ADR 0033)", %{
      conn: conn,
      fake: fake
    } do
      receive_frame(fake, position_frame(0x30, 5000, [state: :riding] ++ @on_water), 1_000_000)
      # The tag was re-provisioned and restarted its sequence.
      receive_frame(fake, position_frame(0x30, 10, [state: :sos] ++ @on_water), 2_000_000)
      assert Alerts.open_for(0x30) == []
      Station.Store.flush()

      {:ok, view, _} = live(conn, ~p"/setup")
      assert view |> element("#devices td.warn") |> render() =~ "1"

      html =
        view
        |> element(~s(#devices button[phx-click=reset_window][phx-value-id="48"]))
        |> render_click()

      assert html =~ "Replay window reset for #000030"

      receive_frame(fake, position_frame(0x30, 11, [state: :sos] ++ @on_water), 3_000_000)
      assert [%{rule: "sos"}] = Alerts.open_for(0x30)
      assert [_] = Station.Events.by_kind(:replay_window_reset)
    end

    test "bad input is refused with a reason", %{conn: conn} do
      {:ok, view, _} = live(conn, ~p"/setup")

      html = view |> form("#devices form", device: %{id: "zz", label: "x"}) |> render_submit()
      assert html =~ "Device ID must be hex"

      bad_spot =
        ~s({"type":"FeatureCollection","features":[
        {"type":"Feature","properties":{"role":"water"},"geometry":{"type":"Polygon","coordinates":[[9.3,46.1]]}}]})

      html = view |> form("#spot form", spot: %{text: bad_spot}) |> render_submit()
      assert html =~ "Spot not saved"
      assert Station.Config.get("spot") == nil

      radio = %{
        freq_hz: "869525000",
        sf: "seven",
        bw_khz: "125",
        cr: "5",
        preamble: "8",
        sync_word: "18",
        tx_power_dbm: "14"
      }

      assert view |> form("#radio form", radio: radio) |> render_submit() =~
               "sf must be an integer"
    end

    test "devices can be removed from the registry", %{conn: conn} do
      {:ok, _} = Station.Roster.upsert_device(0x31, %{label: "lost tag"})
      {:ok, view, _} = live(conn, ~p"/setup")

      view
      |> element(~s(#devices button[phx-click=delete_device][phx-value-id="49"]))
      |> render_click()

      assert Station.Roster.get_device(0x31) == nil
      refute render(view) =~ "lost tag"
    end

    test "the page follows alerts and the alarm while open", %{conn: conn, fake: fake} do
      {:ok, view, html} = live(conn, ~p"/setup")
      refute html =~ "alarm-indicator"
      receive_frame(fake, position_frame(0x32, 1, state: :sos), 1_000_000)
      html = render(view)
      assert html =~ "alarm-indicator"

      send(view.pid, :status)
      assert render(view) =~ "RX 1"
    end

    test "setting a PIN locks actions until the operator signs in with it", %{conn: conn} do
      {:ok, view, _} = live(conn, ~p"/setup")
      assert view |> form("#pin form", pin: %{pin: "12"}) |> render_submit() =~ "4–6 digits"
      assert Station.Config.operator_pin() == nil

      assert {:error, {:live_redirect, %{to: "/operator"}}} =
               view |> form("#pin form", pin: %{pin: "2468"}) |> render_submit()

      assert Station.Config.operator_pin() == "2468"
      assert [%{payload: %{"set" => true}}] = Station.Events.by_kind(:operator_pin_changed)

      {:ok, view, html} = live(build_conn(), ~p"/setup")
      assert html =~ "Unlock actions"
      assert render_click(view, "alarm_test", %{}) =~ "Actions are locked"
    end
  end

  describe "operator sign-in" do
    test "asks for a name, and for the PIN only when one is set", %{conn: conn} do
      html = conn |> get(~p"/operator") |> html_response(200)
      assert html =~ "Your name"
      refute html =~ "Operator PIN"

      :ok = Station.Config.put_operator_pin("1357")
      html = build_conn() |> get(~p"/operator") |> html_response(200)
      assert html =~ "Operator PIN"

      no_name = build_conn() |> post(~p"/operator", operator: %{name: "  ", pin: "1357"})
      assert html_response(no_name, 200) =~ "Enter your name"
    end

    test "a PIN that cannot be read locks actions instead of opening them", %{
      conn: conn,
      fake: fake
    } do
      :ok = Station.Config.put_operator_pin("1357")
      receive_frame(fake, position_frame(0x34, 1, state: :sos), 1_000_000)
      [a] = Alerts.list_open()
      {:ok, view, _} = live(conn, ~p"/alerts")

      # The config table becomes unreadable (the test's transaction undoes this).
      Station.Repo.query!("ALTER TABLE config RENAME TO config_unreadable")

      ExUnit.CaptureLog.capture_log(fn ->
        assert Station.Config.operator_pin() == :unavailable
        assert render_click(view, "ack", %{"id" => a.id}) =~ "Actions are locked"

        signed_in = build_conn() |> post(~p"/operator", operator: %{name: "Marco", pin: "0000"})
        assert html_response(signed_in, 200) =~ "cannot be checked"
      end)

      Station.Repo.query!("ALTER TABLE config_unreadable RENAME TO config")
      refute Alerts.get(a.id).acked_at
    end

    test "signing out locks the session again", %{conn: conn, fake: fake} do
      :ok = Station.Config.put_operator_pin("1357")
      receive_frame(fake, position_frame(0x33, 1, state: :sos), 1_000_000)
      [a] = Alerts.list_open()

      conn = post(conn, ~p"/operator", operator: %{name: "Marco", pin: "1357"})
      assert redirected_to(conn) == "/"
      {:ok, view, _} = live(recycle(conn), ~p"/alerts")
      assert has_element?(view, "#operator-name", "Marco")

      conn = conn |> recycle() |> delete(~p"/operator")
      assert redirected_to(conn) == "/"

      {:ok, view, html} = live(recycle(conn), ~p"/alerts")
      assert html =~ "Unlock actions"
      assert render_click(view, "ack", %{"id" => a.id}) =~ "Actions are locked"
      refute Alerts.get(a.id).acked_at
    end
  end
end

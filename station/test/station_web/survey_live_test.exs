defmodule StationWeb.SurveyLiveTest do
  @moduledoc "The survey page and the CSV download (spec 14.8, ADR 0041)."
  use Station.PipelineCase

  import Plug.Conn, only: [get_resp_header: 2]
  import Phoenix.ConnTest
  import Phoenix.LiveViewTest
  use StationWeb, :verified_routes

  alias Station.Survey

  @endpoint StationWeb.Endpoint
  @test_mode [fix_valid: true, test_mode: true]

  setup do
    {:ok, _} =
      Station.Config.put_spot(~s({"type":"FeatureCollection","features":[
        {"type":"Feature","properties":{"role":"station"},
         "geometry":{"type":"Point","coordinates":[9.30,46.15]}}]}))

    %{conn: build_conn()}
  end

  test "marks are added and withdrawn from the page; test-mode tags are listed", %{
    conn: conn,
    fake: fake
  } do
    receive_frame(fake, position_frame(0x07, 1, lat: 46.16, lon: 9.30, flags: @test_mode), 1_000)

    {:ok, view, html} = live(conn, ~p"/survey")
    assert html =~ "#000007"
    assert html =~ "No marks yet"

    view
    |> form("#mark-form", mark: %{tag: "7", condition: "submerged", label: "helmet", at: ""})
    |> render_submit()

    assert [%{tag_id: 7, condition: "submerged", label: "helmet", actor: "operator"} = m] =
             Survey.marks()

    assert has_element?(view, "#mark-#{m.id}", "helmet")

    view
    |> form("#mark-form", mark: %{tag: "zz", condition: "riding"})
    |> render_submit()

    assert render(view) =~ "tag IDs are hex"

    view |> element("#mark-#{m.id} button", "withdraw") |> render_click()
    assert Survey.marks() == []
    refute has_element?(view, "#mark-#{m.id}")
  end

  test "withdrawing a mark that is already gone tells the operator", %{conn: conn} do
    {:ok, m} = Survey.add_mark(%{tag_id: 7, condition: "submerged"}, "operator")
    {:ok, view, _} = live(conn, ~p"/survey")
    refute render(view) =~ "already withdrawn"

    # Another operator withdrew it first; this page's click is stale.
    :ok = Survey.void_mark(m.id, "someone else")
    render_click(view, "void_mark", %{"id" => m.id})

    assert render(view) =~ "already withdrawn"
    assert [%{payload: %{"actor" => "someone else"}}] = Station.Events.by_kind(:survey_mark_void)
  end

  test "Setup links to the survey page", %{conn: conn} do
    {:ok, view, _} = live(conn, ~p"/setup")
    assert has_element?(view, ~s(#survey a[href="/survey"]))
  end

  test "the download is a CSV, logged with the operator's name", %{conn: conn, fake: fake} do
    receive_frame(fake, position_frame(0x07, 1, lat: 46.16, lon: 9.30, flags: @test_mode), 1_000)
    Station.Store.flush()

    conn =
      conn
      |> post(~p"/operator", operator: %{name: "Marco"})
      |> recycle()
      |> get(~p"/survey/export.csv?#{[from: "2026-01-01T00:00", tag: "000007"]}")

    assert response_content_type(conn, :csv) =~ "text/csv"

    assert get_resp_header(conn, "content-disposition") |> hd() =~
             "survey-000007-20260101T0000.csv"

    [header, row] = conn |> response(200) |> String.split("\n", trim: true)
    assert header |> String.split(",") |> Enum.take(3) == ~w(time_iso tag_id lat)
    assert row =~ ",000007,46.16"

    assert [%{payload: %{"actor" => "Marco", "rows" => 1}}] =
             Station.Events.by_kind(:survey_export)
  end

  test "with a PIN set, the download needs an unlocked session", %{conn: conn} do
    :ok = Station.Config.put_operator_pin("2468")
    assert redirected_to(get(conn, ~p"/survey/export.csv")) == ~p"/operator"
    assert Station.Events.by_kind(:survey_export) == []

    conn =
      conn
      |> post(~p"/operator", operator: %{name: "Marco", pin: "2468"})
      |> recycle()
      |> get(~p"/survey/export.csv")

    assert response(conn, 200) =~ "time_iso,tag_id"
  end

  test "bad parameters and a spot without a station are refused", %{conn: conn} do
    assert response(get(conn, ~p"/survey/export.csv?from=yesterday"), 400) =~ "UTC"
    assert response(get(conn, ~p"/survey/export.csv?tag=zz"), 400) =~ "hex"
    assert response(get(conn, ~p"/survey/export.csv?max_fix_age_s=999"), 400) =~ "0–255"

    {:ok, _} = Station.Config.put_spot(~s({"type":"FeatureCollection","features":[]}))
    assert response(get(conn, ~p"/survey/export.csv"), 422) =~ "station"
  end
end

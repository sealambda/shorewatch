defmodule Station.AlertsTest do
  @moduledoc "Alert lifecycle (spec 14.3) and rule-driven alerts through the pipeline."
  use Station.PipelineCase

  @id 0x000021

  test "lost contact escalates WATCH → ALERT on the rule clock and clears on contact", %{
    fake: fake
  } do
    receive_frame(
      fake,
      position_frame(@id, 1, state: :riding, speed_mps: 8.0, lat: 46.13, lon: 9.33),
      1_000_000
    )

    assert Alerts.list_open() == []

    advance(119_000)
    assert Alerts.list_open() == []
    advance(1_000)
    assert [%{rule: "lost_contact", level: "watch"} = a] = Alerts.list_open()
    assert Station.Alarm.current() == nil, "WATCH is visual only"

    advance(180_000)
    assert [%{rule: "lost_contact", level: "alert", id: id}] = Alerts.list_open()
    assert id == a.id, "same alert escalates"
    assert Station.Alarm.current() == :alert

    receive_frame(
      fake,
      position_frame(@id, 2, state: :riding, speed_mps: 8.0, lat: 46.13, lon: 9.33),
      2_000_000
    )

    assert Alerts.list_open() == []
    assert Alerts.get(a.id).notes =~ "contact restored"
    assert Station.Alarm.current() == nil
  end

  test "tag ALERT cleared by motion is logged as such", %{fake: fake} do
    receive_frame(fake, position_frame(@id, 1, state: :alert), 1_000_000)
    assert [%{id: id, rule: "tag_alert"}] = Alerts.list_open()
    receive_frame(fake, position_frame(@id, 2, state: :riding, speed_mps: 7.0), 2_000_000)
    assert Alerts.list_open() == []
    assert Alerts.get(id).notes =~ "cleared by motion"
    assert Alerts.get(id).actor == "auto"
  end

  test "PRE_ALERT raises WATCH, escalation to tag ALERT clears it and raises ALERT", %{fake: fake} do
    receive_frame(fake, position_frame(@id, 1, state: :pre_alert), 1_000_000)
    assert [%{rule: "tag_pre_alert", level: "watch"}] = Alerts.list_open()
    receive_frame(fake, position_frame(@id, 2, state: :alert), 2_000_000)
    assert [%{rule: "tag_alert", level: "alert"}] = Alerts.list_open()
  end

  test "operator-resolved WATCH stays quiet until the condition clears, but re-raises on escalation",
       %{fake: fake} do
    receive_frame(fake, position_frame(@id, 1, state: :stopped, lat: 46.13, lon: 9.33), 1_000_000)
    advance(120_000)
    assert [%{id: id, level: "watch"}] = Alerts.list_open()
    {:ok, _} = Alerts.resolve(id, "op", "tag battery died, rider waved")
    advance(10_000)
    assert Alerts.list_open() == []
    advance(180_000)
    assert [%{level: "alert", id: id2}] = Alerts.list_open()
    assert id2 != id
  end

  test "ack, responding and resolve on unknown ids" do
    assert {:error, :not_found} = Alerts.ack("nope", "op")
    assert {:error, :not_found} = Alerts.responding("nope", "op")
    assert {:error, :not_found} = Alerts.resolve("nope", "op")
  end

  test "open alerts survive a station restart", %{fake: fake} do
    receive_frame(fake, position_frame(@id, 1, state: :sos), 1_000_000)
    [a] = Alerts.list_open()
    :ok = stop_supervised(Station.Alerts)
    start_supervised!(Station.Alerts)
    assert [%{id: id}] = Alerts.list_open()
    assert id == a.id
  end
end

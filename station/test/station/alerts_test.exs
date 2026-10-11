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

  test "tag ALERT that ends in RIDING was resolved by a responder, never cleared by motion (spec 7.2)",
       %{fake: fake} do
    # The tag leaves ALERT for RIDING only on SEEN level 3; an operator's
    # Resolved has already closed the alert, so here a mobile responder did.
    receive_frame(fake, position_frame(@id, 1, state: :alert), 1_000_000)
    assert [%{id: id, rule: "tag_alert"}] = Alerts.list_open()
    receive_frame(fake, position_frame(@id, 2, state: :riding, speed_mps: 7.0), 2_000_000)
    assert Alerts.list_open() == []
    assert Alerts.get(id).notes == "resolved by a responder (SEEN level 3)"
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

  @on_water [lat: 46.13, lon: 9.33]

  test "escalation clears the acknowledgement so the alarm sounds again (spec 14.7)", %{
    fake: fake
  } do
    receive_frame(
      fake,
      position_frame(@id, 1, [state: :riding, speed_mps: 8.0] ++ @on_water),
      1_000_000
    )

    advance(120_000)
    [%{level: "watch"} = a] = Alerts.list_open()
    {:ok, acked} = Alerts.ack(a.id, "op")
    assert acked.acked_at && acked.actor == "op"

    advance(180_000)
    assert [%{id: id, level: "alert", acked_at: nil}] = Alerts.list_open()
    assert id == a.id
    assert Station.Alarm.current() == :alert

    # An operator resolution without notes keeps the alert's history.
    {:ok, resolved} = Alerts.resolve(a.id, "op")
    assert resolved.notes =~ "escalated to alert"
    assert Station.Alarm.current() == nil
  end

  test "rider-reported changes auto-resolve with actor auto (spec 7.2, 14.7)", %{fake: fake} do
    # ALERT → short press → STOPPED: the rider reports OK.
    receive_frame(fake, position_frame(0x22, 1, state: :alert), 1_000_000)
    [ok] = Alerts.open_for(0x22)
    receive_frame(fake, position_frame(0x22, 2, state: :stopped), 2_000_000)

    assert %{actor: "auto", resolved_at: %DateTime{}, notes: "rider reported OK"} =
             Alerts.get(ok.id)

    # ALERT → SOS: the tag ALERT closes and an SOS alert takes over.
    receive_frame(fake, position_frame(0x23, 1, state: :alert), 1_000_000)
    [tag_alert] = Alerts.open_for(0x23)
    receive_frame(fake, position_frame(0x23, 2, state: :sos), 2_000_000)
    assert [%{rule: "sos", level: "sos"}] = Alerts.open_for(0x23)
    assert %{actor: "auto", resolved_at: %DateTime{}, notes: n1} = Alerts.get(tag_alert.id)
    assert n1

    # SOS cancelled on the tag (hold 10 s → RIDING/STOPPED).
    receive_frame(fake, position_frame(0x23, 3, state: :stopped), 3_000_000)
    assert Alerts.open_for(0x23) == []

    # PRE_ALERT cancelled by a short press.
    receive_frame(fake, position_frame(0x24, 1, state: :pre_alert), 1_000_000)
    [pre] = Alerts.open_for(0x24)
    receive_frame(fake, position_frame(0x24, 2, state: :stopped), 2_000_000)
    assert %{actor: "auto", resolved_at: %DateTime{}, notes: n2} = Alerts.get(pre.id)
    assert n2

    assert Station.Alarm.current() == nil
    assert length(Station.Events.by_kind(:alert_cleared)) == 4
  end

  test "low battery is an INFO alert that never sounds the alarm and clears with the flag", %{
    fake: fake
  } do
    low = [fix_valid: true, low_battery: true]

    receive_frame(
      fake,
      position_frame(@id, 1, [state: :riding, speed_mps: 6.0, flags: low] ++ @on_water),
      1_000_000
    )

    assert [%{rule: "low_battery", level: "info"} = a] = Alerts.list_open()
    assert Station.Alarm.current() == nil

    receive_frame(
      fake,
      position_frame(@id, 2, [state: :riding, speed_mps: 6.0] ++ @on_water),
      2_000_000
    )

    assert Alerts.list_open() == []
    assert %{actor: "auto", notes: notes} = Alerts.get(a.id)
    assert notes
  end

  test "after an operator resolves an SOS, a new SOS raises again once the first has ended (ADR 0021)",
       %{fake: fake} do
    receive_frame(fake, position_frame(@id, 1, state: :sos), 1_000_000)
    [first] = Alerts.list_open()
    {:ok, _} = Alerts.resolve(first.id, "op", "picked up")

    receive_frame(fake, position_frame(@id, 2, state: :sos), 6_000_000)
    assert Alerts.list_open() == [], "still the same emergency"

    receive_frame(fake, position_frame(@id, 3, state: :riding, speed_mps: 6.0), 11_000_000)
    receive_frame(fake, position_frame(@id, 4, state: :sos), 16_000_000)
    assert [%{rule: "sos", id: second}] = Alerts.list_open()
    assert second != first.id
    assert Station.Alarm.current() == :sos
  end

  test "the alarm plays the highest unacknowledged level", %{fake: fake} do
    receive_frame(fake, position_frame(0x25, 1, state: :sos), 1_000_000)
    receive_frame(fake, position_frame(0x26, 1, state: :alert), 1_100_000)
    assert Station.Alarm.current() == :sos

    [sos] = Alerts.open_for(0x25)
    {:ok, _} = Alerts.ack(sos.id, "op")
    settle()
    assert Station.Alarm.current() == :alert

    [alert] = Alerts.open_for(0x26)
    {:ok, _} = Alerts.ack(alert.id, "op")
    settle()
    assert Station.Alarm.current() == nil
  end

  test "after a restart acknowledged alerts stay silent and unacknowledged ones sound (ADR 0024)",
       %{fake: fake} do
    receive_frame(fake, position_frame(0x25, 1, state: :sos), 1_000_000)
    receive_frame(fake, position_frame(0x26, 1, state: :alert), 1_100_000)
    [sos] = Alerts.open_for(0x25)
    {:ok, _} = Alerts.ack(sos.id, "op")

    :ok = stop_supervised(Station.Alerts)
    :ok = stop_supervised(Station.Alarm)
    start_supervised!(Station.Alarm)
    start_supervised!(Station.Alerts)
    settle()

    assert Station.Alarm.current() == :alert
    assert [%{acked_at: %DateTime{}}] = Alerts.open_for(0x25)
  end

  test "every lifecycle step is broadcast and resolved alerts move to the recent list", %{
    fake: fake
  } do
    Alerts.subscribe()
    receive_frame(fake, position_frame(@id, 1, state: :sos), 1_000_000)
    assert_received {:alert, %{rule: "sos", id: id, resolved_at: nil}}

    {:ok, _} = Alerts.ack(id, "anna")
    assert_received {:alert, %{id: ^id, acked_at: %DateTime{}, actor: "anna"}}
    {:ok, _} = Alerts.responding(id, "anna")
    assert_received {:alert, %{id: ^id, responding_at: %DateTime{}}}
    assert Alerts.list_recent() == []

    {:ok, _} = Alerts.resolve(id, "anna", "ashore")
    assert_received {:alert, %{id: ^id, resolved_at: %DateTime{}, notes: "ashore"}}
    assert [%{id: ^id}] = Alerts.list_recent()
  end

  test "one open alert per (device, rule): repeated conditions never duplicate it" do
    dev = 0x77
    :ok = Alerts.reconcile(dev, %{lost_contact: :alert})
    :ok = Alerts.reconcile(dev, %{lost_contact: :alert, low_battery: :info})
    :ok = Alerts.reconcile(dev, %{lost_contact: :watch, low_battery: :info})

    assert [%{rule: "lost_contact"}] =
             Alerts.open_for(dev) |> Enum.filter(&(&1.rule == "lost_contact"))

    assert length(Station.Events.by_kind(:alert_raised)) == 2

    :ok = Alerts.reconcile(dev, %{})
    assert Alerts.open_for(dev) == []

    notes =
      Alerts.list_recent() |> Enum.filter(&(&1.device_id == dev)) |> Map.new(&{&1.rule, &1.notes})

    assert notes["lost_contact"] =~ "contact restored"
    assert notes["low_battery"]
  end

  test "an operator-resolved SOS stays quiet while the tag's other conditions change (ADR 0021)",
       %{fake: fake} do
    receive_frame(fake, position_frame(@id, 1, [state: :sos] ++ @on_water), 1_000_000)
    [sos] = Alerts.list_open()
    {:ok, _} = Alerts.resolve(sos.id, "op", "RIB on its way back with the rider")

    # Still in SOS, now also on low battery: only the new condition is raised.
    low = [fix_valid: true, low_battery: true]
    receive_frame(fake, position_frame(@id, 2, [state: :sos, flags: low] ++ @on_water), 6_000_000)
    assert [%{rule: "low_battery"}] = Alerts.list_open()

    # A restarted rules process re-reports every condition; the SOS stays resolved.
    :ok = stop_supervised(Station.Rules)
    start_supervised!(Station.Rules)
    advance(1_000)
    assert [%{rule: "low_battery"}] = Alerts.list_open()
    assert Station.Alarm.current() == nil
  end

  test "open alerts list the oldest first within a level, by time, not by term order" do
    # 10:05:00.900 and 10:06:00.100: term order compares microseconds before minutes.
    for {id, at} <- [
          {0x71, ~U[2026-10-06 10:06:00.100000Z]},
          {0x72, ~U[2026-10-06 10:05:00.900000Z]}
        ] do
      Station.Repo.insert!(%Station.Schema.Alert{
        id: Station.ULID.generate(DateTime.to_unix(at, :millisecond)),
        device_id: id,
        level: "watch",
        rule: "lost_contact",
        raised_at: at
      })
    end

    :ok = stop_supervised(Station.Alerts)
    start_supervised!(Station.Alerts)
    assert Enum.map(Alerts.list_open(), & &1.device_id) == [0x72, 0x71]
  end
end

defmodule Station.StorageDownTest do
  @moduledoc """
  A database that cannot be written never stops alerting (spec 14.7, ADR 0077).
  `PRAGMA query_only` makes every write on the test's connection fail, as a
  full disk or a read-only SD card would; reads keep working.
  """
  use Station.PipelineCase

  alias Station.{Repo, Storage}
  alias Station.Schema.Alert

  @id 0x000061
  @on_water [lat: 46.13, lon: 9.33]

  # Connection-level, so it must be switched off even when an assertion fails.
  defp readonly(on?), do: Repo.query!("PRAGMA query_only = #{if on?, do: "ON", else: "OFF"}")

  defp storage_down_alerts,
    do: Enum.filter(Alerts.open_for(Station.Config.station_id()), &(&1.rule == "storage_down"))

  test "an SOS while storage is down alarms, gets its SEEN and can be handled; storage_down clears on proof",
       %{fake: fake} do
    receive_frame(
      fake,
      position_frame(@id, 1, [state: :riding, speed_mps: 7.0] ++ @on_water),
      1_000_000
    )

    readonly(true)

    try do
      receive_frame(fake, position_frame(@id, 2, [state: :sos] ++ @on_water), 6_000_000)
      assert [%{rule: "sos", level: "sos"} = sos] = Alerts.open_for(@id)
      assert Station.Alarm.current() == :sos

      assert [%{seen: %{level: 1, target_seq: 2}}] = seen_txs(fake),
             "the reserved seqs still answer"

      assert Storage.down?()

      advance(1_000)
      assert [%{level: "alert"} = down] = storage_down_alerts()

      # The operator can still act; memory holds it until the disk does.
      assert {:ok, %{acked_at: %DateTime{}}} = Alerts.ack(sos.id, "op")
      assert {:ok, %{responding_at: %DateTime{}}} = Alerts.responding(sos.id, "op")
      assert Station.Alarm.current() == :alert, "storage_down still sounds"

      readonly(false)
      # Proof: the next batch reaches the disk.
      receive_frame(fake, position_frame(@id, 3, [state: :sos] ++ @on_water), 11_000_000)
      Station.Store.flush()
      refute Storage.down?()

      advance(1_000)
      assert storage_down_alerts() == []
      assert %{resolved_at: %DateTime{}, actor: "auto"} = Repo.get(Alert, down.id)

      assert %{acked_at: %DateTime{}, responding_at: %DateTime{}} = Repo.get(Alert, sos.id),
             "alerts changed while storage was down are written once it is back"
    after
      readonly(false)
    end
  end

  test "Events.log and Config.put report a failed write instead of raising" do
    readonly(true)

    try do
      assert {:error, _} = Station.Events.log(:test_event, %{})
      assert {:error, _} = Station.Config.put("k", 1)
      assert Storage.down?()
    after
      readonly(false)
    end

    assert :ok = Station.Config.put("k", 1)
    refute Storage.down?()
  end

  test "radio_down and storage_down never clear each other", %{fake: _fake} do
    station = Station.Config.station_id()
    :ok = Alerts.reconcile(station, %{radio_down: :alert}, %{only: ["radio_down"]})
    :ok = Alerts.reconcile(station, %{storage_down: :alert}, %{only: ["storage_down"]})

    assert ~w(radio_down storage_down) ==
             station |> Alerts.open_for() |> Enum.map(& &1.rule) |> Enum.sort()

    :ok = Alerts.reconcile(station, %{}, %{only: ["radio_down"]})
    assert ["storage_down"] == station |> Alerts.open_for() |> Enum.map(& &1.rule)
  end

  test "the Responder starts without a reservation and answers once a retry stores one", %{
    fake: fake
  } do
    :ok = stop_supervised(Station.Responder)
    readonly(true)

    try do
      start_supervised!(Station.Responder)
      receive_frame(fake, position_frame(@id, 1, state: :sos), 1_000_000)
      assert seen_txs(fake) == [], "no seq is used that is not stored"
    after
      readonly(false)
    end

    send(Process.whereis(Station.Responder), :reserve)
    receive_frame(fake, position_frame(@id, 2, state: :sos), 6_000_000)
    assert [%{seen: %{target_seq: 2}}] = seen_txs(fake)
  end
end

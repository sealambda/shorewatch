defmodule Station.ResponderTest do
  @moduledoc "SEEN scheduling and sequence persistence (spec 6.5, 7.6)."
  use Station.PipelineCase

  test "tx_at_us = rx_done + 400 ms ± 50 ms across many frames", %{fake: fake} do
    for seq <- 1..60 do
      receive_frame(fake, position_frame(0x31, seq, state: :sos), seq * 5_000_000)
    end

    txs = seen_txs(fake)
    assert length(txs) == 60

    offsets =
      for {tx, seq} <- Enum.zip(txs, 1..60) do
        assert tx.seen.target_seq == seq
        tx.tx_at_us - seq * 5_000_000
      end

    assert Enum.all?(offsets, &(&1 >= 350_000 and &1 <= 450_000))
    assert Enum.min(offsets) < 380_000 and Enum.max(offsets) > 420_000, "jitter spans the slot"
  end

  test "seq_reserved is persisted at start, before any SEEN, and the counter resumes after restart",
       %{fake: fake} do
    assert Station.Config.get("responder_seq_reserved") == 1024,
           "reserved at start-up, so the first SEEN never waits for SQLite (ADR 0070)"

    receive_frame(fake, position_frame(0x32, 1, state: :sos), 1_000_000)
    assert Station.Config.get("responder_seq_reserved") == 1024
    [tx] = seen_txs(fake)
    assert tx.seen.seq == 0

    :ok = stop_supervised(Station.Responder)
    start_supervised!(Station.Responder)
    receive_frame(fake, position_frame(0x32, 2, state: :sos), 6_000_000)
    assert List.last(seen_txs(fake)).seen.seq == 1024, "never reuses a seq after a restart"
    assert Station.Config.get("responder_seq_reserved") == 2048
  end

  test "reserves again when the counter reaches the reserve", %{fake: fake} do
    Station.Config.put("responder_seq_reserved", 2)
    :ok = stop_supervised(Station.Responder)
    start_supervised!(Station.Responder)

    for seq <- 1..3,
        do: receive_frame(fake, position_frame(0x33, seq, state: :sos), seq * 5_000_000)

    assert Enum.map(seen_txs(fake), & &1.seen.seq) == [2, 3, 4]
    assert Station.Config.get("responder_seq_reserved") == 2 + 1024
  end

  test "tops up the reservation right after a SEEN once few numbers are left (ADR 0070)", %{
    fake: fake
  } do
    cfg = Application.get_env(:station, Station.Responder, [])
    on_exit(fn -> Application.put_env(:station, Station.Responder, cfg) end)

    Application.put_env(
      :station,
      Station.Responder,
      Keyword.merge(cfg, seq_reserve_step: 16, seq_low_water: 4)
    )

    Station.Config.put("responder_seq_reserved", 1000)
    restart_responder()
    assert Station.Config.get("responder_seq_reserved") == 1016, "start-up reserves 1000..1015"

    for seq <- 1..12,
        do: receive_frame(fake, position_frame(0x3A, seq, state: :sos), seq * 5_000_000)

    assert Station.Config.get("responder_seq_reserved") == 1016, "4 numbers left: not yet"

    receive_frame(fake, position_frame(0x3A, 13, state: :sos), 13 * 5_000_000)

    assert Station.Config.get("responder_seq_reserved") == 1032,
           "3 left: topped up after the SEEN"

    assert Enum.map(seen_txs(fake), & &1.seen.seq) == Enum.to_list(1000..1012)
  end

  test "the SEEN's event row is written by the store's next batch", %{fake: fake} do
    receive_frame(fake, position_frame(0x3B, 1, state: :sos), 1_000_000)
    Station.Store.flush()
    assert [%{payload: %{"target_id" => 0x3B, "level" => 1}}] = Station.Events.by_kind(:seen_tx)
  end

  test "operator level resets when the tag leaves its emergency", %{fake: fake} do
    receive_frame(fake, position_frame(0x34, 1, state: :alert), 1_000_000)
    Responder.set_level(0x34, 2)
    receive_frame(fake, position_frame(0x34, 2, state: :riding), 2_000_000)
    receive_frame(fake, position_frame(0x34, 3, state: :alert), 3_000_000)
    assert Enum.map(seen_txs(fake), & &1.seen.level) == [1, 1]
  end

  defp sos_rx(id, seq, rx_done_us, opts \\ []) do
    modem_says({:rx, rx_done_us, -900, 75, position_frame(id, seq, [state: :sos] ++ opts)})
  end

  defp restart_responder do
    :ok = stop_supervised(Station.Responder)
    start_supervised!(Station.Responder)
  end

  describe "modem rejections (spec 14.7, ADR 0009 duty-cycle backstop)" do
    test "a duty-cycle rejection is logged and the next unacknowledged frame gets a fresh SEEN",
         %{fake: fake} do
      intercept_modem(fake)
      sos_rx(0x35, 1, 1_000_000)
      assert [%{seen: %{target_seq: 1, level: 1}}] = seen_txs(fake)

      modem_says({:tx_rejected, 1})
      assert Responder.status().rejected == %{duty_cycle: 1}
      Station.Store.flush()

      assert [%{payload: %{"reason" => "duty_cycle", "target_id" => 0x35, "level" => 1}}] =
               Station.Events.by_kind(:seen_rejected)

      release_modem(fake)
      receive_frame(fake, position_frame(0x35, 2, state: :sos), 6_000_000)
      assert [_, %{seen: %{target_seq: 2, level: 1}}] = seen_txs(fake)
      assert Responder.status().rejected == %{duty_cycle: 1}
    end

    test "a modem reboot or a lost link drops queued SEENs; both are logged", %{fake: fake} do
      intercept_modem(fake)
      sos_rx(0x36, 1, 1_000_000)
      modem_says({:hello, 0, 0x100, 0xF0})
      assert Responder.status().rejected == %{modem_rebooted: 1}

      sos_rx(0x36, 2, 6_000_000)
      :ok = Radio.disconnect()
      settle()
      assert Responder.status().rejected == %{modem_rebooted: 1, not_connected: 1}
      Station.Store.flush()

      reasons =
        Station.Events.by_kind(:seen_rejected) |> Enum.map(& &1.payload["reason"]) |> Enum.sort()

      assert reasons == ["modem_rebooted", "not_connected"]
    end
  end

  describe "until acknowledged (spec 14.3, ADR 0009)" do
    test "after Resolved, level 3 answers every emergency frame, acknowledged or not, until the tag leaves it",
         %{fake: fake} do
      receive_frame(fake, position_frame(0x37, 1, state: :sos), 1_000_000)
      [alert] = Alerts.open_for(0x37)
      {:ok, _} = Alerts.resolve(alert.id, "op")
      settle()
      assert Responder.level(0x37) == 3

      acked = [fix_valid: true, seen_received: true, responder_coming: true]

      for seq <- 2..4 do
        receive_frame(
          fake,
          position_frame(0x37, seq, state: :sos, flags: acked),
          seq * 5_000_000
        )
      end

      assert Enum.map(seen_txs(fake), & &1.seen.level) == [1, 3, 3, 3]

      # Level 3 brings the tag out of SOS (spec 7.2); then it is no longer answered.
      receive_frame(fake, position_frame(0x37, 5, state: :riding), 25_000_000)
      assert Responder.level(0x37) == 1
      assert length(seen_txs(fake)) == 4
    end

    test "Responding on a tag ALERT answers with level 2 until the tag reports responder_coming",
         %{fake: fake} do
      receive_frame(fake, position_frame(0x38, 1, state: :alert), 1_000_000)
      [alert] = Alerts.open_for(0x38)
      assert alert.rule == "tag_alert"
      {:ok, _} = Alerts.responding(alert.id, "op")
      settle()
      assert Responder.level(0x38) == 2

      seen = [fix_valid: true, seen_received: true]
      receive_frame(fake, position_frame(0x38, 2, state: :alert, flags: seen), 6_000_000)

      coming = [fix_valid: true, seen_received: true, responder_coming: true]
      receive_frame(fake, position_frame(0x38, 3, state: :alert, flags: coming), 11_000_000)

      assert Enum.map(seen_txs(fake), &{&1.seen.target_seq, &1.seen.level}) == [{1, 1}, {2, 2}]
    end
  end

  test "when the sequence space is exhausted the station stops sending SEEN (spec 6.5 wrap)", %{
    fake: fake
  } do
    Station.Config.put("responder_seq_reserved", 0xFFFFFF)
    restart_responder()

    receive_frame(fake, position_frame(0x39, 1, state: :sos), 1_000_000)
    assert [%{seen: %{seq: 0xFFFFFF}}] = seen_txs(fake), "the last u24 seq is still used"
    assert Station.Config.get("responder_seq_reserved") == 0x1000000

    for seq <- 2..3 do
      receive_frame(fake, position_frame(0x39, seq, state: :sos), seq * 5_000_000)
    end

    assert length(seen_txs(fake)) == 1, "a seq is never reused"
    assert Responder.status().exhausted
    assert [_] = Station.Events.by_kind(:seq_exhausted)
    assert [%{rule: "sos"}] = Alerts.open_for(0x39), "the operator is still alerted"
  end

  test "a station ID outside the shore-station range is reported at start (spec 6.1)" do
    id = Application.fetch_env!(:station, :station_id)
    on_exit(fn -> Application.put_env(:station, :station_id, id) end)
    Application.put_env(:station, :station_id, 0x000123)

    log = ExUnit.CaptureLog.capture_log(fn -> restart_responder() end)
    assert log =~ "outside 0xF00000"
  end

  describe "areas of responsibility (spec 14.10, ADR 0137)" do
    # This station is 0xF00001 (config.exs): west of 9.35° E is its area.
    setup do
      ring = fn lon0, lon1 ->
        [[[lon0, 46.08], [lon1, 46.08], [lon1, 46.19], [lon0, 46.19], [lon0, 46.08]]]
      end

      area = fn id, lon0, lon1 ->
        %{
          "type" => "Feature",
          "properties" => %{"role" => "area", "station_id" => id},
          "geometry" => %{"type" => "Polygon", "coordinates" => ring.(lon0, lon1)}
        }
      end

      {:ok, _} =
        Station.Config.put_spot(%{
          "type" => "FeatureCollection",
          "features" => [area.("0xF00001", 9.25, 9.35), area.("0xF00002", 9.35, 9.42)]
        })

      :ok
    end

    defp offset(fake, rx_done_us), do: List.last(seen_txs(fake)).tx_at_us - rx_done_us

    test "own area: shore slot", %{fake: fake} do
      receive_frame(fake, position_frame(0x50, 1, state: :sos, lat: 46.14, lon: 9.30), 1_000_000)
      assert offset(fake, 1_000_000) in 350_000..450_000
    end

    test "another's area: held back until unanswered for 10 s, then the deferred slot",
         %{fake: fake} do
      east = [state: :sos, lat: 46.14, lon: 9.40]
      receive_frame(fake, position_frame(0x51, 1, east ++ [state_age_s: 5]), 1_000_000)
      assert seen_txs(fake) == []

      receive_frame(fake, position_frame(0x51, 2, east ++ [state_age_s: 10]), 6_000_000)
      assert [%{seen: %{target_seq: 2, level: 1}}] = seen_txs(fake)
      assert offset(fake, 6_000_000) in 600_000..700_000

      answered = east ++ [state_age_s: 20, flags: [fix_valid: true, seen_received: true]]
      receive_frame(fake, position_frame(0x51, 3, answered), 11_000_000)
      assert length(seen_txs(fake)) == 1, "the owner answered: stay back"
    end

    test "another's area: an operator level goes at once, in the deferred slot", %{fake: fake} do
      east = [state: :sos, lat: 46.14, lon: 9.40]
      receive_frame(fake, position_frame(0x52, 1, east), 1_000_000)
      Responder.set_level(0x52, 2)
      receive_frame(fake, position_frame(0x52, 2, east), 6_000_000)
      assert [%{seen: %{level: 2}}] = seen_txs(fake)
      assert offset(fake, 6_000_000) in 600_000..700_000
    end

    test "no position: the configured slot", %{fake: fake} do
      none = [state: :sos, flags: [fix_valid: false]]
      receive_frame(fake, position_frame(0x53, 1, none), 1_000_000)
      assert offset(fake, 1_000_000) in 350_000..450_000

      cfg = Application.get_env(:station, Station.Responder, [])
      on_exit(fn -> Application.put_env(:station, Station.Responder, cfg) end)

      Application.put_env(
        :station,
        Station.Responder,
        Keyword.put(cfg, :no_position_slot, :deferred)
      )

      receive_frame(fake, position_frame(0x53, 2, none), 6_000_000)
      assert offset(fake, 6_000_000) in 600_000..700_000
    end
  end
end

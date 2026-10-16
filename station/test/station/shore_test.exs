defmodule Station.ShoreTest do
  @moduledoc "The SHORE beacon (spec 6.8, 14.1, ADR 0113) and SHOREs heard from other stations."
  use Station.PipelineCase

  alias Station.Shore

  defp shores(fake) do
    for %{frame: bytes} = tx <- FakeModem.txs(fake),
        {:ok, %Frame{type: :shore} = f} <- [Codec.decode(bytes)],
        do: Map.put(tx, :shore, f)
  end

  defp at(ms) do
    Clock.set(ms)
    Shore.run_tick()
    settle()
  end

  test "sends at start, then every period ± 10% with the station's power", %{fake: fake} do
    start = Clock.now_ms()
    at(start)
    assert [%{shore: s}] = shores(fake)
    assert {s.src_id, s.tx_power_dbm, s.period_s} == {Station.Config.station_id(), 14, 60}

    # Nothing before 54 s; by 66 s exactly one more.
    at(start + 53_999)
    assert length(shores(fake)) == 1
    for t <- 54_000..66_000//500, do: at(start + t)
    assert length(shores(fake)) == 2
  end

  test "the jitter spans ± 10% of the period", %{fake: fake} do
    gaps =
      for _ <- 1..30 do
        before = length(shores(fake))
        from = Clock.now_ms()

        Enum.find(0..70_000//500, fn dt ->
          at(from + dt)
          length(shores(fake)) > before
        end)
      end

    # The first send is at once; the rest wait one jittered period.
    [_ | gaps] = gaps
    assert Enum.all?(gaps, &(&1 >= 54_000 and &1 <= 66_500))
    assert Enum.min(gaps) < 57_000 and Enum.max(gaps) > 63_000
  end

  test "SEEN and SHORE share one seq counter", %{fake: fake} do
    at(Clock.now_ms())
    receive_frame(fake, position_frame(0x31, 1, state: :sos), 1_000_000)
    at(Clock.now_ms() + 70_000)
    seqs = for %{frame: b} <- FakeModem.txs(fake), {:ok, f} = Codec.decode(b), do: {f.type, f.seq}
    assert seqs == [{:shore, 0}, {:seen, 1}, {:shore, 2}]
  end

  test "waits while a TX is pending: SEENs always come first", %{fake: fake} do
    intercept_modem(fake)
    modem_says({:rx, 1_000_000, -900, 75, position_frame(0x31, 1, state: :sos)})
    assert Radio.pending_tx() == 1
    t = Clock.now_ms()
    at(t)
    assert shores(fake) == []
    modem_says({:tx_done, 1_450_000, 61_000})
    at(t + 999)
    assert shores(fake) == [], "retried a second later"
    at(t + 1000)
    assert [_] = shores(fake)
  end

  test "a busy or duty-capped SHORE is retried a second later, never logged as a SEEN",
       %{fake: fake} do
    intercept_modem(fake)
    t = Clock.now_ms()
    at(t)
    assert [_] = shores(fake)
    modem_says({:tx_rejected, 3})
    assert Shore.status().rejected == %{busy: 1}
    at(t + 999)
    assert length(shores(fake)) == 1
    at(t + 1000)
    assert length(shores(fake)) == 2

    modem_says({:tx_rejected, 1})
    at(t + 2000)
    assert length(shores(fake)) == 3

    # Too late or a bad config waits for the next period.
    modem_says({:tx_rejected, 2})
    at(t + 3000)
    assert length(shores(fake)) == 3

    Station.Store.flush()
    assert Station.Events.by_kind(:seen_rejected) == []
    assert length(Station.Events.by_kind(:shore_rejected)) == 3
    assert Responder.status().rejected == %{}
  end

  test "another station's SHORE is logged as a neighbour heard, nothing else", %{fake: fake} do
    {:ok, bytes} = Codec.encode_shore(0xF00002, 5, 14, 60)
    receive_frame(fake, bytes, 1_000_000, rssi_x10: -1100)
    Station.Store.flush()

    assert [%{payload: %{"station_id" => 0xF00002, "rssi" => -110.0, "period_s" => 60}}] =
             Station.Events.by_kind(:neighbour_heard)

    assert Tracker.get(0xF00002) == nil
    assert Tracker.all() == []
  end

  test "a SHORE from a tag ID is dropped" do
    {:ok, bytes} = Codec.encode_shore(0x000005, 5, 14, 60)
    assert {:rejected, :not_a_station} = Station.Ingest.rx_sync(bytes, %{})
    Station.Store.flush()
    assert Station.Events.by_kind(:neighbour_heard) == []
  end
end

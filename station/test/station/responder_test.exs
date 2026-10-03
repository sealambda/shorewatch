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

  test "seq_reserved is persisted before the first SEEN and the counter resumes after restart", %{
    fake: fake
  } do
    assert Station.Config.get("responder_seq_reserved") == nil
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

  test "operator level resets when the tag leaves its emergency", %{fake: fake} do
    receive_frame(fake, position_frame(0x34, 1, state: :alert), 1_000_000)
    Responder.set_level(0x34, 2)
    receive_frame(fake, position_frame(0x34, 2, state: :riding), 2_000_000)
    receive_frame(fake, position_frame(0x34, 3, state: :alert), 3_000_000)
    assert Enum.map(seen_txs(fake), & &1.seen.level) == [1, 1]
  end
end

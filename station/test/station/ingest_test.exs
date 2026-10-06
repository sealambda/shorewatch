defmodule Station.IngestTest do
  @moduledoc """
  The receive pipeline's verdicts (spec 3, 6.4, 6.5): verified frames go on to
  the tracker, responder and rules; foreign, corrupt, duplicate and
  out-of-window frames stop at the door and are counted.
  """
  use Station.PipelineCase

  import Bitwise

  defp meta(rx_done_us) do
    %{
      rx_done_us: rx_done_us,
      rssi: -90.0,
      snr: 7.5,
      received_at: Clock.utc_now(),
      host_ms: Clock.now_ms(),
      receiver_id: Station.Config.station_id()
    }
  end

  defp rx(bytes, rx_done_us) do
    outcome = Station.Ingest.rx_sync(bytes, meta(rx_done_us))
    settle()
    outcome
  end

  test "each received frame gets exactly one verdict, and the stats count them", %{fake: fake} do
    sos = position_frame(0x81, 1000, state: :sos)
    assert {:accepted, %Frame{type: :sos, src_id: 0x81, seq: 1000}} = rx(sos, 1_000_000)
    assert {:duplicate, %Frame{seq: 1000}} = rx(sos, 1_000_100)
    assert {:rejected, :too_old} = rx(position_frame(0x81, 900, state: :sos), 2_000_000)

    assert {:rejected, :too_far_ahead} =
             rx(position_frame(0x81, 1000 + (1 <<< 20) + 1, state: :sos), 3_000_000)

    {:ok, foreign} =
      Codec.encode(:beacon, 0x81, 1001, Frame.position_fields([]), :binary.copy(<<0x55>>, 16))

    assert {:error, :bad_mic} = rx(foreign, 4_000_000)

    {:ok, seen} = Codec.encode_seen(0xF10001, 1, 0x81, 1000, 2, 2)
    assert {:seen, %Frame{type: :seen, target_id: 0x81, level: 2}} = rx(seen, 5_000_000)

    assert %{
             accepted: 1,
             duplicates: 1,
             rejected: %{too_old: 1, too_far_ahead: 1},
             errors: %{bad_mic: 1},
             seen_observed: 1
           } = Station.Ingest.stats()

    # Only the accepted SOS was answered and raised an alert.
    assert [%{seen: %{target_seq: 1000}}] = seen_txs(fake)
    assert [%{rule: "sos"}] = Alerts.open_for(0x81)
    assert Tracker.get(0x81).replay_rejected == 2
  end

  test "an authentic SOS outside the replay window is never answered nor alerted (spec 6.5)", %{
    fake: fake
  } do
    receive_frame(
      fake,
      position_frame(0x82, 5000, state: :riding, lat: 46.15, lon: 9.35),
      500_000
    )

    assert {:rejected, :too_old} = rx(position_frame(0x82, 10, state: :sos), 1_000_000)

    assert seen_txs(fake) == []
    assert Alerts.open_for(0x82) == []
    assert Tracker.get(0x82).frame.state == :riding
  end
end

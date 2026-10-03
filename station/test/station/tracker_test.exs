defmodule Station.TrackerTest do
  @moduledoc "Tracker: replay window persistence, link stats, track buffer, third-party SEEN."
  use Station.PipelineCase

  import Bitwise
  alias Station.ReplayWindow

  test "replay window survives a restart through devices.last_seq / seq_bitmap", %{fake: fake} do
    for seq <- [10, 12, 13], do: receive_frame(fake, position_frame(0x51, seq), seq * 1_000_000)
    Station.Store.flush()
    d = Station.Roster.get_device(0x51)
    assert d.kind == "tag" and d.last_seq == 13

    :ok = stop_supervised(Station.Tracker)
    start_supervised!(Station.Tracker)

    # A replay of seq 12 after restart is still a duplicate; 11 is new.
    receive_frame(fake, position_frame(0x51, 12), 20_000_000)
    assert Station.Ingest.stats().duplicates == 1
    receive_frame(fake, position_frame(0x51, 11), 21_000_000)
    assert Tracker.get(0x51).received == 1
  end

  test "frames, positions and stats", %{fake: fake} do
    receive_frame(fake, position_frame(0x52, 1, lat: 46.14, lon: 9.34), 1_000_000,
      rssi_x10: -1012,
      snr_x10: 45
    )

    receive_frame(fake, position_frame(0x52, 4, lat: 46.141, lon: 9.341), 2_000_000)
    Station.Store.flush()
    t = Tracker.get(0x52)
    assert t.gaps == 2
    assert_in_delta Station.Tracker.Tag.delivery_ratio(t), 0.5, 1.0e-9
    assert length(t.track) == 2
    assert Station.Repo.aggregate(Station.Schema.FrameRow, :count) == 2
    assert Station.Repo.aggregate(Station.Schema.Position, :count) == 2
    [row | _] = Station.Repo.all(Station.Schema.FrameRow)
    assert row.rssi == -101.2 and row.snr == 4.5
    assert row.decoded["state"] == "riding"
  end

  test "track keeps 30 minutes", %{fake: fake} do
    receive_frame(fake, position_frame(0x53, 1), 1_000_000)
    Clock.advance(31 * 60_000)
    receive_frame(fake, position_frame(0x53, 2), 2_000_000)
    assert length(Tracker.get(0x53).track) == 1
  end

  test "SEEN from a RIB is recorded on the target tag", %{fake: fake} do
    receive_frame(fake, position_frame(0x54, 1, state: :sos), 1_000_000)
    {:ok, seen} = Station.Codec.encode_seen(0xF10001, 7, 0x54, 1, 2, 2)
    receive_frame(fake, seen, 1_900_000)
    assert %{0xF10001 => %{level: 2, kind: 2}} = Tracker.get(0x54).seen_by
  end

  test "replay window semantics mirror beacon-core" do
    w = ReplayWindow.new()
    {{:accept, 0}, w} = ReplayWindow.accept(w, 1000)
    {:duplicate, _} = ReplayWindow.accept(w, 1000)
    {{:accept, 2}, w} = ReplayWindow.accept(w, 1003)
    {{:accept, 0}, w} = ReplayWindow.accept(w, 1001)
    {:duplicate, _} = ReplayWindow.accept(w, 1001)
    {:too_old, _} = ReplayWindow.accept(w, 1003 - 65)
    {{:accept, _}, w2} = ReplayWindow.accept(w, 1003 - 64)
    {:too_far_ahead, _} = ReplayWindow.accept(w2, 1003 + (1 <<< 20) + 1)

    assert ReplayWindow.to_unsigned(ReplayWindow.to_signed(0xFFFF_FFFF_FFFF_FFFF)) ==
             0xFFFF_FFFF_FFFF_FFFF
  end
end

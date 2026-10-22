defmodule Station.TrackerTest do
  @moduledoc "Tracker: replay window persistence, link stats, track buffer, third-party SEEN."
  use Station.PipelineCase

  import Bitwise
  alias Station.ReplayWindow
  alias Station.Tracker.Tag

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
    assert_in_delta Tag.delivery_ratio(t), 0.5, 1.0e-9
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

  defp restart_tracker do
    Station.Store.flush()
    :ok = stop_supervised(Station.Tracker)
    start_supervised!(Station.Tracker)
  end

  test "duplicates are dropped but keep the strongest RSSI (spec 6.5)", %{fake: fake} do
    f = position_frame(0x55, 1)
    receive_frame(fake, f, 1_000_000, rssi_x10: -1000)
    receive_frame(fake, f, 1_000_100, rssi_x10: -800)
    receive_frame(fake, f, 1_000_200, rssi_x10: -1200)

    t = Tracker.get(0x55)
    assert {t.received, t.duplicates, t.rssi} == {1, 2, -80.0}
    assert length(t.dup_ms) == 2, "the flooding rule counts them (ADR 0129)"
  end

  test "a replay window with the top bitmap bit set survives SQLite and a restart", %{fake: fake} do
    receive_frame(fake, position_frame(0x56, 1000), 1_000_000)
    receive_frame(fake, position_frame(0x56, 1064), 2_000_000)
    restart_tracker()

    receive_frame(fake, position_frame(0x56, 1000), 3_000_000)
    assert Station.Ingest.stats().duplicates == 1, "seq 1000 sits at bit 63"
    receive_frame(fake, position_frame(0x56, 1001), 4_000_000)
    assert Station.Ingest.stats().accepted == 3
  end

  test "SEENs from other responders: replays are ignored and a new emergency starts clean", %{
    fake: fake
  } do
    receive_frame(fake, position_frame(0x57, 1, state: :sos), 1_000_000)
    {:ok, seen} = Station.Codec.encode_seen(0xF10002, 7, 0x57, 1, 1, 2)
    receive_frame(fake, seen, 1_900_000)
    %{0xF10002 => %{t_ms: t1}} = Tracker.get(0x57).seen_by

    Clock.advance(5_000)
    receive_frame(fake, seen, 6_900_000)
    assert %{0xF10002 => %{t_ms: ^t1}} = Tracker.get(0x57).seen_by

    receive_frame(fake, position_frame(0x57, 2, state: :riding), 10_000_000)
    assert Tracker.get(0x57).seen_by == %{}
  end

  test "this station's own SEENs are not recorded as a third-party responder's", %{fake: fake} do
    receive_frame(fake, position_frame(0x58, 1, state: :sos), 1_000_000)
    {:ok, own} = Station.Codec.encode_seen(Station.Config.station_id(), 500, 0x58, 1, 1, 1)
    receive_frame(fake, own, 1_900_000)

    assert Tracker.get(0x58).seen_by == %{}
    assert Station.Ingest.stats().seen_observed == 1
  end

  test "tag updates and replay rejections are broadcast to the UI", %{fake: fake} do
    Tracker.subscribe()
    receive_frame(fake, position_frame(0x59, 100), 1_000_000)
    assert_received {:tag, %Tag{id: 0x59, received: 1}}

    receive_frame(fake, position_frame(0x59, 1), 2_000_000)
    assert_received {:tag, %Tag{id: 0x59, replay_rejected: 1}}
  end

  test "stored frame rows that cannot be decoded are skipped on restore", %{fake: fake} do
    receive_frame(fake, position_frame(0x5A, 1, lat: 46.15, lon: 9.35), 1_000_000)
    Station.Store.flush()

    for {id, decoded} <- [
          {0x5B, %{"state" => "riding"}},
          {0x5C, %{"raw" => %{"zz_no_such_field" => 1}}}
        ] do
      Station.Repo.insert!(%Station.Schema.FrameRow{
        device_id: id,
        seq: 1,
        type: "beacon",
        received_at: Clock.utc_now(),
        decoded: decoded
      })
    end

    restart_tracker()
    assert Tracker.get(0x5A).frame.state == :riding
    assert Tracker.get(0x5B) == nil
    assert Tracker.get(0x5C) == nil
  end

  test "the no-fix clock: the newest fix, deaf time and a restart (ADR 0129)", %{fake: fake} do
    no_fix = [flags: [fix_valid: false]]
    receive_frame(fake, position_frame(0x53, 1, no_fix), 1_000_000)
    first = Tracker.get(0x53).fix_ms
    assert first == Clock.now_ms(), "starts at the first frame heard"

    Clock.advance(60_000)
    receive_frame(fake, position_frame(0x53, 2), 2_000_000)
    fixed = Tracker.get(0x53).fix_ms
    assert fixed == first + 60_000, "a frame with a fix restarts it"

    Clock.advance(60_000)
    receive_frame(fake, position_frame(0x53, 3, no_fix), 3_000_000)
    assert Tracker.get(0x53).fix_ms == fixed, "a frame without one does not"

    :ok = Tracker.discount_deaf(Clock.now_ms(), 30_000)
    assert Tracker.get(0x53).fix_ms == fixed + 30_000, "deaf time does not count"

    Station.Store.flush()
    :ok = stop_supervised(Station.Tracker)
    start_supervised!(Station.Tracker)
    assert Tracker.get(0x53).fix_ms != nil, "rebuilt from the stored frames"
  end

  test "a tag without frame or track has no position" do
    assert Tag.position(%Tag{}) == nil
    assert Tracker.discount_deaf(0, 0) == :ok
  end
end

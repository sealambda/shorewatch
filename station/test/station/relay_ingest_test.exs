defmodule Station.RelayIngestTest do
  @moduledoc """
  Relayed frames (spec 14.9, ADR 0112): the RELAY is the relayer's frame, the
  inner frame its own sender's, and neither is a link sample of the other.
  """
  use Station.PipelineCase

  import Ecto.Query

  alias Station.Schema.FrameRow

  @x 0x41
  @r 0x42
  @r2 0x43
  @on_water [lat: 46.15, lon: 9.35]

  defp relay(by, seq, inner, opts \\ []) do
    fields = %{
      hops: 1,
      rssi_dbm: Keyword.get(opts, :rssi_dbm, -97),
      snr_db_x4: Keyword.get(opts, :snr_db_x4, -18),
      inner: inner
    }

    {:ok, bytes} = Codec.encode(:relay, by, seq, fields)
    bytes
  end

  defp sos(seq), do: position_frame(@x, seq, [state: :sos] ++ @on_water)

  defp rows(id) do
    Station.Store.flush()

    Station.Repo.all(
      from f in FrameRow, where: f.device_id == ^id, order_by: f.id, select: {f.type, f.via_id}
    )
  end

  test "a relayed SOS drives the tag; the RELAY only the relayer's link", %{fake: fake} do
    receive_frame(fake, relay(@r, 900, sos(7)), 2_000_000, rssi_x10: -1012, snr_x10: 30)

    x = Tracker.get(@x)
    assert x.frame.type == :sos
    assert x.via == %{id: @r, rssi: -97, snr: -4.5}
    assert x.link == [], "a relayed frame is not a sample of the tag's link"
    assert {x.rssi, x.snr} == {nil, nil}
    assert x.last_seen_ms == Clock.now_ms(), "the silence clock restarts"
    assert [%{rule: "sos"}] = Alerts.open_for(@x)

    r = Tracker.get(@r)
    assert r.frame == nil, "a RELAY carries no state, position or battery"
    assert r.window.highest == 900
    assert [%{rssi: -101.2, snr: 3.0}] = r.link
    assert r.last_seen_ms == Clock.now_ms()

    assert rows(@x) == [{"sos", @r}]
    assert rows(@r) == [{"relay", nil}]
  end

  test "the Responder answers a relayed SOS at the RELAY's rx_done + 400 ms", %{fake: fake} do
    receive_frame(fake, relay(@r, 900, sos(7)), 2_000_000)
    assert [tx] = seen_txs(fake)
    assert {tx.seen.target_id, tx.seen.target_seq, tx.seen.level} == {@x, 7, 1}
    assert (tx.tx_at_us - 2_000_000) in 350_000..450_000
  end

  test "a duplicate inner frame is dropped after the RELAY is counted", %{fake: fake} do
    receive_frame(fake, sos(7), 1_000_000)
    receive_frame(fake, relay(@r, 900, sos(7)), 2_000_000)
    receive_frame(fake, relay(@r2, 50, sos(7)), 2_100_000)

    assert length(seen_txs(fake)) == 1, "one SEEN for one frame"
    assert Tracker.get(@x).duplicates == 2
    assert Tracker.get(@x).via == nil, "the direct frame was first"
    assert Tracker.get(@r).window.highest == 900
    assert Tracker.get(@r2).window.highest == 50
    assert Tracker.get(@x).link |> length() == 1, "the relayed copies add no link sample"
    assert rows(@x) == [{"sos", nil}]
  end

  test "both replay windows apply: a replayed RELAY is dropped whole", %{fake: fake} do
    bytes = relay(@r, 900, sos(7))
    receive_frame(fake, bytes, 2_000_000)
    assert {:duplicate, %{type: :relay}} = Station.Ingest.rx_sync(bytes, %{rx_done_us: 3_000_000})
    assert Tracker.get(@r).duplicates == 1
    assert Tracker.get(@x).duplicates == 0, "the inner frame is not even looked at"

    # A new RELAY of an old inner frame counts for the relayer only.
    assert {:relayed, _, {:duplicate, _}} =
             Station.Ingest.rx_sync(relay(@r, 901, sos(7)), %{rx_done_us: 4_000_000})

    assert Tracker.get(@r).window.highest == 901
  end

  test "a later direct frame clears via and is a link sample again", %{fake: fake} do
    receive_frame(fake, relay(@r, 900, sos(7)), 2_000_000)
    receive_frame(fake, sos(8), 7_000_000)
    x = Tracker.get(@x)
    assert x.via == nil
    assert [%{snr: 7.5}] = x.link
  end

  test "a relayed SEEN from another responder is recorded as heard", %{fake: fake} do
    receive_frame(fake, sos(7), 1_000_000)
    {:ok, seen} = Codec.encode_seen(0xF10001, 3, @x, 7, 2, 2)
    receive_frame(fake, relay(@r, 900, seen), 2_000_000)
    assert %{0xF10001 => %{level: 2}} = Tracker.get(@x).seen_by
    # This station's own SEEN coming back is ignored.
    {:ok, own} = Codec.encode_seen(Station.Config.station_id(), 99, @x, 7, 1)
    assert {:relayed, _, {:seen, _}} = Station.Ingest.rx_sync(relay(@r, 901, own), %{})
    refute Map.has_key?(Tracker.get(@x).seen_by, Station.Config.station_id())
  end

  test "the survey export keeps only direct frames", %{fake: fake} do
    spot =
      ~s({"type":"FeatureCollection","features":[
      {"type":"Feature","properties":{"role":"station"},"geometry":{"type":"Point","coordinates":[9.30,46.15]}}]})

    {:ok, _} = Station.Config.put_spot(spot)
    receive_frame(fake, sos(7), 1_000_000)
    receive_frame(fake, relay(@r, 900, sos(8)), 6_000_000)
    Station.Store.flush()
    {:ok, rows} = Station.Survey.rows(all_frames: true, tag: @x)
    assert length(rows) == 1
  end

  test "the drawer row and the card name the relayer", %{fake: fake} do
    receive_frame(fake, relay(@r, 900, sos(7)), 2_000_000)
    row = StationWeb.Present.tag_row(Tracker.get(@x), %{})
    assert row.via.id == @r
    assert StationWeb.Present.fmt_via(row.via) =~ ~r/^via .* · -97\.0 dBm \/ -4\.5 dB$/
  end
end

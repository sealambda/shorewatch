defmodule Station.StoreTest do
  @moduledoc """
  Batched persistence (spec 14.7 "Persistence batching", ADR 0023): `frames`,
  `positions` and replay windows are written in batches off the hot path.
  """
  use Station.DataCase

  import ExUnit.CaptureLog

  alias Station.{ReplayWindow, Store}
  alias Station.Schema.{Device, FrameRow, Position}

  @moduletag :capture_log

  defp frame_row(id, seq) do
    %{
      device_id: id,
      seq: seq,
      type: "beacon",
      received_at: DateTime.utc_now(),
      rssi: -90.0,
      snr: 7.5,
      decoded: %{"state" => "riding"},
      receiver_id: 0xF00001
    }
  end

  defp position_row(id) do
    %{
      device_id: id,
      ts: DateTime.utc_now(),
      lat: 46.15,
      lon: 9.35,
      speed: 1.0,
      course: 0.0,
      state: "riding"
    }
  end

  defp eventually(fun), do: Station.PipelineCase.eventually(fun)

  test "buffered rows are written on the flush interval, without an explicit flush" do
    start_supervised!({Store, flush_ms: 20})
    Store.frame(frame_row(0x10, 1))
    Store.position(position_row(0x10))
    Store.window(0x10, "tag", 1, 0)

    assert eventually(fn ->
             Repo.aggregate(FrameRow, :count) == 1 and Repo.aggregate(Position, :count) == 1 and
               Repo.get(Device, 0x10) != nil
           end)
  end

  test "within a batch the latest replay window of a device wins, and updates replace it" do
    start_supervised!(Store)
    Store.window(0x11, "tag", 10, 1)
    Store.window(0x11, "tag", 12, 5)
    :ok = Store.flush()
    assert %Device{kind: "tag", last_seq: 12, seq_bitmap: 5} = Repo.get(Device, 0x11)

    top_bit = Bitwise.bsl(1, 63)
    Store.window(0x11, "tag", 76, top_bit)
    :ok = Store.flush()
    d = Repo.get(Device, 0x11)
    assert d.last_seq == 76
    assert ReplayWindow.to_unsigned(d.seq_bitmap) == top_bit
  end

  test "an orderly shutdown flushes what is still buffered" do
    start_supervised!(Store)
    Store.frame(frame_row(0x12, 1))
    Store.window(0x12, "tag", 1, 0)
    :ok = stop_supervised(Store)

    assert Repo.aggregate(FrameRow, :count) == 1
    assert %Device{last_seq: 1} = Repo.get(Device, 0x12)
  end

  test "a failed flush keeps the replay windows for the next one" do
    start_supervised!(Store)
    Store.frame(%{frame_row(0x13, 1) | device_id: nil})
    Store.window(0x13, "tag", 7, 3)

    assert capture_log(fn -> :ok = Store.flush() end) =~ "store flush failed"
    assert Repo.get(Device, 0x13) == nil

    :ok = Store.flush()
    assert %Device{last_seq: 7, seq_bitmap: 3} = Repo.get(Device, 0x13)
  end
end

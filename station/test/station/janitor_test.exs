defmodule Station.JanitorTest do
  @moduledoc "Retention (spec 14.5): `frames` are kept 7 days."
  use Station.DataCase

  alias Station.Janitor
  alias Station.Schema.FrameRow

  @moduletag :capture_log

  defp frame_aged(days) do
    Repo.insert!(%FrameRow{
      device_id: 0x10,
      seq: System.unique_integer([:positive]),
      type: "beacon",
      received_at: DateTime.add(DateTime.utc_now(), -round(days * 86_400), :second)
    })
  end

  defp frame_ids, do: Repo.all(from f in FrameRow, select: f.id) |> Enum.sort()

  setup do
    start_supervised!(Janitor)
    :ok
  end

  test "frames older than 7 days are purged, younger ones kept" do
    old = frame_aged(7.5)
    keep = [frame_aged(6.5), frame_aged(0)]

    assert {1, _positions} = Janitor.purge_now()
    assert frame_ids() == Enum.sort(Enum.map(keep, & &1.id))
    refute Repo.get(FrameRow, old.id)
  end

  test "the retention period is a parameter" do
    cfg = Application.get_env(:station, Janitor)
    on_exit(fn -> Application.put_env(:station, Janitor, cfg) end)
    Application.put_env(:station, Janitor, Keyword.put(cfg, :frames_retention_days, 1))

    frame_aged(2)
    keep = frame_aged(0.5)
    assert {1, _} = Janitor.purge_now()
    assert frame_ids() == [keep.id]
  end

  test "a purge deletes in chunks until none is left (ADR 0075 #8)" do
    cfg = Application.get_env(:station, Janitor)
    on_exit(fn -> Application.put_env(:station, Janitor, cfg) end)
    Application.put_env(:station, Janitor, Keyword.put(cfg, :delete_chunk, 2))

    for _ <- 1..5, do: frame_aged(8)
    keep = frame_aged(0)
    assert {5, _} = Janitor.purge_now()
    assert frame_ids() == [keep.id]
  end

  test "the periodic purge runs and keeps running" do
    frame_aged(8)
    janitor = Process.whereis(Janitor)
    send(janitor, :purge)
    :sys.get_state(janitor)

    assert frame_ids() == []
    assert Process.alive?(janitor)
  end
end

defmodule Station.Store do
  @moduledoc """
  Batched SQLite writer for the high-rate tables (`frames`, `positions`,
  device replay windows) and for events logged off the SEEN path
  (`Station.Events.log_async/2`, ADR 0070). Rows are buffered and flushed
  every `flush_ms` so 30+ tags at 20× twin speed don't serialise on SQLite.
  """
  use GenServer
  require Logger

  alias Station.Repo
  alias Station.Schema.{Device, Event, FrameRow, Position}

  @flush_ms 500

  def start_link(opts \\ []), do: GenServer.start_link(__MODULE__, opts, name: __MODULE__)

  def frame(row), do: GenServer.cast(__MODULE__, {:frame, row})
  def position(row), do: GenServer.cast(__MODULE__, {:position, row})

  @doc "Queues an event row; it is inserted, then broadcast, with the next batch."
  def event(%Event{} = ev), do: GenServer.cast(__MODULE__, {:event, ev})

  @doc "Records a device's replay window (latest value wins within a batch)."
  def window(id, kind, highest, bitmap),
    do: GenServer.cast(__MODULE__, {:window, id, kind, highest, bitmap})

  @doc "Flushes synchronously (tests, shutdown)."
  def flush, do: GenServer.call(__MODULE__, :flush)

  @impl true
  def init(opts) do
    Process.flag(:trap_exit, true)
    interval = Keyword.get(opts, :flush_ms, @flush_ms)
    schedule(interval)
    {:ok, %{frames: [], positions: [], events: [], windows: %{}, interval: interval}}
  end

  @impl true
  def handle_cast({:frame, row}, s), do: {:noreply, %{s | frames: [row | s.frames]}}
  def handle_cast({:position, row}, s), do: {:noreply, %{s | positions: [row | s.positions]}}
  def handle_cast({:event, ev}, s), do: {:noreply, %{s | events: [ev | s.events]}}

  def handle_cast({:window, id, kind, h, b}, s),
    do: {:noreply, %{s | windows: Map.put(s.windows, id, {kind, h, b})}}

  @impl true
  def handle_call(:flush, _from, s), do: {:reply, :ok, do_flush(s)}

  @impl true
  def handle_info(:flush, s) do
    schedule(s.interval)
    {:noreply, do_flush(s)}
  end

  @impl true
  def terminate(_reason, s), do: do_flush(s)

  defp schedule(ms), do: Process.send_after(self(), :flush, ms)

  defp do_flush(%{frames: [], positions: [], events: [], windows: w} = s) when map_size(w) == 0,
    do: s

  defp do_flush(s) do
    now = DateTime.utc_now()

    try do
      Repo.transaction(fn ->
        s.frames
        |> Enum.reverse()
        |> Enum.chunk_every(200)
        |> Enum.each(&Repo.insert_all(FrameRow, &1))

        s.positions
        |> Enum.reverse()
        |> Enum.chunk_every(200)
        |> Enum.each(&Repo.insert_all(Position, &1))

        s.events
        |> Enum.reverse()
        |> Enum.map(&Map.take(&1, [:id, :ts, :kind, :payload, :synced_at]))
        |> Enum.chunk_every(200)
        |> Enum.each(&Repo.insert_all(Event, &1))

        devices =
          for {id, {kind, h, b}} <- s.windows do
            %{
              id: id,
              kind: kind,
              last_seq: h,
              seq_bitmap: Station.ReplayWindow.to_signed(b),
              inserted_at: now,
              updated_at: now
            }
          end

        if devices != [] do
          Repo.insert_all(Device, devices,
            on_conflict: {:replace, [:last_seq, :seq_bitmap, :updated_at]},
            conflict_target: :id
          )
        end
      end)

      Station.Storage.ok()
      s.events |> Enum.reverse() |> Enum.each(&Station.Events.broadcast/1)
      %{s | frames: [], positions: [], events: [], windows: %{}}
    rescue
      e ->
        # Keep the replay windows for the next flush (latest value wins, so the
        # map stays small); drop the bulk rows so memory stays bounded. Storage
        # down raises `storage_down` (ADR 0077).
        Logger.error("store flush failed, batch dropped: #{Exception.message(e)}")
        Station.Storage.failed(Exception.message(e))
        %{s | frames: [], positions: [], events: []}
    end
  end
end

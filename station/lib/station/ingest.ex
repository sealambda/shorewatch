defmodule Station.Ingest do
  @moduledoc """
  The receive pipeline (spec 3 data flow): modem RX → codec → tracker →
  responder (fast path) → rules → alerts. Counts foreign and corrupt frames.
  """
  use GenServer

  alias Station.{Codec, Config, Frame, Responder, Rules, Tracker}

  def start_link(opts \\ []), do: GenServer.start_link(__MODULE__, opts, name: __MODULE__)

  @doc "Hands a raw received LoRa frame to the pipeline."
  def rx(frame, meta), do: GenServer.cast(__MODULE__, {:rx, frame, meta})

  def stats, do: GenServer.call(__MODULE__, :stats)

  @doc "Synchronous variant (tests): returns the outcome."
  def rx_sync(frame, meta), do: GenServer.call(__MODULE__, {:rx_sync, frame, meta})

  @impl true
  def init(_),
    do: {:ok, %{accepted: 0, duplicates: 0, errors: %{}, rejected: %{}, seen_observed: 0}}

  @impl true
  def handle_cast({:rx, frame, meta}, s), do: {:noreply, elem(process(frame, meta, s), 1)}

  @impl true
  def handle_call({:rx_sync, frame, meta}, _from, s) do
    {outcome, s} = process(frame, meta, s)
    {:reply, outcome, s}
  end

  def handle_call(:stats, _from, s), do: {:reply, s, s}

  defp process(bytes, meta, s) do
    case Codec.decode(bytes) do
      {:ok, %Frame{type: :seen} = f} ->
        if f.src_id != Config.station_id(), do: Tracker.record_seen(f, meta)
        {{:seen, f}, %{s | seen_observed: s.seen_observed + 1}}

      {:ok, f} ->
        case Tracker.ingest(f, meta) do
          {:accepted, tag} ->
            Responder.on_frame(f, Map.put(meta, :episode, tag.episode))
            Rules.on_frame(f.src_id)
            {{:accepted, f}, %{s | accepted: s.accepted + 1}}

          {:duplicate, _} ->
            {{:duplicate, f}, %{s | duplicates: s.duplicates + 1}}

          {:rejected, reason} ->
            {{:rejected, reason}, %{s | rejected: Map.update(s.rejected, reason, 1, &(&1 + 1))}}
        end

      {:error, reason} ->
        # Foreign key, other networks on the sub-band, or corruption (spec 6.4).
        {{:error, reason}, %{s | errors: Map.update(s.errors, reason, 1, &(&1 + 1))}}
    end
  end
end

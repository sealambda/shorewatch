defmodule Station.Ingest do
  @moduledoc """
  The receive pipeline (spec 3 data flow): modem RX → codec → tracker →
  responder (fast path) → rules → alerts. Unwraps RELAYs (spec 14.9), logs
  other stations' SHOREs, and counts foreign and corrupt frames.
  """
  use GenServer

  alias Station.{Codec, Config, Events, Frame, Responder, Rules, Tracker}

  def start_link(opts \\ []), do: GenServer.start_link(__MODULE__, opts, name: __MODULE__)

  @doc "Hands a raw received LoRa frame to the pipeline."
  def rx(frame, meta), do: GenServer.cast(__MODULE__, {:rx, frame, meta})

  def stats, do: GenServer.call(__MODULE__, :stats)

  @doc "Synchronous variant (tests): returns the outcome."
  def rx_sync(frame, meta), do: GenServer.call(__MODULE__, {:rx_sync, frame, meta})

  @impl true
  def init(_),
    do:
      {:ok,
       %{
         accepted: 0,
         duplicates: 0,
         errors: %{},
         rejected: %{},
         seen_observed: 0,
         relayed: 0,
         neighbours: 0
       }}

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
      {:ok, %Frame{type: :relay} = r} ->
        relay(r, meta, s)

      {:ok, %Frame{type: :shore} = f} ->
        shore(f, meta, s)

      {:ok, f} ->
        frame(f, meta, s)

      {:error, reason} ->
        # Foreign key, other networks on the sub-band, or corruption (spec 6.4).
        {{:error, reason}, %{s | errors: Map.update(s.errors, reason, 1, &(&1 + 1))}}
    end
  end

  defp frame(%Frame{type: :seen} = f, meta, s) do
    if f.src_id != Config.station_id(), do: Tracker.record_seen(f, meta)
    {{:seen, f}, %{s | seen_observed: s.seen_observed + 1}}
  end

  defp frame(f, meta, s) do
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
  end

  # A RELAY carries two frames (spec 14.9): the RELAY is the relayer's, the
  # inner frame its own sender's, handled as if heard directly but with the
  # relayer's RSSI and SNR (6.7). A duplicate inner frame is dropped after the
  # RELAY has been counted. The Responder answers at the RELAY's `rx_done`.
  defp relay(r, meta, s) do
    case Tracker.ingest_relay(r, meta) do
      {:accepted, _} ->
        via = %{id: r.src_id, rssi: r.rssi_dbm * 1.0, snr: r.snr_db}

        {outcome, s} =
          frame(r.inner, Map.merge(meta, %{via: via, rssi: via.rssi, snr: via.snr}), s)

        {{:relayed, r, outcome}, %{s | relayed: s.relayed + 1}}

      {:duplicate, _} ->
        {{:duplicate, r}, %{s | duplicates: s.duplicates + 1}}

      {:rejected, reason} ->
        {{:rejected, reason}, %{s | rejected: Map.update(s.rejected, reason, 1, &(&1 + 1))}}
    end
  end

  # Another shore station's SHORE (6.8, ADR 0113): a neighbour heard, a hint
  # for a second station's coverage, and nothing else. Only station IDs send it.
  defp shore(f, meta, s) do
    if f.src_id in 0xF00000..0xF0FFFF and f.src_id != Config.station_id() do
      Events.log_async(:neighbour_heard, %{
        station_id: f.src_id,
        seq: f.seq,
        tx_power_dbm: f.tx_power_dbm,
        period_s: f.period_s,
        rssi: meta[:rssi],
        snr: meta[:snr]
      })

      {{:shore, f}, %{s | neighbours: s.neighbours + 1}}
    else
      {{:rejected, :not_a_station},
       %{s | rejected: Map.update(s.rejected, :not_a_station, 1, &(&1 + 1))}}
    end
  end
end

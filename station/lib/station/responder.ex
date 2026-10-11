defmodule Station.Responder do
  @moduledoc """
  Builds and schedules SEEN frames (spec 6.3, 7.6, 14.3).

  * Every SOS or ALERT frame is answered automatically with SEEN level 1.
  * After the operator presses Responding the answer becomes level 2, after
    Resolved level 3. The tag only listens in the RX window after its own
    transmission, so a level is delivered by answering the tag's next frame.
  * An operator's level belongs to the emergency episode it was set in
    (`Station.Tracker`, ADR 0071). A frame from a new episode, for example an
    SOS after a resolved ALERT whose next beacon was lost, is answered from
    level 1: a Resolved never cancels an emergency it was not given for.
  * SEEN is scheduled on the modem clock at `rx_done_us + 400 ms ± 50 ms`
    (shore slot), independent of the rule clock.
  * The station's `src_id` comes from config (0xF00000–0xF0FFFF). Its sequence
    counter follows spec 6.5: `seq_reserved` is persisted in the `config`
    table (+1024) at start-up, and topped up right after a transmission once
    fewer than `seq_low_water` numbers are left.
  * No SQLite write sits between a received frame and its SEEN request
    (ADR 0070): the reservation is written ahead of need and the `seen_tx`
    event goes to `Station.Store`'s next batch.
  """
  use GenServer
  require Logger

  alias Station.{Codec, Config, Events, Frame, Radio, Tracker}

  @seq_key "responder_seq_reserved"
  @seq_limit 0x1000000

  def start_link(opts \\ []), do: GenServer.start_link(__MODULE__, opts, name: __MODULE__)

  @doc "Called for every accepted position frame (fast path)."
  def on_frame(%Frame{} = frame, meta), do: GenServer.cast(__MODULE__, {:frame, frame, meta})

  @doc """
  Sets the SEEN level to answer this device with (2 = responding, 3 =
  resolved), for its current emergency episode.
  """
  def set_level(device_id, level), do: GenServer.cast(__MODULE__, {:level, device_id, level})

  def level(device_id), do: GenServer.call(__MODULE__, {:get_level, device_id})

  def status, do: GenServer.call(__MODULE__, :status)

  defp cfg, do: Application.get_env(:station, __MODULE__, [])

  @impl true
  def init(_opts) do
    station_id = Config.station_id()

    unless station_id in 0xF00000..0xF0FFFF do
      Logger.error("station_id #{inspect(station_id)} is outside 0xF00000–0xF0FFFF")
    end

    reserved = Config.get(@seq_key, 0)

    # The first block is reserved now, not at the first SEEN, so that SEEN
    # never waits for SQLite (spec 6.5, ADR 0070).
    {:ok,
     reserve(%{
       station_id: station_id,
       seq: reserved,
       reserved: reserved,
       levels: %{},
       # The Tracker outlives a crash of this process (rest_for_one), so its
       # episodes are current: `Alerts.init` re-applies Responding under them
       # (ADR 0075 #1).
       episodes: Map.new(Tracker.all(), &{&1.id, &1.episode}),
       sent: 0,
       rejected: %{},
       exhausted: false
     })}
  end

  @impl true
  def handle_cast({:frame, frame, meta}, s) do
    id = frame.src_id

    if Frame.emergency?(frame) do
      episode = Map.get(meta, :episode, Map.get(s.episodes, id, 0))
      s = %{s | episodes: Map.put(s.episodes, id, episode)}
      level = current_level(s, id)

      if acknowledged?(frame, level) do
        {:noreply, s}
      else
        {:noreply, send_seen(s, frame, level, meta)}
      end
    else
      # The tag left its emergency: forget any operator level.
      {:noreply, %{s | levels: Map.delete(s.levels, id)}}
    end
  end

  def handle_cast({:level, id, level}, s),
    do: {:noreply, %{s | levels: Map.put(s.levels, id, {Map.get(s.episodes, id, 0), level})}}

  @impl true
  def handle_call({:get_level, id}, _from, s), do: {:reply, current_level(s, id), s}

  def handle_call(:status, _from, s) do
    levels = Map.new(s.levels, fn {id, {_episode, level}} -> {id, level} end)
    status = Map.take(s, [:station_id, :seq, :reserved, :sent, :rejected, :exhausted])
    {:reply, Map.put(status, :levels, levels), s}
  end

  # The operator's level if it was set in this device's current episode, else 1.
  defp current_level(s, id) do
    episode = Map.get(s.episodes, id, 0)

    case Map.get(s.levels, id) do
      {^episode, level} -> level
      _ -> 1
    end
  end

  @impl true
  def handle_info({:radio_tx, :done, _info}, s), do: {:noreply, s}

  def handle_info({:radio_tx, {:rejected, reason}, info}, s) do
    Logger.warning("SEEN rejected by modem: #{reason} #{inspect(info)}")
    # Off the SEEN path like `seen_tx`: never wait on SQLite (ADR 0075 #8).
    Events.log_async(:seen_rejected, Map.put(info, :reason, reason))
    {:noreply, %{s | rejected: Map.update(s.rejected, reason, 1, &(&1 + 1))}}
  end

  # Answer only until the tag's own flags acknowledge the level (spec 14.3,
  # ADR 0009): level 1 until `seen_received`, level 2 until
  # `responder_coming`; level 3 until the tag leaves SOS/ALERT, which ends the
  # emergency frames anyway. `until_acknowledged: false` restores "every frame".
  defp acknowledged?(frame, level) do
    Keyword.get(cfg(), :until_acknowledged, true) and
      case level do
        1 -> frame.flags.seen_received
        2 -> frame.flags.responder_coming
        _ -> false
      end
  end

  defp send_seen(%{exhausted: true} = s, _frame, _level, _meta), do: s

  defp send_seen(s, frame, level, meta) do
    if s.seq >= @seq_limit do
      Logger.error("responder sequence space exhausted; re-provision the station ID (spec 6.5)")
      Events.log(:seq_exhausted, %{station_id: s.station_id})
      %{s | exhausted: true}
    else
      s = reserve(s)
      {:ok, bytes} = Codec.encode_seen(s.station_id, s.seq, frame.src_id, frame.seq, level, 1)
      tx_at = tx_at_us(meta.rx_done_us)

      info = %{
        target_id: frame.src_id,
        target_seq: frame.seq,
        level: level,
        seq: s.seq,
        tx_at_us: tx_at
      }

      Radio.transmit(bytes, tx_at, info)
      Tracker.note_seen_sent(frame.src_id, level)
      Events.log_async(:seen_tx, info)
      top_up(%{s | seq: s.seq + 1, sent: s.sent + 1})
    end
  end

  @doc "Shore slot: rx_done + 400 ms ± 50 ms (spec 7.6)."
  def tx_at_us(rx_done_us) do
    slot = Keyword.get(cfg(), :shore_slot_ms, 400)
    j = Keyword.get(cfg(), :slot_jitter_ms, 50)
    jitter_us = :rand.uniform(2 * j * 1000 + 1) - 1 - j * 1000
    rx_done_us + slot * 1000 + jitter_us
  end

  # Fallback: a block is written before its first number is used. With the
  # start-up reservation and `top_up/1` it only runs at start-up.
  defp reserve(%{seq: seq, reserved: reserved} = s) when seq < reserved, do: s

  defp reserve(s) do
    step = Keyword.get(cfg(), :seq_reserve_step, 1024)
    reserved = min(s.seq + step, @seq_limit)
    :ok = Config.put(@seq_key, reserved)
    %{s | reserved: reserved}
  end

  # After a SEEN has gone to the radio, extend the reservation while some of it
  # is left, so the write follows a SEEN instead of preceding one (ADR 0070).
  defp top_up(%{seq: seq, reserved: reserved} = s) do
    low = Keyword.get(cfg(), :seq_low_water, 64)

    if reserved - seq < low and reserved < @seq_limit do
      step = Keyword.get(cfg(), :seq_reserve_step, 1024)
      reserved = min(reserved + step, @seq_limit)
      :ok = Config.put(@seq_key, reserved)
      %{s | reserved: reserved}
    else
      s
    end
  end
end

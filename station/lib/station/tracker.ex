defmodule Station.Tracker do
  @moduledoc """
  Live per-tag state (spec 14.1) in a public ETS table: last frame, a
  30-minute track ring buffer, link statistics (RSSI, SNR, delivery ratio
  from seq gaps) and the replay window (spec 6.5), which survives restarts
  through `devices.last_seq` / `devices.seq_bitmap`.

  Writes go through this GenServer; reads (`get/1`, `all/0`) hit ETS directly.
  """
  use GenServer
  import Ecto.Query

  alias Station.{Clock, Frame, ReplayWindow, Store}

  @table :station_tags

  defmodule Tag do
    @moduledoc "Snapshot of one sender."
    defstruct id: nil,
              kind: "tag",
              frame: nil,
              last_seen_ms: nil,
              last_seen_at: nil,
              rssi: nil,
              snr: nil,
              track: [],
              window: %Station.ReplayWindow{},
              first_seq: nil,
              received: 0,
              duplicates: 0,
              gaps: 0,
              seen_by: %{},
              seen_sent: nil

    def delivery_ratio(%__MODULE__{window: w, first_seq: f}),
      do: Station.ReplayWindow.recent_delivery(w, f)

    def position(%__MODULE__{frame: %{lat: lat, lon: lon}}), do: {lat, lon}
    def position(%__MODULE__{track: [%{lat: lat, lon: lon} | _]}), do: {lat, lon}
    def position(_), do: nil
  end

  def start_link(opts \\ []), do: GenServer.start_link(__MODULE__, opts, name: __MODULE__)

  @doc """
  Ingests a verified position frame. Returns `{:accepted, tag}`,
  `{:duplicate, tag}` or `{:rejected, reason}` (too old / too far ahead).
  """
  def ingest(%Frame{} = frame, meta), do: GenServer.call(__MODULE__, {:ingest, frame, meta})

  @doc "Records a SEEN from another responder (e.g. a RIB) aimed at a tag."
  def record_seen(%Frame{type: :seen} = frame, meta),
    do: GenServer.call(__MODULE__, {:seen, frame, meta})

  @doc "Notes that this station sent SEEN `level` to `id`."
  def note_seen_sent(id, level), do: GenServer.cast(__MODULE__, {:seen_sent, id, level})

  def get(id) do
    case :ets.lookup(@table, id) do
      [{^id, tag}] -> tag
      [] -> nil
    end
  end

  def all do
    :ets.tab2list(@table) |> Enum.map(&elem(&1, 1)) |> Enum.filter(&(&1.kind == "tag"))
  end

  @doc "Clears live state (tests)."
  def reset, do: GenServer.call(__MODULE__, :reset)

  def subscribe, do: Phoenix.PubSub.subscribe(Station.PubSub, "tags")

  # ---------------------------------------------------------------- server

  @impl true
  def init(_opts) do
    :ets.new(@table, [:named_table, :set, :protected, read_concurrency: true])
    load_windows()
    {:ok, %{}}
  end

  defp load_windows do
    rows =
      Station.Repo.all(
        from d in Station.Schema.Device,
          where: not is_nil(d.last_seq),
          select: {d.id, d.kind, d.last_seq, d.seq_bitmap}
      )

    for {id, kind, h, b} <- rows do
      w = ReplayWindow.from_parts(h, ReplayWindow.to_unsigned(b))
      :ets.insert(@table, {id, %Tag{id: id, kind: kind, window: w, first_seq: h}})
    end
  rescue
    _ -> :ok
  end

  @impl true
  def handle_call({:ingest, frame, meta}, _from, state) do
    id = frame.src_id
    tag = get(id) || %Tag{id: id, kind: Station.Roster.kind_for_id(id)}

    case ReplayWindow.accept(tag.window, frame.seq) do
      {{:accept, gap}, window} ->
        now_ms = Map.get(meta, :host_ms, Clock.now_ms())
        tag = accept(tag, frame, meta, window, gap, now_ms)
        :ets.insert(@table, {id, tag})
        persist(tag, frame, meta)
        Phoenix.PubSub.broadcast(Station.PubSub, "tags", {:tag, tag})
        {:reply, {:accepted, tag}, state}

      {:duplicate, _} ->
        # Drop, but keep the better RSSI (spec 6.5).
        tag = %{tag | duplicates: tag.duplicates + 1, rssi: max_rssi(tag.rssi, meta[:rssi])}
        :ets.insert(@table, {id, tag})
        {:reply, {:duplicate, tag}, state}

      {reason, _} ->
        {:reply, {:rejected, reason}, state}
    end
  end

  def handle_call({:seen, frame, meta}, _from, state) do
    sender =
      get(frame.src_id) || %Tag{id: frame.src_id, kind: Station.Roster.kind_for_id(frame.src_id)}

    case ReplayWindow.accept(sender.window, frame.seq) do
      {{:accept, _}, window} ->
        :ets.insert(
          @table,
          {frame.src_id, %{sender | window: window, last_seen_ms: Clock.now_ms()}}
        )

        Store.window(frame.src_id, sender.kind, window.highest, window.bitmap)

        if target = get(frame.target_id) do
          entry = %{
            level: frame.level,
            kind: frame.responder_kind,
            t_ms: Clock.now_ms(),
            rssi: meta[:rssi]
          }

          target = %{target | seen_by: Map.put(target.seen_by, frame.src_id, entry)}
          :ets.insert(@table, {target.id, target})
          Phoenix.PubSub.broadcast(Station.PubSub, "tags", {:tag, target})
        end

        {:reply, :accepted, state}

      {verdict, _} ->
        {:reply, verdict, state}
    end
  end

  def handle_call(:reset, _from, state) do
    :ets.delete_all_objects(@table)
    {:reply, :ok, state}
  end

  @impl true
  def handle_cast({:seen_sent, id, level}, state) do
    if tag = get(id) do
      :ets.insert(@table, {id, %{tag | seen_sent: %{level: level, t_ms: Clock.now_ms()}}})
    end

    {:noreply, state}
  end

  defp accept(tag, frame, meta, window, gap, now_ms) do
    window_ms = Application.get_env(:station, __MODULE__, [])[:track_window_s] * 1000

    point = %{
      t_ms: now_ms,
      lat: frame.lat,
      lon: frame.lon,
      speed_mps: frame.speed_mps,
      course_deg: frame.course_deg,
      state: frame.state,
      fix_valid: frame.flags.fix_valid
    }

    track = [point | Enum.take_while(tag.track, &(now_ms - &1.t_ms <= window_ms))]

    %{
      tag
      | frame: frame,
        last_seen_ms: now_ms,
        last_seen_at: meta[:received_at] || DateTime.utc_now(),
        rssi: meta[:rssi],
        snr: meta[:snr],
        track: track,
        window: window,
        first_seq: tag.first_seq || frame.seq,
        received: tag.received + 1,
        gaps: tag.gaps + gap,
        # A new emergency starts with a clean slate of third-party SEENs.
        seen_by: if(Frame.emergency?(frame), do: tag.seen_by, else: %{})
    }
  end

  defp persist(tag, frame, meta) do
    ts = meta[:received_at] || DateTime.utc_now()

    Store.frame(%{
      device_id: frame.src_id,
      seq: frame.seq,
      type: Atom.to_string(frame.type),
      received_at: ts,
      rssi: meta[:rssi],
      snr: meta[:snr],
      decoded: decoded_json(frame),
      receiver_id: meta[:receiver_id]
    })

    Store.position(%{
      device_id: frame.src_id,
      ts: ts,
      lat: frame.lat,
      lon: frame.lon,
      speed: frame.speed_mps,
      course: frame.course_deg,
      state: Atom.to_string(frame.state)
    })

    Store.window(tag.id, tag.kind, tag.window.highest, tag.window.bitmap)
  end

  defp decoded_json(frame) do
    frame
    |> Map.from_struct()
    |> Map.drop([:fields])
    |> Map.put(:raw, frame.fields)
    |> Map.new(fn
      {k, v} when is_atom(v) and v not in [nil, true, false] -> {k, Atom.to_string(v)}
      kv -> kv
    end)
  end

  defp max_rssi(nil, b), do: b
  defp max_rssi(a, nil), do: a
  defp max_rssi(a, b), do: max(a, b)
end

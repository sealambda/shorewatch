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
  require Logger

  alias Station.{Clock, Frame, ReplayWindow, Store}
  alias Station.Rules.Engine

  @table :station_tags

  # Duplicate times kept per tag: more than any `flood_duplicates` the
  # flooding rule would use (ADR 0129).
  @dup_kept 64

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
              seen_sent: nil,
              replay_rejected: 0,
              # When the newest duplicates arrived, newest first, at most
              # @dup_kept (ADR 0129): the flooding rule counts them.
              dup_ms: [],
              # Rule time of the newest frame with `fix_valid`, or of the first
              # frame heard since the last one; moved forward over deaf time
              # like `last_seen_ms`. The no-fix rule reads it (ADR 0129).
              fix_ms: nil,
              # `{percent, low_battery}` of the newest frame whose battery was
              # known (ADR 0090): an unknown reading (255) never replaces it.
              last_battery: nil,
              # The last `link_window_s` of `%{t_ms, snr, rssi, missed}`, newest
              # first, from every accepted frame, with or without a position
              # (ADR 0091). `missed` is the seq gap before it (ADR 0092).
              link: [],
              # Emergency episode counter (ADR 0071): see `next_episode/3`.
              episode: 0,
              # Another device ended an emergency episode with SEEN level 3
              # (ADR 0122): see `remote_resolution/3`.
              remote_resolution: false,
              # The newest frame came inside a RELAY (spec 14.9): `%{id,
              # rssi, snr}` of the relayer and how it heard the tag; nil
              # once a direct frame arrives.
              via: nil,
              # When the current state started, UTC (spec 14.7 "Time in
              # state", ADR 0136): see `state_since/5`.
              state_since: nil,
              # The start came from a saturated `state_age`: only a bound.
              state_since_capped: false

    def delivery_ratio(%__MODULE__{window: w, first_seq: f}),
      do: Station.ReplayWindow.recent_delivery(w, f)

    @doc """
    Best known position: the last frame's, or for a frame without a position
    (no fix since boot, spec 6.2) the newest track point; nil if none.
    """
    def position(%__MODULE__{frame: %Station.Frame{lat: lat, lon: lon} = f} = tag) do
      if Station.Frame.position?(f), do: {lat, lon}, else: track_position(tag)
    end

    def position(tag), do: track_position(tag)

    defp track_position(%__MODULE__{track: [%{lat: lat, lon: lon} | _]}), do: {lat, lon}
    defp track_position(_), do: nil
  end

  def start_link(opts \\ []), do: GenServer.start_link(__MODULE__, opts, name: __MODULE__)

  @doc """
  Ingests a verified position frame. Returns `{:accepted, tag}`,
  `{:duplicate, tag}` or `{:rejected, reason}` (too old / too far ahead).
  """
  def ingest(%Frame{} = frame, meta), do: GenServer.call(__MODULE__, {:ingest, frame, meta})

  @doc """
  Ingests a RELAY as its relayer's frame (spec 14.9): replay window, last
  seen, link statistics and seq gaps, never state, position or battery.
  The inner frame goes through `ingest/2` with `meta.via` set.
  """
  def ingest_relay(%Frame{type: :relay} = relay, meta),
    do: GenServer.call(__MODULE__, {:relay, relay, meta})

  @doc "Records a SEEN from another responder (e.g. a RIB) aimed at a tag."
  def record_seen(%Frame{type: :seen} = frame, meta),
    do: GenServer.call(__MODULE__, {:seen, frame, meta})

  @doc "Notes that this station sent SEEN `level` to `id`."
  def note_seen_sent(id, level), do: GenServer.cast(__MODULE__, {:seen_sent, id, level})

  @doc """
  Records the deaf period `Station.Rules` has started (`%{since: rule_ms,
  reason: atom}`). It lives here, with the silence clocks it pauses, so a
  restart of `Station.Rules` alone resumes it instead of counting the outage
  so far as silence. A restart of the Tracker rebuilds the clocks without the
  down time (ADR 0024) and starts with none.
  """
  def deaf_started(deaf), do: GenServer.call(__MODULE__, {:deaf_started, deaf})

  @doc "The deaf period recorded by `deaf_started/1`, or nil."
  def deaf_period, do: GenServer.call(__MODULE__, :deaf_period)

  @doc """
  Deaf time (ADR 0025): the station could not hear from `since_ms` for
  `deaf_ms` of rule time. Every tag last heard at or before `since_ms` has its
  silence clock moved forward by `deaf_ms`, so the outage does not count
  towards lost contact. Ends the recorded deaf period.
  """
  def discount_deaf(since_ms, deaf_ms),
    do: GenServer.call(__MODULE__, {:discount_deaf, since_ms, deaf_ms})

  @doc """
  Forgets a device's replay window (spec 6.5), in memory and in `devices`:
  the recovery path after a tag is re-keyed or its sequence rewinds (ADR 0033).
  """
  def reset_window(id), do: GenServer.call(__MODULE__, {:reset_window, id})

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

  defp broadcast(tag) do
    _ = Phoenix.PubSub.broadcast(Station.PubSub, "tags", {:tag, tag})
    :ok
  end

  # ---------------------------------------------------------------- server

  @impl true
  def init(_opts) do
    @table = :ets.new(@table, [:named_table, :set, :protected, read_concurrency: true])
    # Store outlives a Tracker crash (rest_for_one) and may still hold window
    # updates newer than SQLite: write them before reading the windows back.
    if Process.whereis(Store), do: Store.flush()
    load_windows()
    restore_frames()
    {:ok, %{deaf: nil}}
  end

  # Restart recovery (ADR 0024): rebuild the last frame and track of every tag
  # heard within the track window before the station went deaf. Stored
  # wall-clock times map onto the rule clock as if the station had never been
  # down: only listening time counts as silence. Older tags stay without a
  # frame, so they keep any open alert but raise nothing new.
  # One default for both readers (ADR 0075).
  defp track_window_s, do: Application.get_env(:station, __MODULE__, [])[:track_window_s] || 1800

  defp restore_frames do
    window_s = track_window_s()

    if deaf_since = deaf_since() do
      cutoff = DateTime.add(deaf_since, -window_s, :second)
      now_ms = Clock.now_ms()
      scale = Clock.time_scale()

      to_rule_ms = fn ts ->
        now_ms - round(DateTime.diff(deaf_since, ts, :millisecond) * scale)
      end

      Station.Repo.all(
        from f in Station.Schema.FrameRow,
          where: f.type in ["beacon", "sos"] and f.received_at >= ^cutoff,
          order_by: [asc: f.received_at, asc: f.id]
      )
      |> Enum.group_by(& &1.device_id)
      |> Enum.each(fn {id, rows} -> restore_tag(id, rows, to_rule_ms) end)
    end

    :ok
  rescue
    e -> Logger.error("tracker restore failed: #{Exception.message(e)}")
  catch
    :exit, reason -> Logger.error("tracker restore failed: #{inspect(reason)}")
  end

  defp restore_tag(id, rows, to_rule_ms) do
    frames =
      for row <- rows, frame = row_to_frame(row), frame != nil do
        {frame, row, to_rule_ms.(row.received_at)}
      end

    case List.last(frames) do
      nil ->
        :ok

      {frame, row, t_ms} ->
        tag = get(id) || %Tag{id: id, kind: Station.Roster.kind_for_id(id)}

        track =
          for {f, _row, t} <- Enum.reverse(frames), Frame.position?(f), do: track_point(f, t)

        # Rebuilt without logging: these state changes were logged when heard.
        {_, since, capped} =
          Enum.reduce(frames, {nil, nil, false}, fn {f, r, _t}, {prev, since, capped} ->
            {s, c, _new?} = state_since(prev, since, capped, f, r.received_at)
            {f, s, c}
          end)

        :ets.insert(
          @table,
          {id,
           %{
             tag
             | frame: frame,
               last_seen_ms: t_ms,
               last_seen_at: row.received_at,
               # A relayed row holds the relayer's values (spec 14.9).
               rssi: if(row.via_id, do: tag.rssi, else: row.rssi),
               snr: if(row.via_id, do: tag.snr, else: row.snr),
               track: track,
               link:
                 for(
                   {_f, r, t} <- Enum.reverse(frames),
                   r.snr != nil and r.via_id == nil,
                   do: link_sample(t, r.snr, r.rssi)
                 )
                 |> Enum.take_while(&(t_ms - &1.t_ms <= link_window_s() * 1000)),
               last_battery:
                 Enum.reduce(frames, tag.last_battery, fn {f, _, _}, acc ->
                   known_battery(f, acc)
                 end),
               fix_ms:
                 Enum.reduce(frames, nil, fn {f, _, t}, acc ->
                   if f.flags.fix_valid, do: t, else: acc || t
                 end),
               state_since: since,
               state_since_capped: capped
           }}
        )
    end
  end

  # `decoded.raw` holds the wire fields (spec 6.2) as stored by `persist/3`.
  defp row_to_frame(%{decoded: %{"raw" => raw}, type: type, device_id: id, seq: seq})
       when is_map(raw) do
    fields = Map.new(raw, fn {k, v} -> {String.to_existing_atom(k), v} end)
    Frame.new(String.to_existing_atom(type), id, seq, fields)
  rescue
    _ -> nil
  end

  defp row_to_frame(_), do: nil

  # The last moment the station is known to have been listening: the newest
  # frame or listening heartbeat (`Station.Rules`), whichever is later.
  defp deaf_since do
    if Process.whereis(Store), do: Store.flush()

    last_frame =
      Station.Repo.one(from f in Station.Schema.FrameRow, select: max(f.received_at))

    heartbeat =
      case Station.Config.get("listening_at") do
        ts when is_binary(ts) ->
          case DateTime.from_iso8601(ts) do
            {:ok, dt, _} -> dt
            _ -> nil
          end

        _ ->
          nil
      end

    [last_frame, heartbeat]
    |> Enum.reject(&is_nil/1)
    |> Enum.max(DateTime, fn -> nil end)
  end

  defp load_windows do
    rows =
      Station.Repo.all(
        from d in Station.Schema.Device,
          where: not is_nil(d.last_seq),
          select: {d.id, d.kind, d.last_seq, d.seq_bitmap}
      )

    tags =
      for {id, kind, h, b} <- rows do
        w = ReplayWindow.from_parts(h, ReplayWindow.to_unsigned(b))
        {id, %Tag{id: id, kind: kind, window: w, first_seq: h}}
      end

    true = :ets.insert(@table, tags)
    :ok
  rescue
    # Without the stored windows every tag starts fresh, so old frames would be
    # accepted again (spec 6.5): never let that pass silently.
    e -> Logger.error("tracker replay windows not restored: #{Exception.message(e)}")
  catch
    :exit, reason -> Logger.error("tracker replay windows not restored: #{inspect(reason)}")
  end

  @impl true
  def handle_call({:ingest, frame, meta}, _from, state) do
    id = frame.src_id
    tag = get(id) || %Tag{id: id, kind: Station.Roster.kind_for_id(id)}

    case ReplayWindow.accept(tag.window, frame.seq) do
      {{:accept, gap}, window} ->
        now_ms = Map.get(meta, :host_ms, Clock.now_ms())
        {new, new_state?} = accept(tag, frame, meta, window, gap, now_ms)
        :ets.insert(@table, {id, new})
        persist(new, frame, meta)
        if new_state?, do: log_state(tag, new, frame, meta)
        broadcast(new)
        {:reply, {:accepted, new}, state}

      {:duplicate, _} when is_map_key(meta, :via) ->
        # A relayed copy says nothing about this tag's own link (14.9).
        tag = %{tag | duplicates: tag.duplicates + 1}
        :ets.insert(@table, {id, tag})
        {:reply, {:duplicate, tag}, state}

      {:duplicate, _} ->
        # Drop, but keep the better RSSI (spec 6.5).
        tag = %{
          tag
          | duplicates: tag.duplicates + 1,
            dup_ms: Enum.take([Map.get(meta, :host_ms, Clock.now_ms()) | tag.dup_ms], @dup_kept),
            rssi: max_rssi(tag.rssi, meta[:rssi]),
            link: best_link(tag.link, meta)
        }

        :ets.insert(@table, {id, tag})
        {:reply, {:duplicate, tag}, state}

      {reason, _} ->
        # Authentic but outside the replay window: count it per device so
        # Setup can show it and offer a reset (spec 14.7).
        :ets.insert(@table, {id, %{tag | replay_rejected: tag.replay_rejected + 1}})
        broadcast(get(id))
        {:reply, {:rejected, reason}, state}
    end
  end

  def handle_call({:relay, relay, meta}, _from, state) do
    id = relay.src_id
    tag = get(id) || %Tag{id: id, kind: Station.Roster.kind_for_id(id)}

    case ReplayWindow.accept(tag.window, relay.seq) do
      {{:accept, gap}, window} ->
        now_ms = Map.get(meta, :host_ms, Clock.now_ms())

        tag = %{
          tag
          | last_seen_ms: now_ms,
            last_seen_at: meta[:received_at] || Clock.utc_now(),
            rssi: meta[:rssi],
            snr: meta[:snr],
            link: link(tag, meta, gap, now_ms),
            window: window,
            first_seq: tag.first_seq || relay.seq,
            received: tag.received + 1,
            gaps: tag.gaps + gap
        }

        :ets.insert(@table, {id, tag})
        persist(tag, relay, meta)
        broadcast(tag)
        {:reply, {:accepted, tag}, state}

      {:duplicate, _} ->
        :ets.insert(@table, {id, %{tag | duplicates: tag.duplicates + 1}})
        {:reply, {:duplicate, tag}, state}

      {reason, _} ->
        :ets.insert(@table, {id, %{tag | replay_rejected: tag.replay_rejected + 1}})
        {:reply, {:rejected, reason}, state}
    end
  end

  def handle_call({:discount_deaf, since_ms, deaf_ms}, _from, state) do
    if deaf_ms > 0 do
      shifted =
        for {id, %Tag{last_seen_ms: t} = tag} <- :ets.tab2list(@table),
            t != nil,
            t <= since_ms,
            do:
              {id, %{tag | last_seen_ms: t + deaf_ms, fix_ms: tag.fix_ms && tag.fix_ms + deaf_ms}}

      true = :ets.insert(@table, shifted)
    end

    {:reply, :ok, %{state | deaf: nil}}
  end

  def handle_call({:deaf_started, deaf}, _from, state), do: {:reply, :ok, %{state | deaf: deaf}}
  def handle_call(:deaf_period, _from, state), do: {:reply, state.deaf, state}

  def handle_call({:reset_window, id}, _from, state) do
    if tag = get(id) do
      :ets.insert(
        @table,
        {id, %{tag | window: %ReplayWindow{}, first_seq: nil, replay_rejected: 0}}
      )
    end

    Station.Repo.update_all(
      from(d in Station.Schema.Device, where: d.id == ^id),
      set: [last_seq: nil, seq_bitmap: nil]
    )

    Station.Events.log(:replay_window_reset, %{device_id: id})
    {:reply, :ok, state}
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
          broadcast(target)
        end

        {:reply, :accepted, state}

      {verdict, _} ->
        {:reply, verdict, state}
    end
  end

  def handle_call(:reset, _from, state) do
    :ets.delete_all_objects(@table)
    {:reply, :ok, %{state | deaf: nil}}
  end

  @impl true
  def handle_cast({:seen_sent, id, level}, state) do
    if tag = get(id) do
      sent = %{level: level, t_ms: Clock.now_ms(), episode: tag.episode}
      :ets.insert(@table, {id, %{tag | seen_sent: sent}})
    end

    {:noreply, state}
  end

  defp accept(tag, frame, meta, window, gap, now_ms) do
    window_ms = track_window_s() * 1000

    recent = Enum.take_while(tag.track, &(now_ms - &1.t_ms <= window_ms))
    # A frame without a position (spec 6.2) adds no track point.
    track = if Frame.position?(frame), do: [track_point(frame, now_ms) | recent], else: recent

    # A late frame from the replay window's past (spec 6.5) still counts as heard,
    # but the tag's last frame, which the rules read, only moves forward.
    newest? = window.highest == frame.seq
    episode = next_episode(tag, frame, window)

    # A relayed frame is not a link sample: its RSSI and SNR are the
    # relayer's (spec 14.9).
    via = meta[:via]
    at = meta[:received_at] || Clock.utc_now()

    {since, capped, new_state?} = date_state(tag, frame, at, newest?)

    tag = %{
      tag
      | frame: if(newest? or tag.frame == nil, do: frame, else: tag.frame),
        last_seen_ms: now_ms,
        last_seen_at: at,
        rssi: if(via, do: tag.rssi, else: meta[:rssi]),
        snr: if(via, do: tag.snr, else: meta[:snr]),
        via: if(newest?, do: via, else: tag.via),
        track: track,
        link: if(via, do: recent_link(tag.link, now_ms), else: link(tag, meta, gap, now_ms)),
        window: window,
        first_seq: tag.first_seq || frame.seq,
        last_battery:
          if(newest?, do: known_battery(frame, tag.last_battery), else: tag.last_battery),
        fix_ms: fix_ms(tag, frame, newest?, now_ms),
        received: tag.received + 1,
        gaps: tag.gaps + gap,
        # A new emergency starts with a clean slate of third-party SEENs.
        seen_by: if(Frame.emergency?(frame), do: tag.seen_by, else: %{}),
        episode: episode,
        remote_resolution: remote_resolution(tag, frame, episode),
        state_since: since,
        state_since_capped: capped
    }

    {tag, new_state?}
  end

  # Only the newest frame dates the state; a late one says nothing about now.
  defp date_state(%Tag{frame: %Frame{}} = tag, _frame, _at, false),
    do: {tag.state_since, tag.state_since_capped, false}

  defp date_state(tag, frame, at, _newest?),
    do: state_since(tag.frame, tag.state_since, tag.state_since_capped, frame, at)

  # Time in state (spec 14.7, ADR 0136): `{since, capped, new_state?}` after
  # `frame`, received at `at`, follows `prev` whose state started at `since`.
  # `state_age` is the start of its step, so `at - state_age` is never before
  # the true start: a new state starts there, and later frames of the same
  # state only move it earlier.
  @doc false
  def state_since(prev, since, capped, %Frame{} = frame, %DateTime{} = at) do
    start = DateTime.add(at, -wall_ms(frame.state_age_s), :millisecond)
    frame_capped = Frame.state_age_capped?(frame)

    cond do
      new_state?(prev, since, frame, at) -> {start, frame_capped, true}
      DateTime.compare(start, since) == :lt -> {start, frame_capped, false}
      true -> {since, capped, false}
    end
  end

  # The tag entered a state the station had not dated yet: its first frame, a
  # different state, or the same one left and re-entered, shown as for
  # episodes (14.3) or by a `state_age` step that cannot reach back to `since`.
  defp new_state?(nil, _since, _frame, _at), do: true
  defp new_state?(_prev, nil, _frame, _at), do: true

  defp new_state?(prev, since, frame, at) do
    prev.state != frame.state or
      frame.state_age_s < prev.state_age_s or
      (prev.flags.seen_received and not frame.flags.seen_received) or
      started_after?(frame, since, at)
  end

  defp started_after?(frame, since, at) do
    case Frame.state_age_step_s(frame) do
      nil ->
        false

      step ->
        reach_s = frame.state_age_s + step + state_since_slack_s()
        DateTime.compare(DateTime.add(at, -wall_ms(reach_s), :millisecond), since) == :gt
    end
  end

  # Rule-clock seconds → wall-clock ms, as `last_seen_at` ages are scaled
  # back (ADR 0072): `Station.Clock.wall_ms/1` floors at 1 ms.
  defp wall_ms(rule_s), do: round(rule_s * 1000 / Clock.time_scale())

  defp state_since_slack_s,
    do: Application.get_env(:station, __MODULE__, [])[:state_since_slack_s] || 10

  # Spec 14.7, ADR 0136: one `tag_state` event per new state, off the SEEN
  # path (batched by `Station.Store`).
  defp log_state(%Tag{frame: prev}, %Tag{} = tag, frame, meta) do
    payload =
      %{
        device_id: tag.id,
        seq: frame.seq,
        state: frame.state,
        reason: frame.reason,
        from: prev && prev.state,
        # `Events` would flatten a DateTime struct into its fields.
        since: DateTime.to_iso8601(tag.state_since),
        since_capped: tag.state_since_capped,
        via: meta[:via] && meta.via.id,
        test_mode: frame.flags.test_mode
      }
      |> Map.merge(if Frame.position?(frame), do: %{lat: frame.lat, lon: frame.lon}, else: %{})

    Station.Events.log_async(:tag_state, payload)
  end

  # The no-fix clock (ADR 0129): restarts at the newest frame with a fix.
  defp fix_ms(_tag, %Frame{flags: %{fix_valid: true}}, true, now_ms), do: now_ms
  defp fix_ms(tag, _frame, _newest?, now_ms), do: tag.fix_ms || now_ms

  # Latched per emergency episode (ADR 0122): a frame carrying
  # `resolved_remotely` after an episode this station did not answer with SEEN
  # level 3 sets it, and only a new episode clears it, so the alert never
  # clears itself. Episodes count from this start, so after a restart a tag
  # still carrying the flag from an earlier rescue raises nothing.
  defp remote_resolution(%Tag{episode: n}, _frame, episode) when episode != n, do: false
  defp remote_resolution(%Tag{remote_resolution: true}, _frame, _episode), do: true

  defp remote_resolution(%Tag{episode: n} = tag, frame, _episode) do
    n > 0 and frame.flags.resolved_remotely and not Frame.emergency?(frame) and
      not resolved_here?(tag)
  end

  defp resolved_here?(%Tag{seen_sent: %{level: 3, episode: n}, episode: n}), do: true
  defp resolved_here?(_tag), do: false

  # An emergency episode (ADR 0071) is one stretch of SOS or ALERT frames. A
  # new one starts when an emergency frame follows a non-emergency one, when
  # the tag switches between ALERT and SOS, or when it shows that it left and
  # re-entered its state in between: `seen_received` back to 0 (the flags clear
  # only on entering IDLE, RIDING or STOPPED, spec 7.8) or a lower `state_age`.
  # Only the newest frame counts: a late frame from the replay window's past
  # says nothing about the tag now.
  defp next_episode(%Tag{frame: prev, episode: n}, frame, window) do
    newest? = window.highest == frame.seq

    cond do
      not newest? or not Frame.emergency?(frame) -> n
      prev == nil or not Frame.emergency?(prev) -> n + 1
      prev.state != frame.state -> n + 1
      prev.flags.seen_received and not frame.flags.seen_received -> n + 1
      frame.state_age_s < prev.state_age_s -> n + 1
      true -> n
    end
  end

  defp link(tag, meta, gap, now_ms) do
    if meta[:snr] do
      [
        %{link_sample(now_ms, meta[:snr], meta[:rssi]) | missed: missed(tag, gap, now_ms)}
        | recent_link(tag.link, now_ms)
      ]
    else
      recent_link(tag.link, now_ms)
    end
  end

  defp link_window_s, do: Application.get_env(:station, __MODULE__, [])[:link_window_s] || 300
  defp link_sample(t_ms, snr, rssi), do: %{t_ms: t_ms, snr: snr, rssi: rssi, missed: 0}

  # The seq gap before a frame, capped by how many beacons fit between it and
  # the last frame: a reboot jumps to the next reserved seq block (6.5).
  # ponytail: restored samples carry missed 0; the loss check refills in 2 min.
  defp missed(%Tag{frame: nil}, _gap, _now_ms), do: 0

  defp missed(%Tag{frame: f, last_seen_ms: seen}, gap, now_ms) do
    iv_ms = Engine.expected_interval_s(f, Station.Rules.config()) * 1000
    min(gap, max(round((now_ms - seen) / iv_ms) - 1, 0))
  end

  defp recent_link(link, now_ms),
    do: Enum.take_while(link, &(now_ms - &1.t_ms <= link_window_s() * 1000))

  # Another receiver heard the same frame: keep the best receiver's values.
  # ponytail: assumes the duplicate is of the newest frame; a late duplicate of
  # an older one can lift the newest sample, harmless for a trend.
  defp best_link([%{snr: snr} = head | rest], meta) when is_number(snr) do
    if is_number(meta[:snr]) and meta[:snr] > snr,
      do: [%{head | snr: meta[:snr], rssi: max_rssi(head.rssi, meta[:rssi])} | rest],
      else: [head | rest]
  end

  defp best_link(link, _meta), do: link

  defp known_battery(%Frame{battery: nil}, last), do: last
  defp known_battery(%Frame{battery: b, flags: flags}, _last), do: {b, flags.low_battery}

  defp track_point(frame, t_ms) do
    %{
      t_ms: t_ms,
      lat: frame.lat,
      lon: frame.lon,
      speed_mps: frame.speed_mps,
      course_deg: frame.course_deg,
      state: frame.state,
      fix_valid: frame.flags.fix_valid
    }
  end

  defp persist(tag, frame, meta) do
    ts = meta[:received_at] || Clock.utc_now()

    Store.frame(%{
      device_id: frame.src_id,
      seq: frame.seq,
      type: Atom.to_string(frame.type),
      received_at: ts,
      rssi: meta[:rssi],
      snr: meta[:snr],
      decoded: decoded_json(frame),
      receiver_id: meta[:receiver_id],
      via_id: meta[:via] && meta.via.id
    })

    if Frame.position?(frame) do
      Store.position(%{
        device_id: frame.src_id,
        ts: ts,
        lat: frame.lat,
        lon: frame.lon,
        speed: frame.speed_mps,
        course: frame.course_deg,
        state: Atom.to_string(frame.state)
      })
    end

    Store.window(tag.id, tag.kind, tag.window.highest, tag.window.bitmap)
  end

  # A RELAY keeps its prefix; its inner frame is stored as that tag's own row.
  defp decoded_json(%Frame{type: :relay} = r),
    do: %{
      hops: r.hops,
      rssi_dbm: r.rssi_dbm,
      snr_db: r.snr_db,
      inner_id: r.inner && r.inner.src_id
    }

  defp decoded_json(frame) do
    frame
    |> Map.from_struct()
    |> Map.drop([:fields, :inner])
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

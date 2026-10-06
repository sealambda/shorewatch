defmodule Station.Rules do
  @moduledoc """
  Runs `Station.Rules.Engine` on every accepted frame and on a 1 s tick of
  the rule clock (spec 14.1), and hands changed condition sets to
  `Station.Alerts.reconcile/2`.

  It also owns the station's own health (spec 14.2 "Radio down", ADR 0025):

  * **Deaf time.** While the modem link is closed or unresponsive, or every
    active tag has gone quiet at once, the station is deaf. Lost-contact
    clocks are frozen at the start of the deaf period and, when it ends,
    moved forward by its length (`Station.Tracker.discount_deaf/2`).
  * **Radio down.** One ALERT for the station's own ID, rule `radio_down`.
  * **Listening heartbeat.** While not deaf it writes `listening_at` to the
    `config` table, so a restart knows when the station stopped listening
    (ADR 0024).

  A tag without a frame (not heard since the restart) is never reconciled:
  no verdict is better than closing its open alerts.
  """
  use GenServer
  require Logger

  alias Station.{Alerts, Clock, Config, Geo, Radio, Tracker}
  alias Station.Rules.Engine

  @heartbeat_wall_ms 5_000

  def start_link(opts \\ []), do: GenServer.start_link(__MODULE__, opts, name: __MODULE__)

  @doc "Evaluate one tag now (after a frame)."
  def on_frame(id), do: GenServer.cast(__MODULE__, {:frame, id})

  @doc "Evaluate every tag synchronously (tests; the timer does this every tick)."
  def run_tick, do: GenServer.call(__MODULE__, :tick)

  @doc "Current deaf period `%{since: rule_ms, reason: atom}` or nil."
  def deaf, do: GenServer.call(__MODULE__, :deaf)

  def config, do: Map.new(Application.get_env(:station, __MODULE__, []))

  @impl true
  def init(opts) do
    auto = Keyword.get(opts, :auto_tick, not Clock.manual?())
    if auto, do: schedule()
    {:ok, %{last: %{}, auto: auto, deaf: nil, heartbeat_at: nil}}
  end

  @impl true
  def handle_cast({:frame, id}, s), do: {:noreply, evaluate(Tracker.get(id), s)}

  @impl true
  def handle_call(:tick, _from, s), do: {:reply, :ok, tick(s)}
  def handle_call(:deaf, _from, s), do: {:reply, s.deaf, s}

  @impl true
  def handle_info(:tick, s) do
    schedule()
    {:noreply, tick(s)}
  end

  defp schedule do
    Process.send_after(self(), :tick, Clock.wall_ms(config()[:tick_ms] || 1000))
  end

  defp tick(s) do
    s = s |> radio_health() |> heartbeat()
    Enum.reduce(Tracker.all(), s, &evaluate/2)
  end

  defp evaluate(nil, s), do: s
  defp evaluate(%Tracker.Tag{frame: nil}, s), do: s

  defp evaluate(tag, s) do
    cfg = Map.put(config(), :deaf_since_ms, s.deaf && s.deaf.since)
    conditions = Engine.evaluate(tag, Clock.now_ms(), cfg, Config.spot())
    reconcile(s, tag.id, conditions, %{state: tag.frame.state})
  end

  defp reconcile(s, id, conditions, ctx) do
    if Map.get(s.last, id) == conditions do
      s
    else
      Alerts.reconcile(id, conditions, ctx)
      %{s | last: Map.put(s.last, id, conditions)}
    end
  end

  # ------------------------------------------------------------ radio health

  defp radio_health(s) do
    cfg = config()
    now = Clock.now_ms()
    h = health()
    after_ms = round((cfg[:radio_down_after_s] || 30) * 1000)
    link_bad = link_bad?(h, after_ms)

    s =
      cond do
        s.deaf == nil and link_bad ->
          since = min(h[:link_down_since_ms] || now, now)
          start_deaf(s, since, :link)

        s.deaf == nil and silent?(now, cfg) ->
          start_deaf(s, now, :silence)

        s.deaf != nil and still_deaf?(s.deaf, link_bad) ->
          s

        s.deaf != nil ->
          end_deaf(s, now)

        true ->
          s
      end

    # A Radio too busy to answer cannot say when its link went down: count
    # from the start of the deaf period, or the alert would never fire.
    link_down_since =
      h[:link_down_since_ms] || (s.deaf != nil and s.deaf.reason == :link and s.deaf.since) ||
        now

    down =
      (s.deaf != nil and s.deaf.reason == :silence) or
        (h[:configured] == true and
           ((h[:link_up] == false and now - link_down_since >= after_ms) or
              (h[:link_up] == true and (h[:pong_age_ms] || 0) >= after_ms)))

    conditions = if down, do: %{radio_down: :alert}, else: %{}
    reconcile(s, Config.station_id(), conditions, %{})
  end

  defp health do
    if Process.whereis(Radio) do
      try do
        Radio.health()
      catch
        # A Radio process too busy to answer cannot be relied on to hear.
        :exit, _ -> %{configured: true, link_up: false, link_down_since_ms: nil}
      end
    else
      %{configured: false}
    end
  end

  # The link is closed, or open but the modem has stopped answering PINGs.
  defp link_bad?(%{configured: true, link_up: false}, _after_ms), do: true

  defp link_bad?(%{configured: true, link_up: true, pong_age_ms: age}, after_ms)
       when is_integer(age),
       do: age >= after_ms

  defp link_bad?(_h, _after_ms), do: false

  # Every active tag has gone quiet at once: no frame from anyone for
  # `radio_silent_after_s` while at least `radio_silent_min_active` tags were
  # active (last state not IDLE, outside launch zones, heard recently).
  defp silent?(now, cfg) do
    silent_ms = round((cfg[:radio_silent_after_s] || 60) * 1000)
    recent_ms = round((cfg[:lost_contact_alert_s] || 300) * 1000)
    tags = Enum.filter(Tracker.all(), &(&1.frame != nil and &1.last_seen_ms != nil))
    last_rx = tags |> Enum.map(& &1.last_seen_ms) |> Enum.max(fn -> nil end)
    zones = Config.spot().launch_zones

    active =
      Enum.count(tags, fn t ->
        pos = Tracker.Tag.position(t)

        t.frame.state != :idle and now - t.last_seen_ms < recent_ms and
          not (pos != nil and Geo.in_circles?(pos, zones))
      end)

    last_rx != nil and now - last_rx >= silent_ms and
      active >= (cfg[:radio_silent_min_active] || 3)
  end

  defp still_deaf?(%{reason: :link}, link_bad), do: link_bad

  defp still_deaf?(%{reason: :silence, since: since}, link_bad) do
    link_bad or
      not Enum.any?(Tracker.all(), &(&1.last_seen_ms != nil and &1.last_seen_ms >= since))
  end

  defp start_deaf(s, since, reason) do
    Logger.warning("station deaf since #{since} ms (#{reason})")
    Station.Events.log(:station_deaf, %{reason: reason})
    %{s | deaf: %{since: since, reason: reason}}
  end

  defp end_deaf(s, now) do
    deaf_ms = now - s.deaf.since
    Logger.info("station listening again after #{deaf_ms} ms deaf")
    Station.Events.log(:station_listening, %{deaf_ms: deaf_ms, reason: s.deaf.reason})
    Tracker.discount_deaf(s.deaf.since, deaf_ms)
    %{s | deaf: nil}
  end

  # While listening, record when, at most every 5 s of wall time (ADR 0024).
  defp heartbeat(%{deaf: nil} = s) do
    mono = System.monotonic_time(:millisecond)

    if s.heartbeat_at == nil or mono - s.heartbeat_at >= @heartbeat_wall_ms do
      try do
        Config.put("listening_at", DateTime.to_iso8601(Clock.utc_now()))
      rescue
        e -> Logger.warning("listening heartbeat not written: #{Exception.message(e)}")
      end

      %{s | heartbeat_at: mono}
    else
      s
    end
  end

  defp heartbeat(s), do: s
end

defmodule Station.Rules do
  @moduledoc """
  Runs `Station.Rules.Engine` on every accepted frame and on a 1 s tick of
  the rule clock (spec 14.1), and hands changed condition sets to
  `Station.Alerts.reconcile/2`.

  It also owns the station's own health (spec 14.2 "Radio down", ADR 0025):

  * **Deaf time.** While the modem link is closed or unresponsive, or every
    active tag has gone quiet at once, the station is deaf. Lost-contact
    clocks are frozen at the start of the deaf period and, when it ends,
    moved forward by its length (`Station.Tracker.discount_deaf/2`). The
    period is recorded in `Station.Tracker`, so a restart of this process
    resumes it.
  * **Radio down.** One ALERT for the station's own ID, rule `radio_down`.
    It clears only on proof that the station hears again: a fresh PONG on an
    open link, and for a silence trigger a frame. While the radio state is
    unknown, such as the first 30 s after a restart with the modem still
    unplugged, an open alert and its acknowledgement are left alone.
  * **Listening heartbeat.** While not deaf it writes `listening_at` to the
    `config` table, so a restart knows when the station stopped listening
    (ADR 0024).

  A tag without a frame (not heard since the restart) is never reconciled:
  no verdict is better than closing its open alerts.
  """
  use GenServer
  require Logger

  alias Station.{Alerts, Clock, Config, Geo, Radio, Storage, Tracker}
  alias Station.Rules.Engine

  @heartbeat_wall_ms 5_000
  # The station's own rules each reconcile alone (ADR 0077).
  @radio_only %{only: ["radio_down"]}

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
    deaf = Tracker.deaf_period()

    {:ok,
     %{
       last: %{},
       auto: auto,
       deaf: deaf,
       # A radio_down alert left open by an earlier run, with no deaf period
       # to say why: this run cannot know which trigger raised it, so it
       # clears only once a frame proves the station hears (ADR 0025).
       unconfirmed: deaf == nil and radio_down_open?(),
       heartbeat_at: nil,
       # The radio's spreading factor, for link margins (ADR 0092): read once
       # a tick, not per tag, since it lives in SQLite.
       sf: radio_sf()
     }}
  end

  @impl true
  def handle_cast({:frame, id}, s),
    do: {:noreply, evaluate(Tracker.get(id), %{s | unconfirmed: false})}

  @impl true
  def handle_call(:tick, _from, s), do: {:reply, :ok, tick(s)}
  def handle_call(:deaf, _from, s), do: {:reply, s.deaf, s}

  @impl true
  def handle_info(:tick, s) do
    schedule()
    {:noreply, tick(s)}
  end

  # The tick timer is never cancelled, so its reference is not kept.
  defp schedule do
    _ = Process.send_after(self(), :tick, Clock.wall_ms(config()[:tick_ms] || 1000))
    :ok
  end

  defp tick(s) do
    s = %{s | sf: radio_sf()} |> radio_health() |> heartbeat() |> storage_health()
    Enum.reduce(Tracker.all(), s, &evaluate/2)
  end

  defp evaluate(nil, s), do: s
  defp evaluate(%Tracker.Tag{frame: nil}, s), do: s

  defp evaluate(tag, s) do
    cfg = config() |> Map.put(:deaf_since_ms, s.deaf && s.deaf.since) |> Map.put(:sf, s.sf)
    conditions = Engine.evaluate(tag, Clock.now_ms(), cfg, Config.spot())
    reconcile(s, tag.id, conditions, %{state: tag.frame.state, episode: tag.episode})
  end

  defp radio_sf, do: Config.radio().sf

  # Only changes reach `Alerts`; a new emergency episode (ADR 0071) is a change
  # even when the conditions read the same, such as SOS again after a resolved SOS.
  # The station's own rules are reconciled one at a time (`only`), so each is
  # remembered on its own.
  defp reconcile(s, id, conditions, ctx) do
    slot = {id, Map.get(ctx, :only)}
    key = {Map.get(ctx, :episode), conditions}

    if Map.get(s.last, slot) == key do
      s
    else
      Alerts.reconcile(id, conditions, ctx)
      %{s | last: Map.put(s.last, slot, key)}
    end
  end

  # ---------------------------------------------------------- storage health

  # One ALERT while SQLite cannot be written; it clears on the next successful
  # write (ADR 0077). Reconciled apart from radio_down, so neither clears the other.
  defp storage_health(s) do
    conditions = if Storage.down?(), do: %{storage_down: :alert}, else: %{}
    reconcile(s, Config.station_id(), conditions, %{only: ["storage_down"]})
  end

  # ------------------------------------------------------------ radio health

  # Alert logic pinned by ADR 0025's tests; not restructured for a metric.
  # credo:disable-for-next-line Credo.Check.Refactor.CyclomaticComplexity
  defp radio_health(s) do
    cfg = config()
    now = Clock.now_ms()
    h = health()
    after_ms = round((cfg[:radio_down_after_s] || 30) * 1000)
    link_ok = link_ok?(h, after_ms)

    s =
      cond do
        s.deaf == nil and link_bad?(h, after_ms) ->
          since = min(h[:link_down_since_ms] || now, now)
          start_deaf(s, since, :link)

        s.deaf == nil and silent?(now, cfg) ->
          start_deaf(s, now, :silence)

        s.deaf != nil and still_deaf?(s.deaf, link_ok) ->
          s

        s.deaf != nil ->
          end_deaf(s, now)

        true ->
          s
      end

    # A Radio too busy to answer, or restarted after this process, cannot say
    # when the link went down: count from the start of the deaf period too,
    # or the alert would fire late or never.
    link_down_since =
      [h[:link_down_since_ms], s.deaf != nil and s.deaf.reason == :link and s.deaf.since]
      |> Enum.filter(&is_integer/1)
      |> Enum.min(fn -> now end)

    down =
      (s.deaf != nil and s.deaf.reason == :silence) or
        (h[:configured] == true and
           ((h[:link_up] == false and now - link_down_since >= after_ms) or
              (h[:link_up] == true and (h[:pong_age_ms] || 0) >= after_ms) or
              h[:config_mismatch] == true))

    cond do
      # Seen down by this run: its own trigger now decides when it clears.
      down ->
        reconcile(
          %{s | unconfirmed: false},
          Config.station_id(),
          %{radio_down: :alert},
          @radio_only
        )

      s.deaf == nil and link_ok and not s.unconfirmed ->
        reconcile(s, Config.station_id(), %{}, @radio_only)

      true ->
        s
    end
  end

  # A Radio too busy to answer, or between a crash and its restart, cannot be
  # relied on to hear (ADR 0075 #7).
  defp health do
    if Process.whereis(Radio) do
      try do
        Radio.health()
      catch
        :exit, _ -> no_radio()
      end
    else
      no_radio()
    end
  end

  defp no_radio, do: %{configured: true, link_up: false, link_down_since_ms: nil}

  # The link is closed, or open but the modem has stopped answering PINGs, or
  # it listens with other radio settings than the station's (ADR 0078).
  defp link_bad?(%{configured: true, config_mismatch: true}, _after_ms), do: true
  defp link_bad?(%{configured: true, link_up: false}, _after_ms), do: true

  defp link_bad?(%{configured: true, link_up: true, pong_age_ms: age}, after_ms)
       when is_integer(age),
       do: age >= after_ms

  defp link_bad?(_h, _after_ms), do: false

  # Proof that the modem hears: the link is open and a PONG has arrived since
  # it opened, recently. An opened port alone is not proof (ADR 0025).
  defp link_ok?(%{configured: true} = h, after_ms) do
    h[:link_up] == true and h[:ponged] == true and is_integer(h[:pong_age_ms]) and
      h[:pong_age_ms] < after_ms and h[:config_mismatch] != true
  end

  defp link_ok?(_h, _after_ms), do: true

  # `Station.Alerts` starts before this process and has loaded the open alerts.
  defp radio_down_open? do
    Process.whereis(Alerts) != nil and
      Enum.any?(Alerts.open_for(Config.station_id()), &(&1.rule == "radio_down"))
  end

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

  defp still_deaf?(%{reason: :link}, link_ok), do: not link_ok

  defp still_deaf?(%{reason: :silence, since: since}, link_ok) do
    not link_ok or
      not Enum.any?(Tracker.all(), &(&1.last_seen_ms != nil and &1.last_seen_ms >= since))
  end

  defp start_deaf(s, since, reason) do
    Logger.warning("station deaf since #{since} ms (#{reason})")
    Station.Events.log(:station_deaf, %{reason: reason})
    deaf = %{since: since, reason: reason}
    Tracker.deaf_started(deaf)
    %{s | deaf: deaf}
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
      # A failed write marks storage down (ADR 0077); one that succeeds is proof it is back.
      _ = Config.put("listening_at", DateTime.to_iso8601(Clock.utc_now()))
      %{s | heartbeat_at: mono}
    else
      s
    end
  end

  defp heartbeat(s), do: s
end

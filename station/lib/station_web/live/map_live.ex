defmodule StationWeb.MapLive do
  @moduledoc "Live map, the default page (spec 14.4)."
  use StationWeb, :live_view

  alias Station.{Clock, Config, Tracker}
  alias StationWeb.{BasemapController, LiveCommon, Present}

  @flush_ms 250

  @impl true
  def mount(_params, _session, socket) do
    if connected?(socket) do
      {:ok, _} = :timer.send_interval(1000, :tick)
      LiveCommon.subscribe()
    end

    socket =
      socket
      |> assign(:page_title, "Map")
      |> assign(:spot_json, Jason.encode!(Present.spot_for_map(Config.spot())))
      |> assign(:map_assets, BasemapController.assets())
      # Shore marks need the basemap's ferry routes or the spot's shore places.
      |> assign(:shore, BasemapController.available?() or Config.spot().places != [])
      |> assign(:marks_json, Jason.encode!(Present.marks()))
      |> assign(:selected, nil)
      |> assign(:dirty, MapSet.new())
      |> assign(:flush_pending, false)
      |> assign(:now, Clock.utc_now())
      |> LiveCommon.assign_alerts()
      |> assign_rows()

    {:ok, socket}
  end

  @impl true
  def handle_params(params, _uri, socket) do
    case Integer.parse(params["tag"] || "") do
      {id, ""} ->
        {:noreply, select(socket, id, true)}

      _ ->
        {:noreply, socket}
    end
  end

  defp assign_rows(socket) do
    rows =
      Enum.map(Tracker.all(), &Present.tag_row(&1, socket.assigns.levels, socket.assigns.now))

    assign(socket, :rows, Present.sort_rows(rows))
  end

  defp vms(socket, tags),
    do:
      Enum.map(
        tags,
        &Present.tag_vm(&1, socket.assigns.levels, socket.assigns.tops, socket.assigns.rules)
      )

  # Only the selected tag's whole track goes to the map; every other tag
  # carries just its tail (spec 14.4).
  defp select(socket, id, fly) do
    socket
    |> assign(:selected, id)
    |> push_event("select", %{id: id, fly: fly})
    |> push_track(id)
  end

  defp push_track(socket, nil), do: socket

  defp push_track(socket, id) do
    case Tracker.get(id) do
      nil -> socket
      tag -> push_event(socket, "track", %{id: id, coords: Present.track_coords(tag)})
    end
  end

  @impl true
  def handle_event("map_ready", _params, socket) do
    socket = push_event(socket, "tags", %{tags: vms(socket, Tracker.all()), replace: true})

    if id = socket.assigns.selected,
      do: {:noreply, select(socket, id, true)},
      else: {:noreply, socket}
  end

  def handle_event("select", %{"id" => id}, socket), do: {:noreply, select(socket, id, false)}

  def handle_event("focus", %{"id" => id}, socket) do
    id = if is_binary(id), do: String.to_integer(id), else: id
    {:noreply, select(socket, id, true)}
  end

  def handle_event("close_drawer", _params, socket),
    do: {:noreply, socket |> assign(:selected, nil) |> push_event("select", %{id: nil})}

  def handle_event(event, params, socket) when event in ~w(ack responding resolve) do
    {:noreply, socket} = LiveCommon.handle_alert_event(event, params, socket)
    {:noreply, socket |> push_all() |> assign_rows()}
  end

  @impl true
  def handle_info({:tag, tag}, socket) do
    socket = update(socket, :dirty, &MapSet.put(&1, tag.id))

    if socket.assigns.flush_pending do
      {:noreply, socket}
    else
      Process.send_after(self(), :flush, @flush_ms)
      {:noreply, assign(socket, :flush_pending, true)}
    end
  end

  def handle_info(:flush, socket) do
    tags = socket.assigns.dirty |> Enum.map(&Tracker.get/1) |> Enum.reject(&is_nil/1)

    sel = socket.assigns.selected

    {:noreply,
     socket
     |> push_event("tags", %{tags: vms(socket, tags)})
     |> push_track(if MapSet.member?(socket.assigns.dirty, sel), do: sel)
     |> assign(dirty: MapSet.new(), flush_pending: false)
     |> assign_rows()}
  end

  def handle_info({:alert, alert}, socket),
    do: {:noreply, socket |> LiveCommon.on_alert(alert) |> push_all() |> assign_rows()}

  def handle_info({:alarm, level}, socket), do: {:noreply, assign(socket, :alarm, level)}
  def handle_info(:roster_changed, socket), do: {:noreply, socket |> push_all() |> assign_rows()}

  def handle_info({:spot_changed, spot}, socket) do
    {:noreply,
     socket
     |> assign(:spot_json, Jason.encode!(Present.spot_for_map(spot)))
     |> push_navigate(to: ~p"/")}
  end

  # Silent tags get no frames to push them: the tick does, so their age and
  # search hypotheses grow (ADR 0091). A frame un-stales a tag by itself.
  def handle_info(:tick, socket) do
    now = Clock.utc_now()

    stale =
      Enum.filter(Tracker.all(), &Present.stale?(&1, Present.seen_age_s(&1.last_seen_at, now)))

    socket =
      if stale == [], do: socket, else: push_event(socket, "tags", %{tags: vms(socket, stale)})

    {:noreply, socket |> assign(:now, now) |> assign_rows()}
  end

  def handle_info(_msg, socket), do: {:noreply, socket}

  defp push_all(socket),
    do: push_event(socket, "tags", %{tags: vms(socket, Tracker.all()), replace: true})

  @impl true
  def render(assigns) do
    rows = assigns.rows

    assigns =
      assign(assigns,
        sel: Enum.find(rows, &(&1.id == assigns.selected)),
        out: Enum.count(rows, &(&1.state not in [nil, :idle])),
        idle: Enum.count(rows, &(&1.state == :idle)),
        by_id: Map.new(rows, &{&1.id, &1}),
        # One card per rider: its highest open alert (list_open order), with
        # the rider's other open alerts as a line inside it.
        cards:
          assigns.open_alerts
          |> Enum.group_by(& &1.device_id)
          |> Enum.map(fn {_id, [top | also]} -> {top, also} end)
          |> Enum.sort_by(fn {top, _} -> Enum.find_index(assigns.open_alerts, &(&1 == top)) end),
        # The rider board's columns never move; only their values change.
        cols: "grid grid-cols-[1.5rem_minmax(0,1fr)_5.5rem_4.5rem_3.25rem] gap-x-2"
      )

    ~H"""
    <Layouts.app
      flash={@flash}
      current={:map}
      alarm={@alarm}
      operator={@operator}
      can_act={@can_act}
      pin_required={@pin_required}
      wide
    >
      <div class="flex flex-col lg:flex-row lg:h-full">
        <div class="relative h-[46vh] min-h-72 lg:h-full lg:flex-1 bg-water">
          <div
            id="map"
            phx-hook="Map"
            phx-update="ignore"
            data-spot={@spot_json}
            data-basemap={@map_assets.basemap}
            data-glyphs={@map_assets.glyphs}
            data-sprite={@map_assets.sprite}
            data-marks={@marks_json}
            class="h-full w-full"
          >
          </div>
          <.legend
            shore={@shore}
            class="hidden sm:flex absolute left-3 top-3 z-10 flex-col gap-1 px-3 py-2 rounded-lg bg-paper shadow-[0_1px_2px_rgb(15_34_51/0.18),0_6px_16px_rgb(15_34_51/0.12)]"
          />
        </div>
        <aside class="lg:w-[26rem] lg:shrink-0 lg:overflow-y-auto bg-shell lg:border-l border-line">
          <section id="tally" class="px-4 py-3 bg-paper border-b border-line">
            <p class="flex flex-wrap items-baseline gap-x-5 gap-y-1 tabular-nums">
              <span><b class="text-2xl font-extrabold">{@out}</b> on the water</span>
              <span><b class="text-2xl font-extrabold">{@idle}</b> idle</span>
              <span :if={@open_alerts == []} class="ok-text inline-flex items-center gap-1">
                <LiveCommon.glyph name="check" class="size-4" /> No open alerts.
              </span>
              <span :if={@open_alerts != []}>
                <b class="text-2xl font-extrabold">{length(@cards)}</b> with open alerts
              </span>
            </p>
          </section>

          <section :if={@sel} id="drawer" class="px-4 pt-4 pb-5 bg-paper border-b border-line">
            <div class="flex items-start gap-3">
              <LiveCommon.level_mark
                level={@sel.level}
                glyph={@tops[@sel.id] && Present.alert_glyph(@tops[@sel.id])}
                class="size-11 shrink-0"
              />
              <div class="min-w-0 flex-1">
                <h2 class="text-2xl font-extrabold leading-tight truncate">{@sel.name}</h2>
                <p class="text-sm text-ink-2 tabular-nums">{drawer_subtitle(@sel)}</p>
              </div>
              <button
                phx-click="close_drawer"
                class="-mr-2 -mt-1 size-11 grid place-items-center rounded-md hover:bg-shell cursor-pointer"
                aria-label="Close"
              >
                <.icon name="hero-x-mark" class="size-6" />
              </button>
            </div>
            <div class="mt-3 space-y-1 text-sm">
              <p :if={@sel.responder_coming} class="flex items-center gap-1.5 font-bold text-help">
                <LiveCommon.glyph name="lifebuoy" class="size-5 shrink-0" />
                Tag confirms: rider knows help is coming.
              </p>
              <p
                :if={@sel.seen_received and not @sel.responder_coming}
                class="flex items-center gap-1.5 font-bold"
              >
                <LiveCommon.glyph name="check" class="size-5 shrink-0" /> Tag confirms: SEEN received.
              </p>
              <p :if={@sel.impact} class="flex items-center gap-1.5 font-bold">
                <LiveCommon.level_mark level={:alert} glyph="exclaim" class="size-5 shrink-0" />
                Impact detected.
              </p>
              <p :if={@sel.via} class="flex items-center gap-1.5 font-bold">
                <LiveCommon.glyph name="tower" class="size-5 shrink-0" />
                Heard {Present.fmt_via(@sel.via)}.
              </p>
              <p :for={{rid, s} <- @sel.seen_by}>
                Mobile {Station.Roster.format_id(rid)} answered level {s.level}.
              </p>
            </div>
            <dl class="mt-3 grid grid-cols-2 gap-px bg-line border border-line rounded-lg overflow-hidden text-sm tabular-nums">
              <div class="col-span-2 bg-paper px-3 py-2">
                <dt class="text-xs text-muted">From station</dt>
                <dd class="flex items-center gap-2 text-lg font-extrabold">
                  <span
                    :if={@sel.bearing_deg}
                    class="inline-flex"
                    style={"transform: rotate(#{round(@sel.bearing_deg)}deg)"}
                  >
                    <.icon name="hero-arrow-up-mini" class="size-5" />
                  </span>
                  {Present.fmt_distance(@sel.distance_m)} · {Present.fmt_bearing(@sel.bearing_deg)}
                </dd>
              </div>
              <.fact label="Last seen">{Present.fmt_age(@sel.last_seen_s)} ago</.fact>
              <.fact label="Time in state">{Present.fmt_age(@sel.time_in_state_s)}</.fact>
              <.fact label="Battery">
                <span class={@sel.low_battery && "warn"}>{Present.fmt_battery(@sel.battery)}</span>
              </.fact>
              <.fact label="Fix">
                {cond do
                  @sel.fix_valid -> "valid"
                  not @sel.has_position -> "no fix since boot"
                  true -> "last known (#{@sel.fix_age_s} s)"
                end}
              </.fact>
              <.fact label="RSSI / SNR">
                {Present.fmt_db(@sel.rssi)} dBm / {Present.fmt_db(@sel.snr)} dB
              </.fact>
              <.fact label="Link margin">{Present.fmt_db(Present.link_margin(@sel.snr))} dB</.fact>
              <.fact label="Delivery" class="col-span-2">{Present.fmt_pct(@sel.delivery)}</.fact>
            </dl>
            <LiveCommon.evidence :if={@sel.evidence} row={@sel} class="mt-3" />
          </section>

          <section id="open-alerts" class={["space-y-2", @open_alerts != [] && "p-3"]}>
            <LiveCommon.alert_card
              :for={{{a, also}, i} <- Enum.with_index(@cards)}
              alert={a}
              also={also}
              can_act={@can_act}
              plate={i == 0}
              row={@by_id[a.device_id]}
              now={@now}
            />
          </section>

          <.legend
            shore={@shore}
            class="sm:hidden flex flex-wrap gap-x-4 gap-y-1.5 mx-3 mt-3 px-3 py-2.5 rounded-lg bg-paper border border-line"
          />

          <section id="tag-list" class="px-2 pb-3">
            <div class="flex items-baseline justify-between px-2 pt-4 pb-2">
              <h2 class="font-extrabold">Riders</h2>
              <span class="text-sm text-muted tabular-nums">{length(@rows)}</span>
            </div>
            <div class={[@cols, "px-2 pb-1.5 text-xs font-bold text-muted border-b-2 border-ink"]}>
              <span></span><span>Rider</span><span>State</span>
              <span class="text-right">From stn.</span><span class="text-right">Heard</span>
            </div>
            <button
              :for={r <- @rows}
              phx-click="focus"
              phx-value-id={r.id}
              class={[
                @cols,
                "w-full items-center px-2 min-h-12 text-left border-b border-line cursor-pointer transition-colors duration-150 hover:bg-paper",
                r.id == @selected && "bg-paper"
              ]}
            >
              <LiveCommon.level_mark
                level={r.level}
                glyph={@tops[r.id] && Present.alert_glyph(@tops[r.id])}
                class="size-6"
              />
              <span class="min-w-0">
                <span class="sr-only">{Present.fmt_level(r.level)}:</span>
                <span class="block font-bold truncate">{r.name}</span>
                <span :if={r.rider} class="block text-xs text-muted tabular-nums">{r.hex}</span>
              </span>
              <span class="text-sm truncate">{Present.fmt_state(r.state)}</span>
              <span class="text-sm text-right tabular-nums">{Present.fmt_distance(r.distance_m)}</span>
              <span class="text-sm text-right tabular-nums">{Present.fmt_age_short(r.last_seen_s)}</span>
            </button>
          </section>
          <p :if={@map_assets.basemap} class="px-4 pb-4 text-xs text-muted">
            Map data © OpenStreetMap contributors (ODbL), Protomaps.
          </p>
        </aside>
      </div>
    </Layouts.app>
    """
  end

  # "Watch · #000007 · STOPPED", without repeating the level as the state.
  defp drawer_subtitle(r) do
    level = to_string(r.level)

    [
      level not in ~w(ok idle) && Present.fmt_level(r.level),
      r.rider && r.hex,
      to_string(r.state) != level && Present.fmt_state(r.state)
    ]
    |> Enum.filter(& &1)
    |> Enum.join(" · ")
  end

  attr :label, :string, required: true
  attr :class, :any, default: nil
  slot :inner_block, required: true

  defp fact(assigns) do
    ~H"""
    <div class={["bg-paper px-3 py-2", @class]}>
      <dt class="text-xs text-muted">{@label}</dt>
      <dd class="font-bold">{render_slot(@inner_block)}</dd>
    </div>
    """
  end

  attr :class, :any, required: true
  attr :shore, :boolean, required: true

  # What the marks mean (spec 14.4: never colour alone): over the map on a
  # large screen, under it on a phone.
  defp legend(assigns) do
    ~H"""
    <ul class={["text-xs font-bold", @class]} aria-label="Map legend">
      <li class="flex items-center gap-2">
        <LiveCommon.level_mark level={:ok} heading={45} class="size-4" /> Riding
      </li>
      <li class="flex items-center gap-2">
        <LiveCommon.level_mark level={:ok} class="size-4" /> Stopped
      </li>
      <li class="flex items-center gap-2">
        <LiveCommon.level_mark level={:idle} class="size-4" /> Idle
      </li>
      <li class="flex items-center gap-2">
        <LiveCommon.level_mark level={:watch} class="size-4" /> Watch
      </li>
      <li class="flex items-center gap-2">
        <LiveCommon.level_mark level={:alert} class="size-4" /> Alert
      </li>
      <li class="flex items-center gap-2">
        <LiveCommon.level_mark level={:sos} class="size-4" /> SOS
      </li>
      <li class="flex items-center gap-2">
        <LiveCommon.glyph name="lifebuoy" class="size-4 text-help" /> Help coming
      </li>
      <li class="flex items-center gap-2">
        <svg viewBox="0 0 16 16" class="size-4" aria-hidden="true">
          <path d="M3 13 11 5" class="stroke-ink" stroke-width="2" stroke-dasharray="2 2" />
          <path d="M14 2 12.5 8.5 7.5 3.5z" class="fill-ink" />
        </svg>
        Drift, next 5 min
      </li>
      <li class="flex items-center gap-2">
        <svg viewBox="0 0 16 16" class="size-4" aria-hidden="true">
          <path d="M8 2 13.5 14 8 11 2.5 14z" class="fill-paper stroke-ink" stroke-width="1.5" />
        </svg>
        Not heard lately
      </li>
      <li class="flex items-center gap-2">
        <svg viewBox="0 0 16 16" class="size-4" aria-hidden="true">
          <circle cx="8" cy="8" r="6.5" class="fill-none stroke-ink" stroke-width="1.2" />
          <path
            d="M8 8 15 1"
            class="stroke-ink"
            stroke-width="2"
            stroke-linecap="round"
            stroke-dasharray="0.1 3"
          />
        </svg>
        Silent: if drifting, if riding
      </li>
      <li :if={@shore} class="w-full h-px bg-line my-0.5" aria-hidden="true"></li>
      <li :if={@shore} class="flex items-center gap-2">
        <svg viewBox="0 0 16 16" class="size-4" aria-hidden="true">
          <path d="M1 12 15 4" class="stroke-route" stroke-width="2" stroke-dasharray="3 1.5" />
        </svg>
        <LiveCommon.glyph name="ferry" class="size-4 text-route -ml-1" /> Ferry route, pier
      </li>
      <li :if={@shore} class="flex items-center gap-2">
        <LiveCommon.glyph name="anchor" class="size-4 text-ink-2" /> Marina
      </li>
      <li :if={@shore} class="flex items-center gap-2">
        <LiveCommon.glyph name="slipway" class="size-4 text-ink-2" /> Slipway
      </li>
    </ul>
    """
  end
end

defmodule StationWeb.MapLive do
  @moduledoc """
  The operator's page (spec 14.4, ADR 0128): the who-is-out board beside a
  map that keeps trouble in view. Below 1024 px they are two views, Board
  and Map, of this one page.
  """
  use StationWeb, :live_view

  alias Station.{Clock, Config, Tracker}
  alias StationWeb.{BasemapController, LiveCommon, Present}

  @flush_ms 250
  @front ~w(watch alert sos)

  @impl true
  def mount(_params, _session, socket) do
    if connected?(socket) do
      {:ok, _} = :timer.send_interval(1000, :tick)
      LiveCommon.subscribe()
    end

    view = Application.fetch_env!(:station, Present)

    socket =
      socket
      |> assign(:page_title, "Map")
      |> assign(:spot_json, Jason.encode!(Present.spot_for_map(Config.spot())))
      |> assign(:map_assets, BasemapController.assets())
      |> assign(:names_zoom, view[:names_min_zoom])
      |> assign(:pins_max, view[:edge_pins_max])
      |> assign(:marks_json, Jason.encode!(Present.marks()))
      |> assign(:selected, nil)
      |> assign(:view, :board)
      |> assign(:dirty, MapSet.new())
      |> assign(:flush_pending, false)
      |> assign(:now, Clock.utc_now())
      |> LiveCommon.assign_alerts()
      |> assign_rows()

    {:ok, socket}
  end

  @impl true
  def handle_params(params, _uri, socket) do
    # A link to a rider (from Alerts or Roster) opens the Map view.
    case Integer.parse(params["tag"] || "") do
      {id, ""} -> {:noreply, socket |> assign(:view, :map) |> select(id, true)}
      _ -> {:noreply, assign(socket, :view, if(params["view"] == "map", do: :map, else: :board))}
    end
  end

  defp assign_rows(socket) do
    rows =
      Enum.map(Tracker.all(), &Present.tag_row(&1, socket.assigns.levels, socket.assigns.now))

    assign(socket, :rows, rows)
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

  # A rider picked on the board or a pin: the map flies to them, and on a
  # phone the Map view opens.
  def handle_event("focus", %{"id" => id}, socket) do
    id = if is_binary(id), do: String.to_integer(id), else: id
    {:noreply, socket |> select(id, true) |> push_patch(to: ~p"/?view=map")}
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
    by_id = Map.new(assigns.rows, &{&1.id, &1})

    # One tile per rider (or the station) in the front row: its highest open
    # alert (list_open order), with its other open alerts in the details.
    front =
      assigns.open_alerts
      |> Enum.group_by(& &1.device_id)
      |> Enum.map(fn {_id, [top | also]} -> {top, also} end)
      |> Enum.filter(fn {top, _} -> top.level in @front end)
      |> Enum.sort_by(fn {top, _} -> Enum.find_index(assigns.open_alerts, &(&1 == top)) end)

    in_front = MapSet.new(front, fn {top, _} -> top.device_id end)

    # Every rider keeps an A to Z place; one in the front row leaves it held.
    {idle, out} =
      assigns.rows
      |> Enum.sort_by(&{String.downcase(&1.name), &1.id})
      |> Enum.split_with(&(&1.level == :idle))

    assigns =
      assign(assigns,
        by_id: by_id,
        front: front,
        in_front: in_front,
        out: out,
        idle: idle,
        sel: by_id[assigns.selected],
        top: match?([_ | _], front) && elem(hd(front), 0),
        on_water: Enum.count(assigns.rows, &(&1.state not in [nil, :idle])),
        idle_count: Enum.count(assigns.rows, &(&1.state == :idle))
      )

    ~H"""
    <Layouts.app
      flash={@flash}
      current={:map}
      view={@view}
      open={map_size(@levels)}
      alarm={@alarm}
      operator={@operator}
      can_act={@can_act}
      pin_required={@pin_required}
      wide
    >
      <section
        id="tag-list"
        aria-label="Board"
        class={[
          "absolute inset-0 overflow-y-auto overscroll-contain bg-shell lg:static lg:shrink-0 lg:w-[clamp(26rem,38vw,38rem)] lg:border-r lg:border-line",
          @view == :map && "max-lg:hidden"
        ]}
      >
        <.status levels={@levels} on_water={@on_water} idle={@idle_count} />
        <div id="open-alerts" class={["grid gap-2 px-3", @front != [] && "pt-3"]}>
          <%= for {{a, also}, i} <- Enum.with_index(@front) do %>
            <LiveCommon.alert_card
              :if={i == 0}
              alert={a}
              also={also}
              can_act={@can_act}
              plate
              row={@by_id[a.device_id]}
              now={@now}
              class="tile-in"
            />
            <.trouble_tile
              :if={i > 0}
              alert={a}
              row={@by_id[a.device_id]}
              selected={a.device_id == @selected}
              can_act={@can_act}
              now={@now}
            />
          <% end %>
        </div>
        <h2 :if={@out != []} class="flex items-baseline justify-between px-4 pt-5 pb-2 font-extrabold">
          On the water <span class="text-sm font-bold text-ink-2 tabular-nums">{length(@out)}</span>
        </h2>
        <div class="board-grid px-3">
          <%= for r <- @out do %>
            <.held_tile :if={MapSet.member?(@in_front, r.id)} row={r} />
            <.rider_tile
              :if={not MapSet.member?(@in_front, r.id)}
              row={r}
              selected={r.id == @selected}
              now={@now}
            />
          <% end %>
        </div>
        <details
          :if={@idle != []}
          id="idle-tags"
          phx-mounted={JS.ignore_attributes("open")}
          class="group mt-3"
        >
          <summary class="flex items-center gap-1.5 min-h-12 px-4 font-extrabold cursor-pointer list-none [&::-webkit-details-marker]:hidden">
            <.icon
              name="hero-chevron-right-mini"
              class="size-5 group-open:rotate-90 transition-transform"
            /> Idle
            <span class="ml-auto text-sm font-bold text-ink-2 tabular-nums">{length(@idle)}</span>
          </summary>
          <div class="board-grid px-3">
            <.rider_tile :for={r <- @idle} row={r} selected={r.id == @selected} now={@now} />
          </div>
        </details>
        <p :if={@map_assets.basemap} class="px-4 pt-4 pb-5 text-xs text-ink-2">
          Map data © OpenStreetMap contributors (ODbL), Protomaps.
        </p>
      </section>
      <div
        id="map-pane"
        class={[
          "absolute inset-0 bg-water lg:relative lg:flex-1",
          @view == :board && "map-pane-hidden"
        ]}
      >
        <div
          id="map"
          phx-hook="Map"
          phx-update="ignore"
          data-spot={@spot_json}
          data-basemap={@map_assets.basemap}
          data-glyphs={@map_assets.glyphs}
          data-sprite={@map_assets.sprite}
          data-marks={@marks_json}
          data-names-zoom={@names_zoom}
          data-pins-max={@pins_max}
          class="h-full w-full"
        >
        </div>
        <%!-- The top alert within thumb reach on the phone's Map view; the board has it otherwise. --%>
        <div
          :if={@top && is_nil(@sel)}
          data-cover
          class="lg:hidden absolute inset-x-2 bottom-2 z-10"
        >
          <LiveCommon.alert_card
            id={"dock-alert-#{@top.id}"}
            alert={@top}
            can_act={@can_act}
            plate
            row={@by_id[@top.device_id]}
            now={@now}
          />
        </div>
        <.drawer
          :if={@sel}
          sel={@sel}
          tops={@tops}
          alerts={Enum.filter(@open_alerts, &(&1.device_id == @sel.id))}
          can_act={@can_act}
          now={@now}
        />
      </div>
    </Layouts.app>
    """
  end

  attr :levels, :map, required: true
  attr :on_water, :integer, required: true
  attr :idle, :integer, required: true

  # The glance (spec 14.4): no open alerts, or who is in trouble by level.
  defp status(assigns) do
    counts = assigns.levels |> Map.values() |> Enum.frequencies()

    assigns =
      assign(assigns,
        counts: for(l <- [:sos, :alert, :watch, :info], n = counts[l], do: {l, n})
      )

    ~H"""
    <section id="tally" class="px-4 pt-3 pb-3 bg-paper border-b border-line">
      <p :if={@counts == []} class="ok-text flex items-center gap-2 text-xl font-extrabold">
        <LiveCommon.glyph name="check" class="size-6" /> No open alerts
      </p>
      <p
        :if={@counts != []}
        class="flex flex-wrap items-center gap-x-4 gap-y-1 text-xl font-extrabold"
      >
        <span :for={{l, n} <- @counts} class="inline-flex items-center gap-1.5 tabular-nums">
          <LiveCommon.level_mark level={l} glyph={l == :sos && "sos"} class="size-7" />
          {n} {Present.fmt_level(l)}
        </span>
      </p>
      <p class="mt-0.5 text-sm text-ink-2 tabular-nums">
        <b class="text-ink">{@on_water}</b> on the water · <b class="text-ink">{@idle}</b> idle
      </p>
    </section>
    """
  end

  attr :alert, :map, required: true
  attr :row, :map, default: nil
  attr :selected, :boolean, required: true
  attr :can_act, :boolean, required: true
  attr :now, DateTime, required: true

  # A rider in the front row after the first: flag colour, what and where,
  # and only the next step; the rest is in the rider panel.
  defp trouble_tile(assigns) do
    assigns = assign(assigns, :next, LiveCommon.next_step(assigns.alert))

    ~H"""
    <article
      id={"alert-#{@alert.id}"}
      phx-click="focus"
      phx-value-id={@alert.device_id}
      class={[
        "tile tile-trouble tile-in flex flex-wrap items-center gap-x-3 gap-y-2 px-3 py-2 cursor-pointer",
        Present.level_class(@alert.level),
        @selected && "tile-selected"
      ]}
    >
      <div class="flex items-start gap-2.5 min-w-0 flex-1 basis-56">
        <span class="grid place-items-center size-8 shrink-0 rounded-full bg-paper">
          <LiveCommon.level_mark
            level={@alert.level}
            glyph={Present.alert_glyph(@alert)}
            class="size-6"
          />
        </span>
        <div class="min-w-0 flex-1">
          <div class="flex items-baseline gap-2">
            <button
              phx-click="focus"
              phx-value-id={@alert.device_id}
              class="font-extrabold leading-tight truncate text-left py-2.5 -my-2.5 hover:underline cursor-pointer"
            >
              {Station.Roster.display_name(@alert.device_id)}
            </button>
            <span class="ml-auto text-sm font-bold tabular-nums shrink-0">
              {Present.fmt_age_short(max(DateTime.diff(@now, @alert.raised_at), 0))}
            </span>
          </div>
          <p class="text-sm font-bold leading-snug">
            {Present.fmt_level(@alert.level)} · {Present.alert_name(@alert)}
          </p>
          <p :if={@row && @row.distance_m} class="text-sm leading-snug tabular-nums">
            {Present.fmt_distance(@row.distance_m)} {Station.Geo.compass(@row.bearing_deg)}{step_note(
              @alert,
              @row
            )}
          </p>
        </div>
      </div>
      <button
        :if={@next == :ack}
        phx-click="ack"
        phx-value-id={@alert.id}
        disabled={not @can_act}
        class="btn-plate shrink-0 max-sm:grow"
      >
        Seen
      </button>
      <button
        :if={@next == :responding}
        phx-click="responding"
        phx-value-id={@alert.id}
        disabled={not @can_act}
        class="btn-plate shrink-0 max-sm:grow"
      >
        <LiveCommon.glyph name="lifebuoy" class="size-5" /> Responding
      </button>
      <button
        :if={@next == :resolve}
        phx-click="resolve"
        phx-value-id={@alert.id}
        disabled={not @can_act}
        data-confirm="Close this alert? Tags in SOS/ALERT get SEEN level 3."
        class="btn-plate shrink-0 max-sm:grow"
      >
        Resolved
      </button>
    </article>
    """
  end

  # After where: how long a silent rider has been unheard, then the newest step.
  defp step_note(alert, row) do
    silent = if row.stale, do: " · not heard #{Present.fmt_age_short(row.last_seen_s)}", else: ""

    step =
      cond do
        alert.responding_at -> " · Responding"
        row.responder_coming and alert.level in ~w(alert sos) -> " · Help coming"
        alert.acked_at -> " · Seen"
        true -> ""
      end

    "#{silent}#{step}"
  end

  attr :row, :map, required: true

  # The place a rider in the front row left: held, so no other tile moves.
  defp held_tile(assigns) do
    ~H"""
    <button
      id={"rider-#{@row.id}"}
      phx-click={JS.push("focus", value: %{id: @row.id})}
      aria-label={"#{@row.name}, #{Present.fmt_level(@row.level)}, at the top of the board: show on the map"}
      class="tile tile-held flex items-center gap-2.5 min-h-14 px-3 py-2 text-left cursor-pointer"
    >
      <span class="grid place-items-center size-6 shrink-0">
        <LiveCommon.level_mark level={@row.level} class="size-4" />
      </span>
      <span class="min-w-0 flex-1 text-ink-2">
        <span class="block font-bold leading-tight truncate">{@row.name}</span>
        <span class="flex items-center gap-0.5 text-sm leading-tight">
          {Present.fmt_level(@row.level)} <.icon name="hero-arrow-up-mini" class="size-4" />
        </span>
      </span>
    </button>
    """
  end

  attr :row, :map, required: true
  attr :selected, :boolean, required: true
  attr :now, DateTime, required: true

  # A rider in their A to Z place: mark, name, where; how long ago only when
  # not heard lately. INFO keeps its place in its colour (spec 14.4).
  defp rider_tile(assigns) do
    ~H"""
    <button
      id={"rider-#{@row.id}"}
      phx-click="focus"
      phx-value-id={@row.id}
      aria-pressed={to_string(@selected)}
      class={[
        "tile flex items-center gap-2.5 min-h-14 px-3 py-2 text-left cursor-pointer",
        if(@row.level == :info,
          do: Present.level_class(:info),
          else: "bg-paper text-ink hover:bg-shell"
        ),
        @row.level == :idle && "text-ink-2",
        @selected && "tile-selected"
      ]}
    >
      <span class={[
        "grid place-items-center size-6 shrink-0",
        @row.level == :info && "rounded-full bg-paper size-7"
      ]}>
        <LiveCommon.level_mark
          level={@row.level}
          heading={@row.heading}
          hollow={@row.stale}
          glyph={@row.level == :info && "info"}
          class="size-5"
        />
      </span>
      <span class="min-w-0 flex-1">
        <span class="sr-only">{Present.fmt_level(@row.level)}:</span>
        <span class="block font-bold leading-tight truncate">{@row.name}</span>
        <span :if={@row.stale} class="block text-sm leading-tight warn">
          {Present.fmt_age_short(@row.last_seen_s)} ago
        </span>
        <span
          :if={not @row.stale}
          class={[
            "block text-sm leading-tight tabular-nums truncate",
            @row.level != :info && "text-ink-2"
          ]}
        >
          {Present.fmt_distance(@row.distance_m)}{@row.bearing_deg &&
            " #{Station.Geo.compass(@row.bearing_deg)}"}
        </span>
      </span>
    </button>
    """
  end

  attr :sel, :map, required: true
  attr :tops, :map, required: true
  attr :alerts, :list, required: true, doc: "the rider's open alerts, highest first"
  attr :can_act, :boolean, required: true
  attr :now, DateTime, required: true

  # The rider panel (spec 14.4, ADR 0128), over the map's corner or as a sheet
  # on a phone: where, when heard and battery first, the rider's open alerts
  # with their actions, then what the tag confirmed; the radio under More.
  defp drawer(assigns) do
    ~H"""
    <section
      id="drawer"
      data-cover
      aria-label={"Rider #{@sel.name}"}
      class="absolute z-20 bg-paper overflow-y-auto overscroll-contain max-lg:inset-x-0 max-lg:bottom-0 max-lg:max-h-[min(70%,34rem)] max-lg:rounded-t-xl lg:top-3 lg:left-3 lg:w-[26rem] lg:max-h-[calc(100%-1.5rem)] lg:rounded-lg shadow-[0_2px_4px_rgb(15_34_51/0.18),0_10px_28px_rgb(15_34_51/0.16)]"
    >
      <div class="flex items-start gap-3 px-4 pt-3">
        <LiveCommon.level_mark
          level={@sel.level}
          glyph={@tops[@sel.id] && Present.alert_glyph(@tops[@sel.id])}
          class="size-11 shrink-0 mt-0.5"
        />
        <div class="min-w-0 flex-1 pt-0.5">
          <h2 class="text-2xl font-extrabold leading-tight truncate">{@sel.name}</h2>
          <p class="text-sm font-bold text-ink-2">{drawer_subtitle(@sel)}</p>
        </div>
        <button
          phx-click="close_drawer"
          class="-mr-2 size-11 grid place-items-center rounded-md hover:bg-shell cursor-pointer"
          aria-label="Close"
        >
          <.icon name="hero-x-mark" class="size-6" />
        </button>
      </div>
      <dl class="grid grid-cols-[1fr_auto_auto] gap-x-5 px-4 pt-3 pb-3 tabular-nums">
        <div>
          <dt class="text-xs font-bold text-ink-2">From station</dt>
          <dd class="flex items-center gap-1 text-lg font-extrabold whitespace-nowrap">
            <span
              :if={@sel.bearing_deg}
              class="inline-flex"
              style={"transform: rotate(#{round(@sel.bearing_deg)}deg)"}
            >
              <.icon name="hero-arrow-up-mini" class="size-5" />
            </span>
            {Present.fmt_distance(@sel.distance_m)} {@sel.bearing_deg &&
              Station.Geo.compass(@sel.bearing_deg)}
          </dd>
        </div>
        <div>
          <dt class="text-xs font-bold text-ink-2">Heard</dt>
          <dd class="text-lg font-extrabold whitespace-nowrap">
            <span class={@sel.stale && "warn"}>{Present.fmt_age_short(@sel.last_seen_s)} ago</span>
          </dd>
        </div>
        <div>
          <dt class="text-xs font-bold text-ink-2">Battery</dt>
          <dd class="text-lg font-extrabold">
            <span class={@sel.low_battery && "warn"}>{Present.fmt_battery(@sel.battery)}</span>
          </dd>
        </div>
      </dl>
      <div :if={@alerts != []} class="mx-4 mb-2 divide-y divide-line border-y border-line">
        <LiveCommon.alert_card
          :for={a <- @alerts}
          id={"drawer-alert-#{a.id}"}
          alert={a}
          can_act={@can_act}
          row={@sel}
          now={@now}
          flat
        />
      </div>
      <div class="px-4 space-y-1 text-sm">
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
        <p :if={@sel.area} id="drawer-area" class="flex items-center gap-1.5">
          <LiveCommon.glyph name="tower" class="size-5 shrink-0" />
          {Present.fmt_area(@sel.area)}
        </p>
        <p :if={@sel.via} class="flex items-center gap-1.5 font-bold">
          <LiveCommon.glyph name="tower" class="size-5 shrink-0" /> Heard {Present.fmt_via(@sel.via)}.
        </p>
        <LiveCommon.evidence :if={@sel.evidence && @alerts == []} row={@sel} />
      </div>
      <details id="drawer-more" phx-mounted={JS.ignore_attributes("open")} class="group px-4 pb-3">
        <summary class="inline-flex items-center gap-1 min-h-11 text-sm font-bold underline underline-offset-3 cursor-pointer list-none [&::-webkit-details-marker]:hidden">
          <.icon
            name="hero-chevron-right-mini"
            class="size-4 group-open:rotate-90 transition-transform"
          /> Radio and tag
        </summary>
        <dl class="grid grid-cols-2 gap-px bg-line border border-line rounded-lg overflow-hidden text-sm tabular-nums">
          <.fact label="Tag">{@sel.hex}</.fact>
          <.fact label="Time in state">
            {if @sel.time_in_state_capped, do: "over "}{Present.fmt_age(@sel.time_in_state_s)}
          </.fact>
          <.fact label="Last seen">{Present.fmt_age(@sel.last_seen_s)} ago</.fact>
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
        <p :for={{rid, s} <- @sel.seen_by} class="mt-2 text-sm">
          Mobile {Station.Roster.format_id(rid)} answered level {s.level}.
        </p>
      </details>
    </section>
    """
  end

  # "Watch · Stopped", without repeating the level as the state.
  # A silent rider's state is only what it was when last heard.
  defp drawer_subtitle(r) do
    level = to_string(r.level)
    state = Present.state_word(r.state)

    [
      level not in ~w(ok idle) && Present.fmt_level(r.level),
      to_string(r.state) != level &&
        if(r.stale, do: "Last heard #{String.downcase(state)}", else: state),
      r.speed_mps && r.state == :riding && "#{Float.round(r.speed_mps * 1.0, 1)} m/s"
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
      <dt class="text-xs text-ink-2">{@label}</dt>
      <dd class="font-bold">{render_slot(@inner_block)}</dd>
    </div>
    """
  end
end

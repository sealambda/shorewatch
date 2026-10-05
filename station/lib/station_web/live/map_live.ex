defmodule StationWeb.MapLive do
  @moduledoc "Live map, the default page (spec 14.4)."
  use StationWeb, :live_view

  alias Station.{Clock, Config, Tracker}
  alias StationWeb.{BasemapController, LiveCommon, Present}

  @flush_ms 250

  @impl true
  def mount(_params, _session, socket) do
    if connected?(socket) do
      LiveCommon.subscribe()
      :timer.send_interval(1000, :tick)
    end

    socket =
      socket
      |> assign(:page_title, "Map")
      |> assign(:spot_json, Jason.encode!(Present.spot_for_map(Config.spot())))
      |> assign(:map_assets, BasemapController.assets())
      |> assign(:selected, nil)
      |> assign(:dirty, MapSet.new())
      |> assign(:flush_pending, false)
      |> assign(:now_ms, Clock.now_ms())
      |> LiveCommon.assign_alerts()
      |> assign_rows()

    {:ok, socket}
  end

  @impl true
  def handle_params(params, _uri, socket) do
    case Integer.parse(params["tag"] || "") do
      {id, ""} ->
        {:noreply, socket |> assign(:selected, id) |> push_event("select", %{id: id, fly: true})}

      _ ->
        {:noreply, socket}
    end
  end

  defp assign_rows(socket) do
    rows =
      Enum.map(Tracker.all(), &Present.tag_row(&1, socket.assigns.levels, socket.assigns.now_ms))

    assign(socket, :rows, Present.sort_rows(rows))
  end

  defp vms(socket, tags), do: Enum.map(tags, &Present.tag_vm(&1, socket.assigns.levels))

  @impl true
  def handle_event("map_ready", _params, socket) do
    {:noreply, push_event(socket, "tags", %{tags: vms(socket, Tracker.all()), replace: true})}
  end

  def handle_event("select", %{"id" => id}, socket) do
    {:noreply, socket |> assign(:selected, id) |> push_event("select", %{id: id, fly: false})}
  end

  def handle_event("focus", %{"id" => id}, socket) do
    id = if is_binary(id), do: String.to_integer(id), else: id
    {:noreply, socket |> assign(:selected, id) |> push_event("select", %{id: id, fly: true})}
  end

  def handle_event("close_drawer", _params, socket),
    do: {:noreply, assign(socket, :selected, nil)}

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

    {:noreply,
     socket
     |> push_event("tags", %{tags: vms(socket, tags)})
     |> assign(dirty: MapSet.new(), flush_pending: false)
     |> assign_rows()}
  end

  def handle_info({:alert, alert}, socket) do
    before = MapSet.new(socket.assigns.open_alerts, & &1.id)
    socket = LiveCommon.assign_alerts(socket)

    socket =
      if is_nil(alert.resolved_at) and not MapSet.member?(before, alert.id) and
           alert.level != "info" do
        push_event(socket, "chime", %{level: alert.level})
      else
        socket
      end

    {:noreply, socket |> push_all() |> assign_rows()}
  end

  def handle_info({:alarm, level}, socket), do: {:noreply, assign(socket, :alarm, level)}
  def handle_info(:roster_changed, socket), do: {:noreply, socket |> push_all() |> assign_rows()}

  def handle_info({:spot_changed, spot}, socket) do
    {:noreply,
     socket
     |> assign(:spot_json, Jason.encode!(Present.spot_for_map(spot)))
     |> push_navigate(to: ~p"/")}
  end

  def handle_info(:tick, socket),
    do: {:noreply, socket |> assign(:now_ms, Clock.now_ms()) |> assign_rows()}

  def handle_info(_msg, socket), do: {:noreply, socket}

  defp push_all(socket),
    do: push_event(socket, "tags", %{tags: vms(socket, Tracker.all()), replace: true})

  @impl true
  def render(assigns) do
    assigns = assign(assigns, :sel, Enum.find(assigns.rows, &(&1.id == assigns.selected)))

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
      <div class="flex flex-col lg:flex-row lg:h-[calc(100vh-82px)]">
        <div
          id="map"
          phx-hook="Map"
          phx-update="ignore"
          data-spot={@spot_json}
          data-basemap={@map_assets.basemap}
          data-glyphs={@map_assets.glyphs}
          data-sprite={@map_assets.sprite}
          class="h-[55vh] lg:h-full lg:flex-1 bg-neutral-900"
        >
        </div>
        <aside class="lg:w-[26rem] lg:overflow-y-auto p-2 space-y-2 border-l-2 border-white/30">
          <section :if={@sel} id="drawer" class="border-2 border-white p-3 space-y-1 bg-neutral-900">
            <div class="flex items-center gap-2">
              <h2 class="text-xl font-black">{@sel.name}</h2>
              <LiveCommon.level_badge level={@sel.level} />
              <button
                phx-click="close_drawer"
                class="ml-auto text-2xl leading-none"
                aria-label="Close"
              >×</button>
            </div>
            <dl class="grid grid-cols-2 gap-x-3 text-base">
              <dt>Tag</dt><dd class="font-bold">{@sel.hex}</dd>
              <dt>State</dt><dd class="font-bold">{Present.fmt_state(@sel.state)}</dd>
              <dt>Time in state</dt><dd>{Present.fmt_age(@sel.time_in_state_s)}</dd>
              <dt>Battery</dt><dd class={@sel.low_battery && "text-yellow-300 font-bold"}>
                {Present.fmt_battery(@sel.battery)}
              </dd>
              <dt>Last seen</dt><dd>{Present.fmt_age(@sel.last_seen_s)} ago</dd>
              <dt>RSSI / SNR</dt><dd>
                {Present.fmt_db(@sel.rssi)} dBm / {Present.fmt_db(@sel.snr)} dB
              </dd>
              <dt>From station</dt><dd class="font-bold">
                {Present.fmt_distance(@sel.distance_m)} · {Present.fmt_bearing(@sel.bearing_deg)}
              </dd>
              <dt>Fix</dt><dd>
                {cond do
                  @sel.fix_valid -> "valid"
                  not @sel.has_position -> "no fix since boot"
                  true -> "last known (#{@sel.fix_age_s} s)"
                end}
              </dd>
              <dt>Delivery</dt><dd>{Present.fmt_pct(@sel.delivery)}</dd>
            </dl>
            <p :if={@sel.responder_coming} class="font-bold text-green-300">
              Tag confirms: rider knows help is coming.
            </p>
            <p :if={@sel.seen_received and not @sel.responder_coming} class="font-bold">
              Tag confirms: SEEN received.
            </p>
            <p :if={@sel.impact} class="font-bold text-orange-300">Impact detected.</p>
            <p :for={{rid, s} <- @sel.seen_by} class="text-sm">
              Mobile {Station.Roster.format_id(rid)} answered level {s.level}.
            </p>
          </section>

          <section id="open-alerts" class="space-y-2">
            <p :if={@open_alerts == []} class="text-green-400 font-bold">No open alerts.</p>
            <LiveCommon.alert_card :for={a <- @open_alerts} alert={a} can_act={@can_act} />
          </section>

          <section id="tag-list">
            <h2 class="font-black mt-3 mb-1">Riders ({length(@rows)})</h2>
            <button
              :for={r <- @rows}
              phx-click="focus"
              phx-value-id={r.id}
              class="w-full flex items-center gap-2 py-1 border-b border-white/20 text-left"
            >
              <LiveCommon.level_badge level={r.level} />
              <span class="font-bold">{r.name}</span>
              <span class="text-sm">{Present.fmt_state(r.state)}</span>
              <span class="ml-auto text-sm">{Present.fmt_age(r.last_seen_s)}</span>
            </button>
          </section>
          <p :if={@map_assets.basemap} class="text-xs text-white/60">
            Map data © OpenStreetMap contributors (ODbL), Protomaps.
          </p>
        </aside>
      </div>
    </Layouts.app>
    """
  end
end

defmodule StationWeb.AlertsLive do
  @moduledoc "Open and recent alerts with their actions, plus the audit log tail (spec 14.4)."
  use StationWeb, :live_view

  alias Station.{Alerts, Clock, Events}
  alias StationWeb.{LiveCommon, Present}

  @impl true
  def mount(_params, _session, socket) do
    if connected?(socket) do
      # Ages on the cards and the log move on by themselves (ADR 0109).
      {:ok, _} = :timer.send_interval(1000, :tick)
      LiveCommon.subscribe(["events"])
    end

    {:ok,
     socket
     |> assign(page_title: "Alerts", now: Clock.utc_now())
     |> LiveCommon.assign_alerts()
     |> assign_history()}
  end

  defp assign_history(socket) do
    socket
    |> assign(recent: Alerts.list_recent(30), events: Events.recent(40))
    |> assign_rows()
  end

  # Where each rider with an open alert is, for the cards (spec 14.4).
  defp assign_rows(socket) do
    %{open_alerts: open, levels: levels, now: now} = socket.assigns

    rows =
      for id <- open |> Enum.map(& &1.device_id) |> Enum.uniq(),
          tag = Station.Tracker.get(id),
          into: %{},
          do: {id, Present.tag_row(tag, levels, now)}

    assign(socket, :rows, rows)
  end

  @impl true
  def handle_event(event, params, socket) when event in ~w(ack responding resolve) do
    {:noreply, socket} = LiveCommon.handle_alert_event(event, params, socket)
    {:noreply, assign_history(socket)}
  end

  def handle_event("focus", %{"id" => id}, socket),
    do: {:noreply, push_navigate(socket, to: ~p"/?#{[tag: id]}")}

  @impl true
  def handle_info({:alert, alert}, socket),
    do: {:noreply, socket |> LiveCommon.on_alert(alert) |> assign_history()}

  def handle_info({:alarm, level}, socket), do: {:noreply, assign(socket, :alarm, level)}

  def handle_info(:tick, socket),
    do: {:noreply, socket |> assign(:now, Clock.utc_now()) |> assign_rows()}

  def handle_info({:event, _}, socket), do: {:noreply, assign(socket, :events, Events.recent(40))}
  def handle_info(_msg, socket), do: {:noreply, socket}

  @impl true
  def render(assigns) do
    ~H"""
    <Layouts.app
      flash={@flash}
      current={:alerts}
      open={map_size(@levels)}
      alarm={@alarm}
      operator={@operator}
      can_act={@can_act}
      pin_required={@pin_required}
    >
      <h1 class="flex flex-wrap items-baseline gap-x-3 text-2xl font-extrabold">
        Open alerts
        <span :if={@open_alerts != []} class="text-base font-bold text-ink-2 tabular-nums">
          {length(@open_alerts)} for {map_size(@levels)} {if map_size(@levels) == 1,
            do: "rider",
            else: "riders"}
        </span>
      </h1>
      <div :if={@open_alerts == []} class="mt-3 panel">
        <p class="ok-text flex items-center gap-2 text-lg">
          <LiveCommon.glyph name="check" class="size-5" /> No open alerts.
        </p>
        <p class="mt-1 text-sm text-ink-2">
          A new alert appears here and on the board, with its rider in the front row, and sounds on every page.
        </p>
      </div>
      <div id="open-alerts" class="mt-3 space-y-2">
        <LiveCommon.alert_card
          :for={{a, i} <- Enum.with_index(@open_alerts)}
          alert={a}
          can_act={@can_act}
          plate={i == 0}
          row={@rows[a.device_id]}
          now={@now}
        />
      </div>

      <h2 class="flex items-baseline gap-3 text-xl font-extrabold mt-8 mb-2">
        Recently closed
        <span class="text-sm font-bold text-ink-2 tabular-nums">{length(@recent)}</span>
      </h2>
      <p :if={@recent == []} class="text-sm text-ink-2">Nothing closed yet today.</p>
      <div id="recent-alerts" class="grid gap-1.5 sm:grid-cols-2">
        <LiveCommon.alert_card :for={a <- @recent} alert={a} now={@now} compact />
      </div>

      <details id="log" phx-mounted={JS.ignore_attributes("open")} class="group mt-8">
        <summary class="flex items-center gap-1.5 min-h-11 text-xl font-extrabold cursor-pointer list-none [&::-webkit-details-marker]:hidden">
          <.icon name="hero-chevron-right" class="size-5 group-open:rotate-90 transition-transform" />
          Log <span class="text-sm font-bold text-ink-2">the last {length(@events)} events</span>
        </summary>
        <ol id="events" class="mt-1 text-sm tabular-nums divide-y divide-line border-y border-line">
          <li :for={e <- @events} class="py-1.5 break-words">
            <b>{e.kind}</b>
            <span :for={{k, v} <- Present.event_fields(e.payload)} class="text-ink-2">
              · {k} <span class="text-ink">{v}</span>
            </span>
            <span class="block text-xs text-ink-2">
              {Present.fmt_ago(e.ts, @now)} · <LiveCommon.stamp id={"event-#{e.id}"} at={e.ts} />
            </span>
          </li>
        </ol>
      </details>
    </Layouts.app>
    """
  end
end

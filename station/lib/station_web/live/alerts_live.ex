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

  defp assign_history(socket),
    do: assign(socket, recent: Alerts.list_recent(30), events: Events.recent(40))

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
  def handle_info(:tick, socket), do: {:noreply, assign(socket, :now, Clock.utc_now())}
  def handle_info({:event, _}, socket), do: {:noreply, assign(socket, :events, Events.recent(40))}
  def handle_info(_msg, socket), do: {:noreply, socket}

  @impl true
  def render(assigns) do
    ~H"""
    <Layouts.app
      flash={@flash}
      current={:alerts}
      alarm={@alarm}
      operator={@operator}
      can_act={@can_act}
      pin_required={@pin_required}
    >
      <h1 class="text-2xl font-extrabold mb-3">Open alerts</h1>
      <p :if={@open_alerts == []} class="ok-text">No open alerts.</p>
      <div id="open-alerts" class="space-y-2">
        <LiveCommon.alert_card
          :for={{a, i} <- Enum.with_index(@open_alerts)}
          alert={a}
          can_act={@can_act}
          plate={i == 0}
          now={@now}
        />
      </div>

      <h2 class="text-xl font-extrabold mt-6 mb-2">Recently closed</h2>
      <div id="recent-alerts" class="space-y-1">
        <LiveCommon.alert_card :for={a <- @recent} alert={a} now={@now} compact />
      </div>

      <h2 class="text-xl font-extrabold mt-6 mb-2">Log</h2>
      <ul id="events" class="text-sm font-mono space-y-0.5">
        <li :for={e <- @events}>
          {Present.fmt_ago(e.ts, @now)} · <LiveCommon.stamp id={"event-#{e.id}"} at={e.ts} />
          <b>{e.kind}</b>
          {Jason.encode!(e.payload)}
        </li>
      </ul>
    </Layouts.app>
    """
  end
end

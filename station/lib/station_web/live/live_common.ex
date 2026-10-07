defmodule StationWeb.LiveCommon do
  @moduledoc "Subscriptions, alert actions and components shared by the LiveViews."
  use StationWeb, :html

  alias Station.Alerts
  alias StationWeb.{OperatorAuth, Present}

  def subscribe do
    for topic <- ~w(tags alerts alarm roster config) do
      Phoenix.PubSub.subscribe(Station.PubSub, topic)
    end
  end

  @doc "Assigns open alerts, per-device levels and the alarm state."
  def assign_alerts(socket) do
    open = Alerts.list_open()

    socket
    |> Phoenix.Component.assign(:open_alerts, open)
    |> Phoenix.Component.assign(:levels, Present.levels_by_device(open))
    |> Phoenix.Component.assign(:alarm, Station.Alarm.current())
  end

  @doc """
  Re-assigns the open alerts after an `{:alert, alert}` broadcast and, when it
  is a newly raised WATCH, ALERT or SOS, pushes the browser chime (spec 14.2).
  Every page does this, so a WATCH, which has no physical alarm, is heard
  whichever page the operator has open.
  """
  def on_alert(socket, alert) do
    before = MapSet.new(socket.assigns[:open_alerts] || [], & &1.id)
    socket = assign_alerts(socket)

    if is_nil(alert.resolved_at) and alert.level != "info" and
         not MapSet.member?(before, alert.id) do
      Phoenix.LiveView.push_event(socket, "chime", %{level: alert.level})
    else
      socket
    end
  end

  @doc "Handles ack / responding / resolve events (PIN-gated)."
  def handle_alert_event(event, %{"id" => id} = params, socket) do
    OperatorAuth.guarded(socket, fn ->
      actor = OperatorAuth.actor(socket)

      result =
        case event do
          "ack" -> Alerts.ack(id, actor)
          "responding" -> Alerts.responding(id, actor)
          "resolve" -> Alerts.resolve(id, actor, blank_to_nil(params["notes"]))
        end

      socket =
        case result do
          {:ok, _} ->
            socket

          {:error, :not_found} ->
            Phoenix.LiveView.put_flash(socket, :error, "Alert already closed")
        end

      {:noreply, assign_alerts(socket)}
    end)
  end

  defp blank_to_nil(nil), do: nil
  defp blank_to_nil(s), do: if(String.trim(s) == "", do: nil, else: s)

  attr :alert, :map, required: true
  attr :can_act, :boolean, default: true
  attr :compact, :boolean, default: false

  def alert_card(assigns) do
    ~H"""
    <div
      id={"alert-#{@alert.id}"}
      class={["rounded border-2 border-white/40 p-3", Present.level_class(@alert.level)]}
    >
      <div class="flex items-baseline gap-2 flex-wrap">
        <span class="font-black uppercase">{@alert.level}</span>
        <span class="font-bold">{Present.rule_name(@alert.rule)}</span>
        <button
          phx-click="focus"
          phx-value-id={@alert.device_id}
          class="font-black underline text-lg"
        >
          {Station.Roster.display_name(@alert.device_id)}
        </button>
        <span class="text-sm ml-auto">raised {Present.fmt_time(@alert.raised_at)}</span>
      </div>
      <div class="text-sm mt-1">
        <span :if={@alert.acked_at}>Seen {Present.fmt_time(@alert.acked_at)} by {@alert.actor}.</span>
        <span :if={@alert.responding_at} class="font-bold">Responding since {Present.fmt_time(
          @alert.responding_at
        )}.</span>
        <span :if={@alert.notes}>{@alert.notes}</span>
      </div>
      <div :if={not @compact} class="flex gap-2 mt-2 flex-wrap">
        <button
          :if={is_nil(@alert.acked_at)}
          phx-click="ack"
          phx-value-id={@alert.id}
          disabled={not @can_act}
          class="btn-act"
        >
          Seen
        </button>
        <button
          :if={is_nil(@alert.responding_at) and @alert.rule != "radio_down"}
          phx-click="responding"
          phx-value-id={@alert.id}
          disabled={not @can_act}
          class="btn-act"
        >
          Responding
        </button>
        <button
          phx-click="resolve"
          phx-value-id={@alert.id}
          disabled={not @can_act}
          data-confirm="Close this alert? Tags in SOS/ALERT get SEEN level 3."
          class="btn-act"
        >
          Resolved
        </button>
      </div>
    </div>
    """
  end

  attr :level, :any, required: true

  def level_badge(assigns) do
    ~H"""
    <span class={["px-2 py-0.5 rounded font-black uppercase text-xs", Present.level_class(@level)]}>
      {@level}
    </span>
    """
  end
end

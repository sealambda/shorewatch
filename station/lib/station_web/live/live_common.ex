defmodule StationWeb.LiveCommon do
  @moduledoc "Subscriptions, alert actions and components shared by the LiveViews."
  use StationWeb, :html

  alias Station.Alerts
  alias Station.Rules.Engine
  alias StationWeb.{OperatorAuth, Present}

  def subscribe(extra \\ []) do
    # A page that silently missed alerts would be worse than one that crashes
    # and remounts, so a failed subscription raises.
    for topic <- ~w(tags alerts alarm roster config) ++ extra do
      :ok = Phoenix.PubSub.subscribe(Station.PubSub, topic)
    end

    :ok
  end

  @doc "Assigns open alerts, per-device levels and the alarm state."
  def assign_alerts(socket) do
    open = Alerts.list_open()

    socket
    |> Phoenix.Component.assign(:open_alerts, open)
    |> Phoenix.Component.assign(:levels, Present.levels_by_device(open))
    |> Phoenix.Component.assign(:tops, Present.top_alerts(open))
    |> Phoenix.Component.assign(:rules, Present.rules_by_device(open))
    |> Phoenix.Component.assign(:alarm, Station.Alarm.current())
  end

  @doc """
  Re-assigns the open alerts after an `{:alert, alert}` broadcast and, when it
  is a newly raised WATCH, ALERT or SOS, or an open alert escalated to one,
  pushes the browser chime (spec 14.2). Every page does this, so a WATCH,
  which has no physical alarm, is heard whichever page the operator has open.
  Low battery escalating from INFO to WATCH must be heard (ADR 0090).
  """
  def on_alert(socket, alert) do
    before = Map.new(socket.assigns[:open_alerts] || [], &{&1.id, &1.level})
    socket = assign_alerts(socket)
    was = Map.get(before, alert.id)

    if is_nil(alert.resolved_at) and alert.level != "info" and
         (was == nil or rank(alert.level) > rank(was)) do
      Phoenix.LiveView.push_event(socket, "chime", %{level: alert.level})
    else
      socket
    end
  end

  defp rank(level), do: Engine.level_rank(String.to_existing_atom(level))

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

  @doc """
  What the station knew when it last heard a silent tag (ADR 0091): facts for
  the operator, who tells a dead battery from a submerged antenna, not a rule.
  """
  attr :row, :map, required: true
  attr :class, :any, default: nil

  def evidence(assigns) do
    ~H"""
    <div class={["text-sm", @class]}>
      <p class="font-bold">Last heard {Present.fmt_age(@row.last_seen_s)} ago:</p>
      <ul class="list-disc pl-5">
        <li :for={line <- @row.evidence}>{line}</li>
      </ul>
    </div>
    """
  end

  attr :alert, :map, required: true
  attr :can_act, :boolean, default: true
  attr :compact, :boolean, default: false
  attr :plate, :boolean, default: false, doc: "the reversed plate: the one most urgent alert"
  attr :row, :map, default: nil, doc: "the tag's row, for distance, bearing and flags"
  attr :also, :list, default: [], doc: "the rider's other open alerts, shown as one line"
  attr :now, DateTime, default: nil, doc: "the page clock, for the alert's age"

  def alert_card(assigns) do
    a = assigns.alert

    assigns =
      assign(assigns,
        next: next_action(a),
        help_confirmed:
          assigns.row != nil and assigns.row.responder_coming == true and
            is_nil(a.responding_at) and a.level in ~w(alert sos)
      )

    ~H"""
    <div
      id={"alert-#{@alert.id}"}
      class={[
        "rounded-lg",
        @compact && "px-3 py-2.5 bg-paper border border-line",
        (not @compact and @plate) &&
          [
            "p-4 shadow-[0_2px_4px_rgb(15_34_51/0.18),0_10px_28px_rgb(15_34_51/0.16)]",
            Present.level_class(@alert.level)
          ],
        (not @compact and not @plate) && "p-4 bg-paper border border-line"
      ]}
    >
      <div class="flex items-start gap-3">
        <span class={[
          "grid place-items-center shrink-0 rounded-full",
          if(@compact, do: "size-8", else: "size-11 bg-paper"),
          @compact && @alert.resolved_at && "opacity-60"
        ]}>
          <.level_mark
            level={@alert.level}
            glyph={Present.alert_glyph(@alert)}
            class={if @compact, do: "size-7", else: "size-9"}
          />
        </span>
        <div class="min-w-0 flex-1">
          <div class="flex items-baseline gap-2">
            <button
              phx-click="focus"
              phx-value-id={@alert.device_id}
              class={[
                "font-extrabold leading-tight truncate hover:underline cursor-pointer text-left py-3 -my-3",
                if(@compact, do: "text-base", else: "text-xl")
              ]}
            >
              {Station.Roster.display_name(@alert.device_id)}
            </button>
            <%!-- Full strength on a plate: 80% of paper on blue or red falls below 4.5:1. --%>
            <span
              :if={@now}
              class={["ml-auto text-sm font-bold tabular-nums shrink-0", not @plate && "opacity-80"]}
            >
              {Present.fmt_ago(@alert.raised_at, @now)}
            </span>
          </div>
          <p class="text-sm font-bold">
            {Present.fmt_level(@alert.level)} · {Present.alert_name(@alert)}<span :if={
              @row && @row.distance_m
            }> · {Present.fmt_distance(@row.distance_m)} {Station.Geo.compass(@row.bearing_deg)}</span>
          </p>
          <p class="text-sm">
            Raised <.stamp id={"alert-#{@alert.id}-raised"} at={@alert.raised_at} />
          </p>
          <p :if={@row && @row.via && is_nil(@alert.resolved_at)} class="text-sm">
            {Present.fmt_via(@row.via)}
          </p>
        </div>
      </div>
      <div
        :if={
          @alert.acked_at || @alert.responding_at || @alert.notes || @help_confirmed || @also != [] ||
            (@row && @row.evidence)
        }
        class="mt-2 text-sm space-y-0.5"
      >
        <p :if={@alert.acked_at} class="flex items-center gap-1.5">
          <.glyph name="check" class="size-4 shrink-0" />
          <span>
            Seen{if @now, do: " #{Present.fmt_ago(@alert.acked_at, @now)}"} by {@alert.actor} ·
            <.stamp id={"alert-#{@alert.id}-seen"} at={@alert.acked_at} />
          </span>
        </p>
        <p :if={@alert.responding_at} class="flex items-center gap-1.5 font-bold">
          <.glyph name="lifebuoy" class="size-4 shrink-0" />
          <span>
            Responding{if @now, do: " since #{Present.fmt_ago(@alert.responding_at, @now)}"} ·
            <.stamp id={"alert-#{@alert.id}-responding"} at={@alert.responding_at} />
          </span>
        </p>
        <p :if={@help_confirmed} class="flex items-center gap-1.5 font-bold">
          <.glyph name="lifebuoy" class="size-4 shrink-0" />
          Tag confirms help is coming: a responder answered.
        </p>
        <p :if={@alert.notes}>{@alert.notes}</p>
        <.evidence :if={@row && @row.evidence} row={@row} />
        <p :if={@also != []}>
          Also open: {Enum.map_join(@also, ", ", fn x ->
            "#{Present.fmt_level(x.level)} · #{Present.alert_name(x)}"
          end)}.
        </p>
      </div>
      <%!-- On a phone the steps fill the row (one row from 390 px), never a stranded button. --%>
      <div :if={not @compact} class="flex gap-2 mt-3 flex-wrap max-sm:*:grow max-sm:*:px-3">
        <button
          :if={is_nil(@alert.acked_at)}
          phx-click="ack"
          phx-value-id={@alert.id}
          disabled={not @can_act}
          class={btn(@plate, @next == :ack)}
        >
          Seen
        </button>
        <button
          :if={is_nil(@alert.responding_at) and @alert.rule not in ~w(radio_down storage_down)}
          phx-click="responding"
          phx-value-id={@alert.id}
          disabled={not @can_act}
          class={btn(@plate, @next == :responding)}
        >
          <.glyph name="lifebuoy" class="size-5" /> Responding
        </button>
        <button
          phx-click="resolve"
          phx-value-id={@alert.id}
          disabled={not @can_act}
          data-confirm="Close this alert? Tags in SOS/ALERT get SEEN level 3."
          class={btn(@plate, @next == :resolve)}
        >
          Resolved
        </button>
      </div>
    </div>
    """
  end

  # The operator flow's next step (spec 14.3) is the filled button.
  defp next_action(a) do
    cond do
      is_nil(a.acked_at) -> :ack
      is_nil(a.responding_at) and a.rule not in ~w(radio_down storage_down) -> :responding
      true -> :resolve
    end
  end

  defp btn(true, true), do: "btn-plate"
  defp btn(true, false), do: "btn-plate-ghost"
  defp btn(false, true), do: "btn-hc"
  defp btn(false, false), do: "btn-act"

  attr :id, :string, required: true
  attr :at, DateTime, required: true

  @doc """
  A time as the viewer's local clock and UTC, the radio standard (spec 14.4,
  ADR 0109). The LocalTime hook fills in the local part; without JavaScript,
  or for a viewer in UTC, only UTC shows.
  """
  def stamp(assigns) do
    ~H"""
    <span class="tabular-nums whitespace-nowrap"><time
      id={@id}
      datetime={DateTime.to_iso8601(@at)}
      phx-hook="LocalTime"
      phx-update="ignore"
    ></time>{Present.fmt_time(@at)} UTC</span>
    """
  end

  attr :level, :any, required: true

  @doc "Level as mark and word: never colour alone (spec 14.4)."
  def level_badge(assigns) do
    ~H"""
    <span class="inline-flex items-center gap-1.5 font-bold text-xs uppercase tracking-wide">
      <.level_mark level={@level} class="size-4 shrink-0" />
      <span class={to_string(@level) in ~w(ok idle) && "text-muted"}>{Present.fmt_level(@level)}</span>
    </span>
    """
  end

  attr :level, :any, required: true
  attr :glyph, :string, default: nil, doc: "a glyph name, or \"sos\" for the letters"
  attr :heading, :any, default: nil, doc: "degrees; an OK tag with a heading is a chevron"
  attr :class, :any, default: "size-5"

  @doc "A level's shape, with the open alert's glyph inside: the map marker in HTML."
  def level_mark(assigns) do
    {shape_cls, glyph_cls} = Present.level_mark_class(assigns.level)
    ok? = to_string(assigns.level) == "ok"

    assigns =
      assign(assigns,
        shape:
          if(ok? and is_nil(assigns.heading),
            do: Present.marks().shapes["dot"],
            else: Present.shape_path(assigns.level)
          ),
        shape_cls: shape_cls,
        glyph_cls: glyph_cls,
        gpath: assigns.glyph && assigns.glyph != "sos" && Present.glyph_path(assigns.glyph),
        gtransform: glyph_transform(assigns.level),
        rotate: ok? && assigns.heading
      )

    ~H"""
    <svg
      viewBox="0 0 32 32"
      class={@class}
      aria-hidden="true"
      style={@rotate && "transform: rotate(#{@rotate}deg)"}
    >
      <path d={@shape} class={@shape_cls} stroke-width="2" stroke-linejoin="round" />
      <text
        :if={@glyph == "sos"}
        x="16"
        y="19.4"
        text-anchor="middle"
        font-size="9.5"
        font-weight="800"
        class="fill-paper"
      >
        SOS
      </text>
      <path
        :if={@gpath}
        d={@gpath}
        transform={@gtransform}
        fill="none"
        class={@glyph_cls}
        stroke-width="2.75"
        stroke-linecap="round"
        stroke-linejoin="round"
      />
    </svg>
    """
  end

  # Centre a 24-unit glyph in the 32-unit shape; the triangle's centre sits low.
  defp glyph_transform(level) do
    case to_string(level) do
      "watch" -> "translate(10.25 13.25) scale(0.48)"
      "alert" -> "translate(9.5 9.5) scale(0.54)"
      _ -> "translate(8.8 8.8) scale(0.6)"
    end
  end

  attr :name, :string, required: true
  attr :class, :any, default: "size-5"

  @doc "One of the stroked glyphs shared with the map (`Present.marks/0`)."
  def glyph(assigns) do
    assigns = assign(assigns, :d, Present.glyph_path(assigns.name))

    ~H"""
    <svg
      viewBox="0 0 24 24"
      class={@class}
      fill="none"
      stroke="currentColor"
      stroke-width="2"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <path d={@d} />
    </svg>
    """
  end
end

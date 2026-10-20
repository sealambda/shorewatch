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
  attr :id, :string, default: nil, doc: "the card's DOM id, `alert-<id>` unless given"
  attr :class, :any, default: nil
  attr :can_act, :boolean, default: true
  attr :compact, :boolean, default: false, doc: "a closed alert in a list: no actions"
  attr :flat, :boolean, default: false, doc: "inside a panel: no card of its own"
  attr :plate, :boolean, default: false, doc: "the reversed plate: the one most urgent alert"
  attr :row, :map, default: nil, doc: "the tag's row, for distance, bearing and flags"
  attr :also, :list, default: [], doc: "the rider's other open alerts, shown as one line"
  attr :now, DateTime, default: nil, doc: "the page clock, for the alert's age"

  @doc """
  An open alert: who, what, where, its age, its newest step and the three
  actions with the next one filled (spec 14.3). Times, the relay path, the
  evidence and the rider's other alerts are one tap away (spec 14.4, ADR 0128).
  """
  def alert_card(assigns) do
    a = assigns.alert

    assigns =
      assign(assigns,
        id: assigns.id || "alert-#{a.id}",
        next: next_step(a),
        help_confirmed:
          assigns.row != nil and assigns.row.responder_coming == true and
            is_nil(a.responding_at) and a.level in ~w(alert sos),
        relayed: assigns.row != nil and assigns.row.via != nil and is_nil(a.resolved_at)
      )

    ~H"""
    <article
      id={@id}
      class={[
        "rounded-lg",
        @class,
        @compact && "px-3 py-2.5 bg-paper border border-line",
        (not @compact and @plate) &&
          [
            "p-4 shadow-[0_2px_4px_rgb(15_34_51/0.18),0_10px_28px_rgb(15_34_51/0.16)]",
            Present.level_class(@alert.level)
          ],
        (not @compact and not @plate and not @flat) && "p-4 bg-paper border border-line",
        @flat && "py-3"
      ]}
    >
      <div :if={@flat}>
        <p class="flex items-baseline gap-2 text-sm font-bold">
          <span>{Present.fmt_level(@alert.level)} · {Present.alert_name(@alert)}</span>
          <span :if={@now} class="ml-auto tabular-nums shrink-0 text-ink-2">
            {Present.fmt_ago(@alert.raised_at, @now)}
          </span>
        </p>
        <.alert_step alert={@alert} now={@now} help_confirmed={false} relayed={false} />
      </div>
      <div :if={not @flat} class="flex items-start gap-3">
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
              class={["ml-auto text-sm font-bold tabular-nums shrink-0", not @plate && "text-ink-2"]}
            >
              {Present.fmt_ago(@alert.raised_at, @now)}
            </span>
          </div>
          <p class="text-sm font-bold">
            {Present.fmt_level(@alert.level)} · {Present.alert_name(@alert)}<span :if={
              @row && @row.distance_m
            }> · {Present.fmt_distance(@row.distance_m)} {Station.Geo.compass(@row.bearing_deg)}</span>
          </p>
          <.alert_step
            alert={@alert}
            now={@now}
            help_confirmed={@help_confirmed}
            relayed={@relayed}
            row={@row}
          />
        </div>
      </div>
      <%!-- On a phone the steps fill the row (one row from 390 px), never a stranded button. --%>
      <div
        :if={not @compact}
        class={[
          "flex gap-2 flex-wrap max-sm:*:grow max-sm:*:px-3",
          if(@flat, do: "mt-2", else: "mt-3")
        ]}
      >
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
      <details
        id={"#{@id}-more"}
        phx-mounted={JS.ignore_attributes("open")}
        class="group mt-2 -mb-1.5"
      >
        <summary class="inline-flex items-center gap-1 min-h-11 text-sm font-bold underline underline-offset-3 cursor-pointer list-none [&::-webkit-details-marker]:hidden">
          <.icon
            name="hero-chevron-right-mini"
            class="size-4 group-open:rotate-90 transition-transform"
          /> Times and details
        </summary>
        <.alert_times id={@id} alert={@alert} now={@now} row={@row} also={@also} />
      </details>
    </article>
    """
  end

  attr :alert, :map, required: true
  attr :now, DateTime, default: nil
  attr :help_confirmed, :boolean, required: true
  attr :relayed, :boolean, required: true
  attr :row, :map, default: nil

  # The newest step on the alert's way to help, on the card's face; for a
  # closed alert, who closed it and why.
  defp alert_step(%{alert: %{resolved_at: %DateTime{}}} = assigns) do
    ~H"""
    <p class="text-sm">
      Closed{if @now, do: " #{Present.fmt_ago(@alert.resolved_at, @now)}"} by {@alert.actor}<span :if={
        @alert.notes
      }>: {@alert.notes}</span>
    </p>
    """
  end

  defp alert_step(assigns) do
    ~H"""
    <p :if={@help_confirmed} class="flex items-center gap-1.5 text-sm font-bold">
      <.glyph name="lifebuoy" class="size-4 shrink-0" /> Tag confirms help is coming
    </p>
    <p
      :if={not @help_confirmed and @alert.responding_at != nil}
      class="flex items-center gap-1.5 text-sm font-bold"
    >
      <.glyph name="lifebuoy" class="size-4 shrink-0" />
      Responding{if @now, do: " since #{Present.fmt_ago(@alert.responding_at, @now)}"}
    </p>
    <p
      :if={is_nil(@alert.responding_at) and not @help_confirmed and @alert.acked_at != nil}
      class="flex items-center gap-1.5 text-sm"
    >
      <.glyph name="check" class="size-4 shrink-0" />
      Seen{if @now, do: " #{Present.fmt_ago(@alert.acked_at, @now)}"} by {@alert.actor}
    </p>
    <p :if={@relayed} class="flex items-center gap-1.5 text-sm font-bold">
      <.glyph name="tower" class="size-4 shrink-0" /> Heard via {@row.via.name}
    </p>
    <p :if={@row && @row.evidence} class="text-sm font-bold">
      Not heard for {Present.fmt_age(@row.last_seen_s)}
    </p>
    """
  end

  attr :id, :string, required: true, doc: "the card's id, prefixing the stamps'"
  attr :alert, :map, required: true
  attr :now, DateTime, default: nil
  attr :row, :map, default: nil
  attr :also, :list, default: []

  # Every time in three forms (ADR 0109), the relay path, the evidence for a
  # silent tag and the rider's other open alerts.
  defp alert_times(assigns) do
    ~H"""
    <div class="mt-1 text-sm space-y-0.5">
      <p>Raised <.stamp id={"#{@id}-raised"} at={@alert.raised_at} /></p>
      <p :if={@alert.acked_at}>
        Seen{if @now, do: " #{Present.fmt_ago(@alert.acked_at, @now)}"} by {@alert.actor} ·
        <.stamp id={"#{@id}-seen"} at={@alert.acked_at} />
      </p>
      <p :if={@alert.responding_at}>
        Responding{if @now, do: " since #{Present.fmt_ago(@alert.responding_at, @now)}"} ·
        <.stamp id={"#{@id}-responding"} at={@alert.responding_at} />
      </p>
      <p :if={@row && @row.responder_coming && @alert.level in ~w(alert sos)}>
        Tag confirms help is coming: a responder answered.
      </p>
      <p :if={@row && @row.via && is_nil(@alert.resolved_at)}>{Present.fmt_via(@row.via)}</p>
      <p :if={@alert.notes}>{@alert.notes}</p>
      <.evidence :if={@row && @row.evidence} row={@row} />
      <p :if={@also != []}>
        Also open: {Enum.map_join(@also, ", ", fn x ->
          "#{Present.fmt_level(x.level)} · #{Present.alert_name(x)}"
        end)}.
      </p>
    </div>
    """
  end

  @doc "The operator's next step on an alert (spec 14.3): `:ack`, `:responding` or `:resolve`."
  def next_step(a) do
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
  attr :hollow, :boolean, default: false, doc: "an OK tag not heard lately (ADR 0091)"
  attr :class, :any, default: "size-5"

  @doc "A level's shape, with the open alert's glyph inside: the map marker in HTML."
  def level_mark(assigns) do
    {shape_cls, glyph_cls} = Present.level_mark_class(assigns.level)
    ok? = to_string(assigns.level) == "ok"
    shape_cls = if ok? and assigns.hollow, do: "fill-paper stroke-ink", else: shape_cls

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
      <path
        d={@shape}
        class={@shape_cls}
        stroke-width={if @hollow, do: "2.5", else: "2"}
        stroke-linejoin="round"
      />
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

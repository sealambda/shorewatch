defmodule StationWeb.RosterLive do
  @moduledoc "Roster: every tag sorted by level, then last seen; rider check-in (spec 14.4)."
  use StationWeb, :live_view

  alias Station.{Clock, Roster, Tracker}
  alias StationWeb.{LiveCommon, OperatorAuth, Present}

  @impl true
  def mount(_params, _session, socket) do
    if connected?(socket) do
      {:ok, _} = :timer.send_interval(1000, :tick)
      LiveCommon.subscribe()
    end

    {:ok,
     socket
     |> assign(:page_title, "Roster")
     |> LiveCommon.assign_alerts()
     |> assign_rows()}
  end

  defp assign_rows(socket) do
    now = Clock.utc_now()
    live = Map.new(Tracker.all(), &{&1.id, &1})
    # Registered tags that have not transmitted yet still appear.
    registered =
      for d <- Roster.list_devices(), d.kind == "tag", not Map.has_key?(live, d.id), do: d.id

    rows =
      Enum.map(Map.values(live), &Present.tag_row(&1, socket.assigns.levels, now)) ++
        Enum.map(
          registered,
          &Present.tag_row(%Station.Tracker.Tag{id: &1}, socket.assigns.levels, now)
        )

    assign(socket, rows: Present.sort_rows(rows), sessions: Roster.open_sessions())
  end

  @impl true
  def handle_event("check_in", %{"check_in" => %{"device" => dev, "rider" => rider}}, socket) do
    OperatorAuth.guarded(socket, fn ->
      with {id, ""} <- parse_id(dev), true <- String.trim(rider) != "" do
        Roster.check_in(id, String.trim(rider))

        {:noreply,
         socket
         |> put_flash(:info, "#{rider} checked in on #{Roster.format_id(id)}")
         |> assign_rows()}
      else
        _ ->
          {:noreply,
           put_flash(socket, :error, "Enter a tag ID (hex, e.g. 0007) and a rider name")}
      end
    end)
  end

  def handle_event("check_out", %{"id" => id}, socket) do
    OperatorAuth.guarded(socket, fn ->
      Roster.check_out(String.to_integer(id))
      {:noreply, assign_rows(socket)}
    end)
  end

  def handle_event("focus", %{"id" => id}, socket),
    do: {:noreply, push_navigate(socket, to: ~p"/?#{[tag: id]}")}

  defp parse_id(s) do
    s
    |> String.trim()
    |> String.trim_leading("#")
    |> String.trim_leading("0x")
    |> Integer.parse(16)
  end

  @impl true
  def handle_info({:alert, alert}, socket),
    do: {:noreply, socket |> LiveCommon.on_alert(alert) |> assign_rows()}

  def handle_info({:alarm, level}, socket), do: {:noreply, assign(socket, :alarm, level)}
  def handle_info(:tick, socket), do: {:noreply, assign_rows(socket)}
  def handle_info(:roster_changed, socket), do: {:noreply, assign_rows(socket)}
  def handle_info(_msg, socket), do: {:noreply, socket}

  @impl true
  def render(assigns) do
    ~H"""
    <Layouts.app
      flash={@flash}
      current={:roster}
      open={map_size(@levels)}
      alarm={@alarm}
      operator={@operator}
      can_act={@can_act}
      pin_required={@pin_required}
    >
      <div class="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
        <h1 class="text-2xl font-extrabold">Roster</h1>
        <p class="text-sm text-ink-2 tabular-nums">
          <b class="text-ink">{length(@sessions)}</b>
          riders checked in · <b class="text-ink">{length(@rows)}</b>
          tags
        </p>
      </div>

      <section id="check-in" class="panel mt-3">
        <h2 class="font-extrabold">Check in a rider</h2>
        <.form
          for={%{}}
          as={:check_in}
          id="check-in-form"
          phx-submit="check_in"
          class="mt-2 grid grid-cols-[7rem_1fr] sm:flex sm:flex-wrap gap-2 sm:items-end"
        >
          <label class="text-sm font-bold">
            Tag ID (hex)<input
              name="check_in[device]"
              class="input-hc w-full sm:w-28 mt-1 tabular-nums"
              placeholder="0007"
              autocomplete="off"
            />
          </label>
          <label class="text-sm font-bold">
            Rider name<input
              name="check_in[rider]"
              class="input-hc w-full sm:w-56 mt-1"
              autocomplete="off"
            />
          </label>
          <button class="btn-hc col-span-full sm:col-auto" disabled={not @can_act}>Check in</button>
        </.form>
      </section>

      <div class="flex items-center justify-between gap-3 mt-6 mb-1">
        <h2 class="text-xl font-extrabold">Tags</h2>
        <button
          id="radio-columns"
          type="button"
          aria-pressed="false"
          phx-click={
            JS.toggle_class("show-radio", to: "#roster")
            |> JS.toggle_attribute({"aria-pressed", "true", "false"})
          }
          class="link-act text-sm font-bold max-sm:hidden"
        >
          Radio columns
        </button>
      </div>
      <p class="text-sm text-ink-2 mb-2">
        Trouble first, then tags not heard lately, then A to Z. A name opens the rider on the map.
      </p>
      <div class="overflow-x-auto">
        <table id="roster" class="w-full text-left text-base">
          <thead>
            <tr>
              <th class="pr-2">Level</th>
              <th class="pr-2">Rider</th>
              <th class="pr-2 max-sm:hidden">State</th>
              <th class="pr-2">Heard</th>
              <th class="pr-2 max-sm:hidden">Battery</th>
              <th class="pr-2 max-md:hidden">From station</th>
              <th class="pr-2 radio-col">RSSI</th>
              <th class="pr-2 radio-col">Delivery</th>
              <th><span class="sr-only">Check out</span></th>
            </tr>
          </thead>
          <tbody>
            <tr :for={r <- @rows} id={"row-#{r.id}"}>
              <td class="py-1 pr-2"><LiveCommon.level_badge level={r.level} /></td>
              <td class="pr-2">
                <button
                  phx-click="focus"
                  phx-value-id={r.id}
                  class="block text-left font-bold hover:underline cursor-pointer min-h-11"
                >
                  {r.rider || "–"}
                  <span class="block text-xs font-bold text-ink-2 tabular-nums">{r.hex}</span>
                </button>
              </td>
              <td class="pr-2 max-sm:hidden">
                {if r.stale,
                  do: "Last heard #{String.downcase(Present.state_word(r.state))}",
                  else: Present.state_word(r.state)}
              </td>
              <td class="pr-2 whitespace-nowrap">
                <span class={r.stale && "warn"}>{Present.fmt_age_short(r.last_seen_s)}</span>
              </td>
              <td class={["pr-2 max-sm:hidden", r.low_battery && "warn"]}>
                {Present.fmt_battery(r.battery)}
              </td>
              <td class="pr-2 max-md:hidden whitespace-nowrap">
                {Present.fmt_distance(r.distance_m)}{r.bearing_deg &&
                  " #{Station.Geo.compass(r.bearing_deg)}"}
              </td>
              <td class="pr-2 radio-col whitespace-nowrap">{Present.fmt_db(r.rssi)} dBm</td>
              <td class="pr-2 radio-col">{Present.fmt_pct(r.delivery)}</td>
              <td class="text-right">
                <button
                  :if={r.rider}
                  phx-click="check_out"
                  phx-value-id={r.id}
                  disabled={not @can_act}
                  data-confirm={"Check #{r.rider} out? The tag shows its ID again until the next check-in."}
                  class="link-act"
                >
                  check out
                </button>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </Layouts.app>
    """
  end
end

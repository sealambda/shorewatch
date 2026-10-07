defmodule StationWeb.RosterLive do
  @moduledoc "Roster: every tag sorted by level, then last seen; rider check-in (spec 14.4)."
  use StationWeb, :live_view

  alias Station.{Clock, Roster, Tracker}
  alias StationWeb.{LiveCommon, OperatorAuth, Present}

  @impl true
  def mount(_params, _session, socket) do
    if connected?(socket) do
      LiveCommon.subscribe()
      :timer.send_interval(1000, :tick)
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
      alarm={@alarm}
      operator={@operator}
      can_act={@can_act}
      pin_required={@pin_required}
    >
      <h1 class="text-2xl font-black mb-3">Roster</h1>
      <div class="overflow-x-auto">
        <table id="roster" class="w-full text-left text-base">
          <thead class="border-b-2 border-white">
            <tr>
              <th class="pr-2">Level</th>
              <th class="pr-2">Rider</th>
              <th class="pr-2">Tag</th>
              <th class="pr-2">State</th>
              <th class="pr-2">Last seen</th>
              <th class="pr-2">Batt.</th>
              <th class="pr-2">RSSI</th>
              <th class="pr-2">Deliv.</th>
              <th class="pr-2">Distance</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            <tr :for={r <- @rows} id={"row-#{r.id}"} class="border-b border-white/20">
              <td class="py-1 pr-2"><LiveCommon.level_badge level={r.level} /></td>
              <td class="pr-2 font-bold">{r.rider || "–"}</td>
              <td class="pr-2">{r.hex}</td>
              <td class="pr-2">{Present.fmt_state(r.state)}</td>
              <td class="pr-2">{Present.fmt_age(r.last_seen_s)}</td>
              <td class={["pr-2", r.low_battery && "text-yellow-300 font-bold"]}>
                {Present.fmt_battery(r.battery)}
              </td>
              <td class="pr-2">{Present.fmt_db(r.rssi)}</td>
              <td class="pr-2">{Present.fmt_pct(r.delivery)}</td>
              <td class="pr-2">{Present.fmt_distance(r.distance_m)}</td>
              <td>
                <button
                  :if={r.rider}
                  phx-click="check_out"
                  phx-value-id={r.id}
                  disabled={not @can_act}
                  class="underline"
                >
                  check out
                </button>
              </td>
            </tr>
          </tbody>
        </table>
      </div>

      <h2 class="text-xl font-black mt-6 mb-2">Check in a rider</h2>
      <.form
        for={%{}}
        as={:check_in}
        id="check-in-form"
        phx-submit="check_in"
        class="flex flex-wrap gap-2 items-end"
      >
        <label>Tag ID (hex)<input name="check_in[device]" class="input-hc w-32" placeholder="0007" /></label>
        <label>Rider name<input name="check_in[rider]" class="input-hc w-56" /></label>
        <button class="btn-hc" disabled={not @can_act}>Check in</button>
      </.form>
    </Layouts.app>
    """
  end
end

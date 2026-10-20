defmodule StationWeb.SurveyLive do
  @moduledoc """
  Survey (spec 14.8, M8): condition marks for range runs and float tests, and
  the CSV download for `analysis/calibrate.py`. Linked from Setup. Times are
  UTC, like everywhere on the station.
  """
  use StationWeb, :live_view

  alias Station.{Clock, Roster, Survey}
  alias StationWeb.{LiveCommon, OperatorAuth}

  @impl true
  def mount(_params, _session, socket) do
    if connected?(socket) do
      {:ok, _} = :timer.send_interval(2000, :tick)
      LiveCommon.subscribe(["events"])
    end

    {:ok,
     socket
     |> assign(:page_title, "Survey")
     |> assign(:mark_error, nil)
     |> assign(:export_from, Calendar.strftime(Clock.utc_now(), "%Y-%m-%dT00:00"))
     |> LiveCommon.assign_alerts()
     |> assign_marks()
     |> assign_live()}
  end

  defp assign_marks(socket), do: assign(socket, :marks, Enum.reverse(Survey.marks()))

  defp assign_live(socket) do
    test_tags =
      for t <- Station.Tracker.all(),
          t.frame != nil and t.frame.type in [:beacon, :sos] and t.frame.flags.test_mode,
          do: t.id

    assign(socket, now: Clock.utc_now(), test_tags: Enum.sort(test_tags))
  end

  @impl true
  def handle_event("add_mark", %{"mark" => p}, socket) do
    OperatorAuth.guarded(socket, fn ->
      result =
        with {:ok, tag} <- Survey.parse_tag(p["tag"]),
             {:ok, at} <- Survey.parse_time(p["at"]) do
          Survey.add_mark(
            %{tag_id: tag, condition: p["condition"], label: p["label"], at: at},
            OperatorAuth.actor(socket)
          )
        end

      case result do
        {:ok, m} ->
          {:noreply,
           socket
           |> assign(:mark_error, nil)
           |> put_flash(:info, "Marked #{Roster.format_id(m.tag_id)} #{m.condition}")
           |> assign_marks()}

        {:error, msg} ->
          {:noreply, assign(socket, :mark_error, msg)}
      end
    end)
  end

  def handle_event("void_mark", %{"id" => id}, socket) do
    OperatorAuth.guarded(socket, fn ->
      case Survey.void_mark(id, OperatorAuth.actor(socket)) do
        :ok ->
          {:noreply, socket |> assign(:mark_error, nil) |> assign_marks()}

        {:error, :not_found} ->
          {:noreply,
           socket
           |> assign(:mark_error, "That mark was already withdrawn, or no longer exists.")
           |> assign_marks()}
      end
    end)
  end

  @impl true
  def handle_info(:tick, socket), do: {:noreply, assign_live(socket)}
  def handle_info({:alert, alert}, socket), do: {:noreply, LiveCommon.on_alert(socket, alert)}
  def handle_info({:alarm, level}, socket), do: {:noreply, assign(socket, :alarm, level)}

  def handle_info({:event, %{kind: k}}, socket) when k in ~w(survey_mark survey_mark_void),
    do: {:noreply, assign_marks(socket)}

  def handle_info(_msg, socket), do: {:noreply, socket}

  @impl true
  def render(assigns) do
    ~H"""
    <Layouts.app
      flash={@flash}
      current={:setup}
      open={map_size(@levels)}
      alarm={@alarm}
      operator={@operator}
      can_act={@can_act}
      pin_required={@pin_required}
    >
      <h1 class="text-2xl font-extrabold mb-1">Survey</h1>
      <p class="text-sm text-ink-2 mb-3 max-w-[70ch]">
        Range runs and float tests (M8). Put the tags in test mode (<code>test on</code>, 2 s beacons),
        mark each antenna's condition as it changes, then download the CSV for <code>calibrate.py</code>.
        Times are UTC: station clock <b id="station-clock">{fmt(@now)}</b>.
      </p>

      <section id="test-mode" class="panel mb-4 text-sm">
        <span class="font-extrabold">In test mode now:</span>
        <span :if={@test_tags == []} class="warn">no tag</span>
        <span :for={id <- @test_tags} class="mr-2 ok-text">{Roster.format_id(id)}</span>
      </section>

      <section id="marks" class="panel mb-4">
        <h2 class="font-extrabold text-lg mb-1">Condition marks</h2>
        <p class="text-sm text-ink-2 mb-2 max-w-[70ch]">
          A mark applies to the tag's frames from its time until the tag's next mark; unmarked frames count as riding.
          Leave the time empty for now, or enter the boat crew's noted time (UTC).
        </p>
        <p :if={@mark_error} class="error-box mb-2">{@mark_error}</p>
        <.form
          for={%{}}
          as={:mark}
          id="mark-form"
          phx-submit="add_mark"
          class="flex flex-wrap gap-2 items-end mb-3"
        >
          <label class="text-sm font-bold">
            Tag (hex)<input
              name="mark[tag]"
              class="input-hc w-28 mt-1"
              placeholder="000007"
              list="tag-ids"
            />
          </label>
          <datalist id="tag-ids">
            <option :for={id <- @test_tags} value={Roster.format_id(id)} />
          </datalist>
          <label class="text-sm font-bold">
            Condition
            <select name="mark[condition]" class="input-hc w-36 mt-1">
              <option :for={c <- Survey.conditions()} value={c} selected={c == "riding"}>{c}</option>
            </select>
          </label>
          <label class="text-sm font-bold">
            Label<input
              name="mark[label]"
              class="input-hc w-40 mt-1"
              placeholder="helmet"
              maxlength="40"
            />
          </label>
          <label class="text-sm font-bold">
            Time (UTC, optional)<input
              name="mark[at]"
              type="datetime-local"
              step="1"
              class="input-hc w-56 mt-1"
            />
          </label>
          <button class="btn-hc" disabled={not @can_act}>Add mark</button>
        </.form>

        <p :if={@marks == []} class="text-sm">No marks yet.</p>
        <div :if={@marks != []} class="overflow-x-auto">
          <table class="w-full text-left text-sm">
            <thead>
              <tr>
                <th>Time (UTC)</th><th>Tag</th><th>Condition</th><th>Label</th><th>By</th><th></th>
              </tr>
            </thead>
            <tbody>
              <tr :for={m <- @marks} id={"mark-#{m.id}"}>
                <td>{fmt(m.at)}</td>
                <td>{Roster.format_id(m.tag_id)}</td>
                <td class="font-bold">{m.condition}</td>
                <td>{m.label}</td>
                <td>{m.actor}</td>
                <td>
                  <button
                    phx-click="void_mark"
                    phx-value-id={m.id}
                    disabled={not @can_act}
                    data-confirm="Withdraw this mark?"
                    class="link-act"
                  >withdraw</button>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
      </section>

      <section id="export" class="panel mb-4">
        <h2 class="font-extrabold text-lg mb-1">Export</h2>
        <p class="text-sm text-ink-2 mb-2 max-w-[70ch]">
          One row per test-mode frame with a usable fix. Frames are kept 7 days: export within a week of the run.
          Rider positions are personal data; the download needs the operator PIN when one is set.
        </p>
        <form
          action={~p"/survey/export.csv"}
          method="get"
          id="export-form"
          class="flex flex-wrap gap-2 items-end"
        >
          <label class="text-sm font-bold">
            From (UTC)<input
              name="from"
              type="datetime-local"
              step="1"
              required
              value={@export_from}
              class="input-hc w-56 mt-1"
            />
          </label>
          <label class="text-sm font-bold">
            To (UTC, empty = 24 h after From)<input
              name="to"
              type="datetime-local"
              step="1"
              class="input-hc w-56 mt-1"
            />
          </label>
          <label class="text-sm font-bold">Tag (hex, empty = all)<input
            name="tag"
            class="input-hc w-28 mt-1"
            list="tag-ids"
          /></label>
          <label class="flex items-center gap-2 min-h-11 cursor-pointer">
            <input type="checkbox" name="all" value="1" class="size-5 accent-ink" />
            include frames without test mode
          </label>
          <button class="btn-hc" disabled={not @can_act}>Download CSV</button>
        </form>
      </section>
    </Layouts.app>
    """
  end

  defp fmt(%DateTime{} = t), do: Calendar.strftime(t, "%Y-%m-%d %H:%M:%S")
end

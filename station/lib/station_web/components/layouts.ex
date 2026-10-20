defmodule StationWeb.Layouts do
  @moduledoc """
  This module holds layouts and related functionality
  used by your application.
  """
  use StationWeb, :html

  # Embed all files in layouts/* within this module.
  # The default root.html.heex file contains the HTML
  # skeleton of your application, namely HTML headers
  # and other static content.
  embed_templates "layouts/*"

  @doc """
  Station layout (spec 14.4, ADR 0128): an ink header with the alarm pill and
  the operator, the "awareness tool" notice (spec 19), the page, and below
  1024 px a bottom bar for the Board and Map views and the Alerts and Roster
  pages. `wide` lets the page own the height between them (the map page);
  other pages scroll inside it.
  """
  attr :flash, :map, required: true
  attr :current, :atom, default: nil
  attr :view, :atom, default: :board, doc: "the map page's view below 1024 px: :board or :map"

  attr :open, :integer,
    default: 0,
    doc: "riders and the station with open alerts, for the Alerts tab"

  attr :alarm, :atom, default: nil
  attr :operator, :string, default: nil
  attr :can_act, :boolean, default: true
  attr :pin_required, :boolean, default: false
  attr :wide, :boolean, default: false
  slot :inner_block, required: true

  def app(assigns) do
    ~H"""
    <div class="h-dvh flex flex-col bg-shell text-ink">
      <header class="bg-ink text-paper">
        <div class="flex items-center gap-x-3 lg:gap-x-4 px-3 sm:px-4 min-h-14">
          <.link navigate={~p"/"} class="flex items-center gap-2 py-2 shrink-0">
            <StationWeb.LiveCommon.glyph name="tower" class="size-7" />
            <span class="text-xl font-extrabold tracking-tight max-[22rem]:sr-only">Shorewatch</span>
          </.link>
          <nav aria-label="Pages" class="max-lg:hidden flex gap-1 text-[0.9375rem] font-bold">
            <.nav_link href={~p"/"} icon="hero-map-mini" active={@current == :map}>Map</.nav_link>
            <.nav_link href={~p"/roster"} icon="hero-users-mini" active={@current == :roster}>
              Roster
            </.nav_link>
            <.nav_link href={~p"/alerts"} icon="hero-bell-alert-mini" active={@current == :alerts}>
              Alerts <.count n={@open} />
            </.nav_link>
            <.nav_link href={~p"/setup"} icon="hero-cog-6-tooth-mini" active={@current == :setup}>
              Setup
            </.nav_link>
          </nav>
          <%!-- Read by assets/js/chime.ts, which repeats the alarm sound (ADR 0085). --%>
          <span
            id="alarm-sound"
            hidden
            data-level={@alarm}
            data-repeat-ms={chime_repeat_ms()}
          ></span>
          <span
            :if={@alarm}
            id="alarm-indicator"
            role="status"
            class={[
              "inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md font-extrabold uppercase text-sm alarm-ring",
              @alarm == :sos && "bg-lvl-sos text-paper",
              @alarm == :alert && "bg-lvl-alert text-ink"
            ]}
          >
            <.icon name="hero-bell-alert-solid" class="size-4" />
            {StationWeb.Present.fmt_level(@alarm)}<span class="max-sm:sr-only">alarm</span>
          </span>
          <span class="ml-auto text-sm flex items-center gap-1.5">
            <.link
              navigate={~p"/setup"}
              aria-current={@current == :setup && "page"}
              aria-label="Setup"
              class={[
                "lg:hidden grid place-items-center size-11 rounded-md",
                (@current == :setup && "bg-paper text-ink") || "hover:bg-paper/10"
              ]}
            >
              <.icon name="hero-cog-6-tooth" class="size-6" />
            </.link>
            <.operator operator={@operator} can_act={@can_act} pin_required={@pin_required} />
          </span>
        </div>
      </header>
      <p class="flex items-center gap-1.5 px-3 sm:px-4 py-1.5 text-xs text-ink-2 bg-paper border-b border-line">
        <.icon name="hero-information-circle-mini" class="size-4 shrink-0" />
        <span>
          Awareness tool, not a certified distress device. In an emergency call 112.
          <b :if={Application.get_env(:station, :twin_demo)} id="twin-mark" class="font-bold text-ink">
            Digital twin: simulated riders, synthetic names.
          </b>
        </span>
      </p>
      <%!-- Shown by assets/js/chime.ts while the browser blocks sound (ADR 0085). In the
           page's flow, so it covers nothing; the server never shows it again. --%>
      <button
        id="sound-banner"
        type="button"
        hidden
        phx-mounted={JS.ignore_attributes("hidden")}
        class="flex items-center justify-center gap-2 min-h-11 px-4 py-2 bg-ink text-paper font-bold border-b-2 border-paper cursor-pointer"
      >
        <span class="hero-speaker-x-mark size-5 shrink-0" aria-hidden="true"></span>
        <span class="text-sm sm:text-base">Alarm sound is off: tap to turn it on</span>
      </button>
      <main class={[
        "flex-1 min-h-0",
        @wide && "relative lg:flex",
        not @wide && "overflow-y-auto"
      ]}>
        <div :if={not @wide} class="px-3 sm:px-4 py-5 max-w-5xl w-full mx-auto">
          {render_slot(@inner_block)}
        </div>
        {if @wide, do: render_slot(@inner_block)}
      </main>
      <nav
        aria-label="Views"
        class="lg:hidden grid grid-cols-4 gap-1 px-2 pt-1.5 pb-[max(0.375rem,env(safe-area-inset-bottom))] bg-ink text-paper"
      >
        <.tab
          to={~p"/"}
          patch={@current == :map}
          icon="hero-squares-2x2"
          active={@current == :map and @view == :board}
        >
          Board
        </.tab>
        <.tab
          to={~p"/?view=map"}
          patch={@current == :map}
          icon="hero-map"
          active={@current == :map and @view == :map}
        >
          Map
        </.tab>
        <.tab to={~p"/alerts"} icon="hero-bell-alert" active={@current == :alerts}>
          Alerts <.count n={@open} />
        </.tab>
        <.tab to={~p"/roster"} icon="hero-users" active={@current == :roster}>Roster</.tab>
      </nav>
      <.flash_group flash={@flash} />
    </div>
    """
  end

  attr :operator, :string, default: nil
  attr :can_act, :boolean, required: true
  attr :pin_required, :boolean, required: true

  # Who is acting: unlock, the name (an icon on a phone), or a prompt to set one.
  defp operator(assigns) do
    ~H"""
    <%= cond do %>
      <% @pin_required and not @can_act -> %>
        <.icon name="hero-lock-closed-mini" class="size-4" />
        <a href={~p"/operator"} class="link-act font-bold">Unlock actions</a>
      <% @operator -> %>
        <a
          href={~p"/operator"}
          class="sm:hidden grid place-items-center size-11 -mr-2 rounded-md hover:bg-paper/10"
          aria-label={"Operator: #{@operator}. Change"}
        >
          <.icon name="hero-user-circle" class="size-6" />
        </a>
        <.icon name="hero-user-circle-mini" class="hidden sm:inline-block size-4 text-paper/70" />
        <b id="operator-name" class="hidden sm:inline" aria-label={"Operator: #{@operator}"}>
          {@operator}
        </b>
        <a href={~p"/operator"} class="link-act max-sm:hidden text-paper/75 hover:text-paper">
          change
        </a>
      <% true -> %>
        <%!-- An icon on a phone, as when a name is set, so the alarm pill keeps its row. --%>
        <a
          href={~p"/operator"}
          class="sm:hidden grid place-items-center size-11 -mr-2 rounded-md hover:bg-paper/10"
          aria-label="Set operator name"
        >
          <.icon name="hero-user-circle" class="size-6" />
        </a>
        <a href={~p"/operator"} class="link-act max-sm:hidden">Set operator name</a>
    <% end %>
    """
  end

  attr :n, :integer, required: true

  # How many riders have open alerts, as the board's status line counts them:
  # ink on paper, never a level colour.
  defp count(assigns) do
    ~H"""
    <span
      :if={@n > 0}
      aria-label={"#{@n} with open alerts"}
      class="min-w-5 px-1.5 rounded-full bg-paper text-ink text-xs font-extrabold leading-5 text-center tabular-nums ring-1 ring-ink"
    >
      {@n}
    </span>
    """
  end

  defp chime_repeat_ms do
    s = Application.get_env(:station, __MODULE__, [])[:chime_repeat_s] || 5
    round(s * 1000)
  end

  attr :href, :string, required: true
  attr :icon, :string, required: true
  attr :active, :boolean, default: false
  slot :inner_block, required: true

  defp nav_link(assigns) do
    ~H"""
    <.link
      navigate={@href}
      aria-current={@active && "page"}
      class={[
        "inline-flex items-center justify-center gap-1.5 px-3 min-h-11 rounded-md transition-colors duration-150",
        (@active && "bg-paper text-ink") || "text-paper/80 hover:text-paper hover:bg-paper/10"
      ]}
    >
      <.icon name={@icon} class="size-4" />
      {render_slot(@inner_block)}
    </.link>
    """
  end

  attr :to, :string, required: true
  attr :patch, :boolean, default: false, doc: "a view of the page already open"
  attr :icon, :string, required: true
  attr :active, :boolean, default: false
  slot :inner_block, required: true

  # A bottom-bar destination: icon over label, 56 px tall for the thumb.
  defp tab(assigns) do
    ~H"""
    <.link
      navigate={not @patch && @to}
      patch={@patch && @to}
      aria-current={@active && "page"}
      class={[
        "flex flex-col items-center justify-center gap-0.5 min-h-14 rounded-md text-xs font-bold transition-colors duration-150",
        (@active && "bg-paper text-ink") || "text-paper/80 hover:text-paper hover:bg-paper/10"
      ]}
    >
      <.icon name={@icon} class="size-6" />
      <span class="inline-flex items-center gap-1">{render_slot(@inner_block)}</span>
    </.link>
    """
  end

  @doc """
  Shows the flash group with standard titles and content.

  ## Examples

      <.flash_group flash={@flash} />
  """
  attr :flash, :map, required: true, doc: "the map of flash messages"
  attr :id, :string, default: "flash-group", doc: "the optional id of flash container"

  def flash_group(assigns) do
    ~H"""
    <div id={@id} aria-live="polite">
      <.flash kind={:info} flash={@flash} />
      <.flash kind={:error} flash={@flash} />

      <.flash
        id="client-error"
        kind={:error}
        title="We can't find the internet"
        phx-disconnected={
          show(".phx-client-error #client-error")
          |> JS.remove_attribute("hidden", to: ".phx-client-error #client-error")
        }
        phx-connected={hide("#client-error") |> JS.set_attribute({"hidden", ""})}
        hidden
      >
        Attempting to reconnect
        <.icon name="hero-arrow-path" class="ml-1 size-3 motion-safe:animate-spin" />
      </.flash>

      <.flash
        id="server-error"
        kind={:error}
        title="Something went wrong!"
        phx-disconnected={
          show(".phx-server-error #server-error")
          |> JS.remove_attribute("hidden", to: ".phx-server-error #server-error")
        }
        phx-connected={hide("#server-error") |> JS.set_attribute({"hidden", ""})}
        hidden
      >
        Attempting to reconnect
        <.icon name="hero-arrow-path" class="ml-1 size-3 motion-safe:animate-spin" />
      </.flash>
    </div>
    """
  end
end

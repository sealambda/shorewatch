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
  Station layout: navigation, alarm indicator, operator badge and the
  "awareness tool" notice (spec 19). `wide` gives the map the full width and,
  on large screens, the full height.
  """
  attr :flash, :map, required: true
  attr :current, :atom, default: nil
  attr :alarm, :atom, default: nil
  attr :operator, :string, default: nil
  attr :can_act, :boolean, default: true
  attr :pin_required, :boolean, default: false
  attr :wide, :boolean, default: false
  slot :inner_block, required: true

  def app(assigns) do
    ~H"""
    <div class={["min-h-dvh flex flex-col bg-shell text-ink", @wide && "lg:h-dvh"]}>
      <header class="bg-ink text-paper">
        <div class="flex flex-wrap items-center gap-x-4 gap-y-1 px-3 sm:px-4 min-h-14">
          <.link navigate={~p"/"} class="flex items-center gap-2 py-2 shrink-0">
            <StationWeb.LiveCommon.glyph name="tower" class="size-7" />
            <span class="text-xl font-extrabold tracking-tight">Shorewatch</span>
          </.link>
          <nav class="order-last w-full sm:order-none sm:w-auto flex gap-1 pb-2 sm:pb-0 text-[0.9375rem] font-bold">
            <.nav_link href={~p"/"} icon="hero-map-mini" active={@current == :map}>Map</.nav_link>
            <.nav_link href={~p"/roster"} icon="hero-users-mini" active={@current == :roster}>
              Roster
            </.nav_link>
            <.nav_link href={~p"/alerts"} icon="hero-bell-alert-mini" active={@current == :alerts}>
              Alerts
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
            <%= cond do %>
              <% @pin_required and not @can_act -> %>
                <.icon name="hero-lock-closed-mini" class="size-4" />
                <a href={~p"/operator"} class="link-act font-bold">
                  Unlock actions
                </a>
              <% @operator -> %>
                <a
                  href={~p"/operator"}
                  class="sm:hidden grid place-items-center size-11 -mr-2 rounded-md hover:bg-paper/10"
                  aria-label={"Operator: #{@operator}. Change"}
                >
                  <.icon name="hero-user-circle" class="size-6" />
                </a>
                <.icon
                  name="hero-user-circle-mini"
                  class="hidden sm:inline-block size-4 text-paper/70"
                />
                <b id="operator-name" class="hidden sm:inline" aria-label={"Operator: #{@operator}"}>
                  {@operator}
                </b>
                <a
                  href={~p"/operator"}
                  class="link-act max-sm:hidden text-paper/75 hover:text-paper"
                >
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
      <main class={[
        "flex-1",
        @wide && "lg:min-h-0",
        not @wide && "px-3 sm:px-4 py-5 max-w-5xl w-full mx-auto"
      ]}>
        {render_slot(@inner_block)}
      </main>
      <.flash_group flash={@flash} />
    </div>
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
        "flex-1 sm:flex-none inline-flex items-center justify-center gap-1.5 px-3 min-h-11 rounded-md transition-colors duration-150",
        (@active && "bg-paper text-ink") || "text-paper/80 hover:text-paper hover:bg-paper/10"
      ]}
    >
      <.icon name={@icon} class="size-4" />
      {render_slot(@inner_block)}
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

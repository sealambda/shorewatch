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
  "awareness tool" notice (spec 19). `wide` gives the map the full width.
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
    <div class="min-h-screen flex flex-col bg-black text-white">
      <header class="flex flex-wrap items-center gap-2 px-3 py-2 border-b-2 border-white/30 bg-neutral-950">
        <span class="font-black tracking-tight text-lg mr-2">RESCUE STATION</span>
        <nav class="flex gap-1 text-base font-bold">
          <.nav_link href={~p"/"} active={@current == :map}>Map</.nav_link>
          <.nav_link href={~p"/roster"} active={@current == :roster}>Roster</.nav_link>
          <.nav_link href={~p"/alerts"} active={@current == :alerts}>Alerts</.nav_link>
          <.nav_link href={~p"/setup"} active={@current == :setup}>Setup</.nav_link>
        </nav>
        <span
          :if={@alarm}
          id="alarm-indicator"
          class={[
            "ml-2 px-3 py-1 rounded font-black uppercase animate-pulse",
            @alarm == :sos && "bg-red-600",
            @alarm == :alert && "bg-orange-500 text-black"
          ]}
        >
          Alarm {@alarm}
        </span>
        <span class="ml-auto text-sm">
          <%= cond do %>
            <% @pin_required and not @can_act -> %>
              <a href={~p"/operator"} class="underline font-bold text-yellow-300">Unlock actions</a>
            <% @operator -> %>
              Operator: <b>{@operator}</b>
              <a href={~p"/operator"} class="underline ml-1">change</a>
            <% true -> %>
              <a href={~p"/operator"} class="underline">Set operator name</a>
          <% end %>
        </span>
      </header>
      <p class="px-3 py-1 text-xs bg-yellow-300 text-black font-bold">
        Awareness tool, not a certified distress device. In an emergency call 112.
      </p>
      <main class={["flex-1", not @wide && "px-3 py-4 max-w-5xl w-full mx-auto"]}>
        {render_slot(@inner_block)}
      </main>
      <.flash_group flash={@flash} />
    </div>
    """
  end

  attr :href, :string, required: true
  attr :active, :boolean, default: false
  slot :inner_block, required: true

  defp nav_link(assigns) do
    ~H"""
    <.link
      navigate={@href}
      class={["px-3 py-1 rounded", (@active && "bg-white text-black") || "hover:bg-white/20"]}
    >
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

defmodule StationFw.Application do
  @moduledoc """
  The field station's firmware (spec 14.6, ADR 0108). On the Pi it starts the
  relay when its pins are set, then configures and starts `:station`; the
  release only loads `:station`, so nothing starts it unconfigured.
  """
  use Application

  @impl true
  def start(_type, _args) do
    Supervisor.start_link(children(), strategy: :one_for_one, name: StationFw.Supervisor)
  end

  if Mix.target() == :host do
    defp children, do: []
  else
    defp children do
      relay = if pins = StationFw.Relay.pins(), do: [{StationFw.Relay, pins}], else: []
      # Starting :station waits for this application's start to return.
      relay ++ [{Task, &StationFw.Boot.run/0}]
    end
  end
end

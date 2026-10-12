defmodule Station.Alarm do
  @moduledoc """
  Physical alarm (spec 14.1, 14.2): sounds for unacknowledged ALERT and SOS
  alerts, with a pattern per level; WATCH stays visual plus a browser chime.

  The implementation is a behaviour: `Station.Alarm.Console` for development
  and `StationFw.Relay` for the Nerves relay (`station_fw`, ADR 0108).
  """
  use GenServer

  alias Station.Rules.Engine

  @callback sound(level :: :alert | :sos, info :: map()) :: :ok
  @callback silence() :: :ok
  @callback test() :: :ok

  def start_link(opts \\ []), do: GenServer.start_link(__MODULE__, opts, name: __MODULE__)

  @doc "Re-evaluates the alarm from the list of open alerts."
  def refresh(open_alerts), do: GenServer.cast(__MODULE__, {:refresh, open_alerts})

  @doc "Plays the test pattern (Setup page)."
  def test, do: GenServer.call(__MODULE__, :test)

  @doc "Current alarm level: nil, :alert or :sos."
  def current, do: GenServer.call(__MODULE__, :current)

  defp impl, do: Application.get_env(:station, :alarm, Station.Alarm.Console)

  @impl true
  def init(_opts) do
    # Start from a known output state: after a crash the relay may still be
    # on, and `Station.Alerts` re-sounds whatever is open (ADR 0024).
    impl().silence()
    {:ok, %{level: nil}}
  end

  @impl true
  def handle_cast({:refresh, alerts}, s) do
    sounding =
      alerts
      |> Enum.filter(&(is_nil(&1.acked_at) and &1.level in ["alert", "sos"]))
      |> Enum.map(&String.to_existing_atom(&1.level))
      |> Engine.max_level()

    cond do
      sounding == s.level ->
        {:noreply, s}

      sounding == nil ->
        impl().silence()
        _ = Phoenix.PubSub.broadcast(Station.PubSub, "alarm", {:alarm, nil})
        {:noreply, %{s | level: nil}}

      true ->
        top = Enum.find(alerts, &(&1.level == Atom.to_string(sounding) and is_nil(&1.acked_at)))
        impl().sound(sounding, %{device_id: top && top.device_id, rule: top && top.rule})
        _ = Phoenix.PubSub.broadcast(Station.PubSub, "alarm", {:alarm, sounding})
        {:noreply, %{s | level: sounding}}
    end
  end

  @impl true
  def handle_call(:test, _from, s), do: {:reply, impl().test(), s}
  def handle_call(:current, _from, s), do: {:reply, s.level, s}
end

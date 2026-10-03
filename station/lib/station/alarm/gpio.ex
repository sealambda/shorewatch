defmodule Station.Alarm.Gpio do
  @moduledoc """
  Nerves relay driving the buzzer and strobe (spec 14.6, M8). A stub until
  `station_fw` adds `circuits_gpio`: it logs and stores the requested state so
  the rest of the station can be configured with it today.

  M8 plan: pin numbers from config (`config :station, Station.Alarm.Gpio,
  siren_pin: …, strobe_pin: …`); SOS = siren continuous, ALERT = 1 s on/off.
  """
  @behaviour Station.Alarm
  require Logger

  @impl true
  def sound(level, info) do
    Logger.warning("GPIO alarm (stub) #{level} #{inspect(info)}")
    :ok
  end

  @impl true
  def silence, do: :ok

  @impl true
  def test, do: sound(:alert, %{test: true})
end

defmodule Station.Alarm.Console do
  @moduledoc "Development alarm: logs patterns to the console."
  @behaviour Station.Alarm
  require Logger

  # Patterns per level (initial guesses, validated with the real siren in M8).
  @patterns %{sos: "continuous siren + strobe", alert: "1 s on / 1 s off + strobe"}

  @impl true
  def sound(level, info) do
    Logger.warning(
      "ALARM #{String.upcase(to_string(level))}: #{@patterns[level]} #{inspect(info)}"
    )

    :ok
  end

  @impl true
  def silence do
    Logger.info("ALARM silenced")
    :ok
  end

  @impl true
  def test do
    Logger.warning("ALARM TEST: 2 s pulse")
    :ok
  end
end

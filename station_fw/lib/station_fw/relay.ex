defmodule StationFw.Relay do
  @moduledoc """
  The alarm relay (spec 14.6, ADR 0108): `Station.Alarm` on two GPIO outputs.

  SOS turns the siren and the strobe on; ALERT switches both on and off once a
  second; the test is a 2 s pulse. The patterns are initial guesses, checked
  with the real siren in M8. Pins come from `config :station_fw, :relay`.
  """
  @behaviour Station.Alarm
  use GenServer

  @blink_ms 1000
  @test_ms 2000

  @doc "`{siren, strobe}` from config, or nil while either is unset."
  def pins do
    relay = Application.get_env(:station_fw, :relay, [])

    case {relay[:siren_pin], relay[:strobe_pin]} do
      {siren, strobe} when is_integer(siren) and is_integer(strobe) -> {siren, strobe}
      _ -> nil
    end
  end

  def start_link({siren, strobe}),
    do: GenServer.start_link(__MODULE__, {siren, strobe}, name: __MODULE__)

  @impl Station.Alarm
  def sound(level, _info), do: GenServer.cast(__MODULE__, {:sound, level})

  @impl Station.Alarm
  def silence, do: GenServer.cast(__MODULE__, {:sound, nil})

  @impl Station.Alarm
  def test, do: GenServer.cast(__MODULE__, :test)

  @impl GenServer
  def init({siren, strobe}) do
    # Off from the start: `Station.Alarm` re-sounds whatever is open (ADR 0024).
    {:ok, siren} = Circuits.GPIO.open(siren, :output, initial_value: 0)
    {:ok, strobe} = Circuits.GPIO.open(strobe, :output, initial_value: 0)
    {:ok, %{gpios: [siren, strobe], level: nil, on: false, timer: nil}}
  end

  @impl GenServer
  def handle_cast({:sound, level}, s) do
    s = cancel(s)

    case level do
      :sos -> {:noreply, set(%{s | level: :sos}, true)}
      :alert -> {:noreply, %{set(%{s | level: :alert}, true) | timer: blink()}}
      nil -> {:noreply, set(%{s | level: nil}, false)}
    end
  end

  def handle_cast(:test, %{level: nil} = s) do
    s = cancel(s)
    {:noreply, %{set(s, true) | timer: Process.send_after(self(), :test_end, @test_ms)}}
  end

  # A sounding alarm is its own test.
  def handle_cast(:test, s), do: {:noreply, s}

  @impl GenServer
  def handle_info(:blink, %{level: :alert} = s),
    do: {:noreply, %{set(s, not s.on) | timer: blink()}}

  def handle_info(:test_end, %{level: nil} = s), do: {:noreply, set(%{s | timer: nil}, false)}
  def handle_info(_stale, s), do: {:noreply, s}

  defp blink, do: Process.send_after(self(), :blink, @blink_ms)

  defp cancel(%{timer: nil} = s), do: s

  defp cancel(s) do
    _ = Process.cancel_timer(s.timer)
    %{s | timer: nil}
  end

  defp set(s, on) do
    for g <- s.gpios, do: :ok = Circuits.GPIO.write(g, if(on, do: 1, else: 0))
    %{s | on: on}
  end
end

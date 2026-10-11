defmodule Station.Clock do
  @moduledoc """
  The station's rule clock in milliseconds (spec 14.1, ADR 0006).

  Real time runs at `time_scale` × wall speed, so that against `sim twin
  --speed 20` a 120 s lost-contact timer means 120 simulated seconds. Tests
  switch to a manual clock driven by `set/1` and `advance/1`. SEEN timing never
  uses this clock: it is scheduled on the modem clock (`rx_done_us`).
  """

  @key {__MODULE__, :clock}

  @doc "Initialises the clock from config (called by the application at boot)."
  def init(opts \\ []) do
    scale = Keyword.get(opts, :time_scale, Application.get_env(:station, :time_scale, 1.0)) * 1.0
    mode = Keyword.get(opts, :mode, Application.get_env(:station, :clock_mode, :system))
    ref = :atomics.new(1, signed: true)
    :persistent_term.put(@key, {mode, System.monotonic_time(:millisecond), scale, ref})
    :ok
  end

  @doc "Rule-clock time in ms."
  # p10: allow R1 -- one re-dispatch, after `init/0` has stored the clock (ADR 0075).
  def now_ms do
    case :persistent_term.get(@key, nil) do
      {:manual, _base, _scale, ref} ->
        :atomics.get(ref, 1)

      {:system, base, scale, _ref} ->
        trunc((System.monotonic_time(:millisecond) - base) * scale)

      nil ->
        init()
        now_ms()
    end
  end

  def time_scale do
    case :persistent_term.get(@key, nil) do
      {_mode, _base, scale, _} -> scale
      nil -> 1.0
    end
  end

  @doc "Wall-clock milliseconds that correspond to `ms` of rule time."
  def wall_ms(ms), do: max(1, round(ms / time_scale()))

  @doc """
  UTC timestamp for the database. In manual mode it follows the rule clock
  from a fixed epoch, so persisted times and rule time agree in tests (restart
  recovery maps one onto the other, ADR 0024).
  """
  def utc_now do
    case :persistent_term.get(@key, nil) do
      {:manual, _base, scale, ref} ->
        DateTime.add(
          ~U[2026-01-01 00:00:00.000000Z],
          round(:atomics.get(ref, 1) / scale),
          :millisecond
        )

      _ ->
        DateTime.utc_now()
    end
  end

  def manual?, do: match?({:manual, _, _, _}, :persistent_term.get(@key, nil))

  @doc "Manual mode only: set the time."
  def set(ms) do
    {:manual, _, _, ref} = :persistent_term.get(@key)
    :atomics.put(ref, 1, ms)
  end

  @doc "Manual mode only: advance the time."
  def advance(ms) do
    {:manual, _, _, ref} = :persistent_term.get(@key)
    :atomics.add_get(ref, 1, ms)
  end
end

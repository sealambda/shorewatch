defmodule Station.ClockTest do
  @moduledoc """
  The rule clock (spec 14.7 "Rule clock", ADR 0023): monotonic time scaled by
  `BEACON_TIME_SCALE`, ticks every `tick_ms / time_scale` wall ms, wall-clock
  UTC for the database; a manual mode for tests.
  """
  # The clock is global: never run alongside other tests.
  use ExUnit.Case, async: false

  alias Station.Clock

  setup do
    on_exit(fn -> Clock.init(mode: :manual) end)
  end

  test "system mode runs at time_scale × wall speed" do
    Clock.init(mode: :system, time_scale: 20.0)
    refute Clock.manual?()
    assert Clock.time_scale() == 20.0

    w0 = System.monotonic_time(:millisecond)
    c0 = Clock.now_ms()
    w1 = System.monotonic_time(:millisecond)
    Process.sleep(30)
    w2 = System.monotonic_time(:millisecond)
    c1 = Clock.now_ms()
    w3 = System.monotonic_time(:millisecond)

    # Bounds hold however long the sleep really took.
    assert c1 - c0 >= (w2 - w1) * 20 - 20
    assert c1 - c0 <= (w3 - w0) * 20 + 20
    assert c1 - c0 >= 30 * 20 - 20
  end

  test "rule ticks are shortened in wall time by the time scale, never to zero" do
    Clock.init(mode: :system, time_scale: 20.0)
    assert Clock.wall_ms(1_000) == 50
    assert Clock.wall_ms(1) == 1

    Clock.init(mode: :system, time_scale: 1.0)
    assert Clock.wall_ms(1_000) == 1_000
  end

  test "database timestamps stay wall-clock UTC in system mode" do
    Clock.init(mode: :system, time_scale: 20.0)
    before = DateTime.utc_now()
    t = Clock.utc_now()
    assert DateTime.compare(t, before) != :lt
    assert DateTime.compare(t, DateTime.utc_now()) != :gt
  end

  test "manual mode is driven by set/advance, and its UTC follows the rule clock in wall time" do
    Clock.init(mode: :manual, time_scale: 20.0)
    assert Clock.manual?()
    Clock.set(0)
    assert Clock.now_ms() == 0
    assert Clock.advance(20_000) == 20_000
    assert Clock.now_ms() == 20_000
    # 20 s of rule time at 20× is 1 s of wall time.
    assert Clock.utc_now() == ~U[2026-01-01 00:00:01.000000Z]
  end
end

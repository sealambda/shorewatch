defmodule Station.TwinTest do
  @moduledoc """
  The ADR 0006 client against a Python fake twin on a real pseudo-terminal
  (circuits_uart path, 20× modem clock). Excluded by default; run with
  `mix test --include fake_twin` (needs `uv`).
  """
  use ExUnit.Case, async: false

  @moduletag :fake_twin
  @moduletag :capture_log

  alias Station.{Alerts, Twin}

  test "parses receiver and ready lines" do
    assert {:receiver, %{kind: "station", id: 15_728_641, pty: "/dev/ttys004"}} =
             Twin.parse_line(
               ~s({"event":"receiver","kind":"station","id":15728641,"pty":"/dev/ttys004"})
             )

    assert {:ready, %{control: "http://127.0.0.1:1", speed: 20.0}} =
             Twin.parse_line(
               ~s({"event":"ready","control":"http://127.0.0.1:1","speed":20,"key":"00"})
             )

    assert :other = Twin.parse_line("Compiling beacon-sim")
  end

  test "SOS through a pty at 20×: alert raised and SEEN answered in the shore slot" do
    script = Path.expand("../support/fake_twin.py", __DIR__)

    {:ok, twin} =
      Twin.start(
        cmd: "uv run -q --python 3.12 #{script}",
        scenario: "unused.toml",
        speed: 20,
        timeout: 120_000
      )

    on_exit(fn -> Twin.stop(twin) end)

    Station.DataCase.setup_sandbox(%{async: false})
    # The twin's device, time scale, station ID and key must not leak into
    # later tests: a 20x manual clock puts their marks in the future.
    env = Application.get_all_env(:station)
    on_exit(fn -> Application.put_all_env(station: env) end)
    Twin.apply_station_env(twin)
    Station.Clock.init(mode: :system, time_scale: twin.speed)
    for child <- Station.Application.pipeline_children(), do: start_supervised!(child)

    assert wait_for(fn -> Station.Radio.status().sync != nil end), "PING/PONG over the pty"

    {:ok, %{"ok" => true}} = Twin.command(twin, "sos 7")
    assert wait_for(fn -> match?([%{rule: "sos"}], Alerts.list_open()) end)
    assert wait_for(fn -> match?({:ok, %{"seen_txs" => [_ | _]}}, Twin.state(twin)) end)
    {:ok, %{"seen_txs" => [tx], "rejected" => rejected}} = Twin.state(twin)
    assert rejected == [], "the SEEN reached the modem before its slot even at 20×"
    assert tx["len"] == 19
  end

  defp wait_for(fun, tries \\ 100) do
    cond do
      fun.() -> true
      tries == 0 -> false
      true -> Process.sleep(50) && wait_for(fun, tries - 1)
    end
  end
end

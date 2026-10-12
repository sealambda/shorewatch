defmodule StationFw.LockTest do
  use ExUnit.Case, async: true

  # The Pi must run the dependency versions the station's own tests ran (ADR 0108).
  test "every dependency shared with the station is locked at the station's version" do
    {fw, _} = Code.eval_file("mix.lock")
    {station, _} = Code.eval_file("../station/mix.lock")

    differ =
      for {dep, lock} <- fw, Map.has_key?(station, dep), station[dep] != lock, do: dep

    assert differ == [], "relock in station_fw to the station's versions: #{inspect(differ)}"
  end
end

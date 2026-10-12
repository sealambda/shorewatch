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

  # QEMU boots what the Pi runs, but for the system's own pins (just station-fw-qemu).
  test "the QEMU lock differs from the Pi's only in the system's own pins" do
    {pi, _} = Code.eval_file("mix.lock")
    {qemu, _} = Code.eval_file("mix.qemu.lock")

    differ = for {dep, lock} <- qemu, Map.has_key?(pi, dep), pi[dep] != lock, do: dep

    assert Enum.sort(differ) == [:nerves_system_br, :nerves_toolchain_aarch64_nerves_linux_gnu],
           "relock mix.qemu.lock to mix.lock's versions: #{inspect(differ)}"
  end
end

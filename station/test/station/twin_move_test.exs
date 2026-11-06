defmodule Station.TwinMoveTest do
  @moduledoc "The twin's station follows the spot's station (spec 11.4, ADR 0135)."
  use ExUnit.Case, async: true

  alias Station.Twin

  test "a spot station becomes a `station … at` control line" do
    surface = %{lat: 46.148633, lon: 9.330871, antenna_height_m: 12}
    water = %{lat: 46.15, lon: 9.32, antenna_above_water_m: 20.5}

    assert Twin.move_command(0xF00001, surface) ==
             "station 0xF00001 at 46.148633 9.330871 12.0 surface"

    assert Twin.move_command(0xF00001, water) == "station 0xF00001 at 46.15 9.32 20.5 water"
    assert Twin.move_command(0xF00001, %{lat: 46.15, lon: 9.32}) == nil
    assert Twin.move_command(0xF00001, nil) == nil
  end
end

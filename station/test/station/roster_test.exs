defmodule Station.RosterTest do
  @moduledoc "Device registry and the day's check-in (spec 14.1 `Station.Roster`, 6.1 ID ranges)."
  use Station.DataCase

  alias Station.Roster

  setup do
    Roster.refresh_names()
    on_exit(fn -> Roster.refresh_names() end)
  end

  test "device kind follows the spec 6.1 ID ranges" do
    assert Roster.kind_for_id(0x000001) == "tag"
    assert Roster.kind_for_id(0x0FFFFF) == "tag"
    assert Roster.kind_for_id(0xF00000) == "station"
    assert Roster.kind_for_id(0xF0FFFF) == "station"
    assert Roster.kind_for_id(0xF10000) == "mobile"
    assert Roster.kind_for_id(0xF1FFFF) == "mobile"
    assert Roster.kind_for_id(0x100000) == "other"
    assert Roster.kind_for_id(0xFFFFFF) == "other"
  end

  test "a checked-in rider's name wins over the label, until check-out" do
    {:ok, _} = Roster.upsert_device(0x07, %{label: "Tag 7"})
    assert Roster.display_name(0x07) == "Tag 7"

    :ok = Roster.check_in(0x07, "Giulia")
    assert Roster.display_name(0x07) == "Giulia"
    assert Roster.rider_name(0x07) == "Giulia"

    :ok = Roster.check_in(0x07, "Marco")
    assert [%{rider_name: "Marco"}] = Roster.open_sessions()

    :ok = Roster.check_out(0x07)
    assert Roster.display_name(0x07) == "Tag 7"
    assert Roster.open_sessions() == []
    assert length(Station.Events.by_kind(:check_out)) == 2
  end

  test "unknown devices show their hex ID; the station is named as such" do
    assert Roster.display_name(0x0000AB) == "#0000AB"
    assert Roster.display_name(Station.Config.station_id()) == "Station #F00001"
  end

  test "deleting a device removes its label" do
    {:ok, _} = Roster.upsert_device(0x08, %{label: "spare"})
    assert :ok = Roster.delete_device(0x08)
    assert Roster.get_device(0x08) == nil
    assert Roster.display_name(0x08) == "#000008"
    assert :ok = Roster.delete_device(0x08)
  end
end

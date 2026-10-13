defmodule Station.RemoteResolutionTest do
  @moduledoc """
  The `resolved_remotely` flag (ADR 0122): another device ended an emergency
  episode with SEEN level 3, so the station raises an ALERT that stays until a
  new episode or an operator resolves it.
  """
  use Station.PipelineCase

  @resolved [fix_valid: true, resolved_remotely: true]

  defp rules(id), do: id |> Alerts.open_for() |> Enum.map(& &1.rule) |> Enum.sort()

  test "a level 3 this station never sent keeps an ALERT open", %{fake: fake} do
    receive_frame(fake, position_frame(0x61, 1, state: :sos), 1_000_000)
    assert rules(0x61) == ["sos"]

    # Someone else's level 3 ended the SOS: the SOS alert clears, this one opens.
    receive_frame(fake, position_frame(0x61, 2, state: :stopped, flags: @resolved), 16_000_000)
    assert rules(0x61) == ["remote_resolution"]
    assert [%{level: "alert"}] = Alerts.open_for(0x61)

    # The tag's next state change does not clear it.
    receive_frame(fake, position_frame(0x61, 3, state: :riding, flags: @resolved), 31_000_000)
    assert rules(0x61) == ["remote_resolution"]

    # A new emergency episode does.
    receive_frame(fake, position_frame(0x61, 4, state: :sos), 46_000_000)
    assert rules(0x61) == ["sos"]
  end

  test "the station's own Resolved raises nothing", %{fake: fake} do
    receive_frame(fake, position_frame(0x62, 1, state: :sos), 1_000_000)
    [alert] = Alerts.open_for(0x62)
    {:ok, _} = Alerts.resolve(alert.id, "op")
    settle()

    receive_frame(fake, position_frame(0x62, 2, state: :sos, state_age_s: 10), 6_000_000)
    assert List.last(seen_txs(fake)).seen.level == 3

    receive_frame(fake, position_frame(0x62, 3, state: :stopped, flags: @resolved), 21_000_000)
    assert Alerts.open_for(0x62) == []
  end

  test "a flag from before any emergency this station saw raises nothing", %{fake: fake} do
    receive_frame(fake, position_frame(0x63, 1, state: :riding, flags: @resolved), 1_000_000)
    assert Alerts.open_for(0x63) == []
  end
end

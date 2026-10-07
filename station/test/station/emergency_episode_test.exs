defmodule Station.EmergencyEpisodeTest do
  @moduledoc """
  Emergency episodes (ADR 0071): an operator's level belongs to the episode it
  was given in, and a new episode raises its alert again.
  """
  use Station.PipelineCase

  @acked [fix_valid: true, seen_received: true]

  test "a Resolved tag ALERT never cancels the SOS that follows it", %{fake: fake} do
    receive_frame(fake, position_frame(0x51, 1, state: :alert), 1_000_000)
    [alert] = Alerts.open_for(0x51)
    {:ok, _} = Alerts.resolve(alert.id, "op")
    settle()

    receive_frame(fake, position_frame(0x51, 2, state: :alert, flags: @acked), 6_000_000)
    assert List.last(seen_txs(fake)).seen.level == 3, "the resolved ALERT gets level 3"

    # The tag took level 3 and left ALERT, but that beacon was lost. The rider holds SOS.
    receive_frame(fake, position_frame(0x51, 4, state: :sos), 12_000_000)
    assert List.last(seen_txs(fake)).seen.level == 1, "a new emergency: never level 3"
    assert [%{rule: "sos"}] = Alerts.open_for(0x51)
    assert Station.Alarm.current() == :sos
  end

  test "SOS pressed again after a resolved SOS is a new emergency, though the frame between was lost",
       %{fake: fake} do
    receive_frame(fake, position_frame(0x52, 1, state: :sos), 1_000_000)

    receive_frame(
      fake,
      position_frame(0x52, 2, state: :sos, state_age_s: 10, flags: @acked),
      6_000_000
    )

    [alert] = Alerts.open_for(0x52)
    {:ok, _} = Alerts.resolve(alert.id, "op")
    settle()
    assert Station.Alarm.current() == nil

    receive_frame(
      fake,
      position_frame(0x52, 3, state: :sos, state_age_s: 10, flags: @acked),
      11_000_000
    )

    assert List.last(seen_txs(fake)).seen.level == 3
    assert Alerts.open_for(0x52) == [], "still the resolved SOS: it stays quiet"

    # seen_received back to 0: the tag left SOS (level 3 arrived) and re-entered it.
    receive_frame(fake, position_frame(0x52, 5, state: :sos), 20_000_000)
    assert List.last(seen_txs(fake)).seen.level == 1
    assert [%{rule: "sos"} = again] = Alerts.open_for(0x52)
    assert again.id != alert.id
    assert Station.Alarm.current() == :sos
  end

  test "a lower state_age shows a new SOS even when no SEEN had reached the tag", %{fake: fake} do
    receive_frame(fake, position_frame(0x53, 1, state: :sos, state_age_s: 20), 1_000_000)
    [alert] = Alerts.open_for(0x53)
    {:ok, _} = Alerts.resolve(alert.id, "op")
    settle()

    receive_frame(fake, position_frame(0x53, 2, state: :sos, state_age_s: 30), 6_000_000)
    assert List.last(seen_txs(fake)).seen.level == 3

    receive_frame(fake, position_frame(0x53, 4, state: :sos, state_age_s: 0), 16_000_000)
    assert List.last(seen_txs(fake)).seen.level == 1
    assert [%{rule: "sos"}] = Alerts.open_for(0x53)
  end

  test "a late frame from the replay window's past neither moves the tag back nor starts an episode",
       %{fake: fake} do
    receive_frame(fake, position_frame(0x54, 1, state: :sos), 1_000_000)

    receive_frame(
      fake,
      position_frame(0x54, 3, state: :sos, state_age_s: 10, flags: @acked),
      11_000_000
    )

    [alert] = Alerts.open_for(0x54)
    {:ok, _} = Alerts.resolve(alert.id, "op")
    settle()
    episode = Tracker.get(0x54).episode

    # Seq 2 arrives late, carrying the flags and age it had when sent.
    receive_frame(fake, position_frame(0x54, 2, state: :sos), 12_000_000)
    tag = Tracker.get(0x54)
    assert tag.frame.seq == 3
    assert tag.episode == episode
    assert Alerts.open_for(0x54) == []
  end

  test "Responding carries over when the tag re-enters SOS while its alert is still open", %{
    fake: fake
  } do
    receive_frame(fake, position_frame(0x55, 1, state: :sos), 1_000_000)
    [alert] = Alerts.open_for(0x55)
    {:ok, _} = Alerts.responding(alert.id, "op")
    settle()

    receive_frame(
      fake,
      position_frame(0x55, 2, state: :sos, state_age_s: 10, flags: @acked),
      6_000_000
    )

    assert List.last(seen_txs(fake)).seen.level == 2

    # The rider cancelled (that frame lost) and pressed SOS again.
    receive_frame(fake, position_frame(0x55, 4, state: :sos), 16_000_000)
    assert List.last(seen_txs(fake)).seen.level == 1, "a new episode starts at level 1"
    assert [%{id: id}] = Alerts.open_for(0x55)
    assert id == alert.id, "the open alert stays the operator's"
    assert Responder.level(0x55) == 2, "and its Responding applies to the new episode"
  end
end

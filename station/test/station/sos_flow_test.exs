defmodule Station.SosFlowTest do
  @moduledoc """
  Integration through the in-process fake modem (spec 16): SOS frame in →
  alert raised → alarm sounds → automatic SEEN level 1 with the right
  `tx_at_us` → operator Responding → SEEN level 2 → the tag's next frame
  carries `responder_coming` → Resolved → SEEN level 3, alert closed.
  """
  use Station.PipelineCase

  @tag_id 0x000007
  @slot 400_000
  @jitter 50_000

  for codec <- [:nif, :pure] do
    @tag codec: codec
    test "operator flow end to end (#{codec} codec)", %{fake: fake} do
      FakeModem.subscribe(fake)

      receive_frame(
        fake,
        position_frame(@tag_id, 100, state: :sos, lat: 46.15, lon: 9.35),
        10_000_000
      )

      assert [alert] = Alerts.list_open()
      assert {alert.rule, alert.level, alert.device_id} == {"sos", "sos", @tag_id}
      assert Station.Alarm.current() == :sos

      assert [tx1] = seen_txs(fake)
      assert tx1.seen.type == :seen
      assert tx1.seen.src_id == 0xF00001

      assert {tx1.seen.target_id, tx1.seen.target_seq, tx1.seen.level, tx1.seen.responder_kind} ==
               {@tag_id, 100, 1, 1}

      assert tx1.tx_at_us >= 10_000_000 + @slot - @jitter
      assert tx1.tx_at_us <= 10_000_000 + @slot + @jitter

      # Seen: silences the alarm.
      {:ok, _} = Alerts.ack(alert.id, "anna")
      settle()
      assert Station.Alarm.current() == nil

      # Responding: the next SOS frame is answered with level 2.
      {:ok, a} = Alerts.responding(alert.id, "anna")
      assert a.responding_at
      settle()

      receive_frame(
        fake,
        position_frame(@tag_id, 101, state: :sos, flags: [fix_valid: true, seen_received: true]),
        15_000_000
      )

      assert [_, tx2] = seen_txs(fake)
      assert {tx2.seen.target_seq, tx2.seen.level} == {101, 2}
      assert tx2.seen.seq == tx1.seen.seq + 1

      # The tag's following frame shows the loop is closed.
      receive_frame(
        fake,
        position_frame(@tag_id, 102,
          state: :sos,
          flags: [fix_valid: true, seen_received: true, responder_coming: true]
        ),
        20_000_000
      )

      tag = Tracker.get(@tag_id)
      assert tag.frame.flags.responder_coming
      assert tag.seen_sent.level == 2

      # Level 2 is acknowledged, so that frame is not answered (ADR 0009).
      assert length(seen_txs(fake)) == 2

      # Resolved closes the alert and answers the next frame with level 3.
      {:ok, resolved} = Alerts.resolve(alert.id, "anna", "picked up by RIB")
      assert resolved.resolved_at
      assert Alerts.list_open() == []

      # Still the same SOS: its flags stay set until the tag leaves it (spec 7.8).
      receive_frame(
        fake,
        position_frame(@tag_id, 103,
          state: :sos,
          flags: [fix_valid: true, seen_received: true, responder_coming: true]
        ),
        25_000_000
      )

      assert List.last(seen_txs(fake)).seen.level == 3

      assert Alerts.list_open() == [],
             "an operator-resolved SOS does not re-raise while the tag is still in SOS"

      # Tag leaves SOS: no more SEEN, no new alert.
      receive_frame(fake, position_frame(@tag_id, 104, state: :stopped), 30_000_000)
      assert length(seen_txs(fake)) == 3
      assert Alerts.list_open() == []

      # `seen_tx` rows come with the store's next batch (ADR 0070).
      Station.Store.flush()
      kinds = Station.Events.recent(50) |> Enum.map(& &1.kind)

      for k <- ~w(alert_raised alert_acked alert_responding alert_resolved seen_tx),
          do: assert(k in kinds)
    end
  end

  test "ALERT frames are answered with SEEN level 1 too; non-emergency frames are not", %{
    fake: fake
  } do
    receive_frame(fake, position_frame(0x42, 1, state: :riding), 1_000_000)
    assert seen_txs(fake) == []
    receive_frame(fake, position_frame(0x42, 2, state: :alert), 2_000_000)
    assert [%{seen: %{level: 1, target_seq: 2}}] = seen_txs(fake)
    assert [%{rule: "tag_alert", level: "alert"}] = Alerts.list_open()
  end

  test "automatic level 1 stops once the tag reports seen_received (ADR 0009)", %{fake: fake} do
    receive_frame(fake, position_frame(0x44, 1, state: :sos), 1_000_000)
    assert [%{seen: %{level: 1, target_seq: 1}}] = seen_txs(fake)

    # A lost SEEN: the next frame is still unacknowledged, so it is answered again.
    receive_frame(fake, position_frame(0x44, 2, state: :sos), 6_000_000)
    assert length(seen_txs(fake)) == 2

    # Acknowledged: no more automatic SEENs for this emergency.
    for seq <- 3..6 do
      receive_frame(
        fake,
        position_frame(0x44, seq, state: :sos, flags: [fix_valid: true, seen_received: true]),
        seq * 5_000_000
      )
    end

    assert length(seen_txs(fake)) == 2
  end

  test "duplicates and replays are dropped and never answered", %{fake: fake} do
    f = position_frame(0x43, 10, state: :sos)
    receive_frame(fake, f, 1_000_000)
    receive_frame(fake, f, 1_000_500)
    assert length(seen_txs(fake)) == 1
    assert Tracker.get(0x43).duplicates == 1
  end

  test "foreign and corrupt frames are counted", %{fake: fake} do
    {:ok, foreign} =
      Station.Codec.encode(:beacon, 5, 1, Frame.position_fields([]), :binary.copy(<<0xAA>>, 16))

    receive_frame(fake, foreign, 1_000_000)
    receive_frame(fake, "garbage", 1_000_100)
    stats = Station.Ingest.stats()
    assert stats.errors[:bad_mic] == 1
    assert stats.errors[:too_short] == 1
    assert Tracker.all() == []
  end

  test "late SEEN rejected by the modem is logged", %{fake: fake} do
    # The modem clock is already past rx_done + 400 ms when the TX arrives.
    FakeModem.set_now(fake, 5_000_000)
    FakeModem.inject_rx(fake, position_frame(0x44, 1, state: :sos), rx_done_us: 1_000_000)
    settle()
    settle()
    assert Responder.status().rejected == %{too_late: 1}
    Station.Store.flush()
    assert [%{kind: "seen_rejected"}] = Station.Events.by_kind(:seen_rejected)
  end
end

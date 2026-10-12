defmodule Station.RadioTest do
  @moduledoc """
  Modem link behaviour (spec 8, ADR 0020): CONFIG + PING on open and on HELLO,
  clock sync, COBS stream handling, TX bookkeeping (spec 14.7 "Rejections"),
  and the link-fault half of radio down (spec 14.2, ADR 0025).
  """
  use Station.PipelineCase

  import ExUnit.CaptureLog

  @no_modem "/dev/rescue-beacon-test-no-such-modem"

  defp station_id, do: Station.Config.station_id()

  defp count(fake, pattern_fun), do: Enum.count(FakeModem.received(fake), pattern_fun)

  test "sends CONFIG, PING and GET_STATUS on open", %{fake: fake} do
    msgs = FakeModem.received(fake)
    assert {:config, cfg} = Enum.find(msgs, &match?({:config, _}, &1))
    assert cfg == Map.new(Application.fetch_env!(:station, :radio))
    assert Enum.any?(msgs, &match?({:ping, _}, &1))
    assert :get_status in msgs
    assert %{status: :connected, modem_status: %{fw_version: 0x100}} = Radio.status()
  end

  test "re-sends CONFIG on HELLO and maps the modem clock", %{fake: fake} do
    before = Enum.count(FakeModem.received(fake), &match?({:config, _}, &1))
    FakeModem.set_now(fake, 42_000_000)
    FakeModem.hello(fake)
    settle()
    settle()
    assert Enum.count(FakeModem.received(fake), &match?({:config, _}, &1)) == before + 1
    assert Radio.status().hello.radio_chip == 0xF0
    assert Radio.modem_now_us() >= 42_000_000
  end

  test "a radio config change is pushed to the modem", %{fake: fake} do
    Station.Config.put_radio(%{sf: 8})
    settle()

    assert {:config, %{sf: 8}} =
             FakeModem.received(fake) |> Enum.filter(&match?({:config, _}, &1)) |> List.last()
  end

  test "send_config re-sends the current CONFIG", %{fake: fake} do
    before = count(fake, &match?({:config, _}, &1))
    Radio.send_config()
    settle()
    assert count(fake, &match?({:config, _}, &1)) == before + 1
  end

  test "a modem configured at boot is opened and configured without waiting for HELLO (ADR 0020)",
       %{fake: fake} do
    :ok = stop_supervised(Station.Radio)
    n = length(FakeModem.received(fake))

    start_supervised!({Station.Radio, device: {:fake, fake}})
    settle()

    fresh = Enum.drop(FakeModem.received(fake), n)
    assert Enum.any?(fresh, &match?({:config, _}, &1))
    assert Enum.any?(fresh, &match?({:ping, _}, &1))
    assert :get_status in fresh
    assert %{status: :connected} = Radio.status()
  end

  test "before the first PONG there is no modem clock estimate" do
    :ok = stop_supervised(Station.Radio)
    start_supervised!(Station.Radio)

    assert Radio.modem_now_us() == nil
    assert %{configured: false, link_up: false} = Radio.health()
    assert %{status: :disconnected, sync: nil} = Radio.status()
  end

  test "PINGs the modem every ping interval while connected, never while disconnected", %{
    fake: fake
  } do
    cfg = Application.get_env(:station, Station.Radio)
    on_exit(fn -> Application.put_env(:station, Station.Radio, cfg) end)
    Application.put_env(:station, Station.Radio, Keyword.put(cfg, :ping_interval_ms, 10))

    :ok = Radio.connect({:fake, fake})
    pings = fn -> count(fake, &match?({:ping, _}, &1)) end
    n = pings.()
    assert eventually(fn -> pings.() >= n + 3 end), "PING repeats on its interval"
    assert Radio.status().sync != nil

    :ok = Radio.disconnect()
    n = pings.()
    Process.sleep(50)
    assert pings.() == n, "no PING without a link"
  end

  describe "a rebooted modem's clock restarts at 0 (ADR 0110)" do
    setup %{fake: fake} do
      FakeModem.set_now(fake, 500_000_000)
      send(Process.whereis(Radio), :ping)
      settle()
      assert Radio.modem_now_us() >= 500_000_000
      :ok
    end

    test "HELLO forgets the old clock mapping", %{fake: fake} do
      FakeModem.set_now(fake, 1_000)
      FakeModem.hello(fake)
      settle()
      settle()
      assert Radio.modem_now_us() < 100_000_000, "follows the restarted clock"
      assert Radio.status().sync.rate > 0
    end

    test "a clock that runs backwards starts a new mapping, as when garble ate the HELLO",
         %{fake: fake} do
      FakeModem.set_now(fake, 1_000)
      send(Process.whereis(Radio), :ping)
      settle()
      assert Radio.modem_now_us() < 100_000_000, "follows the restarted clock"
      assert Radio.status().sync.rate > 0
    end
  end

  test "a PONG for a token the station never sent leaves the clock mapping alone" do
    sync = Radio.status().sync
    assert sync != nil
    modem_says({:pong, 999_999, 123})
    assert Radio.status().sync == sync
  end

  describe "serial stream (spec 8 COBS framing)" do
    test "noise is counted and skipped; a frame split across reads is reassembled" do
      errors = Radio.status().decode_errors
      modem_bytes(<<0x05, 0xAA, 0xBB, 0xCC, 0xDD, 0>>)
      assert Radio.status().decode_errors == errors + 1

      {:ok, wire} =
        Codec.modem_encode_modem({:rx, 1_000_000, -900, 75, position_frame(0x71, 1, state: :sos)})

      half = div(byte_size(wire), 2)
      modem_bytes(binary_part(wire, 0, half))
      assert Tracker.get(0x71) == nil, "nothing is decoded before the delimiter"
      modem_bytes(binary_part(wire, half, byte_size(wire) - half))

      assert [%{rule: "sos"}] = Alerts.open_for(0x71)
      assert Radio.status().rx_count == 1
    end

    test "a long run of noise without delimiters does not swallow the next frame" do
      modem_bytes(:binary.copy(<<0x11>>, 5_000))

      {:ok, wire} =
        Codec.modem_encode_modem({:rx, 1_000_000, -900, 75, position_frame(0x72, 1, state: :sos)})

      modem_bytes(wire)
      assert [%{rule: "sos"}] = Alerts.open_for(0x72)
    end

    test "modem LOG lines and stray TX results do not disturb the link" do
      modem_says({:log, 2, "radio ok"})
      rejected = Radio.status().rejected
      modem_says({:tx_done, 5_000_000, 41_000})
      modem_says({:tx_rejected, 3})

      assert %{status: :connected, rejected: r} = Radio.status()
      assert r == rejected + 1
    end
  end

  test "stray messages, e.g. late data from a closed port, are ignored" do
    radio = Process.whereis(Station.Radio)
    send(radio, {:circuits_uart, "/dev/ttyACM9", "late bytes"})
    settle()
    assert %{status: :connected} = Radio.status()

    :ok = Radio.disconnect()
    send(radio, {:circuits_uart, "/dev/ttyACM9", "late bytes"})
    settle()
    assert Process.whereis(Station.Radio) == radio
    assert %{status: :disconnected} = Radio.status()
  end

  describe "TX bookkeeping (spec 8, 14.7)" do
    setup %{fake: fake} do
      # The test decides what the modem answers.
      intercept_modem(fake)
      {:ok, frame} = Codec.encode_seen(0xF00001, 1, 0x10, 1, 1)
      %{frame: frame}
    end

    test "TX_REJECTED goes to the newest pending TX, TX_DONE to the oldest", %{frame: frame} do
      Radio.transmit(frame, 0, %{n: 1})
      Radio.transmit(frame, 0, %{n: 2})
      settle()

      modem_says({:tx_rejected, 1})
      assert_received {:radio_tx, {:rejected, :duty_cycle}, %{n: 2}}
      modem_says({:tx_done, 5_000_000, 41_000})
      assert_received {:radio_tx, :done, %{n: 1}}
    end

    test "the oldest of more pending TX than the modem can hold fail as :no_reply (ADR 0075 #11)",
         %{frame: frame} do
      for n <- 1..9, do: Radio.transmit(frame, 0, %{n: n})
      settle()
      assert_received {:radio_tx, {:rejected, :no_reply}, %{n: 1}}

      for n <- 2..9 do
        modem_says({:tx_done, 5_000_000, 41_000})
        assert_received {:radio_tx, :done, %{n: ^n}}
      end
    end

    test "a frame the serial protocol cannot carry is refused as :too_long, not sent", %{
      fake: fake
    } do
      n = length(FakeModem.txs(fake))
      before = Radio.status()
      Radio.transmit(:binary.copy(<<1>>, 256), 0, %{n: 1})
      settle()
      assert_received {:radio_tx, {:rejected, :too_long}, %{n: 1}}
      assert length(FakeModem.txs(fake)) == n

      # Not a link fault: the link, its error and the modem counters are untouched,
      # so radio down (ADR 0025) cannot see it.
      assert %{status: :connected, last_error: nil, rejected: r, tx_count: t} = Radio.status()
      assert {r, t} == {before.rejected, before.tx_count}
      assert %{link_up: true, link_down_since_ms: nil} = Radio.health()

      # The same frame with the link closed is still the frame's fault.
      :ok = Radio.disconnect()
      Radio.transmit(:binary.copy(<<1>>, 256), 0, %{n: 2})
      settle()
      assert_received {:radio_tx, {:rejected, :too_long}, %{n: 2}}
    end

    test "a TX without request info is still answered", %{frame: frame} do
      Radio.transmit(frame, 0)
      settle()
      modem_says({:tx_done, 5_000_000, 41_000})
      assert_received {:radio_tx, :done, %{}}
    end

    test "every modem rejection reason reaches the requester", %{frame: frame} do
      for {code, reason} <- [{1, :duty_cycle}, {2, :too_late}, {3, :busy}, {4, :bad_config}] do
        Radio.transmit(frame, 0, %{code: code})
        settle()
        modem_says({:tx_rejected, code})
        assert_received {:radio_tx, {:rejected, ^reason}, %{code: ^code}}
      end
    end

    test "a HELLO means the modem rebooted: queued TX fail with :modem_rebooted", %{frame: frame} do
      Radio.transmit(frame, 0, %{n: 1})
      settle()
      modem_says({:hello, 0, 0x100, 0xF0})
      assert_received {:radio_tx, {:rejected, :modem_rebooted}, %{n: 1}}
    end

    test "closing the link fails queued TX, and TX without a link is rejected at once", %{
      frame: frame
    } do
      Radio.transmit(frame, 0, %{n: 1})
      settle()
      :ok = Radio.disconnect()
      assert_received {:radio_tx, {:rejected, :not_connected}, %{n: 1}}

      Radio.transmit(frame, 0, %{n: 2})
      settle()
      assert_received {:radio_tx, {:rejected, :not_connected}, %{n: 2}}
    end
  end

  describe "radio down: link faults (ADR 0025)" do
    test "a modem that cannot be opened raises one station ALERT after 30 s; a working link resolves it",
         %{fake: fake} do
      assert {:error, _} = Radio.connect(@no_modem)
      assert %{status: :disconnected, device: @no_modem} = Radio.status()
      assert %{configured: true, link_up: false} = Radio.health()

      # The station keeps retrying the device.
      log =
        capture_log(fn ->
          send(Process.whereis(Station.Radio), {:reconnect, @no_modem})
          settle()
        end)

      assert log =~ "cannot open modem"

      advance(29_000)
      assert Alerts.open_for(station_id()) == []
      assert %{reason: :link} = Rules.deaf()
      advance(2_000)
      assert [%{rule: "radio_down", level: "alert"} = alert] = Alerts.open_for(station_id())
      assert Station.Alarm.current() == :alert

      :ok = Radio.connect({:fake, fake})
      advance(1_000)
      assert Alerts.open_for(station_id()) == []
      assert Rules.deaf() == nil
      assert %{actor: "auto", notes: notes} = Alerts.get(alert.id)
      assert notes =~ "radio restored"
      assert Station.Alarm.current() == nil

      # The retry timer of the failed device must not replace the working link.
      send(Process.whereis(Station.Radio), {:reconnect, @no_modem})
      settle()
      assert %{status: :connected, device: "fake:" <> _} = Radio.status()
    end

    test "an open link whose modem stopped answering PINGs raises radio_down", %{fake: fake} do
      rules = Application.get_env(:station, Station.Rules)
      on_exit(fn -> Application.put_env(:station, Station.Rules, rules) end)
      # PONG age is wall time scaled to the rule clock: here the scale is 1.
      Application.put_env(:station, Station.Rules, Keyword.put(rules, :radio_down_after_s, 0.1))

      # The modem hangs: nothing it says reaches the station any more.
      intercept_modem(fake)
      Process.sleep(150)
      stale = Radio.health().pong_age_ms
      assert stale >= 100

      advance(1_000)
      assert [%{rule: "radio_down", level: "alert"} = alert] = Alerts.open_for(station_id())
      assert %{reason: :link} = Rules.deaf()

      # Back to the configured threshold before checking recovery.
      Application.put_env(:station, Station.Rules, rules)

      # The modem reboots: HELLO → CONFIG + PING → PONG.
      release_modem(fake)
      FakeModem.hello(fake)
      settle()
      settle()
      assert Radio.health().pong_age_ms < stale, "the PONG refreshed the link health"

      advance(1_000)
      assert Alerts.open_for(station_id()) == []
      assert Alerts.get(alert.id).notes =~ "radio restored"
    end
  end

  describe "modem checks (ADR 0078)" do
    defp status(config) do
      {:status,
       %{
         fw_version: 1,
         uptime_s: 1,
         duty_used_ms_last_hour: 0,
         rx_count: 0,
         crc_error_count: 0,
         config: config
       }}
    end

    defp configs_sent(fake), do: Enum.count(FakeModem.received(fake), &match?({:config, _}, &1))

    defp put_env(mod, kv) do
      old = Application.get_env(:station, mod)
      on_exit(fn -> Application.put_env(:station, mod, old) end)
      Application.put_env(:station, mod, Keyword.merge(old || [], kv))
    end

    test "other radio settings get CONFIG again; twice in a row is radio down until STATUS matches",
         %{fake: fake} do
      intercept_modem(fake)
      wrong = Map.put(Station.Config.radio(), :sf, 12)
      before = configs_sent(fake)

      modem_says(status(wrong))
      assert configs_sent(fake) == before + 1, "CONFIG re-sent on a mismatch"
      refute Radio.health().config_mismatch, "one mismatch may be a CONFIG still in flight"
      advance(1_000)
      assert Alerts.open_for(station_id()) == []

      modem_says(status(wrong))
      assert Radio.health().config_mismatch
      advance(1_000)
      assert [%{rule: "radio_down"} = alert] = Alerts.open_for(station_id())
      assert %{reason: :link} = Rules.deaf()

      modem_says(status(Station.Config.radio()))
      refute Radio.health().config_mismatch
      advance(1_000)
      assert Alerts.open_for(station_id()) == []
      assert Alerts.get(alert.id).notes =~ "radio restored"
    end

    test "STATUS is polled with the PINGs every status_interval_ms", %{fake: fake} do
      polls = fn -> Enum.count(FakeModem.received(fake), &(&1 == :get_status)) end
      put_env(Station.Radio, status_interval_ms: 60_000)
      before = polls.()

      send(Process.whereis(Station.Radio), :ping)
      settle()
      assert polls.() == before, "not yet due"

      put_env(Station.Radio, status_interval_ms: 0)
      send(Process.whereis(Station.Radio), :ping)
      settle()
      assert polls.() == before + 1
    end

    test "an open link without PONG for radio_down_after_s plus a PING interval is reopened",
         %{fake: fake} do
      put_env(Station.Rules, radio_down_after_s: 0.1)
      put_env(Station.Radio, ping_interval_ms: 50)
      intercept_modem(fake)
      # Re-arm the PING timer with the short interval.
      send(Process.whereis(Station.Radio), :ping)

      assert eventually(fn -> Station.Events.by_kind(:modem_recycled) != [] end)
      # Reopening attached the fake modem to the Radio again: PONGs flow.
      assert eventually(fn -> Radio.health().pong_age_ms < 100 end)
    end
  end
end

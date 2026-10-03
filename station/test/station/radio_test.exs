defmodule Station.RadioTest do
  @moduledoc "Modem link behaviour (spec 8): CONFIG + PING on open and on HELLO, clock sync."
  use Station.PipelineCase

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
end

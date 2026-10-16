defmodule Station.PipelineCase do
  @moduledoc """
  Starts the full station pipeline (Config → Radio) per test on a manual
  rule clock, connected to an in-process `Station.FakeModem`.

  Helpers build real frames with `Station.Codec`, inject them through the
  fake modem, and `settle/0` waits until every pipeline stage has drained its
  mailbox, so assertions are deterministic.
  """
  use ExUnit.CaseTemplate

  alias Station.{Clock, Codec, FakeModem, Frame}

  using do
    quote do
      @moduletag :capture_log
      import Station.PipelineCase
      alias Station.{Alerts, Clock, Codec, FakeModem, Frame, Radio, Responder, Rules, Tracker}
    end
  end

  setup tags do
    Station.DataCase.setup_sandbox(Map.put(tags, :async, false))
    Clock.init(mode: :manual)
    Clock.set(Map.get(tags, :start_ms, 1_000_000))
    Application.put_env(:station, :codec_backend, Map.get(tags, :codec, :nif))

    for child <- Station.Application.pipeline_children() do
      start_supervised!(child)
    end

    # Per-test DB: drop names cached by earlier tests.
    _ = Station.Roster.refresh_names()
    fake = start_supervised!({FakeModem, []})
    :ok = Station.Radio.connect({:fake, fake})
    settle()
    on_exit(fn -> Application.put_env(:station, :codec_backend, :nif) end)
    %{fake: fake}
  end

  @doc "Waits until every pipeline process has processed its queued messages."
  def settle do
    for name <- [
          Station.Radio,
          Station.Ingest,
          Station.Tracker,
          Station.Responder,
          Station.Rules,
          Station.Alerts,
          Station.Alarm,
          Station.Shore,
          Station.Radio
        ] do
      if Process.whereis(name), do: :sys.get_state(name)
    end

    :ok
  end

  @doc "Raw frame bytes for a tag position frame."
  def position_frame(id, seq, opts \\ []) do
    type =
      Keyword.get(opts, :type, if(Keyword.get(opts, :state) == :sos, do: :sos, else: :beacon))

    {:ok, bytes} = Codec.encode(type, id, seq, Frame.position_fields(opts))
    bytes
  end

  @doc "Injects a frame at modem time `rx_done_us` and lets the pipeline settle."
  def receive_frame(fake, bytes, rx_done_us, opts \\ []) do
    FakeModem.set_now(fake, rx_done_us)
    FakeModem.inject_rx(fake, bytes, Keyword.put(opts, :rx_done_us, rx_done_us))
    settle()
    settle()
  end

  @doc "Advances the rule clock and runs a rules tick."
  def advance(ms) do
    Clock.advance(ms)
    Station.Rules.run_tick()
    settle()
  end

  @doc "Decodes the SEEN frames the station asked the modem to transmit."
  def seen_txs(fake) do
    for tx <- FakeModem.txs(fake) do
      {:ok, f} = Codec.decode(tx.frame)
      Map.put(tx, :seen, f)
    end
  end

  @doc """
  Puts the test between the fake modem and the station: the modem's replies
  (TX_DONE, PONG, …) come to the test process instead of `Station.Radio`, so
  the test decides what the station hears with `modem_says/1`. The modem still
  records what the station sends (`FakeModem.txs/1`, `received/1`).
  """
  def intercept_modem(fake), do: FakeModem.attach(fake, self())

  @doc "Reconnects the fake modem's replies to `Station.Radio`."
  def release_modem(fake), do: FakeModem.attach(fake, Process.whereis(Station.Radio))

  @doc "Sends one modem → host message (spec 8) to the station over the fake link."
  def modem_says(msg) do
    {:ok, wire} = Codec.modem_encode_modem(msg)
    modem_bytes(wire)
  end

  @doc "Sends raw serial bytes to the station over the fake link."
  def modem_bytes(data) do
    send(Process.whereis(Station.Radio), {:fake_modem, data})
    settle()
    settle()
  end

  @doc "Polls `fun` until it returns a truthy value or `timeout_ms` passes."
  def eventually(fun, timeout_ms \\ 2_000) do
    deadline = System.monotonic_time(:millisecond) + timeout_ms
    poll(fun, deadline)
  end

  defp poll(fun, deadline) do
    cond do
      result = fun.() ->
        result

      System.monotonic_time(:millisecond) > deadline ->
        false

      true ->
        Process.sleep(5)
        poll(fun, deadline)
    end
  end
end

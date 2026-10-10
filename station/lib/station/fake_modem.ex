defmodule Station.FakeModem do
  @moduledoc """
  An in-process stand-in for the radio modem (spec 8, 16 "in-process fake
  modem"), speaking the real wire protocol through `Station.Codec`.

  Tests drive the modem clock explicitly (`set_now/2`), inject received frames
  (`inject_rx/3`) and inspect what the station asked to transmit (`txs/1`, or
  `subscribe/1` for `{:fake_modem_tx, tx}` messages).
  """
  use GenServer

  alias Station.Codec
  alias Station.Codec.Nif

  def start_link(opts \\ []),
    do: GenServer.start_link(__MODULE__, opts, Keyword.take(opts, [:name]))

  def attach(fake, radio), do: GenServer.call(fake, {:attach, radio})
  def host_bytes(fake, data), do: GenServer.call(fake, {:host_bytes, data})

  @doc "Sends a received LoRa frame to the station as an RX message."
  def inject_rx(fake, frame, opts \\ []), do: GenServer.call(fake, {:inject_rx, frame, opts})

  def hello(fake), do: GenServer.call(fake, :hello)
  def set_now(fake, us), do: GenServer.call(fake, {:set_now, us})
  def now(fake), do: GenServer.call(fake, :now)
  def txs(fake), do: GenServer.call(fake, :txs)
  def config(fake), do: GenServer.call(fake, :config)
  def received(fake), do: GenServer.call(fake, :received)
  def subscribe(fake), do: GenServer.call(fake, {:subscribe, self()})

  @doc "A muted modem still takes the host's messages but answers none, like a hung modem."
  def mute(fake, muted), do: GenServer.call(fake, {:mute, muted})

  @impl true
  def init(_opts) do
    {:ok,
     %{radio: nil, now_us: 0, buf: "", txs: [], config: nil, received: [], subs: [], muted: false}}
  end

  @impl true
  def handle_call({:attach, radio}, _from, s), do: {:reply, :ok, %{s | radio: radio}}
  def handle_call({:subscribe, pid}, _from, s), do: {:reply, :ok, %{s | subs: [pid | s.subs]}}
  def handle_call({:mute, muted}, _from, s), do: {:reply, :ok, %{s | muted: muted}}
  def handle_call(:txs, _from, s), do: {:reply, Enum.reverse(s.txs), s}
  def handle_call(:config, _from, s), do: {:reply, s.config, s}
  def handle_call(:received, _from, s), do: {:reply, Enum.reverse(s.received), s}
  def handle_call(:now, _from, s), do: {:reply, s.now_us, s}
  def handle_call({:set_now, us}, _from, s), do: {:reply, :ok, %{s | now_us: us}}

  def handle_call(:hello, _from, s) do
    reply(s, {:hello, 0, 0x100, 0xF0})
    {:reply, :ok, s}
  end

  def handle_call({:inject_rx, frame, opts}, _from, s) do
    rx_done = Keyword.get(opts, :rx_done_us, s.now_us)
    s = %{s | now_us: max(s.now_us, rx_done)}

    reply(
      s,
      {:rx, rx_done, Keyword.get(opts, :rssi_x10, -900), Keyword.get(opts, :snr_x10, 75), frame}
    )

    {:reply, :ok, s}
  end

  def handle_call({:host_bytes, data}, _from, s) do
    parts = :binary.split(s.buf <> data, <<0>>, [:global])
    {blocks, [rest]} = Enum.split(parts, -1)
    s = Enum.reduce(Enum.reject(blocks, &(&1 == "")), %{s | buf: rest}, &handle_block/2)
    {:reply, :ok, s}
  end

  defp handle_block(block, s) do
    case Codec.modem_decode(block, :host_to_modem) do
      {:ok, msg} ->
        s = %{s | received: [msg | s.received]}
        handle_host(msg, s)

      {:error, _} ->
        s
    end
  end

  defp handle_host({:config, c}, s), do: %{s | config: c}

  defp handle_host({:ping, token}, s) do
    reply(s, {:pong, token, s.now_us})
    s
  end

  defp handle_host(:get_status, s) do
    c = s.config || Application.fetch_env!(:station, :radio)

    reply(
      s,
      {:status,
       %{
         fw_version: 0x100,
         uptime_s: div(s.now_us, 1_000_000),
         duty_used_ms_last_hour: 0,
         rx_count: 0,
         crc_error_count: 0,
         config: c
       }}
    )

    s
  end

  defp handle_host({:tx, at, frame}, s) do
    if at != 0 and at < s.now_us do
      reply(s, {:tx_rejected, 2})
      s
    else
      start = if at == 0, do: s.now_us, else: at
      c = s.config || Application.fetch_env!(:station, :radio)
      airtime = Nif.airtime_us(c.sf, c.bw_khz, c.cr, c.preamble, byte_size(frame))
      tx = %{tx_at_us: at, start_us: start, frame: frame, airtime_us: airtime}
      Enum.each(s.subs, &send(&1, {:fake_modem_tx, tx}))
      reply(s, {:tx_done, start + airtime, airtime})
      %{s | txs: [tx | s.txs]}
    end
  end

  defp reply(%{radio: nil}, _msg), do: :ok
  defp reply(%{muted: true}, _msg), do: :ok

  defp reply(s, msg) do
    {:ok, wire} = Codec.modem_encode_modem(msg)
    send(s.radio, {:fake_modem, wire})
  end
end

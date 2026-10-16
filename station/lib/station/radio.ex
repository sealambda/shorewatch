defmodule Station.Radio do
  @moduledoc """
  Owns the modem link (spec 8, 14.1): COBS framing, CONFIG + PING on open and
  on HELLO, PING/PONG every 10 s for the modem↔host clock mapping, TX
  scheduling on the modem clock. Received frames go to `Station.Ingest` as
  `{:rx, frame, meta}`; meta carries `rx_done_us`, `rssi`, `snr` (dB),
  `received_at` and the rule-clock `host_ms`.

  The device is `config :station, :modem_device` (`BEACON_MODEM`): a path such
  as `/dev/ttyACM0` or a twin pty, or `{:fake, pid}` for the in-process modem.
  `connect/1` switches devices at runtime.
  """
  use GenServer
  require Logger

  alias Station.{Clock, Codec, Config, Events, Ingest}

  # Mismatching STATUS replies in a row that count as radio down (ADR 0078).
  @mismatch_limit 2

  def start_link(opts \\ []), do: GenServer.start_link(__MODULE__, opts, name: __MODULE__)

  @doc "Opens `device` (path or `{:fake, pid}`), replacing any current link."
  def connect(device), do: GenServer.call(__MODULE__, {:connect, device})

  def disconnect, do: GenServer.call(__MODULE__, :disconnect)

  @doc """
  Queues a LoRa frame for transmission at `tx_at_us` on the modem clock
  (0 = as soon as possible). The caller receives `{:radio_tx, :done | {:rejected, reason}, info}`.

  Reasons: the modem's (`:duty_cycle`, `:too_late`, `:busy`, `:bad_config`),
  `:modem_rebooted`, `:not_connected` when the link is closed or the write
  fails, `:no_reply` when the modem never answered and newer requests pushed
  it out, or the codec's error when the request cannot be framed at all, e.g.
  `:too_long` for a frame over 255 bytes (spec 8, 14.7). Only link state feeds
  radio down (ADR 0025), never these replies.
  """
  def transmit(frame, tx_at_us, info \\ %{}),
    do: GenServer.cast(__MODULE__, {:tx, frame, tx_at_us, info, self()})

  @doc "Re-sends CONFIG (after a radio config change)."
  def send_config, do: GenServer.cast(__MODULE__, :send_config)

  def status, do: GenServer.call(__MODULE__, :status)

  @doc "Transmissions sent to the modem and not yet done or refused."
  def pending_tx, do: GenServer.call(__MODULE__, :pending_tx)

  @doc """
  Link health for the radio-down rule (spec 14.2, ADR 0025):

  * `configured`: a modem device is set or has been connected in this run;
  * `link_up`: the serial link is open;
  * `link_down_since_ms`: rule-clock time the link closed (nil while up);
  * `pong_age_ms`: rule-clock ms (wall time × time scale) since the last
    PONG, or since the link opened if no PONG has come yet (nil before the
    first connect);
  * `ponged`: a PONG has arrived since the link opened. Only that proves the
    modem answers, so radio down clears on it, not on the link opening;
  * `config_mismatch`: the modem reported radio settings other than the
    station's in its last #{@mismatch_limit} STATUS replies (ADR 0078).
  """
  def health(timeout \\ 1_000), do: GenServer.call(__MODULE__, :health, timeout)

  @doc "Estimated current modem clock in µs, or nil before the first PONG."
  def modem_now_us, do: GenServer.call(__MODULE__, :modem_now_us)

  defp ping_interval,
    do: Application.get_env(:station, __MODULE__, [])[:ping_interval_ms] || 10_000

  defp status_interval,
    do: Application.get_env(:station, __MODULE__, [])[:status_interval_ms] || 30_000

  # A link open this long without a PONG is closed and reopened (ADR 0078): one
  # PING interval past the moment Rules raises radio_down, so it raises first.
  defp recycle_after_ms do
    after_s = Application.get_env(:station, Station.Rules, [])[:radio_down_after_s] || 30
    round(after_s * 1000) + ping_interval()
  end

  # Rule-clock ms since the wall-clock instant `mono`: the link timers run on
  # the rule clock like the thresholds they meet, so against the twin at 20×
  # a hung modem is noticed after 30 simulated seconds (spec 14.7, ADR 0072).
  # In a manual-clock test the scale is 1, so this stays wall time there.
  defp rule_age_ms(mono),
    do: round((System.monotonic_time(:millisecond) - mono) * Clock.time_scale())

  @reject_reasons %{1 => :duty_cycle, 2 => :too_late, 3 => :busy, 4 => :bad_config}

  # ---------------------------------------------------------------- server

  @impl true
  def init(opts) do
    :ok = Phoenix.PubSub.subscribe(Station.PubSub, "config")

    s = %{
      transport: nil,
      handle: nil,
      device: nil,
      buf: "",
      status: :disconnected,
      pending: [],
      pings: %{},
      sync: nil,
      hello: nil,
      modem_status: nil,
      rx_count: 0,
      decode_errors: 0,
      tx_count: 0,
      rejected: 0,
      last_error: nil,
      next_token: 1,
      ever_connected: false,
      link_down_since_ms: Clock.now_ms(),
      last_pong_mono: nil,
      ponged: false,
      ping_timer: nil,
      status_sent_mono: nil,
      mismatches: 0
    }

    case Keyword.get(opts, :device, Application.get_env(:station, :modem_device)) do
      nil -> {:ok, s}
      device -> {:ok, s, {:continue, {:connect, device}}}
    end
  end

  @impl true
  def handle_continue({:connect, device}, s), do: {:noreply, do_connect(s, device)}

  @impl true
  def handle_call({:connect, device}, _from, s) do
    s = do_connect(close(s), device)
    {:reply, if(s.status == :connected, do: :ok, else: {:error, s.last_error}), s}
  end

  def handle_call(:disconnect, _from, s), do: {:reply, :ok, %{close(s) | device: nil}}

  def handle_call(:status, _from, s) do
    {:reply,
     Map.take(s, [
       :status,
       :device,
       :hello,
       :modem_status,
       :rx_count,
       :decode_errors,
       :tx_count,
       :rejected,
       :last_error,
       :sync
     ])
     |> Map.update!(:device, &format_device/1), s}
  end

  def handle_call(:modem_now_us, _from, s), do: {:reply, estimate_modem_now(s), s}
  def handle_call(:pending_tx, _from, s), do: {:reply, length(s.pending), s}

  def handle_call(:health, _from, s) do
    pong_age =
      s.last_pong_mono && rule_age_ms(s.last_pong_mono)

    {:reply,
     %{
       configured: s.ever_connected or s.device != nil,
       link_up: s.status == :connected,
       link_down_since_ms: if(s.status == :connected, do: nil, else: s.link_down_since_ms),
       pong_age_ms: pong_age,
       ponged: s.status == :connected and s.ponged,
       config_mismatch: s.status == :connected and s.mismatches >= @mismatch_limit
     }, s}
  end

  @impl true
  def handle_cast({:tx, frame, tx_at_us, info, owner}, s) do
    with {:ok, wire} <- encode_tx(tx_at_us, frame),
         :ok <- write(s, wire) do
      pending = s.pending ++ [%{info: info, owner: owner}]
      {:noreply, cap_pending(%{s | pending: pending, tx_count: s.tx_count + 1})}
    else
      {:unframeable, reason} ->
        # Nothing was sent and the link is fine: report the frame's own fault.
        send(owner, {:radio_tx, {:rejected, reason}, info})
        {:noreply, s}

      {:error, reason} ->
        send(owner, {:radio_tx, {:rejected, :not_connected}, info})
        {:noreply, %{s | last_error: reason}}
    end
  end

  def handle_cast(:send_config, s) do
    send_msg(s, {:config, Config.radio()})
    {:noreply, s}
  end

  @impl true
  def handle_info(:ping, %{status: :connected} = s) do
    if rule_age_ms(s.last_pong_mono) >= recycle_after_ms() do
      # A re-enumerated or wedged port: open it again (ADR 0075 #6, ADR 0078).
      Logger.warning("modem silent: reopening #{format_device(s.device)}")
      Events.log(:modem_recycled, %{device: format_device(s.device)})
      device = s.device
      {:noreply, do_connect(%{close(s) | device: device}, device)}
    else
      {:noreply, s |> schedule_ping() |> ping() |> poll_status()}
    end
  end

  def handle_info(:ping, s), do: {:noreply, %{s | ping_timer: nil}}

  def handle_info({:reconnect, device}, %{status: :disconnected, device: device} = s)
      when device != nil,
      do: {:noreply, do_connect(s, device)}

  def handle_info({:reconnect, _}, s), do: {:noreply, s}

  def handle_info({:radio_changed, _}, s) do
    send_msg(s, {:config, Config.radio()})
    {:noreply, s}
  end

  def handle_info({:spot_changed, _}, s), do: {:noreply, s}

  def handle_info(msg, %{transport: t, handle: h} = s) when t != nil do
    case t.translate(msg, h) do
      {:modem_bytes, data} ->
        {:noreply, handle_bytes(s, data)}

      {:modem_closed, reason} ->
        Logger.warning("modem link lost: #{inspect(reason)}")
        Events.log(:modem_lost, %{reason: inspect(reason)})
        device = s.device
        s = %{close(s) | device: device, last_error: reason}
        Process.send_after(self(), {:reconnect, device}, 2000)
        {:noreply, s}

      :ignore ->
        {:noreply, s}
    end
  end

  def handle_info(_msg, s), do: {:noreply, s}

  # ------------------------------------------------------------ internals

  defp do_connect(s, device) do
    {transport, dev} = transport_for(device)

    case transport.open(dev, self()) do
      {:ok, handle} ->
        Logger.info("modem connected on #{format_device(device)}")
        Events.log(:modem_connected, %{device: format_device(device)})

        s = %{
          s
          | transport: transport,
            handle: handle,
            device: device,
            status: :connected,
            buf: "",
            last_error: nil,
            ever_connected: true,
            link_down_since_ms: nil,
            # The PONG clock starts at connect: a modem that never answers
            # its first PING still counts as unresponsive (ADR 0025).
            last_pong_mono: System.monotonic_time(:millisecond),
            ponged: false,
            status_sent_mono: System.monotonic_time(:millisecond),
            mismatches: 0
        }

        # The modem may have said HELLO before we opened the port: configure now.
        send_msg(s, {:config, Config.radio()})
        s = ping(s)
        send_msg(s, :get_status)
        schedule_ping(s)

      {:error, reason} ->
        Logger.warning("cannot open modem #{format_device(device)}: #{inspect(reason)}")
        Process.send_after(self(), {:reconnect, device}, 2000)
        %{s | device: device, status: :disconnected, last_error: reason}
    end
  end

  defp transport_for({:fake, pid}), do: {Station.Radio.FakeTransport, pid}
  defp transport_for(path) when is_binary(path), do: {Station.Radio.UART, path}

  defp close(%{transport: nil} = s), do: s

  defp close(s) do
    s.transport.close(s.handle)
    s = fail_pending(s, :not_connected)

    %{
      s
      | transport: nil,
        handle: nil,
        status: :disconnected,
        buf: "",
        link_down_since_ms: Clock.now_ms()
    }
  end

  # One PING timer per link: reconnects must not multiply it.
  defp schedule_ping(s) do
    # The old timer may already have fired: a stray :ping only pings early and
    # reschedules, so whether the cancel found it does not matter.
    if s.ping_timer do
      :ok = Process.cancel_timer(s.ping_timer, info: false)
    end

    %{s | ping_timer: Process.send_after(self(), :ping, Clock.wall_ms(ping_interval()))}
  end

  # TX requests the modem can no longer answer (link closed, modem rebooted).
  defp fail_pending(s, reason) do
    for p <- s.pending, do: send(p.owner, {:radio_tx, {:rejected, reason}, p.info})
    %{s | pending: []}
  end

  # The modem holds at most 4 TX (spec 10.5, `TX_QUEUE`). More than twice
  # that pending, replies in flight included, means some were lost: the
  # oldest are given up on, so the list stays bounded (ADR 0075 #11).
  @max_pending 8

  defp cap_pending(%{pending: pending} = s) when length(pending) > @max_pending do
    {lost, kept} = Enum.split(pending, length(pending) - @max_pending)
    for p <- lost, do: send(p.owner, {:radio_tx, {:rejected, :no_reply}, p.info})
    %{s | pending: kept}
  end

  defp cap_pending(s), do: s

  defp format_device({:fake, pid}), do: "fake:#{inspect(pid)}"
  defp format_device(other), do: other

  defp send_msg(%{transport: nil}, _msg), do: {:error, :not_connected}

  defp send_msg(s, msg) do
    case Codec.modem_encode_host(msg) do
      {:ok, wire} -> s.transport.write(s.handle, wire)
      err -> err
    end
  end

  defp encode_tx(tx_at_us, frame) do
    case Codec.modem_encode_host({:tx, tx_at_us, frame}) do
      {:ok, wire} -> {:ok, wire}
      {:error, reason} -> {:unframeable, reason}
    end
  end

  defp write(%{transport: nil}, _wire), do: {:error, :not_connected}
  defp write(s, wire), do: s.transport.write(s.handle, wire)

  # GET_STATUS rides on the PING timer once `status_interval_ms` has passed.
  defp poll_status(s) do
    if s.status_sent_mono == nil or rule_age_ms(s.status_sent_mono) >= status_interval() do
      send_msg(s, :get_status)
      %{s | status_sent_mono: System.monotonic_time(:millisecond)}
    else
      s
    end
  end

  defp ping(s) do
    token = s.next_token
    send_msg(s, {:ping, token})

    pings =
      s.pings
      |> Map.put(token, System.monotonic_time(:microsecond))
      |> Map.take(Enum.to_list(max(1, token - 5)..token))

    %{s | pings: pings, next_token: token + 1}
  end

  defp handle_bytes(s, data) do
    {blocks, rest} = split_blocks(s.buf <> data)
    s = Enum.reduce(blocks, %{s | buf: rest}, &handle_block/2)
    # Guard against a stream with no delimiters.
    if byte_size(s.buf) > 4096, do: %{s | buf: ""}, else: s
  end

  defp split_blocks(buf) do
    parts = :binary.split(buf, <<0>>, [:global])
    {complete, [rest]} = Enum.split(parts, -1)
    {Enum.reject(complete, &(&1 == "")), rest}
  end

  defp handle_block(block, s) do
    case Codec.modem_decode(block, :modem_to_host) do
      {:ok, msg} -> handle_modem(msg, s)
      {:error, _} -> %{s | decode_errors: s.decode_errors + 1}
    end
  end

  defp handle_modem({:rx, rx_done_us, rssi_x10, snr_x10, frame}, s) do
    meta = %{
      rx_done_us: rx_done_us,
      rssi: rssi_x10 / 10,
      snr: snr_x10 / 10,
      received_at: Clock.utc_now(),
      host_ms: Clock.now_ms(),
      receiver_id: Config.station_id()
    }

    Ingest.rx(frame, meta)
    %{s | rx_count: s.rx_count + 1}
  end

  defp handle_modem({:hello, pv, fw, chip}, s) do
    Logger.info("modem HELLO protocol=#{pv} fw=#{fw} chip=#{chip}")
    Events.log(:modem_hello, %{protocol_version: pv, fw_version: fw, radio_chip: chip})
    # A HELLO means the modem rebooted: its TX queue is gone (spec 8, 14.7).
    s = fail_pending(s, :modem_rebooted)
    # Its clock restarted at 0 too: the old mapping no longer holds (ADR 0110).
    s = %{s | sync: nil}
    send_msg(s, {:config, Config.radio()})
    send_msg(s, :get_status)
    s = ping(s)
    %{s | hello: %{protocol_version: pv, fw_version: fw, radio_chip: chip}}
  end

  defp handle_modem({:pong, token, modem_now}, s) do
    case Map.pop(s.pings, token) do
      {nil, _} ->
        s

      {sent, pings} ->
        now = System.monotonic_time(:microsecond)
        mid = div(sent + now, 2)
        rate = rate(s.sync, mid, modem_now)

        %{
          s
          | pings: pings,
            sync: %{host_us: mid, modem_us: modem_now, rtt_us: now - sent, rate: rate},
            last_pong_mono: System.monotonic_time(:millisecond),
            ponged: true
        }
    end
  end

  defp handle_modem({:tx_done, _end, _airtime}, %{pending: [p | rest]} = s) do
    send(p.owner, {:radio_tx, :done, p.info})
    %{s | pending: rest}
  end

  defp handle_modem({:tx_done, _, _}, s), do: s

  defp handle_modem({:tx_rejected, code}, %{pending: pending} = s) when pending != [] do
    # Rejections are immediate, so they belong to the newest request.
    {rest, [p]} = Enum.split(pending, -1)
    reason = Map.get(@reject_reasons, code, code)
    send(p.owner, {:radio_tx, {:rejected, reason}, p.info})
    %{s | pending: rest, rejected: s.rejected + 1}
  end

  defp handle_modem({:tx_rejected, _}, s), do: %{s | rejected: s.rejected + 1}

  defp handle_modem({:status, st}, s) do
    s = %{s | modem_status: st}
    expected = Map.take(Config.radio(), Map.keys(st.config))

    if st.config == expected do
      %{s | mismatches: 0}
    else
      # A CONFIG may still be in flight: send it again, and count (ADR 0078).
      Logger.warning("modem radio settings #{inspect(st.config)}, expected #{inspect(expected)}")
      Events.log(:modem_config_mismatch, %{reported: st.config, expected: expected})
      send_msg(s, {:config, Config.radio()})
      %{s | mismatches: s.mismatches + 1}
    end
  end

  defp handle_modem({:log, level, text}, s) do
    Logger.info("modem log[#{level}]: #{text}")
    s
  end

  defp handle_modem(_other, s), do: s

  # Modem µs per host µs (1.0 on hardware, ≈ speed in the twin).
  defp rate(nil, _mid, _modem), do: 1.0

  # A modem clock that ran backwards restarted, though its HELLO was lost:
  # start a new mapping (ADR 0110).
  defp rate(prev, _mid, modem) when modem < prev.modem_us, do: 1.0

  defp rate(prev, mid, modem) do
    dh = mid - prev.host_us
    if dh > 0, do: (modem - prev.modem_us) / dh, else: prev.rate
  end

  defp estimate_modem_now(%{sync: nil}), do: nil

  defp estimate_modem_now(%{sync: sync}) do
    now = System.monotonic_time(:microsecond)
    round(sync.modem_us + (now - sync.host_us) * sync.rate)
  end
end

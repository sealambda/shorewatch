defmodule Station.Shore do
  @moduledoc """
  The station's SHORE beacon (spec 6.8, 14.1, ADR 0113): every
  `shore_period_s` (60 s, initial guess) ± 10% on the rule clock, with the
  station's TX power from its radio config, so tags know they are covered.

  It takes its seq from `Station.Responder` (one counter for every station
  frame, spec 6.5). SEENs always come first: while any TX is pending at the
  modem, and after a busy or duty-capped refusal, it tries again a second
  later. Any other refusal waits for the next period.
  """
  use GenServer
  require Logger

  alias Station.{Clock, Codec, Config, Events, Radio, Responder}

  @retry_ms 1_000

  def start_link(opts \\ []), do: GenServer.start_link(__MODULE__, opts, name: __MODULE__)

  @doc "Sends a due SHORE now (tests; the timer does this every second)."
  def run_tick, do: GenServer.call(__MODULE__, :tick)

  def status, do: GenServer.call(__MODULE__, :status)

  defp cfg, do: Application.get_env(:station, __MODULE__, [])
  defp period_s, do: Keyword.get(cfg(), :period_s, 60)

  @impl true
  def init(opts) do
    auto = Keyword.get(opts, :auto_tick, not Clock.manual?())
    if auto, do: schedule()
    # The first SHORE goes out at the first tick: a station announces itself.
    {:ok, %{next_at: Clock.now_ms(), sent: 0, rejected: %{}}}
  end

  @impl true
  def handle_call(:tick, _from, s), do: {:reply, :ok, tick(s)}
  def handle_call(:status, _from, s), do: {:reply, s, s}

  @impl true
  def handle_info(:tick, s) do
    schedule()
    {:noreply, tick(s)}
  end

  def handle_info({:radio_tx, :done, _info}, s), do: {:noreply, s}

  def handle_info({:radio_tx, {:rejected, reason}, info}, s) do
    Logger.info("SHORE rejected by modem: #{reason}")
    Events.log_async(:shore_rejected, Map.put(info, :reason, reason))
    s = %{s | rejected: Map.update(s.rejected, reason, 1, &(&1 + 1))}

    if reason in [:busy, :duty_cycle],
      do: {:noreply, %{s | next_at: Clock.now_ms() + @retry_ms}},
      else: {:noreply, s}
  end

  defp schedule do
    _ = Process.send_after(self(), :tick, Clock.wall_ms(@retry_ms))
    :ok
  end

  defp tick(s) do
    now = Clock.now_ms()

    cond do
      now < s.next_at -> s
      busy?() -> %{s | next_at: now + @retry_ms}
      true -> send_shore(s, now)
    end
  end

  # A pending TX may be a SEEN in its slot; a radio restarting is busy too.
  defp busy? do
    Radio.pending_tx() > 0
  catch
    :exit, _ -> true
  end

  defp send_shore(s, now) do
    period = period_s()
    next = %{s | next_at: now + jittered_ms(period)}

    with {:ok, seq} <- take_seq(),
         {:ok, bytes} <-
           Codec.encode_shore(Config.station_id(), seq, Config.radio().tx_power_dbm, period) do
      Radio.transmit(bytes, 0, %{kind: :shore, seq: seq})
      %{next | sent: s.sent + 1}
    else
      _ -> next
    end
  end

  defp take_seq do
    Responder.take_seq()
  catch
    :exit, _ -> :error
  end

  # ± 10% of the period, so two stations never stay aligned (ADR 0113).
  defp jittered_ms(period_s) do
    ms = period_s * 1000
    spread = div(ms, 10)
    ms - spread + :rand.uniform(2 * spread + 1) - 1
  end
end

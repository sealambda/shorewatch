defmodule Station.Rules do
  @moduledoc """
  Runs `Station.Rules.Engine` on every accepted frame and on a 1 s tick of
  the rule clock (spec 14.1), and hands changed condition sets to
  `Station.Alerts.reconcile/2`.
  """
  use GenServer

  alias Station.{Alerts, Clock, Config, Tracker}
  alias Station.Rules.Engine

  def start_link(opts \\ []), do: GenServer.start_link(__MODULE__, opts, name: __MODULE__)

  @doc "Evaluate one tag now (after a frame)."
  def on_frame(id), do: GenServer.cast(__MODULE__, {:frame, id})

  @doc "Evaluate every tag synchronously (tests; the timer does this every tick)."
  def run_tick, do: GenServer.call(__MODULE__, :tick)

  def config, do: Map.new(Application.get_env(:station, __MODULE__, []))

  @impl true
  def init(opts) do
    auto = Keyword.get(opts, :auto_tick, not Clock.manual?())
    if auto, do: schedule()
    {:ok, %{last: %{}, auto: auto}}
  end

  @impl true
  def handle_cast({:frame, id}, s), do: {:noreply, evaluate(Tracker.get(id), s)}

  @impl true
  def handle_call(:tick, _from, s), do: {:reply, :ok, tick(s)}

  @impl true
  def handle_info(:tick, s) do
    schedule()
    {:noreply, tick(s)}
  end

  defp schedule do
    Process.send_after(self(), :tick, Clock.wall_ms(config()[:tick_ms] || 1000))
  end

  defp tick(s), do: Enum.reduce(Tracker.all(), s, &evaluate/2)

  defp evaluate(nil, s), do: s

  defp evaluate(tag, s) do
    conditions = Engine.evaluate(tag, Clock.now_ms(), config(), Config.spot())

    if Map.get(s.last, tag.id) == conditions do
      s
    else
      Alerts.reconcile(tag.id, conditions, %{state: tag.frame && tag.frame.state})
      %{s | last: Map.put(s.last, tag.id, conditions)}
    end
  end
end

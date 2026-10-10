defmodule Station.Janitor do
  @moduledoc "Retention: frames and positions are kept 7 days (spec 14.5)."
  use GenServer
  import Ecto.Query
  require Logger

  alias Station.Repo
  alias Station.Schema.{FrameRow, Position}

  def start_link(opts \\ []), do: GenServer.start_link(__MODULE__, opts, name: __MODULE__)

  def purge_now, do: GenServer.call(__MODULE__, :purge)

  defp cfg, do: Application.get_env(:station, __MODULE__, [])

  @impl true
  def init(_) do
    Process.send_after(self(), :purge, 60_000)
    {:ok, %{}}
  end

  @impl true
  def handle_call(:purge, _from, s), do: {:reply, purge(), s}

  @impl true
  def handle_info(:purge, s) do
    # purge/0 logs the counts; a failed delete raises and the janitor restarts.
    _ = purge()
    Process.send_after(self(), :purge, cfg()[:interval_ms] || 3_600_000)
    {:noreply, s}
  end

  defp purge do
    cutoff =
      DateTime.add(DateTime.utc_now(), -(cfg()[:frames_retention_days] || 7) * 86_400, :second)

    {f, _} = Repo.delete_all(from r in FrameRow, where: r.received_at < ^cutoff)
    {p, _} = Repo.delete_all(from r in Position, where: r.ts < ^cutoff)
    if f + p > 0, do: Logger.info("janitor purged #{f} frames, #{p} positions")
    {f, p}
  end
end

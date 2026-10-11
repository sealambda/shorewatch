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

    f = delete_older(FrameRow, :received_at, cutoff)
    p = delete_older(Position, :ts, cutoff)
    if f + p > 0, do: Logger.info("janitor purged #{f} frames, #{p} positions")
    {f, p}
  end

  # In chunks, so no one delete holds SQLite's write lock for longer than an
  # insert waits for it (`busy_timeout`, ADR 0075 #8). Ends when a chunk
  # comes back short: each pass deletes a full chunk or is the last.
  # p10: allow R1 -- tail recursion; each pass deletes a full chunk of a finite table or is the last (ADR 0075).
  defp delete_older(schema, ts, cutoff, total \\ 0) do
    # At least 1: a chunk of 0 would never come back short.
    chunk = max(cfg()[:delete_chunk] || 1_000, 1)
    ids = from r in schema, where: field(r, ^ts) < ^cutoff, select: r.id, limit: ^chunk
    {n, _} = Repo.delete_all(from r in schema, where: r.id in subquery(ids))
    if n < chunk, do: total + n, else: delete_older(schema, ts, cutoff, total + n)
  end
end

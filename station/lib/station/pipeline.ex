defmodule Station.Pipeline do
  @moduledoc """
  Supervisor for the receive/alert pipeline (spec 14.7, ADR 0024).

  `rest_for_one` in start order: when a process crashes, every process
  started after it restarts too. Later processes depend on earlier ones (the
  Tracker's ETS table, the Alarm and Responder that `Station.Alerts`
  re-arms in its `init`), so they come back consistent. The Endpoint lives
  outside this tree, so the dashboard stays up while the pipeline recovers.
  """
  use Supervisor

  def start_link(opts \\ []), do: Supervisor.start_link(__MODULE__, opts, name: __MODULE__)

  @impl true
  def init(_opts) do
    Supervisor.init(Station.Application.pipeline_children(),
      strategy: :rest_for_one,
      max_restarts: 10,
      max_seconds: 60
    )
  end
end

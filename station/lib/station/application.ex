defmodule Station.Application do
  @moduledoc false

  use Application

  @impl true
  def start(_type, _args) do
    Station.Clock.init()
    Station.Storage.init()

    children =
      [
        StationWeb.Telemetry,
        Station.Repo,
        {Ecto.Migrator,
         repos: Application.fetch_env!(:station, :ecto_repos), skip: skip_migrations?()},
        {Phoenix.PubSub, name: Station.PubSub}
      ] ++ pipeline() ++ coverage() ++ [StationWeb.Endpoint]

    opts = [strategy: :one_for_one, name: Station.Supervisor]
    Supervisor.start_link(children, opts)
  end

  @impl true
  def config_change(changed, _new, removed) do
    StationWeb.Endpoint.config_change(changed, removed)
    :ok
  end

  @doc """
  The receive/alert pipeline, in start order. `Station.Pipeline` supervises it
  `rest_for_one`; tests start the children per test.
  """
  def pipeline_children do
    [
      Station.Config,
      Station.Store,
      Station.Tracker,
      Station.Alarm,
      Station.Responder,
      Station.Alerts,
      Station.Rules,
      Station.Ingest,
      Station.Radio,
      Station.Janitor,
      # Last: a crash here restarts nothing that hears or answers tags.
      Station.Shore
    ]
  end

  defp pipeline do
    if Application.get_env(:station, :start_pipeline, true), do: [Station.Pipeline], else: []
  end

  # The station is an offline appliance: it creates and migrates its SQLite
  # database at boot. Tests migrate through the `mix test` alias instead.
  # Outside the pipeline: the coverage layer never touches the alarm path (spec 12.2).
  defp coverage do
    if Application.get_env(:station, :start_coverage, true), do: [Station.Coverage], else: []
  end

  defp skip_migrations?, do: Application.get_env(:station, :skip_migrations, false)
end

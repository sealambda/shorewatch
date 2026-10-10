defmodule StationWeb.Router do
  use StationWeb, :router

  pipeline :browser do
    plug :accepts, ["html"]
    plug :fetch_session
    plug :fetch_live_flash
    plug :put_root_layout, html: {StationWeb.Layouts, :root}
    plug :protect_from_forgery
    plug :put_secure_browser_headers
  end

  pipeline :api do
    plug :accepts, ["json"]
  end

  # Operator downloads: the session (operator PIN) without the HTML-only accepts.
  pipeline :download do
    plug :fetch_session
    plug :fetch_live_flash
    plug :protect_from_forgery
    plug :put_secure_browser_headers
  end

  scope "/", StationWeb do
    pipe_through :browser

    live_session :station, on_mount: StationWeb.OperatorAuth do
      live "/", MapLive
      live "/roster", RosterLive
      live "/alerts", AlertsLive
      live "/setup", SetupLive
      live "/survey", SurveyLive
    end

    get "/operator", OperatorController, :new
    post "/operator", OperatorController, :create
    delete "/operator", OperatorController, :delete
  end

  # Survey CSV for analysis/calibrate.py (spec 14.8): rider positions, so it
  # needs the operator PIN like any action.
  scope "/", StationWeb do
    pipe_through :download
    get "/survey/export.csv", SurveyController, :export
  end

  # Local basemap with HTTP Range support, plus its glyphs and sprites (no
  # browser pipeline: binary, cacheable; ADR 0028).
  scope "/", StationWeb do
    get "/basemap/spot.pmtiles", BasemapController, :show
    get "/basemap/assets/*path", BasemapController, :asset
  end

  # Other scopes may use custom stacks.
  # scope "/api", StationWeb do
  #   pipe_through :api
  # end
end

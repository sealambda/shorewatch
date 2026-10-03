defmodule Station.Config do
  @moduledoc """
  Spot and runtime configuration (spec 14.1): water polygon, launch zones,
  boundary, station position, radio config and the optional operator PIN.

  The spot is one GeoJSON FeatureCollection whose features carry
  `properties.role`: `"water"`, `"boundary"` (Polygon/MultiPolygon),
  `"launch_zone"` (Point + `radius_m`) and `"station"` (Point). It is stored in
  the `config` table and cached in `:persistent_term` for the hot paths.
  """
  use GenServer

  alias Station.Repo
  alias Station.Schema.ConfigEntry

  @spot_key {__MODULE__, :spot}

  def start_link(opts \\ []), do: GenServer.start_link(__MODULE__, opts, name: __MODULE__)

  # ------------------------------------------------------------- key/value

  @doc "Reads a value from the `config` table."
  def get(key, default \\ nil) do
    case Repo.get(ConfigEntry, key) do
      %ConfigEntry{value: %{"v" => v}} -> v
      _ -> default
    end
  end

  @doc "Writes a value to the `config` table."
  def put(key, value) do
    Repo.insert!(%ConfigEntry{key: key, value: %{"v" => value}},
      on_conflict: [set: [value: %{"v" => value}]],
      conflict_target: :key
    )

    :ok
  end

  # ------------------------------------------------------------------ spot

  @doc "Parsed spot: `%{water, boundary, launch_zones, station, geojson, name}`."
  def spot do
    case :persistent_term.get(@spot_key, nil) do
      nil -> parse_spot!(default_spot_geojson())
      s -> s
    end
  end

  def launch_zones, do: spot().launch_zones
  def station_position, do: spot().station

  @doc "Validates and stores a new spot GeoJSON (string or map)."
  def put_spot(geojson) do
    GenServer.call(__MODULE__, {:put_spot, geojson})
  end

  def parse_spot(json) when is_binary(json) do
    case Jason.decode(json) do
      {:ok, m} -> parse_spot(m)
      {:error, e} -> {:error, "invalid JSON: #{Exception.message(e)}"}
    end
  end

  def parse_spot(%{"type" => "FeatureCollection", "features" => features} = fc)
      when is_list(features) do
    by_role = Enum.group_by(features, &get_in(&1, ["properties", "role"]))

    zones =
      for %{"geometry" => %{"type" => "Point", "coordinates" => [lon, lat | _]}} = f <-
            Map.get(by_role, "launch_zone", []) do
        %{
          lat: lat * 1.0,
          lon: lon * 1.0,
          radius_m: (get_in(f, ["properties", "radius_m"]) || 100) * 1.0,
          name: get_in(f, ["properties", "name"]) || "launch zone"
        }
      end

    station =
      case Map.get(by_role, "station", []) do
        [%{"geometry" => %{"type" => "Point", "coordinates" => [lon, lat | _]}} = f | _] ->
          %{
            lat: lat * 1.0,
            lon: lon * 1.0,
            name: get_in(f, ["properties", "name"]) || "station",
            antenna_height_m: get_in(f, ["properties", "antenna_height_m"])
          }

        _ ->
          nil
      end

    geom = fn role ->
      case Map.get(by_role, role, []) do
        [%{"geometry" => %{"type" => t} = g} | _] when t in ["Polygon", "MultiPolygon"] -> g
        _ -> nil
      end
    end

    {:ok,
     %{
       name: fc["name"] || "spot",
       water: geom.("water"),
       boundary: geom.("boundary") || geom.("water"),
       launch_zones: zones,
       station: station,
       placeholder: Enum.any?(features, &get_in(&1, ["properties", "placeholder"])),
       geojson: fc
     }}
  end

  def parse_spot(_), do: {:error, "expected a GeoJSON FeatureCollection"}

  defp parse_spot!(json) do
    {:ok, s} = parse_spot(json)
    s
  end

  defp default_spot_geojson do
    path = Application.get_env(:station, :spot_file)

    case path && File.read(path) do
      {:ok, json} -> json
      _ -> ~s({"type":"FeatureCollection","name":"empty","features":[]})
    end
  end

  # ----------------------------------------------------------------- radio

  @doc "Radio CONFIG for the modem (spec 8), stored override or app env."
  def radio do
    defaults = Application.fetch_env!(:station, :radio)

    case safe_get("radio") do
      %{} = m -> Map.merge(defaults, Map.new(m, fn {k, v} -> {String.to_existing_atom(k), v} end))
      _ -> defaults
    end
  end

  def put_radio(map) do
    put("radio", Map.new(map, fn {k, v} -> {to_string(k), v} end))
    Phoenix.PubSub.broadcast(Station.PubSub, "config", {:radio_changed, radio()})
    :ok
  end

  # ------------------------------------------------------------ operator PIN

  @doc "The operator PIN, or nil when actions are open."
  def operator_pin do
    case safe_get("operator_pin") do
      nil -> Application.get_env(:station, :operator_pin)
      "" -> nil
      pin -> pin
    end
  end

  def put_operator_pin(nil), do: put("operator_pin", "")

  def put_operator_pin(pin) do
    if pin == "" or Regex.match?(~r/^\d{4,6}$/, pin),
      do: put("operator_pin", pin),
      else: {:error, "PIN must be 4–6 digits"}
  end

  def station_id, do: Application.fetch_env!(:station, :station_id)

  defp safe_get(key) do
    get(key)
  rescue
    _ -> nil
  end

  # ------------------------------------------------------------- GenServer

  @impl true
  def init(_opts) do
    spot =
      case safe_get("spot") do
        %{} = stored ->
          case parse_spot(stored) do
            {:ok, s} -> s
            _ -> parse_spot!(default_spot_geojson())
          end

        _ ->
          parse_spot!(default_spot_geojson())
      end

    :persistent_term.put(@spot_key, spot)
    {:ok, %{}}
  end

  @impl true
  def handle_call({:put_spot, geojson}, _from, state) do
    with {:ok, spot} <- parse_spot(geojson) do
      put("spot", spot.geojson)
      :persistent_term.put(@spot_key, spot)
      Station.Events.log(:spot_updated, %{name: spot.name, zones: length(spot.launch_zones)})
      Phoenix.PubSub.broadcast(Station.PubSub, "config", {:spot_changed, spot})
      {:reply, {:ok, spot}, state}
    else
      err -> {:reply, err, state}
    end
  end
end

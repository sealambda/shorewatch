defmodule Station.Config do
  @moduledoc """
  Spot and runtime configuration (spec 14.1): water polygon, launch zones,
  boundary, station position, radio config and the optional operator PIN.

  The spot is one GeoJSON FeatureCollection whose features carry
  `properties.role`: `"water"`, `"boundary"` (Polygon/MultiPolygon),
  `"launch_zone"` (Point + `radius_m`), `"station"` (Point), `"area"`
  (Polygon/MultiPolygon + `station_id`, 14.10) and the shore places
  `"marina"`, `"slipway"` and `"ferry_pier"` (Point, map only). It is stored in
  the `config` table and cached in `:persistent_term` for the hot paths.

  A spot shared by several stations carries one `station` point per station,
  each with its `station_id`; this station uses its own (14.10).
  """
  use GenServer
  require Logger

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

  @doc """
  Writes a value to the `config` table: `:ok`, or `{:error, _}` when storage is
  down (ADR 0077). `durable: true` commits with `synchronous=FULL`, so the write
  survives a power cut once this returns (ADR 0093).
  """
  def put(key, value, opts \\ []) do
    upsert = fn ->
      Repo.insert!(%ConfigEntry{key: key, value: %{"v" => value}},
        on_conflict: [set: [value: %{"v" => value}]],
        conflict_target: :key
      )
    end

    write =
      Station.Storage.write(fn ->
        if Keyword.get(opts, :durable, false) and Application.get_env(:station, :full_sync, true),
          do: full_sync(upsert),
          else: upsert.()
      end)

    case write do
      {:ok, _} -> :ok
      {:error, _} -> {:error, "the station's storage cannot be written"}
    end
  end

  # WAL with `synchronous=NORMAL` fsyncs only at checkpoints, so a power cut
  # can roll back the last commits. `FULL` fsyncs the WAL at this commit. The
  # pragma is per connection, so the write holds one connection throughout.
  defp full_sync(fun) do
    Repo.checkout(fn ->
      _ = Repo.query!("PRAGMA synchronous = FULL")

      try do
        fun.()
      after
        _ = Repo.query!("PRAGMA synchronous = NORMAL")
      end
    end)
  end

  # ------------------------------------------------------------------ spot

  # Shore places: drawn on the map, read by no rule (spec 14.7, ADR 0086).
  @shore_roles ~w(marina slipway ferry_pier)

  @doc "Parsed spot: `%{water, boundary, launch_zones, station, areas, places, geojson, name}`."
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

  # p10: allow R1 -- one re-dispatch, from the JSON text to the decoded map (ADR 0075).
  def parse_spot(json) when is_binary(json) do
    case Jason.decode(json) do
      {:ok, m} -> parse_spot(m)
      {:error, e} -> {:error, "invalid JSON: #{Exception.message(e)}"}
    end
  end

  def parse_spot(%{"type" => "FeatureCollection", "features" => features} = fc)
      when is_list(features) do
    case Enum.reject(features, &valid_feature?/1) do
      [] ->
        with {:ok, spot} <- build_spot(fc, features),
             :ok <- Station.Areas.check(spot.areas, station_id()),
             do: {:ok, spot}

      [bad | _] ->
        role = get_in(bad, ["properties", "role"]) || "unknown"
        {:error, "invalid geometry in feature with role #{inspect(role)}"}
    end
  end

  def parse_spot(_), do: {:error, "expected a GeoJSON FeatureCollection"}

  @doc """
  Like `parse_spot/1`, but drops features with invalid geometry instead of
  failing (used at boot for a stored spot, spec 14.7): a bad polygon must not
  crash-loop the rules.
  """
  def parse_spot_lenient(%{"type" => "FeatureCollection", "features" => features} = fc)
      when is_list(features) do
    {good, bad} = Enum.split_with(features, &valid_feature?/1)

    for f <- bad do
      Logger.error("spot: ignoring feature with invalid geometry: #{inspect(f["properties"])}")
    end

    {:ok, spot} = build_spot(fc, good)

    # A partial or overlapping set at boot loses every area: each station then
    # answers in its own slot, which only risks a collision (14.10).
    case Station.Areas.check(spot.areas, station_id()) do
      :ok ->
        {:ok, spot}

      {:error, why} ->
        Logger.error("spot: ignoring all areas of responsibility: #{why}")
        {:ok, %{spot | areas: []}}
    end
  end

  def parse_spot_lenient(other), do: parse_spot(other)

  # Geometry checks for the roles the station uses; other roles pass through.
  defp valid_feature?(%{"properties" => %{"role" => role}, "geometry" => g})
       when role in ["water", "boundary"],
       do: valid_area?(g)

  defp valid_feature?(%{"properties" => %{"role" => "area"} = props, "geometry" => g}),
    do: valid_area?(g) and Station.Areas.station_id(props["station_id"]) != nil

  defp valid_feature?(%{"properties" => %{"role" => role} = props, "geometry" => g})
       when role in ["launch_zone", "station" | @shore_roles] do
    match?(%{"type" => "Point", "coordinates" => c} when is_list(c), g) and
      position?(g["coordinates"]) and
      (role != "launch_zone" or radius?(Map.get(props, "radius_m"))) and
      (role != "station" or one_height?(props))
  end

  defp valid_feature?(%{"properties" => %{"role" => role}})
       when role in ["water", "boundary", "area", "launch_zone", "station" | @shore_roles],
       do: false

  defp valid_feature?(_), do: true

  # A station's antenna height is above the DEM surface or above the water, never both (spec 12.2).
  defp one_height?(props) do
    heights = Enum.map(["antenna_height_m", "antenna_above_water_m"], &Map.get(props, &1))

    Enum.count(heights, &(&1 != nil)) <= 1 and
      Enum.all?(heights, &(&1 == nil or (is_number(&1) and &1 >= 0)))
  end

  defp radius?(nil), do: true
  defp radius?(r), do: is_number(r) and r > 0

  defp valid_area?(%{"type" => "Polygon", "coordinates" => rings}), do: polygon?(rings)

  defp valid_area?(%{"type" => "MultiPolygon", "coordinates" => polys}) when is_list(polys),
    do: polys != [] and Enum.all?(polys, &polygon?/1)

  defp valid_area?(_), do: false

  defp polygon?(rings) when is_list(rings) and rings != [],
    do:
      Enum.all?(
        rings,
        &(is_list(&1) and length(&1) >= 4 and Enum.all?(&1, fn p -> position?(p) end))
      )

  defp polygon?(_), do: false

  defp position?([lon, lat | _]) when is_number(lon) and is_number(lat),
    do: lat >= -90 and lat <= 90 and lon >= -180 and lon <= 180

  defp position?(_), do: false

  defp build_spot(fc, features) do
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
      case own_station(Map.get(by_role, "station", [])) do
        %{"geometry" => %{"type" => "Point", "coordinates" => [lon, lat | _]}} = f ->
          %{
            lat: lat * 1.0,
            lon: lon * 1.0,
            name: get_in(f, ["properties", "name"]) || "station",
            antenna_height_m: get_in(f, ["properties", "antenna_height_m"]),
            antenna_above_water_m: get_in(f, ["properties", "antenna_above_water_m"])
          }

        _ ->
          nil
      end

    places =
      for %{"geometry" => %{"type" => "Point", "coordinates" => [lon, lat | _]}} = f <- features,
          (role = get_in(f, ["properties", "role"])) in @shore_roles do
        %{role: role, lat: lat * 1.0, lon: lon * 1.0, name: get_in(f, ["properties", "name"])}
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
       areas: areas(Map.get(by_role, "area", [])),
       places: places,
       placeholder: Enum.any?(features, &get_in(&1, ["properties", "placeholder"])),
       geojson: fc
     }}
  end

  defp areas(features) do
    for f <- features do
      %{
        station_id: Station.Areas.station_id(f["properties"]["station_id"]),
        name: f["properties"]["name"],
        geometry: f["geometry"]
      }
    end
  end

  # This station's point: the one with its `station_id`, else the first with
  # none (a single-station spot), else none (14.10).
  defp own_station(points) do
    id = station_id()
    sid = &Station.Areas.station_id(get_in(&1, ["properties", "station_id"]))

    Enum.find(points, &(sid.(&1) == id)) ||
      Enum.find(points, &is_nil(get_in(&1, ["properties", "station_id"])))
  end

  # The default spot file goes the boot path too: a shared file whose areas
  # leave this station out must not stop it from starting (14.10).
  defp parse_spot!(json) do
    {:ok, s} = json |> Jason.decode!() |> parse_spot_lenient()
    s
  end

  # The path is the operator's BEACON_SPOT setting.
  # sobelow_skip ["Traversal.FileModule"]
  defp default_spot_geojson do
    path =
      Application.get_env(:station, :spot_file) ||
        Application.app_dir(:station, "priv/spot/upper-como.placeholder.geojson")

    case File.read(path) do
      {:ok, json} -> json
      _ -> ~s({"type":"FeatureCollection","name":"empty","features":[]})
    end
  end

  # ----------------------------------------------------------------- radio

  @radio_key {__MODULE__, :radio}

  @doc """
  Radio CONFIG for the modem (spec 8), stored override or app env. Cached in
  `:persistent_term`: the rules and every rendered tag read it.
  """
  def radio do
    case :persistent_term.get(@radio_key, nil) do
      nil -> load_radio()
      r -> r
    end
  end

  # Not cached when the database cannot be read, so a stored override takes
  # effect once storage is back.
  defp load_radio do
    defaults = Application.fetch_env!(:station, :radio)

    radio =
      case get("radio") do
        %{} = m ->
          Map.merge(defaults, Map.new(m, fn {k, v} -> {String.to_existing_atom(k), v} end))

        _ ->
          defaults
      end

    :persistent_term.put(@radio_key, radio)
    radio
  rescue
    _ -> Application.fetch_env!(:station, :radio)
  end

  @doc false
  # Drops the cached radio CONFIG; the next `radio/0` reads the table.
  def forget_radio, do: :persistent_term.erase(@radio_key)

  def put_radio(map) do
    with :ok <- put("radio", Map.new(map, fn {k, v} -> {to_string(k), v} end)) do
      _ = forget_radio()
      _ = Phoenix.PubSub.broadcast(Station.PubSub, "config", {:radio_changed, radio()})
      :ok
    end
  end

  # ------------------------------------------------------------ operator PIN

  @doc """
  The operator PIN, or nil when actions are open. `:unavailable` when the
  database cannot be read: a PIN may be set, so callers lock actions rather
  than open them to anyone on the Wi-Fi.
  """
  def operator_pin do
    case get("operator_pin") do
      nil -> Application.get_env(:station, :operator_pin)
      "" -> nil
      pin -> pin
    end
  rescue
    e ->
      Logger.error("operator PIN unreadable, actions locked: #{Exception.message(e)}")
      :unavailable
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
          case parse_spot_lenient(stored) do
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
    with {:ok, spot} <- parse_spot(geojson),
         :ok <- put("spot", spot.geojson) do
      :persistent_term.put(@spot_key, spot)
      Station.Events.log(:spot_updated, %{name: spot.name, zones: length(spot.launch_zones)})
      _ = Phoenix.PubSub.broadcast(Station.PubSub, "config", {:spot_changed, spot})
      {:reply, {:ok, spot}, state}
    else
      err -> {:reply, err, state}
    end
  end
end

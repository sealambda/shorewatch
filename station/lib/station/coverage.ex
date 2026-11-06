defmodule Station.Coverage do
  @moduledoc """
  The estimated coverage layer of Setup (spec 12.2, ADR 0134): `beacon-coverage`
  through the NIF over the spot's assets (`just coverage-assets`), drawn as a
  two-band PNG on the DEM's grid.

  - **Outside the alarm path.** It is not part of `Station.Pipeline`, never
    raises in `init/1`, and computes in a monitored process, so a failed or slow
    raster cannot reach the rules, the alarm or the radio.
  - **One at a time.** One raster computes; a newer request replaces a queued
    one, so anyone on the Wi-Fi can open Setup without queueing work.
  - **Cached** as `<key>.png` in the data directory, keyed by the engine
    version, the assets and the station, pruned when the spot changes and
    cleared at start, so a firmware update never serves an old layer.

  Results go out on `topic/0` as `{:coverage, key, {:ok, layer} | {:error, reason}}`.
  """
  use GenServer
  require Logger

  alias Station.Codec.Nif

  # Bump when the engine or the band rule changes, so cached layers are recomputed.
  @engine 1
  @topic "coverage"
  # One hue outside the level colours (spec 14.4), two opacities (spec 12.2, initial guess).
  @green {27, 127, 59}
  @alpha %{marginal: 70, covered: 150}

  @type station :: %{lat: float, lon: float, height_m: number, above_water: boolean}
  @type layer :: %{key: String.t(), url: String.t(), corners: [[float]]}

  def topic, do: @topic

  def start_link(opts \\ []), do: GenServer.start_link(__MODULE__, opts, name: __MODULE__)

  @doc """
  The layer for `station`: `{:ok, layer}` when cached, `{:pending, key}` when it
  is being computed (`{:coverage, key, result}` follows on `topic/0`; a failure
  is not cached, so asking again computes again), or `{:error, reason}`.
  """
  @spec layer(station) :: {:ok, layer} | {:pending, String.t()} | {:error, atom}
  def layer(station) do
    GenServer.call(__MODULE__, {:layer, station})
  catch
    :exit, _ -> {:error, :unavailable}
  end

  @doc "The coverage station of a parsed spot station, or `nil` without a height."
  def station(%{lat: lat, lon: lon} = s) do
    case {s[:antenna_height_m], s[:antenna_above_water_m]} do
      {h, nil} when is_number(h) -> %{lat: lat, lon: lon, height_m: h * 1.0, above_water: false}
      {nil, h} when is_number(h) -> %{lat: lat, lon: lon, height_m: h * 1.0, above_water: true}
      _ -> nil
    end
  end

  def station(_), do: nil

  @doc "Path of a cached layer, or `nil` (a key is 64 lowercase hex digits)."
  def file(key) do
    if key =~ ~r/\A[0-9a-f]{64}\z/, do: Path.join(cache_dir(), key <> ".png")
  end

  @doc "Where cached layers live: next to the database, which is writable (Nerves, ADR 0108)."
  def cache_dir do
    Application.get_env(:station, :coverage_cache_dir) ||
      Path.join(Path.dirname(Application.get_env(:station, Station.Repo)[:database]), "coverage")
  end

  @doc "Where `just coverage-assets` put the DEM, next to the basemap (ADR 0028)."
  def assets_dir do
    Application.get_env(:station, :coverage_assets_dir) ||
      Path.join(
        Path.dirname(
          Application.get_env(:station, :basemap_path) ||
            Application.app_dir(:station, "priv/basemap/spot.pmtiles")
        ),
        "coverage"
      )
  end

  # ------------------------------------------------------------------ server

  @impl true
  # Removes only the configured cache directory, our own files.
  # sobelow_skip ["Traversal.FileModule"]
  def init(opts) do
    :ok = Phoenix.PubSub.subscribe(Station.PubSub, "config")
    _ = File.rm_rf(cache_dir())
    state = %{assets: load_assets(assets_dir()), running: nil, queued: nil}
    if Keyword.get(opts, :precompute, true), do: send(self(), :precompute)
    {:ok, state}
  end

  @impl true
  def handle_call({:layer, station}, _from, state) do
    case request(station, state) do
      {:start, key, st} -> {:reply, {:pending, key}, start(state, key, st)}
      {:queue, key, st} -> {:reply, {:pending, key}, enqueue(state, key, st)}
      other -> {:reply, other, state}
    end
  end

  @impl true
  def handle_info(:precompute, state), do: {:noreply, precompute(state, Station.Config.spot())}

  def handle_info({:spot_changed, spot}, state) do
    keep = with s when s != nil <- station(spot.station), {:ok, key} <- key(s, state), do: key
    _ = prune(keep)
    {:noreply, precompute(state, spot)}
  end

  def handle_info({:done, pid, key, result}, %{running: {key, ref, pid}} = state) do
    Process.demonitor(ref, [:flush])
    finish(state, key, result)
  end

  def handle_info({:DOWN, ref, :process, _pid, reason}, %{running: {key, ref, _}} = state) do
    Logger.error("coverage: raster #{key} failed: #{inspect(reason)}")
    finish(state, key, {:error, :failed})
  end

  def handle_info(_msg, state), do: {:noreply, state}

  # ------------------------------------------------------------------ internals

  defp precompute(state, spot) do
    with s when s != nil <- station(spot.station),
         {:start, key, st} <- request(s, state) do
      start(state, key, st)
    else
      {:queue, key, st} -> enqueue(state, key, st)
      _ -> state
    end
  end

  defp request(station, state) do
    with {:ok, key} <- key(station, state) do
      cond do
        File.regular?(file(key)) -> {:ok, layer(key, state.assets)}
        match?({^key, _, _}, state.running) or match?({^key, _}, state.queued) -> {:pending, key}
        state.running == nil -> {:start, key, station}
        true -> {:queue, key, station}
      end
    end
  end

  # A newer request replaces the queued one; whoever asked for that one is told.
  defp enqueue(%{queued: {old, _}} = state, key, station) when old != key do
    _ = Phoenix.PubSub.broadcast(Station.PubSub, @topic, {:coverage, old, {:error, :superseded}})
    %{state | queued: {key, station}}
  end

  defp enqueue(state, key, station), do: %{state | queued: {key, station}}

  defp key(_station, %{assets: nil}), do: {:error, :no_assets}

  defp key(%{lat: lat, lon: lon, height_m: h, above_water: w}, %{assets: a})
       when is_number(lat) and is_number(lon) and is_number(h) and is_boolean(w) do
    bin = :erlang.term_to_binary({@engine, a.hash, lat * 1.0, lon * 1.0, h * 1.0, w})
    {:ok, Base.encode16(:crypto.hash(:sha256, bin), case: :lower)}
  end

  defp key(_station, _state), do: {:error, :bad_station}

  defp start(state, key, station) do
    parent = self()
    a = state.assets

    {pid, ref} = spawn_monitor(fn -> send(parent, {:done, self(), key, compute(a, station)}) end)
    %{state | running: {key, ref, pid}}
  end

  # The file name is our own SHA-256 key in the configured data directory.
  # sobelow_skip ["Traversal.FileModule"]
  defp finish(state, key, result) do
    msg =
      with {:ok, png} <- result,
           :ok <- File.mkdir_p(cache_dir()),
           :ok <- File.write(file(key), png) do
        {:ok, layer(key, state.assets)}
      else
        {:error, reason} when is_atom(reason) -> {:error, reason}
        other -> {:error, other}
      end

    _ = Phoenix.PubSub.broadcast(Station.PubSub, @topic, {:coverage, key, msg})
    state = %{state | running: nil}

    case state.queued do
      {k, st} -> {:noreply, start(%{state | queued: nil}, k, st)}
      nil -> {:noreply, state}
    end
  end

  defp compute(a, station) do
    case Nif.coverage_bands(a.dem, a.water, a.model, station) do
      {:ok, bands} -> {:ok, png(bands, a.model.cols, a.model.rows)}
      {:error, reason} -> {:error, reason}
    end
  rescue
    e in [ErlangError, UndefinedFunctionError] ->
      Logger.error("coverage: NIF unavailable: #{Exception.message(e)}")
      {:error, :unavailable}
  end

  defp layer(key, %{model: %{transform: [a, c, e, f], rows: rows, cols: cols}}) do
    {west, north, east, south} = {c, f, c + a * cols, f + e * rows}

    %{
      key: key,
      url: "/coverage/#{key}",
      corners: [[west, north], [east, north], [east, south], [west, south]]
    }
  end

  # Only names listed in the configured data directory are removed.
  # sobelow_skip ["Traversal.FileModule"]
  defp prune(keep) do
    case File.ls(cache_dir()) do
      {:ok, names} ->
        for n <- names,
            Path.extname(n) == ".png",
            Path.rootname(n) != keep,
            do: File.rm(Path.join(cache_dir(), n))

      _ ->
        :ok
    end
  end

  # The assets, or nil when any is missing or malformed: the layer is optional (ADR 0028).
  # The directory is the operator's basemap setting.
  # sobelow_skip ["Traversal.FileModule"]
  defp load_assets(dir) do
    with {:ok, json} <- File.read(Path.join(dir, "coverage.json")),
         {:ok, dem} <- File.read(Path.join(dir, "dem.f32")),
         {:ok, water} <- File.read(Path.join(dir, "water.u8")),
         {:ok, %{"format" => 1} = m} <- Jason.decode(json),
         {:ok, model} <- model(m),
         true <- byte_size(water) == model.rows * model.cols do
      %{model: model, dem: dem, water: water, hash: :crypto.hash(:sha256, [json, dem, water])}
    else
      {:error, :enoent} ->
        nil

      other ->
        Logger.warning("coverage: assets in #{dir} unusable: #{inspect(other, limit: 5)}")
        nil
    end
  end

  @floats ~w(water_level_m h_rx_m freq_hz k_factor profile_step_m max_range_m covered_max_loss_db marginal_max_loss_db)a
  @lists ~w(transform water_medium land_medium)a

  defp model(m) do
    with %{"rows" => rows, "cols" => cols, "rx_ground" => rx, "vertical" => v}
         when is_integer(rows) and rows > 0 and is_integer(cols) and cols > 0 and is_binary(rx) and
                is_boolean(v) <- m,
         true <- Enum.all?(@floats, &is_number(m[Atom.to_string(&1)])),
         true <-
           Enum.all?(@lists, &numbers?(m[Atom.to_string(&1)])) do
      floats = Map.new(@floats, &{&1, m[Atom.to_string(&1)] * 1.0})
      lists = Map.new(@lists, &{&1, Enum.map(m[Atom.to_string(&1)], fn x -> x * 1.0 end)})

      {:ok,
       Map.merge(floats, lists)
       |> Map.merge(%{rows: rows, cols: cols, rx_ground: rx, vertical: v})}
    else
      _ -> {:error, :bad_sidecar}
    end
  end

  defp numbers?(l), do: is_list(l) and Enum.all?(l, &is_number/1)

  @doc false
  # An indexed PNG: 0 transparent, 1 estimated marginal, 2 estimated covered.
  def png(bands, width, height) when byte_size(bands) == width * height do
    {r, g, b} = @green
    rows = for <<row::binary-size(^width) <- bands>>, into: <<>>, do: <<0, row::binary>>

    [
      <<137, 80, 78, 71, 13, 10, 26, 10>>,
      chunk("IHDR", <<width::32, height::32, 8, 3, 0, 0, 0>>),
      chunk("PLTE", <<0, 0, 0, r, g, b, r, g, b>>),
      chunk("tRNS", <<0, @alpha.marginal, @alpha.covered>>),
      chunk("IDAT", :zlib.compress(rows)),
      chunk("IEND", <<>>)
    ]
    |> IO.iodata_to_binary()
  end

  defp chunk(type, data),
    do: [<<byte_size(data)::32>>, type, data, <<:erlang.crc32([type, data])::32>>]
end

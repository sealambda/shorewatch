defmodule StationWeb.SetupLive do
  @moduledoc """
  Setup (spec 14.4): device registry (ID ↔ label/profile), spot config as a
  GeoJSON upload, the station's position with its estimated coverage (12.2),
  radio config, alarm test, operator PIN, link status and the way to the
  survey page (14.8).
  """
  use StationWeb, :live_view

  alias Station.{Config, Coverage, Roster}
  alias StationWeb.{BasemapController, LiveCommon, OperatorAuth, Present}

  @radio_fields ~w(freq_hz sf bw_khz cr preamble sync_word tx_power_dbm)a

  @impl true
  def mount(_params, _session, socket) do
    if connected?(socket) do
      {:ok, _} = :timer.send_interval(2000, :status)
      LiveCommon.subscribe()
      :ok = Phoenix.PubSub.subscribe(Station.PubSub, Coverage.topic())
    end

    socket =
      socket
      |> assign(:page_title, "Setup")
      |> LiveCommon.assign_alerts()
      |> assign(:spot_text, "")
      |> assign(:radio_error, nil)
      |> assign(:map_assets, BasemapController.assets())
      |> allow_upload(:spot, accept: :any, max_entries: 1, max_file_size: 2_000_000)
      |> assign_all()
      |> assign_coverage()

    {:ok, if(connected?(socket), do: request_coverage(socket), else: socket)}
  end

  # The pin starts at the spot's station; 6 m is only the form's default height.
  defp assign_coverage(socket) do
    [lon, lat] = Present.spot_for_map(socket.assigns.spot).center
    start = %{lat: lat * 1.0, lon: lon * 1.0, height_m: 6.0, above_water: false}
    cov = Map.merge(start, Coverage.station(socket.assigns.spot.station) || %{})
    assign(socket, cov: cov, cov_status: :none, cov_key: nil, cov_layer: nil)
  end

  defp request_coverage(socket) do
    case Coverage.layer(socket.assigns.cov) do
      {:ok, layer} ->
        show_layer(socket, layer)

      # The old bands go while the new ones compute: never one position's bands under another's pin.
      {:pending, key} ->
        socket
        |> assign(cov_status: :pending, cov_key: key, cov_layer: nil)
        |> push_event("coverage_layer", %{url: nil, corners: nil})

      {:error, reason} ->
        hide_layer(socket, reason)
    end
  end

  defp show_layer(socket, layer) do
    socket
    |> assign(cov_status: :ok, cov_key: layer.key, cov_layer: layer)
    |> push_event("coverage_layer", layer)
  end

  defp hide_layer(socket, reason) do
    socket
    |> assign(cov_status: {:error, reason}, cov_key: nil, cov_layer: nil)
    |> push_event("coverage_layer", %{url: nil, corners: nil})
  end

  defp assign_all(socket) do
    spot = Config.spot()

    socket
    |> assign(:devices, Roster.list_devices())
    |> assign(:spot, spot)
    |> assign(:radio, Config.radio())
    |> assign(:pin_set, Config.operator_pin() != nil)
    |> assign_status()
  end

  defp assign_status(socket) do
    key = Station.Codec.key()

    assign(socket,
      radio_status: Station.Radio.status(),
      ingest: Station.Ingest.stats(),
      responder: Station.Responder.status(),
      key_fp: :crypto.hash(:sha256, key) |> Base.encode16(case: :lower) |> binary_part(0, 8),
      dev_key: key == Base.decode16!("000102030405060708090A0B0C0D0E0F"),
      backend: Application.get_env(:station, :codec_backend),
      time_scale: Station.Clock.time_scale()
    )
  end

  @impl true
  def handle_event("save_device", %{"device" => p}, socket) do
    OperatorAuth.guarded(socket, fn ->
      with {id, ""} <- Integer.parse(String.trim_leading(p["id"] || "", "0x"), 16),
           {:ok, _} <-
             Roster.upsert_device(id, %{label: p["label"], profile: blank(p["profile"])}) do
        {:noreply, socket |> put_flash(:info, "Saved #{Roster.format_id(id)}") |> assign_all()}
      else
        {:error, cs} ->
          {:noreply, put_flash(socket, :error, "Invalid device: #{inspect(cs.errors)}")}

        _ ->
          {:noreply, put_flash(socket, :error, "Device ID must be hex, e.g. 0007")}
      end
    end)
  end

  def handle_event("delete_device", %{"id" => id}, socket) do
    OperatorAuth.guarded(socket, fn ->
      Roster.delete_device(String.to_integer(id))
      {:noreply, assign_all(socket)}
    end)
  end

  def handle_event("reset_window", %{"id" => id}, socket) do
    OperatorAuth.guarded(socket, fn ->
      id = String.to_integer(id)
      :ok = Station.Tracker.reset_window(id)

      {:noreply,
       socket
       |> put_flash(:info, "Replay window reset for #{Roster.format_id(id)}")
       |> assign_all()}
    end)
  end

  def handle_event("validate_spot", _params, socket), do: {:noreply, socket}

  # Trying positions needs no PIN: one raster computes at a time (12.2). Saving does.
  def handle_event("coverage_move", %{"lat" => lat, "lon" => lon}, socket)
      when is_number(lat) and is_number(lon) do
    cov = %{socket.assigns.cov | lat: lat * 1.0, lon: lon * 1.0}
    {:noreply, socket |> assign(:cov, cov) |> request_coverage()}
  end

  def handle_event("coverage_height", %{"cov" => %{"height" => h, "reference" => ref}}, socket) do
    case Float.parse(h) do
      {m, ""} when m >= 0 and m <= 200 ->
        cov = %{socket.assigns.cov | height_m: m, above_water: ref == "water"}
        {:noreply, socket |> assign(:cov, cov) |> request_coverage()}

      _ ->
        {:noreply, assign(socket, :cov_status, {:error, :bad_height})}
    end
  end

  def handle_event("coverage_save", _params, socket) do
    OperatorAuth.guarded(socket, fn ->
      case Config.put_spot(with_station(socket.assigns.spot.geojson, socket.assigns.cov)) do
        {:ok, _} ->
          {:noreply, socket |> put_flash(:info, "Station position saved") |> assign_all()}

        {:error, msg} ->
          {:noreply, put_flash(socket, :error, "Station position not saved: #{msg}")}
      end
    end)
  end

  # The path is LiveView's temporary upload file.
  # sobelow_skip ["Traversal.FileModule"]
  def handle_event("save_spot", params, socket) do
    OperatorAuth.guarded(socket, fn ->
      uploaded =
        consume_uploaded_entries(socket, :spot, fn %{path: path}, _ -> {:ok, File.read!(path)} end)

      text = List.first(uploaded) || get_in(params, ["spot", "text"]) || ""

      case Config.put_spot(text) do
        {:ok, spot} ->
          {:noreply,
           socket
           |> put_flash(:info, "Spot updated: #{spot.name}")
           |> assign(:spot_text, "")
           |> assign_all()}

        {:error, msg} ->
          {:noreply, put_flash(socket, :error, "Spot not saved: #{msg}")}
      end
    end)
  end

  def handle_event("save_radio", %{"radio" => p}, socket) do
    OperatorAuth.guarded(socket, fn ->
      with {:ok, cfg} <- parse_radio(p),
           :ok <- validate_radio(cfg),
           :ok <- Config.put_radio(cfg) do
        Station.Events.log(:radio_config, cfg)

        {:noreply,
         socket
         |> put_flash(:info, "Radio config sent to the modem")
         |> assign(:radio_error, nil)
         |> assign_all()}
      else
        {:error, msg} -> {:noreply, assign(socket, :radio_error, msg)}
      end
    end)
  end

  def handle_event("alarm_test", _params, socket) do
    OperatorAuth.guarded(socket, fn ->
      Station.Alarm.test()
      Station.Events.log(:alarm_test, %{actor: OperatorAuth.actor(socket)})
      {:noreply, put_flash(socket, :info, "Alarm test pattern played")}
    end)
  end

  def handle_event("save_pin", %{"pin" => %{"pin" => pin}}, socket) do
    OperatorAuth.guarded(socket, fn ->
      case Config.put_operator_pin(String.trim(pin)) do
        :ok ->
          Station.Events.log(:operator_pin_changed, %{
            actor: OperatorAuth.actor(socket),
            set: pin != ""
          })

          {:noreply,
           socket
           |> put_flash(:info, if(pin == "", do: "PIN cleared", else: "PIN set; sign in again"))
           |> push_navigate(to: ~p"/operator")}

        {:error, msg} ->
          {:noreply, put_flash(socket, :error, msg)}
      end
    end)
  end

  defp blank(""), do: nil
  defp blank(v), do: v

  defp parse_radio(p) do
    Enum.reduce_while(@radio_fields, {:ok, %{}}, fn k, {:ok, acc} ->
      case Integer.parse(to_string(p[Atom.to_string(k)] || "")) do
        {v, ""} -> {:cont, {:ok, Map.put(acc, k, v)}}
        _ -> {:halt, {:error, "#{k} must be an integer"}}
      end
    end)
  end

  # Spec 5: the whole channel must stay within 869.400–869.650 MHz.
  defp validate_radio(c) do
    half = c.bw_khz * 500

    cond do
      c.bw_khz not in [125, 250, 500] ->
        {:error, "bandwidth must be 125, 250 or 500 kHz"}

      c.freq_hz - half < 869_400_000 or c.freq_hz + half > 869_650_000 ->
        {:error, "channel leaves the 869.40–869.65 MHz sub-band"}

      c.sf not in 5..12 ->
        {:error, "SF must be 5–12"}

      c.cr not in 5..8 ->
        {:error, "coding rate must be 5–8 (4/5–4/8)"}

      c.tx_power_dbm > 22 ->
        {:error, "TX power above 22 dBm"}

      true ->
        :ok
    end
  end

  @impl true
  def handle_info(:status, socket), do: {:noreply, assign_status(socket)}
  def handle_info({:alert, alert}, socket), do: {:noreply, LiveCommon.on_alert(socket, alert)}
  def handle_info({:alarm, level}, socket), do: {:noreply, assign(socket, :alarm, level)}

  def handle_info(:roster_changed, socket),
    do: {:noreply, assign(socket, :devices, Roster.list_devices())}

  def handle_info({:coverage, key, result}, %{assigns: %{cov_key: key}} = socket) do
    case result do
      {:ok, layer} -> {:noreply, show_layer(socket, layer)}
      {:error, reason} -> {:noreply, hide_layer(socket, reason)}
    end
  end

  def handle_info(_msg, socket), do: {:noreply, socket}

  @impl true
  def render(assigns) do
    ~H"""
    <Layouts.app
      flash={@flash}
      current={:setup}
      open={map_size(@levels)}
      alarm={@alarm}
      operator={@operator}
      can_act={@can_act}
      pin_required={@pin_required}
    >
      <h1 class="text-2xl font-extrabold">Setup</h1>

      <section id="status" class="panel mt-3">
        <h2 class="sr-only">Status</h2>
        <p class={[
          "flex items-center gap-2 text-lg font-extrabold",
          @radio_status.status == :connected && "ok-text"
        ]}>
          <LiveCommon.glyph
            name={if @radio_status.status == :connected, do: "check", else: "signal_off"}
            class="size-5"
          />
          <span :if={@radio_status.status == :connected}>Modem connected</span>
          <span :if={@radio_status.status != :connected} class="warn">
            Modem {@radio_status.status}
          </span>
        </p>
        <p :if={@dev_key} class="warn text-sm mt-1 inline-block">
          Using the development test-vector key. Set BEACON_KEY for a deployment.
        </p>
        <dl class="mt-3 grid grid-cols-2 sm:grid-cols-4 gap-x-4 gap-y-2 text-sm tabular-nums">
          <.fact label="Station ID">{Roster.format_id(@responder.station_id)}</.fact>
          <.fact label="Modem">{@radio_status.device || "–"}</.fact>
          <.fact label="Firmware">
            {(@radio_status.hello && @radio_status.hello.fw_version) || "–"}
          </.fact>
          <.fact label="Rule clock">×{@time_scale}</.fact>
          <.fact label="Received">RX {@radio_status.rx_count} · accepted {@ingest.accepted}</.fact>
          <.fact label="Sent">TX {@radio_status.tx_count} · SEEN {@responder.sent}</.fact>
          <.fact label="Refused">
            rejected {@radio_status.rejected} · duplicates {@ingest.duplicates} · foreign or corrupt {@ingest.errors
            |> Map.values()
            |> Enum.sum()}
          </.fact>
          <.fact label="Codec and key">{@backend} · #{@key_fp}</.fact>
        </dl>
      </section>

      <section id="devices" class="panel mt-4">
        <h2 class="font-extrabold text-lg">Device registry</h2>
        <p class="text-sm text-ink-2 mb-2">
          Tags, stations and mobiles the station knows. Riders are checked in on the Roster.
        </p>
        <div class="overflow-x-auto">
          <table class="w-full text-left mb-3">
            <thead>
              <tr>
                <th>ID</th>
                <th>Kind</th>
                <th>Label</th>
                <th class="max-sm:hidden">Profile</th>
                <th>Replay rejected</th>
                <th><span class="sr-only">Remove</span></th>
              </tr>
            </thead>
            <tbody>
              <tr :for={d <- @devices}>
                <td class="font-bold tabular-nums">{Roster.format_id(d.id)}</td>
                <td>{d.kind}</td>
                <td>{d.label}</td>
                <td class="max-sm:hidden">{d.profile}</td>
                <td class={["tabular-nums", replay_rejected(d.id) > 0 && "warn"]}>
                  {replay_rejected(d.id)}
                  <button
                    :if={d.last_seq != nil}
                    phx-click="reset_window"
                    phx-value-id={d.id}
                    disabled={not @can_act}
                    data-confirm="Forget this device's sequence window? Only after re-keying the tag or if its frames are being rejected."
                    class="link-act ml-1"
                  >reset</button>
                </td>
                <td class="text-right">
                  <button
                    phx-click="delete_device"
                    phx-value-id={d.id}
                    disabled={not @can_act}
                    data-confirm="Remove this device?"
                    class="link-act"
                  >remove</button>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
        <.form
          for={%{}}
          as={:device}
          id="device-form"
          phx-submit="save_device"
          class="flex flex-wrap gap-2 items-end"
        >
          <label class="text-sm font-bold">
            ID (hex)<input name="device[id]" class="input-hc w-28 mt-1" placeholder="0007" />
          </label>
          <label class="text-sm font-bold">
            Label<input name="device[label]" class="input-hc w-48 mt-1" placeholder="Tag 7 (yellow)" />
          </label>
          <label class="text-sm font-bold">
            Profile
            <select name="device[profile]" class="input-hc w-28 mt-1">
              <option value="wing">wing</option>
              <option value="kite">kite</option>
              <option value="">–</option>
            </select>
          </label>
          <button class="btn-hc" disabled={not @can_act}>Save device</button>
        </.form>
      </section>

      <div class="grid gap-4 mt-4 lg:grid-cols-2">
        <section id="spot" class="panel lg:col-span-2">
          <h2 class="font-extrabold text-lg">Spot</h2>
          <p class="text-sm max-w-[70ch]">
            <b>{@spot.name}</b>: {length(@spot.launch_zones)} launch zone(s),
            water {if @spot.water, do: "set", else: "missing"}, boundary {if @spot.boundary,
              do: "set",
              else: "missing"},
            station {if @spot.station,
              do: "#{@spot.station.lat}, #{@spot.station.lon}",
              else: "missing"}, {length(@spot.places)} shore place(s).
          </p>
          <p :if={@spot.placeholder} class="warn text-sm mt-1 inline-block">
            Placeholder spot data: replace with the real water polygon, launch zones and station position.
          </p>
          <.form
            for={%{}}
            as={:spot}
            id="spot-form"
            phx-submit="save_spot"
            phx-change="validate_spot"
            class="mt-3 space-y-2"
          >
            <p class="text-sm text-ink-2 max-w-[70ch]">
              Upload a GeoJSON FeatureCollection whose features have <code>properties.role</code>
              "water", "boundary", "launch_zone" (Point + radius_m) or "station" (Point).
              Shore places for the map are Points with role "marina", "slipway" or "ferry_pier"
              and an optional name.
            </p>
            <.live_file_input
              upload={@uploads.spot}
              class="block file:mr-3 file:min-h-11 file:px-4 file:rounded-md file:border-2 file:border-ink file:bg-paper file:font-bold file:cursor-pointer"
            />
            <textarea
              name="spot[text]"
              rows="3"
              class="input-hc w-full font-mono text-xs"
              placeholder="…or paste GeoJSON here"
            ></textarea>
            <button class="btn-hc" disabled={not @can_act}>Save spot</button>
          </.form>
        </section>

        <section id="coverage" class="panel lg:col-span-2">
          <h2 class="font-extrabold text-lg">Station position and estimated coverage</h2>
          <p class="text-sm max-w-[70ch]">
            Drag the station pin and set the antenna height to compare positions. The station
            redraws the estimate when the pin is dropped.
          </p>
          <div
            id="coverage-map"
            phx-hook="CoverageMap"
            phx-update="ignore"
            class="h-96 mt-2 rounded-md border-2 border-ink"
            data-station={Jason.encode!([@cov.lon, @cov.lat])}
            data-basemap={@map_assets.basemap}
            data-glyphs={@map_assets.glyphs}
            data-layer={@cov_layer && Jason.encode!(@cov_layer)}
          >
          </div>
          <p class="text-sm mt-2 max-w-[70ch]">
            <b>Estimated from terrain, not measured.</b>
            A rider inside the band can still be out of reach: waves, a low or covered tag, boats
            and weather all cut range. Darker green is estimated covered, lighter is marginal.
          </p>
          <details
            id="coverage-assumptions"
            phx-mounted={JS.ignore_attributes("open")}
            class="text-sm mt-1 max-w-[70ch]"
          >
            <summary class="cursor-pointer font-bold">Assumptions</summary>
            <p class="mt-1">
              ITU-R P.526 delta-Bullington over the Copernicus 30 m surface model; a rider's
              antenna 0.3 m above the water; covered means a median signal 15 dB above the
              radio's sensitivity, marginal means above it. A median estimate, not calibrated
              until the M8 field measurements. A station goes into service on a measured boat
              run, never on this estimate (spec 12.2).
            </p>
            <p class="mt-1 text-ink-2">
              Produced using Copernicus WorldDEM-30 © DLR e.V. 2010-2014 and © Airbus Defence
              and Space GmbH 2014-2018 provided under COPERNICUS by the European Union and ESA;
              all rights reserved. The organisations in charge of the Copernicus programme incur
              no liability for any use of it.
            </p>
          </details>
          <p id="coverage-status" class="text-sm mt-2" role="status">
            {coverage_status(@cov_status)}
          </p>
          <.form
            for={%{}}
            as={:cov}
            id="coverage-form"
            phx-change="coverage_height"
            phx-submit="coverage_save"
            class="mt-2 flex flex-wrap items-end gap-3"
          >
            <label class="text-sm font-bold">
              Antenna height (m)
              <input
                type="number"
                name="cov[height]"
                value={@cov.height_m}
                min="0"
                max="200"
                step="0.5"
                class="input-hc block w-28"
              />
            </label>
            <label class="text-sm font-bold">
              above
              <select name="cov[reference]" class="input-hc block">
                <option value="surface" selected={not @cov.above_water}>
                  the ground or roof
                </option>
                <option value="water" selected={@cov.above_water}>the water</option>
              </select>
            </label>
            <button class="btn-hc" disabled={not @can_act}>Save station position</button>
          </.form>
        </section>

        <section id="radio" class="panel">
          <h2 class="font-extrabold text-lg">Radio</h2>
          <p class="text-sm text-ink-2 mb-2">
            Sent to the modem as CONFIG; the channel stays within 869.40–869.65 MHz (spec 5).
          </p>
          <p :if={@radio_error} class="error-box mb-2">{@radio_error}</p>
          <.form
            for={%{}}
            as={:radio}
            id="radio-form"
            phx-submit="save_radio"
            class="grid grid-cols-2 gap-2 items-end"
          >
            <label
              :for={k <- ~w(freq_hz sf bw_khz cr preamble sync_word tx_power_dbm)a}
              class="text-sm font-bold"
            >
              {k}<input
                name={"radio[#{k}]"}
                value={Map.get(@radio, k)}
                class="input-hc w-full mt-1 tabular-nums"
              />
            </label>
            <button class="btn-hc" disabled={not @can_act}>Send CONFIG</button>
          </.form>
        </section>

        <div class="grid gap-4 content-start">
          <section id="alarm" class="panel">
            <h2 class="font-extrabold text-lg">Alarm</h2>
            <p class="text-sm text-ink-2 mb-2">Plays the ALERT and SOS patterns on the alarm.</p>
            <button phx-click="alarm_test" class="btn-hc" disabled={not @can_act}>Test alarm</button>
          </section>

          <section id="pin" class="panel">
            <h2 class="font-extrabold text-lg">Operator PIN</h2>
            <p class="text-sm text-ink-2 mb-2">
              {if @pin_set,
                do: "A PIN gates actions.",
                else: "No PIN: anyone on the station Wi-Fi can act."}
            </p>
            <.form
              for={%{}}
              as={:pin}
              id="pin-form"
              phx-submit="save_pin"
              class="flex flex-wrap gap-2 items-end"
            >
              <label class="text-sm font-bold">
                New PIN (4–6 digits, empty to clear)<input
                  name="pin[pin]"
                  inputmode="numeric"
                  class="input-hc w-40 mt-1"
                  autocomplete="off"
                />
              </label>
              <button class="btn-hc" disabled={not @can_act}>Save PIN</button>
            </.form>
          </section>

          <section id="survey" class="panel">
            <h2 class="font-extrabold text-lg">Survey (M8)</h2>
            <p class="text-sm">
              Range runs and float tests: <.link navigate={~p"/survey"} class="link-act font-bold">condition marks and the CSV export</.link>.
            </p>
          </section>
        </div>
      </div>
    </Layouts.app>
    """
  end

  attr :label, :string, required: true
  slot :inner_block, required: true

  defp fact(assigns) do
    ~H"""
    <div class="min-w-0">
      <dt class="text-xs font-bold text-ink-2">{@label}</dt>
      <dd class="font-bold break-words">{render_slot(@inner_block)}</dd>
    </div>
    """
  end

  defp replay_rejected(id) do
    case Station.Tracker.get(id) do
      %{replay_rejected: n} -> n
      _ -> 0
    end
  end

  defp coverage_status(:none), do: ""
  defp coverage_status(:pending), do: "Computing the estimated coverage…"
  defp coverage_status(:ok), do: "Estimated coverage shown."

  defp coverage_status({:error, :no_assets}),
    do: "No coverage data on this station: build it with `just coverage-assets`."

  defp coverage_status({:error, :out_of_range}), do: "The station is outside the elevation data."
  defp coverage_status({:error, :bad_height}), do: "The antenna height must be 0–200 m."

  defp coverage_status({:error, :superseded}),
    do: "Someone else asked for another position meanwhile: drop the pin again."

  defp coverage_status({:error, :unavailable}), do: "The coverage engine is not running."
  defp coverage_status({:error, reason}), do: "No coverage estimate (#{inspect(reason)})."

  # The spot with its station feature moved and its height set, one height key only.
  defp with_station(%{"features" => features} = fc, cov) do
    {old, rest} = Enum.split_with(features, &(get_in(&1, ["properties", "role"]) == "station"))

    props =
      case old do
        [%{"properties" => p} | _] -> p
        _ -> %{"role" => "station", "name" => "station"}
      end
      |> Map.drop(["antenna_height_m", "antenna_above_water_m"])
      |> Map.put(
        if(cov.above_water, do: "antenna_above_water_m", else: "antenna_height_m"),
        cov.height_m
      )

    point = [Float.round(cov.lon, 6), Float.round(cov.lat, 6)]

    station = %{
      "type" => "Feature",
      "properties" => props,
      "geometry" => %{"type" => "Point", "coordinates" => point}
    }

    %{fc | "features" => rest ++ [station]}
  end
end

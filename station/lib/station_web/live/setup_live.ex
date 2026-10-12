defmodule StationWeb.SetupLive do
  @moduledoc """
  Setup (spec 14.4): device registry (ID ↔ label/profile), spot config as a
  GeoJSON upload, radio config, alarm test, operator PIN, link status and the
  way to the survey page (14.8).
  """
  use StationWeb, :live_view

  alias Station.{Config, Roster}
  alias StationWeb.{LiveCommon, OperatorAuth}

  @radio_fields ~w(freq_hz sf bw_khz cr preamble sync_word tx_power_dbm)a

  @impl true
  def mount(_params, _session, socket) do
    if connected?(socket) do
      {:ok, _} = :timer.send_interval(2000, :status)
      LiveCommon.subscribe()
    end

    {:ok,
     socket
     |> assign(:page_title, "Setup")
     |> LiveCommon.assign_alerts()
     |> assign(:spot_text, "")
     |> assign(:radio_error, nil)
     |> allow_upload(:spot, accept: :any, max_entries: 1, max_file_size: 2_000_000)
     |> assign_all()}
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

  def handle_info(_msg, socket), do: {:noreply, socket}

  @impl true
  def render(assigns) do
    ~H"""
    <Layouts.app
      flash={@flash}
      current={:setup}
      alarm={@alarm}
      operator={@operator}
      can_act={@can_act}
      pin_required={@pin_required}
    >
      <h1 class="text-2xl font-extrabold mb-3">Setup</h1>

      <section id="status" class="panel mb-4 text-sm space-y-1">
        <h2 class="font-extrabold text-lg">Status</h2>
        <p>
          Modem: <b class={@radio_status.status == :connected && "ok-text"}>{@radio_status.status}</b>
          {@radio_status.device} · RX {@radio_status.rx_count} · TX {@radio_status.tx_count} · rejected {@radio_status.rejected}
          <span :if={@radio_status.hello}>· fw {@radio_status.hello.fw_version}</span>
        </p>
        <p>
          Frames: accepted {@ingest.accepted}, duplicates {@ingest.duplicates},
          foreign/corrupt {@ingest.errors |> Map.values() |> Enum.sum()}
        </p>
        <p>
          Station ID {Roster.format_id(@responder.station_id)} · SEEN sent {@responder.sent} · codec {@backend} ·
          key #{@key_fp} · rule clock ×{@time_scale}
        </p>
        <p :if={@dev_key} class="warn">
          Using the development test-vector key. Set BEACON_KEY for a deployment.
        </p>
      </section>

      <section id="devices" class="mb-6">
        <h2 class="font-extrabold text-lg mb-1">Device registry</h2>
        <table class="w-full text-left mb-2">
          <thead>
            <tr>
              <th>ID</th><th>Kind</th><th>Label</th><th>Profile</th><th>Replay rejected</th><th></th>
            </tr>
          </thead>
          <tbody>
            <tr :for={d <- @devices}>
              <td>{Roster.format_id(d.id)}</td>
              <td>{d.kind}</td>
              <td>{d.label}</td>
              <td>{d.profile}</td>
              <td class={replay_rejected(d.id) > 0 && "warn"}>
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
              <td>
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
        <.form
          for={%{}}
          as={:device}
          id="device-form"
          phx-submit="save_device"
          class="flex flex-wrap gap-2 items-end"
        >
          <label>ID (hex)<input name="device[id]" class="input-hc w-28" placeholder="0007" /></label>
          <label>Label<input name="device[label]" class="input-hc w-48" placeholder="Tag 7 (yellow)" /></label>
          <label>
            Profile
            <select name="device[profile]" class="input-hc w-28">
              <option value="wing">wing</option>
              <option value="kite">kite</option>
              <option value="">–</option>
            </select>
          </label>
          <button class="btn-hc" disabled={not @can_act}>Save</button>
        </.form>
      </section>

      <section id="spot" class="mb-6">
        <h2 class="font-extrabold text-lg mb-1">Spot</h2>
        <p class="text-sm mb-1">
          <b>{@spot.name}</b>: {length(@spot.launch_zones)} launch zone(s),
          water {if @spot.water, do: "set", else: "missing"}, boundary {if @spot.boundary,
            do: "set",
            else: "missing"},
          station {if @spot.station, do: "#{@spot.station.lat}, #{@spot.station.lon}", else: "missing"}, {length(
            @spot.places
          )} shore place(s).
        </p>
        <p :if={@spot.placeholder} class="warn text-sm mb-1 inline-block">
          Placeholder spot data: replace with the real water polygon, launch zones and station position.
        </p>
        <.form
          for={%{}}
          as={:spot}
          id="spot-form"
          phx-submit="save_spot"
          phx-change="validate_spot"
          class="space-y-2"
        >
          <p class="text-sm">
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

      <section id="radio" class="mb-6">
        <h2 class="font-extrabold text-lg mb-1">Radio (spec 5)</h2>
        <p :if={@radio_error} class="error-box mb-2">{@radio_error}</p>
        <.form
          for={%{}}
          as={:radio}
          id="radio-form"
          phx-submit="save_radio"
          class="flex flex-wrap gap-2 items-end"
        >
          <label :for={k <- ~w(freq_hz sf bw_khz cr preamble sync_word tx_power_dbm)a}>
            {k}<input name={"radio[#{k}]"} value={Map.get(@radio, k)} class="input-hc w-32" />
          </label>
          <button class="btn-hc" disabled={not @can_act}>Send CONFIG</button>
        </.form>
      </section>

      <section id="alarm" class="mb-6">
        <h2 class="font-extrabold text-lg mb-1">Alarm</h2>
        <button phx-click="alarm_test" class="btn-hc" disabled={not @can_act}>Test alarm</button>
      </section>

      <section id="survey" class="mb-6">
        <h2 class="font-extrabold text-lg mb-1">Survey (M8)</h2>
        <p class="text-sm">
          Range runs and float tests: <.link navigate={~p"/survey"} class="link-act font-bold">condition marks and the CSV export</.link>.
        </p>
      </section>

      <section id="pin" class="mb-6">
        <h2 class="font-extrabold text-lg mb-1">Operator PIN</h2>
        <p class="text-sm mb-1">
          {if @pin_set,
            do: "A PIN gates actions.",
            else: "No PIN: anyone on the station Wi-Fi can act."}
        </p>
        <.form for={%{}} as={:pin} id="pin-form" phx-submit="save_pin" class="flex gap-2 items-end">
          <label>New PIN (4–6 digits, empty to clear)<input
            name="pin[pin]"
            inputmode="numeric"
            class="input-hc w-40"
            autocomplete="off"
          /></label>
          <button class="btn-hc" disabled={not @can_act}>Save PIN</button>
        </.form>
      </section>
    </Layouts.app>
    """
  end

  defp replay_rejected(id) do
    case Station.Tracker.get(id) do
      %{replay_rejected: n} -> n
      _ -> 0
    end
  end
end

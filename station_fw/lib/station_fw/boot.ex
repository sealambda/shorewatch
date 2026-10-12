defmodule StationFw.Boot do
  @moduledoc """
  Configures the station from the unit's settings, then starts it (spec 14.6,
  ADR 0108).

  The settings were written into the U-Boot environment when the SD card was
  burnt (`config/provisioning.conf`). Without a community key or a station ID
  the station does not start: it would decode only the test-vector key and
  stay silent about it. Without Wi-Fi settings there is no access point, and
  Ethernet still serves the dashboard.
  """
  require Logger

  @data "/data"
  @ap_address "192.168.4.1"
  @host "rescue.local"
  @port 80

  @doc "Runs on the Pi from `StationFw.Application`."
  def run do
    kv = Nerves.Runtime.KV.get_all()
    start_access_point(kv)

    case settings(kv) do
      {:ok, s} ->
        configure(s, secret_key_base(Path.join(@data, "secret_key_base")))
        {:ok, _} = Application.ensure_all_started(:station, :permanent)
        Logger.info("station started as #{inspect(s.station_id, base: :hex)}")

      {:error, problems} ->
        Logger.error("station not started: #{Enum.join(problems, "; ")} (procedure 13)")
    end
  end

  @doc """
  The station's settings from the U-Boot environment, or every problem with them.
  An empty value counts as missing: fwup writes "" for an unset variable.
  """
  @spec settings(%{String.t() => String.t()}) :: {:ok, map()} | {:error, [String.t()]}
  def settings(kv) do
    fields = [
      community_key: parse_key(get(kv, "beacon_key")),
      station_id: parse_station_id(get(kv, "beacon_station_id")),
      operator_pin: parse_pin(get(kv, "beacon_pin")),
      modem_device: {:ok, get(kv, "beacon_modem") || "/dev/ttyACM0"}
    ]

    case for {_, {:error, why}} <- fields, do: why do
      [] -> {:ok, Map.new(fields, fn {k, {:ok, v}} -> {k, v} end)}
      problems -> {:error, problems}
    end
  end

  @doc "The access point's VintageNet configuration, or why there is none."
  @spec access_point(%{String.t() => String.t()}) :: {:ok, map()} | {:error, String.t()}
  def access_point(kv) do
    ssid = get(kv, "beacon_wifi_ssid")
    psk = get(kv, "beacon_wifi_psk")

    cond do
      ssid == nil ->
        {:error, "BEACON_WIFI_SSID missing"}

      psk == nil or byte_size(psk) not in 8..63 ->
        {:error, "BEACON_WIFI_PSK must be 8 to 63 characters"}

      true ->
        {:ok,
         %{
           type: VintageNetWiFi,
           vintage_net_wifi: %{
             regulatory_domain: get(kv, "beacon_wifi_country") || "00",
             networks: [%{mode: :ap, ssid: ssid, key_mgmt: :wpa_psk, psk: psk}]
           },
           ipv4: %{method: :static, address: @ap_address, prefix_length: 24},
           dhcpd: %{
             start: "192.168.4.10",
             end: "192.168.4.250",
             options: %{dns: [@ap_address], subnet: "255.255.255.0", router: [@ap_address]}
           },
           # Phones without mDNS find the dashboard through the AP's DNS.
           dnsd: %{records: [{@host, @ap_address}]}
         }}
    end
  end

  @doc "Reads the secret key base at `path`, generating it on first boot."
  @spec secret_key_base(Path.t()) :: String.t()
  def secret_key_base(path) do
    case File.read(path) do
      {:ok, secret} when byte_size(secret) >= 64 ->
        secret

      _ ->
        secret = 48 |> :crypto.strong_rand_bytes() |> Base.encode64()
        File.write!(path, secret)
        File.chmod!(path, 0o600)
        secret
    end
  end

  @doc "Puts the station's prod settings, as its `config/runtime.exs` would."
  def configure(s, secret) do
    Application.put_env(:station, :community_key, s.community_key)
    Application.put_env(:station, :station_id, s.station_id)
    Application.put_env(:station, :operator_pin, s.operator_pin)
    Application.put_env(:station, :modem_device, s.modem_device)
    Application.put_env(:station, :alarm, alarm())
    merge(:station, Station.Repo, database: Path.join(@data, "station.db"))

    merge(:station, StationWeb.Endpoint,
      url: [host: @host, port: @port, scheme: "http"],
      # The page's own origin, so the socket works by name and by IP (14.6).
      check_origin: :conn,
      http: [ip: {0, 0, 0, 0, 0, 0, 0, 0}, port: @port],
      server: true,
      secret_key_base: secret
    )
  end

  defp alarm do
    if StationFw.Relay.pins() do
      StationFw.Relay
    else
      Logger.warning("relay pins unset (config :station_fw, :relay): console alarm only")
      Station.Alarm.Console
    end
  end

  defp start_access_point(kv) do
    case access_point(kv) do
      {:ok, config} -> :ok = VintageNet.configure("wlan0", config, persist: false)
      {:error, why} -> Logger.error("no access point: #{why}")
    end
  end

  defp merge(app, key, opts),
    do: Application.put_env(app, key, Keyword.merge(Application.get_env(app, key, []), opts))

  defp get(kv, key) do
    case kv |> Map.get(key, "") |> String.trim() do
      "" -> nil
      v -> v
    end
  end

  defp parse_key(nil), do: {:error, "BEACON_KEY missing"}

  defp parse_key(hex) do
    case Station.Codec.parse_key(hex) do
      {:ok, k} -> {:ok, k}
      {:error, _} -> {:error, "BEACON_KEY must be 32 hex characters"}
    end
  end

  defp parse_station_id(nil), do: {:error, "BEACON_STATION_ID missing"}

  defp parse_station_id(id) do
    parsed =
      case id do
        "0x" <> hex -> Integer.parse(hex, 16)
        dec -> Integer.parse(dec)
      end

    case parsed do
      {n, ""} when n in 0xF00000..0xF0FFFF -> {:ok, n}
      _ -> {:error, "BEACON_STATION_ID must be within 0xF00000–0xF0FFFF"}
    end
  end

  defp parse_pin(nil), do: {:ok, nil}

  defp parse_pin(pin) do
    if pin =~ ~r/\A\d{4,6}\z/,
      do: {:ok, pin},
      else: {:error, "BEACON_PIN must be 4 to 6 digits"}
  end
end

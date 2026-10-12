defmodule StationFw.BootTest do
  use ExUnit.Case, async: true

  alias StationFw.Boot

  @key "000102030405060708090a0b0c0d0e0f"

  test "settings from a fully provisioned card" do
    kv = %{
      "beacon_key" => @key,
      "beacon_station_id" => "0xF00002",
      "beacon_pin" => "1234",
      "beacon_modem" => ""
    }

    assert {:ok, s} = Boot.settings(kv)
    assert s.community_key == Base.decode16!(@key, case: :lower)
    assert s.station_id == 0xF00002
    assert s.operator_pin == "1234"
    assert s.modem_device == "/dev/ttyACM0"
  end

  test "fwup writes empty strings for unset variables: they count as missing" do
    kv = %{"beacon_key" => "", "beacon_station_id" => " ", "beacon_pin" => ""}

    assert {:error, ["BEACON_KEY missing", "BEACON_STATION_ID missing"]} = Boot.settings(kv)
  end

  test "every bad value is named" do
    kv = %{"beacon_key" => "abcd", "beacon_station_id" => "15728640x", "beacon_pin" => "12"}

    assert {:error, problems} = Boot.settings(kv)
    assert length(problems) == 3
    assert Enum.any?(problems, &(&1 =~ "BEACON_KEY must be 32 hex"))
    assert Enum.any?(problems, &(&1 =~ "BEACON_STATION_ID must be within"))
    assert Enum.any?(problems, &(&1 =~ "BEACON_PIN must be 4 to 6 digits"))
  end

  test "a station ID outside the shore range is refused, in decimal too" do
    assert {:error, [_]} =
             Boot.settings(%{"beacon_key" => @key, "beacon_station_id" => "0xF10001"})

    assert {:ok, %{station_id: 0xF00001}} =
             Boot.settings(%{"beacon_key" => @key, "beacon_station_id" => "15728641"})
  end

  test "the access point needs an SSID and a WPA2 passphrase of 8 to 63 characters" do
    assert {:error, "BEACON_WIFI_SSID missing"} = Boot.access_point(%{})

    assert {:error, _} =
             Boot.access_point(%{"beacon_wifi_ssid" => "rescue", "beacon_wifi_psk" => "short"})

    assert {:ok, ap} =
             Boot.access_point(%{
               "beacon_wifi_ssid" => "rescue",
               "beacon_wifi_psk" => "long enough",
               "beacon_wifi_country" => "CH"
             })

    assert ap.vintage_net_wifi.regulatory_domain == "CH"
    assert [%{mode: :ap, ssid: "rescue", key_mgmt: :wpa_psk}] = ap.vintage_net_wifi.networks
    assert ap.dnsd.records == [{"rescue.local", "192.168.4.1"}]
  end

  test "the world regulatory domain when no country is set" do
    {:ok, ap} = Boot.access_point(%{"beacon_wifi_ssid" => "s", "beacon_wifi_psk" => "12345678"})
    assert ap.vintage_net_wifi.regulatory_domain == "00"
  end

  @tag :tmp_dir
  test "the secret key base is generated once and kept", %{tmp_dir: dir} do
    path = Path.join(dir, "secret_key_base")
    secret = Boot.secret_key_base(path)
    assert byte_size(secret) >= 64
    assert Boot.secret_key_base(path) == secret
    assert File.stat!(path).mode |> Bitwise.band(0o777) == 0o600
  end
end

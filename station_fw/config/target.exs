import Config

# The station's Rustler NIF, cross-compiled for the Pi by this project's
# :beacon_nif compiler (mix.exs, ADR 0108); Rustler itself builds only for the host.
config :station, Station.Codec.Nif,
  skip_compilation?: true,
  load_from: {:station_fw, "priv/native/beacon_nif"}

# RingLogger instead of the console (config/runtime.exs).
config :logger, :default_handler, false

config :shoehorn, init: [:nerves_runtime, :nerves_pack]

# Validates new firmware once every application has started, else reboots and
# falls back to the previous one (vm.args: HEART_INIT_TIMEOUT).
config :nerves_runtime, startup_guard_enabled: true

config :nerves, :erlinit, update_clock: true

# SSH for `mix upload` and the IEx console, with the builder's public keys.
keys =
  System.user_home!()
  |> Path.join(".ssh/id_{rsa,ecdsa,ed25519}.pub")
  |> Path.wildcard()

if keys == [],
  do:
    Mix.raise("""
    No SSH public keys found in ~/.ssh. An ssh authorized key is needed to
    log into the Nerves device and update firmware on it using ssh.
    """)

config :nerves_ssh, authorized_keys: Enum.map(keys, &File.read!/1)

# Ethernet is an optional uplink (DHCP). StationFw.Boot configures the access
# point on wlan0 from the unit's settings (spec 14.6).
config :vintage_net,
  regulatory_domain: "00",
  config: [
    {"usb0", %{type: VintageNetDirect}},
    {"eth0", %{type: VintageNetEthernet, ipv4: %{method: :dhcp}}},
    {"wlan0", %{type: VintageNetWiFi}}
  ]

# http://rescue.local (spec 14.6).
config :mdns_lite,
  hosts: [:hostname, "rescue"],
  ttl: 120,
  services: [
    %{protocol: "http", transport: "tcp", port: 80},
    %{protocol: "ssh", transport: "tcp", port: 22}
  ]

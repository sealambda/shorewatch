import Config

# The station's compile-time config, as its release has it (MIX_ENV=prod for the
# firmware: endpoint, digested assets, SQLite built from source). The settings its
# config/runtime.exs reads come from StationFw.Boot on the Pi (ADR 0108).
import_config "../../station/config/config.exs"

Application.start(:nerves_bootstrap)

config :nerves, :firmware,
  rootfs_overlay: "rootfs_overlay",
  # Copies the unit's BEACON_* settings into U-Boot's environment at burn time.
  provisioning: "config/provisioning.conf"

# Reproducible firmware: a fixed timestamp for every file in the image.
config :nerves, source_date_epoch: "1760227200"

# Alarm relay (spec 14.6): BCM GPIO numbers of the siren and the strobe. Unset
# until the relay module is chosen (spec 18); the console alarm runs meanwhile.
config :station_fw, :relay, siren_pin: nil, strobe_pin: nil

if Mix.target() == :host do
  import_config "host.exs"
else
  import_config "target.exs"
end

# 0108 — The Nerves station appliance: the NIF on the Pi, per-unit settings at burn time

Date: 2026-10-12 · Status: Accepted in part (Giorgio, 2026-10-12): the NIF on the Pi, rpi4 first, settings written at burn time, relay pins in config, and a QEMU boot check before the Pi. The rest is Proposed: port 80, no station without a key or station ID, the access point's DNS, and the startup guard with a permanent `:station`

## Context

M8 needs `station_fw`, the field station's Nerves image (spec 14.6, ADR 0069). Four choices had real alternatives.

- **Codec.** Spec 14 allowed the pure Elixir codec as a fallback if cross-compiling the Rustler NIF caused friction.
  - Measured on the dev laptop (M-series, 2026-10-12):
    - the NIF decodes a BEACON in 0.7 µs and encodes one in 0.4 µs;
    - pure Elixir takes 2.2 µs and 3.8 µs.
  - At about two frames a second, both are negligible even on a Pi.
- **Board.** rpi4 or rpi5.
- **Per-unit settings.** Each unit needs its own Wi-Fi SSID and passphrase, community key, station ID and operator PIN, and none of them may sit in git or in the `.fw` file.
- **Alarm relay pins.** The relay module is not chosen yet (spec 18).

## Decision

- **The NIF runs on the Pi too.** `station_fw` cross-compiles `beacon_nif` for `aarch64-unknown-linux-gnu`.
  - Its own `:beacon_nif` Mix compiler (`station_fw/mix.exs`) does the build into `station_fw`'s priv, and the Pi loads it from there (`load_from`). Rustler always copies its output into `station/priv/native`, where the cross build would overwrite the laptop's NIF.
  - Cargo links with the Nerves toolchain's `$CC` through `station_fw/scripts/nerves-cc`.
  - `rust-toolchain.toml` gains the target. The dev shell gains `fwup`, squashfs-tools and the `g`-prefixed coreutils that Nerves wants on macOS.
  - The tag, the laptop, NixOS and the Pi then all run the same fuzzed and mutation-tested `beacon-core`. The pure codec stays as a tested second implementation, selectable with `codec_backend: :pure`.
- **rpi4 first** (`MIX_TARGET=rpi4`, `nerves_system_rpi4` 2.1, OTP 29 like the dev shell). The clock is NTP when Ethernet has an uplink, and otherwise the time `nerves_time` last saved. An RTC module waits for its part to be chosen.
- **Per-unit settings are written when the SD card is burnt.**
  - `config/provisioning.conf` copies `BEACON_*` environment variables into the card's U-Boot environment (`Nerves.Runtime.KV`), and the same image serves every spot.
  - At boot, `StationFw.Boot`:
    - reads the settings and checks them;
    - generates `SECRET_KEY_BASE` into `/data` once;
    - configures the station, then starts it.
  - Without a community key or a station ID the station does not start, and the log says which setting is missing. Otherwise the station would decode only the test-vector key, a silent failure.
  - Without an SSID and a valid passphrase there is no access point, and Ethernet still serves the dashboard.
- **Relay pins are config** (`config :station_fw, :relay`), unset by default. Unset, the station keeps the console alarm and logs a warning at boot. Set, `StationFw.Relay` drives them:
  - SOS: the siren and the strobe on;
  - ALERT: both on and off once a second.
- **QEMU boots the same firmware before any Pi** (`MIX_TARGET=qemu_aarch64`, `nerves_system_qemu_aarch64` 0.3).
  - `just station-fw-qemu-check` checks:
    - provisioning, the KV and `StationFw.Boot`;
    - both NIFs on aarch64 (the codec and SQLite);
    - port 80, the startup guard, the secret across a reboot, and a card without a key.
  - That system ships OTP 28, and a release runs only on the OTP major that compiled it. So a second dev shell, `nerves-qemu`, builds it with OTP 28 and Elixir 1.20.
  - The two systems pin different toolchains. The QEMU target therefore resolves only its own system, into `mix.qemu.lock` and `deps.qemu/`. A test keeps that lock equal to `mix.lock` except for the system's own pins.
- **The dashboard listens on port 80**, at `http://rescue.local` and `http://192.168.4.1`. The access point's DNS answers `rescue.local` too, for phones without mDNS.

## Not adopted

- **The pure Elixir codec on the Pi.** It is fast enough, but it would run a second implementation in the field. Giorgio preferred one codec everywhere.
- **A settings file on the data partition.** It is easy to edit, but it needs a card reader at the beach and a file format to validate.
- **A fixed default passphrase changed on the Setup page.** Every unit would ship with the same Wi-Fi passphrase.
- **Booting the rpi4 image itself in QEMU** (`-M raspi4b`). QEMU's Pi 4 has no PCIe and no Ethernet, so neither the Pi's USB-A ports nor its network exist there, and the boot would be checked blind (qemu.org, raspi docs).
- **UTM.** It bundles QEMU as a library with no command line, so a script cannot drive it.
- **Shoehorn's `:init` for the boot step.** It accepts only applications, not functions, so `station_fw` starts `:station` itself once it is configured.

## Consequences

- Building the firmware needs `nerves_bootstrap` and, once and online, the rpi4 system and toolchain (`just station-fw-setup`). After that it builds offline.
- The station's own `config/runtime.exs` does not run on the Pi, so `StationFw.Boot` carries its prod settings.
- nerves_runtime's startup guard validates new firmware once its applications have started, and otherwise reboots into the previous firmware. Once started, `:station` runs as permanent, so a crash past its supervisor restarts the VM.
- The image is about 52 MB. A release step leaves out the station's Dialyzer PLTs and its laptop NIF.
- QEMU proves the userland, not the Pi: its kernel and firmware, Wi-Fi and the access point, GPIO, the USB modem and the OTP 29 runtime stay with procedure 13 [HW]. The QEMU check is not in `just ci`: it downloads its system once and wants HVF or KVM.
- Booting on a Pi is [HW]: procedure 13.

# 01 — Flashing over SWD, and restoring the factory UF2 bootloader

Spec 10: our bootloader `fw-boot` goes on first, then both firmwares are flashed with probe-rs over SWD behind it (spec 10.7). This **erases the factory UF2 bootloader and SoftDevice**; step 6 puts them back. Updates over USB, without the probe, are procedure 11.

## You need

- A Raspberry Pi Debug Probe (CMSIS-DAP) or a RAKDAP1. A blue pill running dap42 also works: procedure 14 makes one.
- The RAK4631 on its RAK19007 base board, powered from USB or the battery. RAK recommends external power while flashing.
- `probe-rs`: install with the official installer from <https://probe.rs/docs/getting-started/installation/>, then check that `probe-rs --version` works.
- The Rust toolchain from `rust-toolchain.toml` (rustup installs `thumbv7em-none-eabihf` automatically).

## Steps

1. **Wire SWD.** Connect SWDIO, SWCLK, GND and 3V3 between the probe and the RAK4631 SWD pads. Pad positions are shown in RAK's RAKDAP1 quick start: <https://docs.rakwireless.com/product-categories/accessories/rakdap1/quickstart/>. Do not power the board from the probe's 3V3 while USB is plugged in unless the probe is set to sense voltage only.
2. **Check the probe sees the chip:**
   ```sh
   probe-rs list
   probe-rs info --chip nRF52840_xxAA
   ```
3. **Erase the whole chip once, then flash the bootloader.** The erase also clears UICR, which the factory bootloader configured. On first boot the bootloader writes UICR and resets once: REGOUT0 (VDD = 3.3 V, ADR 0035), the RESET pin, NFCPINS on the tag's reference kit (so P0.09 works as a GPIO), and APPROTECT to keep SWD open (ADR 0102). Use `modem` instead of `tag-wisblock` for the board that becomes the modem.
   ```sh
   probe-rs erase --chip nRF52840_xxAA --allow-erase-all
   just fw-flash-boot tag-wisblock
   ```
   The firmwares link behind the bootloader (at 0x16000), so they do not start on a board without it.
4. **Flash and run the modem** (with the RTT log attached):
   ```sh
   cd rust/fw-modem && cargo run --release
   ```
   Expected log lines: `fw-modem 100`, then `SX1262 ready`. Plug the board's USB into the host. A new serial port appears (`/dev/tty.usbmodem*` on macOS, `/dev/ttyACM*` on Linux), and the log shows `host connected` once a program opens it.
5. **Flash and run a tag:**
   ```sh
   cd rust/fw-tag && cargo run --release
   ```
   Expected log lines: `fw-tag 100`, `SX1262 ready`, `not provisioned: use the USB console …`, and after a few seconds the GNSS configuration lines.
6. **Restore the factory bootloader** (only when a board goes back to Arduino or Meshtastic use). RAK publishes the bootloader, with SoftDevice S140 6.1.1, at <https://github.com/RAKWireless/WisBlock/tree/master/bootloader/RAK4630/Latest>, file `wiscore_rak4631_board_bootloader-0.4.4_s140_6.1.1.hex`.
   ```sh
   curl -LO https://raw.githubusercontent.com/RAKWireless/WisBlock/master/bootloader/RAK4630/Latest/wiscore_rak4631_board_bootloader-0.4.4_s140_6.1.1.hex
   probe-rs erase --chip nRF52840_xxAA --allow-erase-all
   probe-rs download --chip nRF52840_xxAA --binary-format hex wiscore_rak4631_board_bootloader-0.4.4_s140_6.1.1.hex
   probe-rs reset --chip nRF52840_xxAA
   ```
   Double-press reset: the `RAK4631` USB drive should appear. RAK's own documented alternative is pyOCD: `pyocd erase -t nrf52840 --chip`, then `pyocd flash -t nrf52840 <hex>`.

## Paste back

- The output of `probe-rs info --chip nRF52840_xxAA` (step 2).
- The first ~20 RTT log lines of the modem (step 4) and of the tag (step 5).
- For step 6, if you ran it: whether the `RAK4631` drive appeared.

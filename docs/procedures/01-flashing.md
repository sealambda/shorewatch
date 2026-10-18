# 01 — Flashing over SWD, and restoring the factory UF2 bootloader

Spec 10: our bootloader `fw-boot` goes on first, then both firmwares are flashed with probe-rs over SWD behind it (spec 10.7). This **erases the factory UF2 bootloader and SoftDevice**; step 6 puts them back. Updates over USB, without the probe, are procedure 11.

## You need

- A Raspberry Pi Debug Probe (CMSIS-DAP) or a RAKDAP1. A blue pill running dap42 also works: procedure 14 makes one.
- The RAK4631 on its RAK19007 base board, powered from USB or the battery. RAK recommends external power while flashing.
- The repo shell: `nix develop`, or `direnv allow` once. It provides `probe-rs`, `just` and `dfu-util` (ADR 0069). Run every command below inside it, from the repo root.
- The Rust toolchain from `rust-toolchain.toml` (rustup installs `thumbv7em-none-eabihf` automatically).
- Linux only: USB permissions for the probe and the boards (step 0).

## Steps

0. **Linux only: give your user access to the probe and the boards.** macOS needs nothing here. Without udev rules, probe-rs finds no probe, and the board's console gives `Permission denied`.
   - **The probe.** Install probe-rs's udev rules, as in procedure 14 step 0.
   - **The boards.** The tag, the modem and their bootloader all enumerate as `1209:0001` (ADR 0031). probe-rs's rules do not cover them. Add a rules file whose number is **below 73**: the `uaccess` tag only works if it is set before systemd's `73-seat-late.rules` runs. The same rule tells ModemManager to leave the console alone, since it may otherwise probe a new serial port with AT commands.
     ```
     # /etc/udev/rules.d/70-rescue-beacon.rules
     SUBSYSTEM=="usb", ATTR{idVendor}=="1209", ATTR{idProduct}=="0001", TAG+="uaccess", ENV{ID_MM_DEVICE_IGNORE}="1"
     SUBSYSTEM=="tty", ATTRS{idVendor}=="1209", ATTRS{idProduct}=="0001", TAG+="uaccess", ENV{ID_MM_DEVICE_IGNORE}="1"
     ```
     The `usb` line is for dfu-util (procedure 11), the `tty` line for the console.
   - **NixOS.** Do not use `services.udev.extraRules`: it writes `99-local.rules`, too late for `uaccess`. Install the file as a package instead, then rebuild:
     ```nix
     services.udev.packages = [
       (pkgs.writeTextFile {
         name = "rescue-beacon-udev";
         destination = "/etc/udev/rules.d/70-rescue-beacon.rules";
         text = ''
           SUBSYSTEM=="usb", ATTR{idVendor}=="1209", ATTR{idProduct}=="0001", TAG+="uaccess", ENV{ID_MM_DEVICE_IGNORE}="1"
           SUBSYSTEM=="tty", ATTRS{idVendor}=="1209", ATTRS{idProduct}=="0001", TAG+="uaccess", ENV{ID_MM_DEVICE_IGNORE}="1"
         '';
       })
     ];
     ```
   - **Other distributions.** Copy the file to `/etc/udev/rules.d/`, then run `sudo udevadm control --reload && sudo udevadm trigger`.
   - **Without udev rules.** Join the `dialout` group (`sudo usermod -aG dialout $USER`) and log in again. That covers the console, not dfu-util.

   Then unplug and replug the boards. `ls -l /dev/serial/by-id/` shows the tag as `usb-beacon_beacon_rider_tag_…-if00`, and `getfacl` on it lists your user.
1. **Wire SWD.** Connect SWDIO, SWCLK and GND between the probe and the RAK4631 SWD pads. Pad positions are shown in RAK's RAKDAP1 quick start: <https://docs.rakwireless.com/product-categories/accessories/rakdap1/quickstart/>. Whether to also connect 3V3 depends on the probe:
   - **A probe that senses the target voltage** (Raspberry Pi Debug Probe, RAKDAP1 set to sense): connect 3V3 too.
   - **A blue pill running dap42:** leave 3V3 unconnected. It cannot sense the target voltage, so its 3.3 V would fight the board's regulator. Wire it as in procedure 14 step 8.

   Never power the board from the probe's 3V3 while USB is plugged in.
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

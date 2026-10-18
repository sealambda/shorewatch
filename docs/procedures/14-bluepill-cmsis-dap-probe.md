# 14 — A blue pill as the SWD probe, flashed through an FT2232H Mini Module

Procedure 01 needs a CMSIS-DAP probe. When no Raspberry Pi Debug Probe or RAKDAP1 is at hand, an STM32F103 "blue pill" running the open-source [dap42](https://github.com/devanlai/dap42) firmware does the same job: probe-rs finds it as a CMSIS-DAP v2 probe, and procedure 01, including the RTT logs from `cargo run`, works unchanged.

A blank blue pill has no USB bootloader. Its STM32F103 does have a serial bootloader in ROM, so the FT2232H Mini Module serves here only as a 3.3 V USB-serial adapter.

```
host ──USB── FT2232H Mini Module ──UART── blue pill        (steps 1–6, once)
host ──USB── blue pill (dap42) ──────SWD── RAK4631          (step 7 onwards, procedure 01)
```

The FT2232H cannot replace the blue pill as the probe. probe-rs drives FTDI chips over JTAG only, and the nRF52840 speaks SWD only.

Tested on macOS. The Linux notes were written on NixOS and should hold on other distributions, since only step 0 (USB permissions) and the serial port names differ between systems.

## You need

- An STM32F103C8 (or CB) blue pill with its two BOOT jumpers, plus a micro-USB cable.
- The FT2232H Mini Module, plus a mini-USB cable.
- About eight female-female jumper wires: 2 for the module's power links, 3 for the UART, 3 for SWD. A 2.54 mm jumper cap can replace one of the power wires.
- A multimeter, only if the blue pill fails to enumerate (step 7).
- Linux only: the probe-rs udev rules (step 0).
- Nix: every tool below comes from the nixpkgs pinned in this repo's `flake.lock` (`--inputs-from .`), so run the commands from the repo root.

## Sources

- FTDI, *FT2232H Mini Module datasheet*, FT_000114 v1.4: CN2/CN3 pinout (section 3) and power configuration (bus-powered: VBUS→VCC, V3V3→VIO).
- dap42 at commit [`a8f5579`](https://github.com/devanlai/dap42/tree/a8f557973f24c3d4aba42d50a1ce18770712512f), with its libopencm3 submodule at `3a85f91`. The `STM32F103-BLUEPILL` target puts SWCLK on PB13, SWDIO on PB14 and nRESET on PB0 (`src/stm32f103/bluepill/DAP/CMSIS_DAP_config.h`). Its USB strings are `DAP103-BLUEPILL CMSIS-DAP` (product) and `CMSIS-DAP v2` (bulk interface), which is how probe-rs recognises it. The v2.0.0 release ships binaries for ST-Link dongles but not for the blue pill, so step 1 builds it.
- STM32F103 ROM bootloader (ST AN2606): USART1 on PA9 (TX) and PA10 (RX), entered with BOOT0 = 1 and BOOT1 = 0.

## Steps

0. **Linux only: give your user access to both boards.** macOS needs nothing here. On Linux, without udev rules, stm32flash fails with `Permission denied` on the serial port and probe-rs finds no probe. probe-rs's udev rules cover both boards: the FT2232H (`0403:6010`, including its serial ports) and any USB device whose product name contains `CMSIS-DAP`, which includes dap42. They grant access to the logged-in user (`uaccess`) and to the `plugdev` group.
   - NixOS: add `services.udev.packages = [ pkgs.probe-rs-tools ];` and `users.groups.plugdev = { };` to the system configuration and rebuild. The package installs the rules as `69-probe-rs.rules`. NixOS has no `plugdev` group by default, and without it udev drops every rule in that file (`journalctl -u systemd-udevd` shows `Failed to resolve group 'plugdev'`), including the `uaccess` part.
   - Other distributions: install `69-probe-rs.rules` as described at <https://probe.rs/docs/getting-started/probe-setup/>, then run `sudo udevadm control --reload && sudo udevadm trigger`.

   Then unplug and replug any board that was already connected.

1. **Build the firmware.** This takes under a minute, and the binary is about 15 KB.
   ```sh
   W=$(mktemp -d)
   curl -sL https://codeload.github.com/devanlai/dap42/tar.gz/a8f557973f24c3d4aba42d50a1ce18770712512f | tar xz -C "$W"
   curl -sL https://codeload.github.com/libopencm3/libopencm3/tar.gz/3a85f91ed8bfe3322cda4ccec63eae2717f67f00 | tar xz -C "$W"
   mv "$W"/dap42-a8f5* "$W"/dap42
   rmdir "$W"/dap42/libopencm3 && mv "$W"/libopencm3-3a85* "$W"/dap42/libopencm3
   nix shell --inputs-from . nixpkgs#gcc-arm-embedded nixpkgs#gnumake nixpkgs#python3 \
     -c make -C "$W"/dap42 DAP103-BLUEPILL.bin
   ls -l "$W"/dap42/build/DAP103-BLUEPILL.bin
   ```
   Keep the terminal open: later steps use `$W`.

2. **Power-jumper the FT2232H Mini Module** (bus-powered, FT_000114 section 3). Unplug it first. CN2 and CN3 are the two 2×13 headers, with pin 1 marked on the board.
   - VBUS → VCC: **CN3-1 to CN3-3.**
   - V3V3 → VIO, so the I/O runs at 3.3 V: **CN2-1 to CN2-11.**

   Two links are enough, one wire per pin. Pins 1 and 3 sit next to each other in the odd-numbered row, so a jumper cap fits across CN3-1 and CN3-3 (check the pin numbers on the silkscreen first). CN2-1 and CN2-11 are five positions apart and need a wire. The datasheet's "CN2 pins 1, 3 & 5 to CN2 pins 11 & 21 and CN3 pins 12 & 22" names every pin on the two nets, not a wire for each pair. Its pin table marks every VIO pin as "connected to all FT2232H VCCIO pins", and CN2-1, 3 and 5 are all the regulator's 3.3 V output. A UART draws only a few mA through VCCIO, so one link carries it easily. Extra links (for example CN2-3 to CN2-21) are harmless, but none of them needs two wires on one pin.

   Without these jumpers the module either does not enumerate or has unpowered I/O. To check them, plug the module in and measure about 3.3 V between CN2-11 (VIO) and CN2-2 (GND).

3. **Find the module's serial ports.** Plug the module into the host. Two new ports should appear, one per channel (A and B).
   - macOS: `ls /dev/cu.usbserial*`. The names end in `A` and `B`. Use the `/dev/cu.*` names, not `/dev/tty.*`, because opening `tty.*` can block on macOS.
   - Linux: `ls -l /dev/serial/by-id/`. The `ftdi_sio` driver creates `/dev/ttyUSB0` and `/dev/ttyUSB1`. In the stable by-id names, `-if00-port0` is channel A and `-if01-port0` is channel B.

   If no port appears, check the power jumpers from step 2. A module without the VBUS → VCC jumper does not enumerate at all: it is missing from `lsusb` on Linux and from `system_profiler SPUSBDataType` on macOS. On Linux, a missing `/dev/serial/by-id/` means no USB serial device is attached at all, so permissions are not the cause. If the ports appear and then vanish after a few seconds (`journalctl -k` shows `USB disconnect`), a power link or the USB cable is loose.

   Put the channel A port in a variable for the following steps:
   ```sh
   PORT=/dev/cu.usbserial-XXXXXXXXA                          # macOS
   PORT=/dev/serial/by-id/usb-FTDI_…-if00-port0              # Linux
   ```
   Step 5 confirms that this port is the right one.

4. **Wire the module to the blue pill.** Unplug both boards first. Channel A's pins in UART mode are AD0 = TXD and AD1 = RXD.

   | FT2232H Mini Module | Blue pill | Signal |
   | --- | --- | --- |
   | CN2-7 (AD0, TXD) | A10 (PA10, USART1 RX) | host → STM32 |
   | CN2-10 (AD1, RXD) | A9 (PA9, USART1 TX) | STM32 → host |
   | CN2-2 (GND) | G | Common ground |

   Do **not** connect the 3.3 V pins between the two boards. The blue pill gets its power from its own micro-USB cable (host or charger), the module from its own USB.

5. **Enter the STM32 bootloader and identify channel A.**
   1. On the blue pill, set **BOOT0 = 1** and leave **BOOT1 = 0**. The jumpers sit on the 3-pin headers labelled BOOT0 and BOOT1: move BOOT0's jumper to the side the silkscreen marks "1".
   2. Plug in both boards, then press the blue pill's **reset** button. The bootloader only runs if BOOT0 is high at reset.
   3. Ask the chip for its ID. This only reads.
      ```sh
      nix shell --inputs-from . nixpkgs#stm32flash -c stm32flash "$PORT"
      ```
      stm32flash prints the bootloader version and `Device ID : 0x0410 (STM32F10xxx Medium-density)`. If it times out with `Failed to init device`, press reset and try the other channel's port: channel B is not wired, so it never answers. Then set `PORT` to the port that answered.

   If neither port answers: press reset again, because the bootloader accepts only one connection after reset. Then check that TX/RX are crossed as in the table, and that BOOT0 really is 1. On Linux, ModemManager can grab a new serial port and send it AT commands. If the failures are intermittent, stop it while you flash (`sudo systemctl stop ModemManager`).

6. **Flash dap42.** Press reset first, since step 5 used up the bootloader's single connection.
   ```sh
   nix shell --inputs-from . nixpkgs#stm32flash -c stm32flash \
     -w "$W"/dap42/build/DAP103-BLUEPILL.bin -v -g 0x0 "$PORT"
   ```
   Expect the write to end with `Wrote and verified address 0x0800…` at `(100.00%) Done.`, then `Starting execution at address 0x08000000... done.`

   Then make it permanent: unplug the blue pill, set **BOOT0 = 0**, and disconnect the FT2232H. Its job is done.

7. **Check that the blue pill enumerates as a probe.** Plug only the blue pill into the host, directly rather than through a hub or dock, with a cable you know carries data. The green LED on PC13 is an activity LED. It flashes once at startup, stays off while idle, and lights during probe traffic. A dark LED therefore says nothing about enumeration (`src/DAP42.c`, `usb_timer`).
   ```sh
   ioreg -p IOUSB -l -w0 | grep -i 'DAP103'   # macOS
   lsusb -d 1209:da42                         # Linux
   probe-rs list
   ```
   `probe-rs list` should show a CMSIS-DAP probe named `DAP103-BLUEPILL CMSIS-DAP` with VID:PID `1209:da42`. On Linux, if `lsusb` shows the board but `probe-rs list` does not, the udev rules from step 0 are not active. The blue pill also exposes a USB serial port (`/dev/cu.usbmodem*` on macOS, `/dev/ttyACM*` on Linux), bridged to its A2 (TX) and A3 (RX) pins at 115200 baud. Nothing in this procedure uses it.

   If nothing shows up, check the cable and the port first. On Linux, `journalctl -k` then shows `Cannot enable. Maybe the USB cable is bad?` or `device not accepting address …, error -71`. After the cable, the most likely cause is the blue pill's USB pull-up. Many boards fit R10 = 10 kΩ (marked `01C` or `103`) on PA12 instead of the 1.5 kΩ the USB specification asks for. Unplug the board and measure between **A12** and **3.3**. If you read about 10 kΩ, solder a **1.8 kΩ** resistor between A12 and 3.3 (10 kΩ ∥ 1.8 kΩ ≈ 1.5 kΩ), or replace R10 with 1.5 kΩ. Then retry.

8. **Wire the blue pill to the RAK4631** (procedure 01, step 1, with this probe):

   | Blue pill | RAK4631 SWD pad |
   | --- | --- |
   | B13 (PB13) | SWCLK |
   | B14 (PB14) | SWDIO |
   | G | GND |

   - Keep the wires short, ideally under 15 cm.
   - Power the RAK4631 from its own USB or battery. Leave the blue pill's 3.3 V unconnected: dap42 has no target-voltage sensing, and two 3.3 V regulators fighting each other is how boards die.
   - B0 (nRESET) is optional, because probe-rs resets the nRF52840 over SWD.

   Then check the link:
   ```sh
   probe-rs info --chip nRF52840_xxAA
   ```
   Continue with procedure 01 from step 2. If other probes are plugged in too, pick this one with `--probe 1209:da42` on the `probe-rs` commands.

## Troubleshooting

- **Write fails with `Failed to write memory` or `Got NACK`.** The chip is likely read- or write-protected. Some boards ship that way. Unprotect it, pressing reset (BOOT0 still 1) before each command, then repeat step 6. Removing read protection **mass-erases the flash**, which is fine here.
  ```sh
  nix shell --inputs-from . nixpkgs#stm32flash -c stm32flash -k "$PORT"
  nix shell --inputs-from . nixpkgs#stm32flash -c stm32flash -u "$PORT"
  ```
- **`Permission denied` on the serial port, or `probe-rs list` is empty while `lsusb` shows the device (Linux).** The udev rules from step 0 are missing, or the board was plugged in before they were loaded. Replug it.
- **Device ID other than `0x0410`, or verify mismatches.** Many blue pills carry a clone chip such as a CS32F103 or GD32F103. Some still report `0x0410`. Paste the full stm32flash output back rather than forcing the flash.
- **`probe-rs info` reports SWD errors or wrong IDCODEs.** Shorten the wires, check the common ground, and retry at a lower clock with `--speed 400`.
- **The board does not enumerate, and you are unsure whether dap42 runs at all.** At reset the LED flashes once, right after the clock setup. If even that flash never comes:
  1. BOOT0 is probably still at 1, so the chip boots into the ROM bootloader, which has no USB. Set it firmly to 0 and press reset.
  2. Reconnect the UART wires from step 4, press reset with BOOT0 at 0, and run `stm32flash "$PORT"`. If it answers, the chip is still in the bootloader, so the BOOT0 jumper is not really at 0. If it times out, dap42 hangs in its clock setup. The likely cause is an 8 MHz crystal that does not start, since dap42 waits forever for the external oscillator. Paste the markings on the crystal and the chip.

  If the flash does come, dap42 runs and the problem is on the USB side: check the cable, the port and R10 (step 7).

## Paste back

- The full stm32flash output from step 5 (device ID) and step 6 (write, verify and start).
- The port listing from step 3, after plugging in (`ls /dev/cu.usbserial*` or `ls -l /dev/serial/by-id/`), and which OS you ran it on.
- `probe-rs list` from step 7.
- `probe-rs info --chip nRF52840_xxAA` from step 8.
- Whether you had to fix R10, and what you measured there.

# 14 — A blue pill as the SWD probe, flashed through an FT2232H Mini Module

Procedure 01 needs a CMSIS-DAP probe. When no Raspberry Pi Debug Probe or RAKDAP1 is at hand, an STM32F103 "blue pill" running the open-source [dap42](https://github.com/devanlai/dap42) firmware does the same job: probe-rs finds it as a CMSIS-DAP v2 probe, and procedure 01, including the RTT logs from `cargo run`, works unchanged.

A blank blue pill has no USB bootloader. Its STM32F103 does have a serial bootloader in ROM, so the FT2232H Mini Module serves here only as a 3.3 V USB-serial adapter.

```
Mac ──USB── FT2232H Mini Module ──UART── blue pill        (steps 1–6, once)
Mac ──USB── blue pill (dap42) ──────SWD── RAK4631          (step 7 onwards, procedure 01)
```

The FT2232H cannot replace the blue pill as the probe. probe-rs drives FTDI chips over JTAG only, and the nRF52840 speaks SWD only.

## You need

- An STM32F103C8 (or CB) blue pill with its two BOOT jumpers, plus a micro-USB cable.
- The FT2232H Mini Module, plus a mini-USB cable.
- About ten female-female jumper wires: 4 for the module's power jumpers, 3 for the UART, 3 for SWD.
- A multimeter, only if the blue pill fails to enumerate (step 7).
- Nix: every tool below comes from the nixpkgs pinned in this repo's `flake.lock` (`--inputs-from .`), so run the commands from the repo root.

## Sources

- FTDI, *FT2232H Mini Module datasheet*, FT_000114 v1.4: CN2/CN3 pinout (section 3) and power configuration (bus-powered: VBUS→VCC, V3V3→VIO).
- dap42 at commit [`a8f5579`](https://github.com/devanlai/dap42/tree/a8f557973f24c3d4aba42d50a1ce18770712512f), with its libopencm3 submodule at `3a85f91`. The `STM32F103-BLUEPILL` target puts SWCLK on PB13, SWDIO on PB14 and nRESET on PB0 (`src/stm32f103/bluepill/DAP/CMSIS_DAP_config.h`). Its USB strings are `DAP103-BLUEPILL CMSIS-DAP` (product) and `CMSIS-DAP v2` (bulk interface), which is how probe-rs recognises it. The v2.0.0 release ships binaries for ST-Link dongles but not for the blue pill, so step 1 builds it.
- STM32F103 ROM bootloader (ST AN2606): USART1 on PA9 (TX) and PA10 (RX), entered with BOOT0 = 1 and BOOT1 = 0.

## Steps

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
   - V3V3 → VIO, so the I/O runs at 3.3 V. Connect all four VIO pins: **CN2-1 to CN2-11, CN2-3 to CN2-21, CN2-5 to CN3-12, CN3-12 to CN3-22.**

   Without these jumpers the module either does not enumerate or has unpowered I/O.

3. **Find the module's serial ports.** Plug the module into the Mac and compare:
   ```sh
   ls /dev/cu.usbserial*      # before plugging in
   ls /dev/cu.usbserial*      # after plugging in
   ```
   Two new ports should appear, one per channel (A and B). Use the `/dev/cu.*` names, not `/dev/tty.*`: on macOS, `tty.*` can block on open. Step 5 shows which port is channel A.

4. **Wire the module to the blue pill.** Unplug both boards first. Channel A's pins in UART mode are AD0 = TXD and AD1 = RXD.

   | FT2232H Mini Module | Blue pill | Signal |
   | --- | --- | --- |
   | CN2-7 (AD0, TXD) | A10 (PA10, USART1 RX) | Mac → STM32 |
   | CN2-10 (AD1, RXD) | A9 (PA9, USART1 TX) | STM32 → Mac |
   | CN2-2 (GND) | G | Common ground |

   Do **not** connect the 3.3 V pins between the two boards. The blue pill gets its power from its own micro-USB cable (Mac or charger), the module from its own USB.

5. **Enter the STM32 bootloader and identify channel A.**
   1. On the blue pill, set **BOOT0 = 1** and leave **BOOT1 = 0**. The jumpers sit on the 3-pin headers labelled BOOT0 and BOOT1: move BOOT0's jumper to the side the silkscreen marks "1".
   2. Plug in both boards, then press the blue pill's **reset** button. The bootloader only runs if BOOT0 is high at reset.
   3. Ask each of the two ports for the chip's ID. This only reads.
      ```sh
      nix shell --inputs-from . nixpkgs#stm32flash -c stm32flash /dev/cu.usbserial-XXXXXXXXA
      ```
      Replace the port name with the ones from step 3. On the port wired to the blue pill, stm32flash prints the bootloader version and `Device ID : 0x0410 (STM32F10xxx Medium-density)`. Channel B times out with `Failed to init device`, which is expected. Use the port that answered from now on.

   If neither port answers: press reset again, because the bootloader accepts only one connection after reset. Then check that TX/RX are crossed as in the table, and that BOOT0 really is 1.

6. **Flash dap42.** Press reset first, since step 5 used up the bootloader's single connection.
   ```sh
   nix shell --inputs-from . nixpkgs#stm32flash -c stm32flash \
     -w "$W"/dap42/build/DAP103-BLUEPILL.bin -v -g 0x0 /dev/cu.usbserial-XXXXXXXXA
   ```
   Expect the write to end with `Wrote and verified address 0x0800…` at `(100.00%) Done.`, then `Starting execution at address 0x08000000... done.`

   Then make it permanent: unplug the blue pill, set **BOOT0 = 0**, and disconnect the FT2232H. Its job is done.

7. **Check that the blue pill enumerates as a probe.** Plug only the blue pill into the Mac. The green LED on PC13 should light.
   ```sh
   ioreg -p IOUSB -l -w0 | grep -i 'DAP103'
   probe-rs list
   ```
   `probe-rs list` should show a CMSIS-DAP probe named `DAP103-BLUEPILL CMSIS-DAP` with VID:PID `1209:da42`. The blue pill also exposes a USB serial port, bridged to its A2 (TX) and A3 (RX) pins at 115200 baud. Nothing in this procedure uses it.

   If nothing shows up, the most likely cause is the blue pill's USB pull-up. Many boards fit R10 = 10 kΩ (marked `01C` or `103`) on PA12 instead of the 1.5 kΩ the USB specification asks for. Unplug the board and measure between **A12** and **3.3**. If you read about 10 kΩ, solder a **1.8 kΩ** resistor between A12 and 3.3 (10 kΩ ∥ 1.8 kΩ ≈ 1.5 kΩ), or replace R10 with 1.5 kΩ. Then retry.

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
  nix shell --inputs-from . nixpkgs#stm32flash -c stm32flash -k /dev/cu.usbserial-XXXXXXXXA
  nix shell --inputs-from . nixpkgs#stm32flash -c stm32flash -u /dev/cu.usbserial-XXXXXXXXA
  ```
- **Device ID other than `0x0410`, or verify mismatches.** Many blue pills carry a clone chip such as a CS32F103 or GD32F103. Some still report `0x0410`. Paste the full stm32flash output back rather than forcing the flash.
- **`probe-rs info` reports SWD errors or wrong IDCODEs.** Shorten the wires, check the common ground, and retry at a lower clock with `--speed 400`.
- **The LED on PC13 never lights after step 6.** BOOT0 is probably still at 1, so the chip boots into the ROM bootloader instead of dap42. Set it to 0 and reset.

## Paste back

- The full stm32flash output from step 5 (device ID) and step 6 (write, verify and start).
- `ls /dev/cu.usbserial*` from step 3, after plugging in.
- `probe-rs list` from step 7.
- `probe-rs info --chip nRF52840_xxAA` from step 8.
- Whether you had to fix R10, and what you measured there.

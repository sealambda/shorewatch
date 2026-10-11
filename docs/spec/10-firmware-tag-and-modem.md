## 10. Firmware (tag and modem)

Both binaries target the RAK4631 (nRF52840 + SX1262) with Embassy, lora-phy for the radio, defmt logging, and probe-rs flashing over SWD. The factory UF2 bootloader is overwritten; document how to restore it. No SoftDevice and no BLE in v0. BLE is part of the product from the first unit that leaves the lab (ADR 0052). Such units carry a field-update bootloader rather than relying on SWD (ADR 0053).

**Board facts to verify** (from RAK documentation and the Meshtastic RAK4631 variant; cite sources in comments): SX1262 SPI pins, NSS, BUSY, DIO1, NRESET; RF switch control (DIO2) and antenna-switch power enable; TCXO voltage on DIO3; I2C pins per WisBlock slot; the switched 3V3\_S peripheral rail enable; RAK12501 interface, reset and enable pins; RAK1904 interrupt pin; RAK18001 buzzer pin; battery voltage divider ratio.

### 10.1 `fw-tag`

| Task | Responsibility |
| --- | --- |
| `gnss` | Power the receiver, configure it, decode its solutions at 1 Hz; feed `Event::Fix` / `NoFix`. One UART task for both receivers (ADR 0038): the L76K (`gnss-l76k`, NMEA RMC + GGA, PCAS commands) or the MAX-M10S (`gnss-m10`, UBX NAV-PVT, CFG-VALSET) |
| `imu` | Configure LIS3DH high-g interrupt at G\_impact; wake on INT; feed `Event::Impact` |
| `button` | Debounce; classify a short press, a 1–3 s hold released, and 3 s and 10 s holds; feed `Event::Button` |
| `app` | Owns `TagApp`; executes actions |
| `radio` | Transmit frames; open RX windows; feed `Event::Rx` and `Event::TxDone` |
| `buzzer` | Play patterns |
| `battery` | SAADC battery reading every 60 s; percent via a LiPo discharge curve |
| `storage` | `seq_reserved`, config and the retained state in internal flash (`sequential-storage` crate) |
| `usb` | Provisioning console (below), active only when USB is connected |

**Provisioning console** over USB CDC, line-based: `id <hex>`, `key <32 hex>`, `profile wing|kite`, `zone add <lat> <lon> <radius_m>`, `zone clear`, `test on|off`, `show`. `tools/beacon-provision` wraps it and allocates IDs from the registry (6.1). The key sits in plain internal flash in v0 (noted in section 19).

**Test mode** beacons every 2 s with `test_mode` set, for field surveys (3% duty cycle).

**Power targets** to verify in M6: average session current ≤ 40 mA with GNSS continuous, so ≥ 12 h on a 1000 mAh LiPo.

**Soft off (ADR 0057).** A sealed tag has no power switch. Off means:
- the nRF52840 in System OFF;
- the 3V3 rail switched off (rev A, 21.4), with the SX1262, GNSS and sensors unpowered and their pins disconnected;
- wake on a 3 s button hold or on docking (VBUS).

Turning off is only possible while docked: a console command, or the dock software at the end of the day. A tag on the water therefore cannot be switched off by accident. The off-state current is measured in M6; the estimate is about 5–10 µA on rev A (ADR 0059).

The GNSS task resets its parser whenever the receiver has been silent past `GNSS_SILENCE`, so a parser caught mid-frame by lost bytes starts clean (ADR 0037).

**GNSS receivers (ADR 0038).** `fw-tag` builds exactly one receiver, chosen by a cargo feature separate from the board feature: `gnss-l76k` (RAK12501, the reference kit's default) or `gnss-m10` (MAX-M10S, rev A/B). The board owns power sequencing and pins; the receiver, behind `fw_board::gnss::Receiver`, owns the baud rate, the configuration and the decoding. The binary links only the selected receiver, and `just fw-build` fails if the other one's code is present.
- **L76K.** 9600 baud. Configured each boot with `$PCAS04,3` (GPS + BeiDou) and `$PCAS03` (RMC and GGA only), 250 ms apart. PCAS has no ACK, so any other sentence still arriving 3 s later logs `gnss config not applied`. NMEA carries no accuracy: h_acc and speed_acc are HDOP × `params::NmeaAccuracy` (initial guesses), with HDOP from the GGA of the same or the previous epoch; without one, the accuracy is unknown (`u32::MAX`) and the speed sample is ignored (7.4). RMC status `A`/`D` with mode `A`/`D` is a fix; status `V` or mode `E` (dead reckoning) is NoFix.
- **MAX-M10S.** 38400 baud, CFG-VALSET and NAV-PVT (21.7).

**Rev A board** (section 21, ADR 0036). Build with `--no-default-features --features board-rev-a,gnss-m10`. The pins are in `fw_board::tag_rev_a`, generated from the netlist. Section 21.7 lists the firmware changes from the WisBlock build.

The console gains `off`: soft off, rev A only, and only reachable while docked because the console runs over USB. Boot logs a self-test line per part and `selftest pass` (procedure 07).

### 10.2 `fw-modem`

USB CDC with the protocol from section 8; continuous RX; scheduled TX against the modem clock; duty-cycle ledger from `core::duty`; status LED for RX/TX; watchdog. It does not decode application frames.

### 10.3 Provisioning console grammar (normative)

The tag exposes a USB CDC-ACM serial port (VID:PID 1209:0001, product "beacon rider tag") whenever USB is connected. The host sends lines terminated by CR, LF or CRLF, of at most 96 bytes. Words are separated by spaces, and leading or trailing whitespace is ignored. Every command produces zero or more info lines followed by exactly one final line that starts with `ok` or `err `. All output lines end with CRLF. On connection the tag prints one banner line, `beacon tag console. Type help.`.

| Command | Argument rules | Effect |
| --- | --- | --- |
| `id <hex>` | 1–6 hex digits, optional `0x`; must be in the tag range 0x000001–0x0FFFFF | Sets the tag ID |
| `key <32 hex>` | Exactly 32 hex digits (AES-128 community key) | Sets the key; it is never echoed |
| `profile wing\|kite` | | Sets the sport profile (7.3) |
| `zone add <lat> <lon> <radius_m>` | Decimal degrees, `[+-]digits[.digits]` with no exponent, with lat in −90..90 and lon in −180..180 (stored at 1e-7 degree, rounded half away from zero); radius 1–5000 m | Adds a launch zone; at most 8 |
| `zone clear` | | Removes all zones |
| `test on\|off` | | Test mode (2 s beacons, `test_mode` flag) |
| `show` | | Prints the report below, then `ok` |
| `help` | | Prints the grammar on one line, then `ok` |

Changes are persisted to flash at once. The application then reloads with the new configuration: `TagApp` is rebuilt, and the sequence counter continues from the persisted `seq_reserved`, so no seq is ever reused. If the stored `seq_reserved` is unreadable and `key` sets a different key, the console resets `seq_reserved` to 0, prints `seq_reserved reset for the new key`, then `ok` (ADR 0033). The tag transmits only once both `id` and `key` are set.

The `show` report contains these lines, in this order, followed by `ok`:

```
id 0x00002a
key set kcv=a1b2c3          (or: key unset)
profile wing
test off
zone 0 46.1520000 9.3300000 120     (one line per zone, index from 0)
seq_reserved 2048                  (omitted if unreadable; then "seq_reserved UNREADABLE (tag stays silent)")
fw 0.1.0
provisioned yes|no
```

`kcv` is the key check value: the first three bytes of K_enc (6.4), in hex. A host holding the key computes the same value with `beacon_core::crypto::Keys::derive`, which confirms the key without it ever being printed.

Error lines read `err <reason>`. The reasons are the strings in `fw_board::console::ParseError::as_str`, plus `err all 8 zone slots used (zone clear first)`, `err storage unavailable`, `err stored config unreadable`, `err flash write failed` and `err line too long or not UTF-8`. Grammar, error strings and report format are covered by host unit tests in `rust/fw-board/src/console.rs`.

### 10.4 Board plan (RAK4631 on RAK19007)

Every fact carries its source in `rust/fw-board/src/rak4631.rs`. Facts that need a check on real hardware are listed in `docs/procedures/00-hardware-facts.md`.

| Function | nRF52840 | Source |
| --- | --- | --- |
| SX1262 NSS / SCK / MOSI / MISO | P1.10 / P1.11 / P1.12 / P1.13 | RAK4631 datasheet; Meshtastic `variant.h` |
| SX1262 BUSY / DIO1 / NRESET | P1.14 / P1.15 / P1.06 | same |
| Antenna-switch power (`ANT_SW`) | P1.05, driven high | same (`SX126X_POWER_EN 37`) |
| RF switch | SX1262 DIO2; P1.07 left untouched | same |
| TCXO | 1.8 V on DIO3; SX1262 DC-DC on | same |
| I2C1 SDA / SCL (all sensor slots) | P0.13 / P0.14 | RAK nRF52 BSP `variant.h` |
| 3V3_S rail enable (WB_IO2) | P1.02 | RAK19007 datasheet; BSP |
| LEDs green / blue | P1.03 / P1.04, active high | BSP |
| Battery divider | AIN3 (P0.05), 3.0 V range, ×1.73 | RAK4630 battery example |

**Tag slot plan (ADR 0032, 0054, 0038).** Slot D rules out the RAK12501: its PPS would land on the buzzer's WB_IO5.

| Slot | Module | Pins used |
| --- | --- | --- |
| A | RAK12501 GNSS (Quectel L76K, UART; UART reaches slots A and D only) | UART1: nRF RX P0.15, TX P0.16 at 9600 baud. Power and RESET both on WB_IO2 = P1.02 (3V3_S), power-cycled 1 s at boot. PPS on WB_IO1 = P0.17, unconfigured |
| B | RAK15001 2 MB SPI flash for session logs; fitted, idle in v0 | WisBlock SPI only (CS P0.26, SCK P0.03, MISO P0.29, MOSI P0.30, from the RAK BSP `variant.h`; added to `rak4631.rs` when the logger lands), always-on 3V3, no IO; left unconfigured in v0 (hardware fact H9) |
| C | RAK1904 accelerometer (LIS3DH, I2C 0x18) | INT1 → WB_IO3 = P0.21 |
| D | RAK18001 buzzer (4 kHz resonant) | WB_IO5 = P0.09 (NFC1, freed by UICR) |
| J11 `AIN1` | IP67 SOS button to GND | P0.31, internal pull-up, active low |

### 10.5 Modem behaviour details (ADR 0031)

- **HELLO** is sent each time the host opens the port (DTR), not only at power-up, because USB is not up at boot. The host still sends CONFIG on HELLO (spec 8).
- **Boot config.** The modem boots with `RadioConfig::station_v0()` and receives immediately.
- **Invalid CONFIG.** A CONFIG outside the sub-band, with an unsupported SF/BW/CR, power above 22 dBm, or a sync word other than 0x12 is refused with a LOG line. Reception continues on the last good config. Every TX is rejected with reason 4 until a valid CONFIG arrives.
  - lora-phy fixes the sync word when the radio is constructed, so v0 firmware supports only the private 0x12.
- **TX queue.** Up to 4 scheduled transmissions are held at once, and they must not overlap: each needs a 10 ms guard.
  - An overlap or a full queue is rejected with reason 3 (busy).
  - `tx_at_us` in the past is rejected with reason 2 (too late).
  - `tx_at_us` more than 5 s ahead, or an empty or oversized frame, is rejected with reason 4.
  - Queued airtime counts against the 10% ledger, which rejects with reason 1.
- **Ledger.** The modem always enforces 10% per rolling hour (`beacon_core::duty`). Protocol v0 has no message for the host to lower the cap, so the host lowers its effective use by scheduling less (spec 8 gap, noted for protocol v1).
- **CRC.** Only frames with a valid LoRa CRC and header are forwarded. RSSI and SNR are packet values at 0.5 dB and 0.25 dB resolution, reported ×10.
- **Watchdog.** The hardware watchdog (5 s) is fed only while the radio task shows a heartbeat at least every 45 s. The heartbeat comes only from radio progress: a successful RX set-up, a received packet or a completed TX. A busy channel gives packets, and a quiet one restarts RX after 30 s without activity, so a working radio beats at least every 30 s, and a hung or failing SX1262 stops the heartbeat and the modem resets. After 3 consecutive failed RX set-ups the task resets and re-initialises the SX1262 first (ADR 0039 #10).

### 10.6 Tag implementation notes (ADR 0033)

- **Storage.** The last 32 KiB of internal flash (0xF8000–0x100000) holds three `sequential-storage` map items. Key 1 is the provisioned config record (versioned, CRC-16; layout in `fw_board::config`). Key 2 is `seq_reserved` (u32 + CRC-16). Key 3 is the retained state (7.8): state, SEEN level and `impact_detected` (3 bytes + CRC-16). The application area in `memory.x` stops at 0xF8000. The region never moves, including across firmware updates (ADR 0053).
- **Persist before transmit.** `Persist` and `Retain` actions are written before the next Transmit, one attempt each. A failed write of either is asked for again before every later transmission until one succeeds (6.5), and each failed `seq_reserved` write plays the low-battery beep. If the flash keeps failing, the tag keeps transmitting: in an emergency, silence is worse than a possible seq reuse after the next reboot.
  - A `seq_reserved` record that exists but fails its CRC keeps the tag silent until re-provisioned, beeping "not ready" (7.5).
  - A retained-state record that is missing or fails its CRC reads as IDLE: it can only ever resume an emergency, never block a boot.
- **Resume (ADR 0039 #1).** At boot the tag reads POWER.RESETREAS and the retained state, and applies the rules of 7.8: a VBUS wake resumes nothing, a power-on or a wake by the button resumes only ALERT and SOS, and a watchdog, lockup or soft reset also resumes STOPPED. Soft off writes IDLE first.
- **Panic.** The panic handler logs the message and resets at once (a soft reset), instead of waiting for the watchdog. The retained state is already in flash. `flip-link` puts the stack below `.bss`, so a stack overflow faults instead of corrupting statics, and the fault ends in a reset.
- **RX windows.** The radio sleeps between operations. RX windows are opened only on `OpenRx` actions, which follow TX in ALERT and SOS.
- **Watchdog.** A wedged tag resets within 10 s. The hardware watchdog times out after 5 s and is fed once a second, only while both hold:
  - the application loop iterated in the last 5 s. It runs at least once a second, and an iteration blocks only on flash writes (well under 1 s) and on space in the radio queue, which a working radio frees within one operation (at most about 1.5 s, an RX window). The queue fills only behind a stuck radio;
  - the radio task is waiting for a command, or its current operation started less than 5 s ago. An idle radio is healthy: in IDLE it waits 30 s between commands.
- **Radio recovery (ADR 0039 #2).** Every radio operation has a time limit: a TX gets twice its airtime plus 500 ms, and preparing a TX or an RX gets 500 ms (`FirmwareParams`, initial guesses). A timeout counts as an error. After 3 consecutive errors the radio task resets and re-initialises the SX1262. A failed re-initialisation leaves the task busy, so the watchdog resets the tag and the boot resumes the emergency.
- **GNSS re-configuration (ADR 0039 #8).** After 4 consecutive silent periods (`GNSS_SILENCE`, 2.5 s each), the GNSS task sends its configuration again, in case the receiver reset and lost it. Rev A keeps V_BCKP on 3V3 (21.5), so the configuration survives a receiver reset there, and this is a fallback.
- **Power.** GNSS runs continuously (7.6). The nRF52840 REG1 DC-DC is left off until the current measurement confirms the inductor that RAK's module schematic shows (`docs/procedures/00-hardware-facts.md`, H6).
- **VDD (ADR 0035).** The nRF52840 runs in high-voltage mode: the battery feeds VDDH and REG0 makes VDD. Both firmwares set UICR.REGOUT0 to 3.3 V on first boot, so VDD matches the SX1262 I/O and the sensor rail. An erased UICR gives 1.8 V.

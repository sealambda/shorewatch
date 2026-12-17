## 10. Firmware (tag and modem)

Both binaries target the RAK4631 (nRF52840 + SX1262) with Embassy, lora-phy for the radio, defmt logging, and probe-rs flashing over SWD. Every unit, lab units included, runs our bootloader `fw-boot` (10.7) in front of them: SWD writes the bootloader once and overwrites the factory UF2 bootloader (procedure 01 restores it), then an application arrives over SWD during development or as a signed image over USB. No SoftDevice and no BLE in v0. BLE is part of the product from the first unit that leaves the lab (ADR 0052).

**Board facts to verify** (from RAK documentation and the Meshtastic RAK4631 variant; cite sources in comments): SX1262 SPI pins, NSS, BUSY, DIO1, NRESET; RF switch control (DIO2) and antenna-switch power enable; TCXO voltage on DIO3; I2C pins per WisBlock slot; the switched 3V3\_S peripheral rail enable; RAK12501 interface, reset and enable pins; RAK1904 interrupt pin; RAK18001 buzzer pin; battery voltage divider ratio.

### 10.1 `fw-tag`

| Task | Responsibility |
| --- | --- |
| `gnss` | Power the receiver, configure it, decode its solutions at 1 Hz; feed `Event::Fix` / `NoFix`. One UART task for both receivers, whichever is fitted (ADR 0038): the L76K (NMEA RMC + GGA, PCAS commands) or the MAX-M10S (UBX NAV-PVT, CFG-VALSET) |
| `imu` | Configure the high-g interrupt at G\_impact (WisBlock: LIS3DH; rev B: the LSM6DSVETR's wake-up function, ADR 0139); wake on INT; feed `Event::Impact`, at most one per `impact_refractory` (1 s, initial guess): a knock that rings is one impact |
| `button` | Debounce; classify a short press, a 1–3 s hold released, and 3 s and 10 s holds; feed `Event::Button` |
| `app` | Owns `TagApp`; executes actions |
| `radio` | Transmit frames; receive continuously between transmissions, or only in RX windows below critical battery (7.6, ADR 0112); feed `Event::Rx` and `Event::TxDone` |
| `buzzer` | Play patterns |
| `led` | Status LED, and the kit's blue debug LED (10.8) |
| `battery` | SAADC battery reading every 60 s; percent via a LiPo discharge curve |
| `storage` | `seq_reserved`, config and the retained state in internal flash (`sequential-storage` crate) |
| `usb` | Provisioning console (below) and the DFU runtime interface (10.7), active only when USB is connected |

**Provisioning console** over USB CDC, line-based: `id <hex>`, `key <32 hex>`, `profile wing|kite`, `zone add <lat> <lon> <radius_m>`, `zone clear`, `test on|off`, `show`. `tools/beacon-provision` wraps it and allocates IDs from the registry (6.1). The key sits in plain internal flash in v0 (noted in section 19).

**Test mode** beacons every 2 s with `test_mode` set, for field surveys (3% duty cycle).

**On-target timing (ADR 0060, procedure 12).** The `timing` feature, off in shipped images, logs over RTT:
- at boot, the DWT cycle counter's min, max and mean over 200 runs of `frame::encode` (header, CTR and MIC);
- per frame, the latest fix → the handoff to the radio task, and the handoff → `TX_DONE`, in ms. Their sum is the position's age when the frame ends.

M6 records these numbers; no target is set for them yet. `just fw-build` lints the feature on both boards.

**Power targets** to verify in M6: average session current ≤ 46 mA with GNSS and LoRa reception continuous, so ≥ 12 h on a 1000 mAh LiPo (about 21 h). Continuous reception adds the SX1262's 4.6 mA receive current (DC-DC mode, 125 kHz; Semtech SX1261/2 datasheet, IDDRX) plus the TCXO, budgeted at 5–7 mA. It was ≤ 40 mA before the relay (ADR 0112).

**Soft off (ADR 0057).** A sealed tag has no power switch. Off means:
- the nRF52840 in System OFF;
- the 3V3 rail switched off (rev B, 21.4), with the SX1262, GNSS and sensors unpowered and their pins disconnected;
- wake on a 3 s button hold or on docking (VBUS).

Turning off is only possible while docked: a console command, or the dock software at the end of the day. A tag on the water therefore cannot be switched off by accident. The off-state current is measured in M6; the estimate is about 5–10 µA on rev B (ADR 0059).

The GNSS task resets its parser whenever the receiver has been silent past `GNSS_SILENCE`, so a parser caught mid-frame by lost bytes starts clean (ADR 0037).

**GNSS receivers (ADR 0038).** Every `fw-tag` image carries both receivers, the L76K (RAK12501 on the reference kit; a rev B variant, 21.5) and the MAX-M10S (rev B), and finds the fitted one at boot. A board's image therefore runs on every GNSS variant of that board, and no update can install the other receiver's firmware. The board owns power sequencing and pins; the receiver, behind `fw_board::gnss::Receiver`, owns the baud rate, the configuration and the decoding.
- **One baud rate.** Both power up at 9600 baud and the tag never changes it, so the UART is opened once, before the receiver is known.
- **Decoding does not depend on the receiver.** Every byte goes to both decoders (`fw_board::gnss::Fitted`), and whichever completes a message reports: NAV-PVT from UBX, RMC with GGA from NMEA. An L76K speaks only NMEA and a configured M10 only UBX; an M10 that lost its configuration speaks NMEA until it is configured again, and those sentences give fixes too.
- **Only the configuration depends on it.** The M10's first CFG-VALSET is sent first, three times at most, 1.5 s apart. An ACK or a NAK means an M10, and its second message follows. No answer means an L76K, which acknowledges nothing: it then gets its PCAS sentences. The log says `gnss receiver MAX-M10S` or `gnss receiver L76K`. So an L76K is configured about 4.5 s later than an M10, and reports fixes meanwhile with its default sentences.
- **The receiver is asked again** with the same sequence, from the M10's message, in two cases:
  - it stays silent (`gnss_reconfigure_after_silences`);
  - 3 s or more after its configuration, it sends an NMEA sentence the configuration switches off (any but RMC, GGA and TXT). Either an M10 reset and lost its configuration (ADR 0039 #8), or an M10 missed the first question and was taken for an L76K, or an L76K did not take its PCAS sentences. Those sentences give fixes, so no silence would ask again. A receiver that was an M10 is asked every time; one taken for an L76K is asked once, and once more after each silence, because an L76K that takes no configuration would be asked for ever.
- **What a missed M10 costs.** One that misses the second question too keeps its default sentences until it falls silent or the tag restarts: it gives fixes, with the accuracy modelled from HDOP and its default constellations.
- The M10's first message holds no `$` byte (a host test checks it), so an L76K that receives it cannot take it for the start of a sentence. Whether an L76K ignores it altogether is checked on the bench (procedure 04).
- **L76K.** 9600 baud. Configured each boot with `$PCAS04,3` (GPS + BeiDou) and `$PCAS03` (RMC and GGA only), 250 ms apart. PCAS has no ACK, so any other sentence still arriving 3 s later has the receiver asked again (above), and after that logs `gnss config not applied`. NMEA carries no accuracy: h_acc and speed_acc are HDOP × `params::NmeaAccuracy` (initial guesses), with HDOP from the GGA of the same or the previous epoch; without one, the accuracy is unknown (`u32::MAX`) and the speed sample is ignored (7.4). RMC status `A`/`D` with mode `A`/`D` is a fix; status `V` or mode `E` (dead reckoning) is NoFix.
- **MAX-M10S.** 9600 baud, the module's power-up rate (data sheet Table 20; the M10 firmware's own default of 38400 does not apply to this module), CFG-VALSET and NAV-PVT (21.7). NAV-PVT at 1 Hz is 100 bytes a second, about a tenth of the line.

**Rev B board** (section 21, ADR 0036). Build with `--no-default-features --features board-rev-b`. The pins are in `fw_board::tag_rev_b`, generated from the netlist. Section 21.7 lists the firmware changes from the WisBlock build.

The console gains `off`: soft off, rev B only, and only reachable while docked because the console runs over USB. Boot logs a self-test line per part and `selftest pass` (procedure 07).

### 10.2 `fw-modem`

USB CDC with the protocol from section 8; continuous RX; scheduled TX against the modem clock; duty-cycle ledger from `core::duty`; status LED for RX/TX; watchdog. It does not decode application frames.

**Rev B in the modem role (ADR 0121).** A `board-rev-b` build of `fw-modem` (image target 4) runs on a rev B board, or on a tag converted by a USB update: the rev B bootloader accepts both roles. It switches on the 3V3 rail and keeps the GNSS and sensors off. At its first boot it erases the tag's config record (ID, key, profile, zones) and retained state, so no modem holds the community key, and it keeps `seq_reserved`, so a board returned to the tag role continues its sequence. Tag and modem images share one version (`fw_board::FW_VERSION`) and are released together, so a role switch never trips the downgrade check. No cell is fitted in the modem role: the charger's power path runs the board from USB, and ride-through belongs on the host's supply.

### 10.3 Provisioning console grammar (normative)

The tag exposes a USB CDC-ACM serial port (VID:PID 1209:0001, product "beacon rider tag") whenever USB is connected. The host sends lines terminated by CR, LF or CRLF, of at most 96 bytes. Words are separated by spaces, and leading or trailing whitespace is ignored. Every command produces zero or more info lines followed by exactly one final line that starts with `ok` or `err `. All output lines end with CRLF. A console session starts each time the host opens the port (DTR rises) and ends when it closes it (DTR falls); either edge discards a partly received line, and output still queued when the port closes is dropped. 100 ms after the port opens the tag prints one banner line, `beacon tag console. Type help.`, unless the host has already sent something. The delay lets the host program put its tty in raw mode first, so the banner is not echoed back as input. A host that never asserts DTR still gets answers, but no banner (ADR 0126).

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

**M9 additions (ADRs 0115, 0116).** `profile` takes every profile name of 24.3, and refuses one whose `requires` the tag cannot meet (ADR 0119). `level` records the upright gravity vector `g0` for the capsize detector, with the boat level, and `profile dinghy` is refused until it has run; `show` prints it, and a `caps` line with the capabilities the boot self-test found (`accel imu pressure haptic ble`, ADR 0119). Both extend this grammar and the config record, whose version is bumped then.

### 10.4 Board plan (RAK4631 on RAK19007)

Every fact carries its source in `rust/fw-board/src/rak4631.rs`. Facts that need a check on real hardware are listed in `docs/procedures/00-hardware-facts.md`.

| Function | nRF52840 | Source |
| --- | --- | --- |
| SX1262 NSS / SCK / MOSI / MISO | P1.10 / P1.11 / P1.12 / P1.13 | RAK4631 datasheet; Meshtastic `variant.h` |
| SX1262 BUSY / DIO1 / NRESET | P1.14 / P1.15 / P1.06 | same |
| Antenna-switch power (`ANT_SW`) | P1.05, driven high | same (`SX126X_POWER_EN 37`) |
| RF switch | SX1262 DIO2; P1.07 left untouched | same |
| TCXO | 1.8 V on DIO3; SX1262 DC-DC on | same |
| RX gain | Boosted on the modem; on the tag from `FirmwareParams::rx_boost` (true, initial guess: about 3 dB of downlink, its current measured in procedure 06; ADR 0122) | Semtech SX1261/2 datasheet |
| I2C1 SDA / SCL (all sensor slots) | P0.13 / P0.14 | RAK nRF52 BSP `variant.h` |
| 3V3_S rail enable (WB_IO2) | P1.02 | RAK19007 datasheet; BSP |
| LEDs green / blue | P1.03 / P1.04, active high; the tag's status and debug LEDs (10.8), the modem's RX and TX (10.2) | BSP |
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

- **Storage.** The last 32 KiB of internal flash (0xF8000–0x100000) holds three `sequential-storage` map items. Key 1 is the provisioned config record (versioned, CRC-16; layout in `fw_board::config`). Key 2 is `seq_reserved` (u32 + CRC-16). Key 3 is the retained state (7.8): the on-air `state` byte with its alert reason (ADR 0114), SEEN level and `impact_detected` (3 bytes + CRC-16). A record from before the reason reads as reason 0. No application or bootloader region reaches it (10.7). The region never moves, including across firmware updates (ADR 0053).
- **Persist before transmit.** `Persist` and `Retain` actions are written before the next Transmit, one attempt each. A failed write of either is asked for again before every later transmission until one succeeds (6.5), and each failed `seq_reserved` write plays the low-battery beep. If the flash keeps failing, the tag keeps transmitting: in an emergency, silence is worse than a possible seq reuse after the next reboot.
  - A `seq_reserved` record that exists but fails its CRC keeps the tag silent until re-provisioned, beeping "not ready" (7.5).
  - A retained-state record that is missing or fails its CRC reads as IDLE: it can only ever resume an emergency, never block a boot.
- **Resume (ADR 0039 #1).** At boot the tag reads POWER.RESETREAS and the retained state, and applies the rules of 7.8: a VBUS wake resumes nothing, a power-on or a wake by the button resumes only ALERT and SOS, and a watchdog, lockup or soft reset also resumes STOPPED. A trial boot after an update (10.7) resumes nothing, like a VBUS wake. Soft off writes IDLE first.
- **Panic.** The panic handler logs the message and resets at once (a soft reset), instead of waiting for the watchdog. The retained state is already in flash. `flip-link` puts the stack below `.bss`, so a stack overflow faults instead of corrupting statics, and the fault ends in a reset.
- **Reception (ADR 0112).** The radio receives continuously and leaves RX only to transmit. It re-issues RX at least every 30 s without a packet, as the modem does (10.5), so a quiet channel still shows radio progress. Below `critical_battery_pct` it sleeps between operations and opens RX only on `OpenRx` actions, which follow TX in ALERT and SOS.
- **Watchdog.** A wedged tag resets within 10 s. The hardware watchdog times out after 5 s and is fed once a second, only while both hold:
  - the application loop iterated in the last 5 s. It runs at least once a second, and an iteration blocks only on flash writes (well under 1 s) and on space in the radio queue, which a working radio frees within one operation (at most about 1.5 s, an RX window). The queue fills only behind a stuck radio;
  - the radio task is waiting for a command, or its current operation started less than 5 s ago, or that operation is continuous reception started less than 35 s ago (the 30 s restart plus a margin, ADR 0112). A receiving radio that stops restarting therefore fails within 35 s, and the tag resets within 40 s. A sleeping radio below critical battery is healthy too: in IDLE it waits 30 s between commands.

  The watchdog does not cover the I²C sensors (ADR 0034). No beaconing path uses the bus, an I²C transaction cannot be cancelled (embassy-nrf's `Twim` has no drop guard, so a timeout would leave EasyDMA writing into a freed buffer), and a sensor that holds SCL low survives the reset, so the boot's configuration would hang again and the tag would reboot in a loop. A hung transaction costs impact detection only: the watchdog task logs `accelerometer stalled` once per stall and keeps feeding, and the tag reports a sensor fault. The GNSS task needs no heartbeat either: every wait in its loop has a time limit, and its writes do not depend on the receiver.
- **Sensor fault (ADR 0129).** While the accelerometer does not answer when configured (or reports the wrong WHO_AM_I), its `INT1_SRC` reads keep failing until it is reconfigured, or a transaction stalls as above, the tag sets `sensor_fault` (6.2) and the status LED shows the fault pattern (10.8). It keeps beaconing and accepts SOS as before. The flag clears when the accelerometer is configured again. The GNSS receiver counts too: once it has stayed silent through `gnss_reconfigure_after_silences` silent periods, when the configuration is sent again, the tag sets `sensor_fault` until the next solution. A receiver that answers without a fix sets nothing: a fix can be missing for good reasons, and the station's `no_fix` rule catches it (14.2). Unverified on hardware until procedure 05 step 9 runs.
- **Radio recovery (ADR 0039 #2).** Every radio operation has a time limit: a TX gets twice its airtime plus 500 ms, and preparing a TX or an RX gets 500 ms (`FirmwareParams`, initial guesses). A timeout counts as an error. After 3 consecutive errors the radio task resets and re-initialises the SX1262. A failed re-initialisation leaves the task busy, so the watchdog resets the tag and the boot resumes the emergency.
- **GNSS re-configuration (ADR 0039 #8).** After 4 consecutive silent periods (`GNSS_SILENCE`, 2.5 s each), the GNSS task sends its configuration again, in case the receiver reset and lost it. Rev B keeps V_BCKP on 3V3 (21.5), so the configuration survives a receiver reset there, and this is a fallback.
- **Power.** GNSS runs continuously (7.6). The nRF52840 REG1 DC-DC is left off until the current measurement confirms the inductor that RAK's module schematic shows (`docs/procedures/00-hardware-facts.md`, H6).
- **VDD (ADR 0035).** The nRF52840 runs in high-voltage mode: the battery feeds VDDH and REG0 makes VDD. The bootloader sets UICR.REGOUT0 to 3.3 V on first boot (10.7), and both firmwares ask for the same value, so VDD matches the SX1262 I/O and the sensor rail. An erased UICR gives 1.8 V.

### 10.7 Bootloader and field updates (ADR 0053, 0102)

`fw-boot` runs before both firmwares. It is built per target (the tag on the reference kit, the tag on rev B, the modem) and flashed once over SWD (procedure 11). It is never updated in the field, so the layout, the image format and the hand-off below are frozen once units leave the lab.

**Flash layout** (nRF52840, 4 KiB pages). The constants are `beacon_core::fwimage::layout`; each `build.rs` generates its `memory.x` from them.

| Region | Range | Size | Written by |
| --- | --- | --- | --- |
| BOOT | 0x00000–0x15000 | 84 KiB | SWD only |
| STATE | 0x15000–0x16000 | 4 KiB | the bootloader (embassy-boot's swap state) |
| ACTIVE | 0x16000–0x86000 | 448 KiB | the bootloader (swap and revert) |
| DFU | 0x86000–0xF7000 | 452 KiB | the bootloader (download, swap and revert) |
| CONFIRM | 0xF7000–0xF8000 | 4 KiB | the application (the confirm token); erased by the bootloader |
| STORAGE | 0xF8000–0x100000 | 32 KiB | the tag (10.6); never moves |

Before it jumps to the application, the bootloader blocks writes to 0x00000–0x86000 (BOOT, STATE and ACTIVE) with the ACL peripheral until the next reset. An application can write only DFU, CONFIRM and STORAGE, so no application can install an image or change the bootloader.

**Signed image, format 1** (frozen bytes; vectors in `spec/test-vectors/fwimage-v1.json`).
- The image is the application's flash from the ACTIVE origin (`objcopy -O binary`).
- **Image info**, 16 bytes at image offset 0x100, right after the 64-entry vector table. All integers little-endian:
  - `RBIM` (4 bytes);
  - format: 1;
  - target: 1 = tag on the reference kit, 2 = tag on rev B, 3 = modem on the reference kit, 4 = modem on rev B (ADR 0121);
  - 2 reserved bytes, zero;
  - firmware version, u32, `0x00MMmmpp` (`fw_board::FW_VERSION`);
  - 4 reserved bytes, zero.
- **Signed file** = image ‖ trailer. The trailer is 76 bytes:
  - `RBSG` (4 bytes);
  - format: 1;
  - 3 reserved bytes, zero;
  - `image_len`, u32: the image's length, so the file is `image_len` + 76 bytes;
  - the Ed25519 signature (64 bytes) over the SHA-512 digest of file bytes 0 … `image_len` + 12, the image and the trailer header. This is embassy-boot's scheme (digest, then the signature right after the signed bytes), so its bootloader-side check can replace ours later (ADR 0102).
- **Checks**, in this order, each with its own error:
  1. the file is at least 0x110 + 76 bytes and at most the ACTIVE size;
  2. the trailer header: magic, format, reserved bytes, and `image_len` = file length − 76;
  3. the image info: magic, format, reserved bytes;
  4. the target is one this bootloader accepts: its own, or for the rev B bootloader either role on rev B, 2 or 4 (ADR 0121);
  5. the version is not lower than the installed image's (equal reinstalls);
  6. the vector table: the initial stack pointer lies in RAM (0x2000_0000 < SP ≤ 0x2004_0000), and the reset vector is a Thumb address inside the image;
  7. the signature verifies (`verify_strict`) under one of the trusted keys.
- The signer, `beacon-fwsign`, reads the target and the version from the image, never from flags, and runs checks 1–6 before it signs.

**Boot sequence.**
1. Read POWER.RESETREAS without clearing it: the application reads and clears it (10.6). Read GPREGRET, then clear it.
2. UICR (ADR 0102). The bootloader writes every UICR word the firmwares' `init` writes, with the same values: REGOUT0 = 3.3 V (ADR 0035), PSELRESET = P0.18, and for the tag on the reference kit NFCPINS = GPIO. Otherwise `init` would reset a trial image before it can confirm, and the reset would roll it back. It also owns debug access:
   - the dev bootloader keeps SWD open: UICR.APPROTECT = HwDisabled, and on build code F or later APPROTECT.DISABLE = SwDisabled on every boot;
   - the `debug-lock` bootloader writes UICR.APPROTECT = Enabled and never unlocks;
   - both firmwares leave APPROTECT alone (`Debug::NotConfigured`).

   After any UICR write the bootloader resets once.
3. Start the watchdog with the firmwares' configuration (`fw_board::rak4631::WDT_*`): 5 s, paused while a debugger halts the core, running in sleep, one reload register. If it already runs with another configuration, wait for it to reset the chip.
4. Apply a confirmation. If STATE says a swap happened and CONFIRM holds `RBOK` followed by the installed image's version, mark STATE booted. Erase a CONFIRM page that holds anything else.
5. Decide whether DFU mode is requested (below). The tag's button gesture is read here, before any swap.
6. Swap or revert (embassy-boot `prepare_boot`). A swap installs a downloaded image on trial; a trial image that did not confirm is reverted. Both survive a power loss and resume, and both copy every ACTIVE page, whatever the image size, so they take seconds (measured in procedure 11).
7. Enter DFU mode if it was requested, VBUS is present and no trial is pending. Enter it also when ACTIVE has no valid vector table and VBUS is present. With no valid image and no VBUS, go to System OFF; plugging in USB wakes the chip. Right after a reset, POWER.USBREGSTATUS can read VBUS absent with USB plugged in, so here and for the gesture in step 5, VBUS counts as absent only after `BootParams::vbus_settle` (100 ms, initial guess; on a RAK4631 VBUS showed 1 ms after the reset, 2026-10-18) without it. Without that wait, a board with no valid image went to System OFF at every reset while plugged in, and no rising VBUS edge came to wake it.
8. Hand off in GPREGRET: 0xB5 for a trial (just installed, not confirmed), 0xB6 for a rollback (the trial was reverted), 0 otherwise. Block writes (ACL), then jump to ACTIVE (VTOR, stack pointer, reset vector). On this path the bootloader starts no clock and enables no interrupt.

**Confirmation.** A trial image confirms itself by writing the token `RBOK` ‖ version (u32) to CONFIRM, once:
- the tag's application loop has iterated and its SX1262 has initialised, or the modem's radio has beaten (10.5); and
- if VBUS was present at boot, a USB host has configured the device. This proves the next update can arrive.

The bootloader turns the token into a confirmed state at the next boot (step 4). Until then the trial runs normally, and any reset reverts to the previous image. A trial refuses DFU detach. A trial boot resumes nothing from the retained state, as a VBUS wake does (10.6): updates happen on the dock.

**DFU mode** (USB DFU 1.1).
- The device has the firmwares' VID:PID (ADR 0031), one DFU interface, `wTransferSize` 4096, download only, and will-detach.
- Blocks are written to DFU, up to the ACTIVE size.
- After the last block the bootloader checks the file (above) against the installed version. On success it erases CONFIRM, marks STATE for a swap and resets.
- Errors: `errTARGET` for a wrong target, `errFILE` for any other failed check, `errADDRESS` for a file larger than ACTIVE, `errWRITE` for a flash error.
- DFU mode ends with a reset when VBUS goes, or after `BootParams::dfu_idle_timeout` (120 s, initial guess) without a DFU request. A download that stops part-way leaves ACTIVE untouched.

**Entering DFU mode.**
- **Application request.** Both firmwares expose a DFU runtime interface next to their CDC port. On DFU_DETACH (`dfu-util -e`, or `dfu-util -D` on its own) they set GPREGRET 0xB7 and reset. A trial refuses.
- **Tag, without the application.** Hold SOS while plugging in USB (a power-on, or a wake from soft off by VBUS), for `BootParams::recovery_hold` (5 s, initial guess). A button wake (ADR 0057) never enters DFU mode.
- **Rev B in either role.** The tag's SOS-hold gesture where the button is wired, the application's DFU detach, or no valid image; a rev B modem needs no double tap (ADR 0121).
- **Modem, without the application.** Press RESET twice within `BootParams::double_tap_window` (500 ms, initial guess). The bootloader marks the first press in a RAM word that only it uses.
- **No valid image** in ACTIVE, with VBUS present. A factory unit gets the bootloader over SWD and its application over USB.

**Keys.** The bootloader trusts the Ed25519 public keys listed, one per line in hex, in the file that `BEACON_FW_KEYS` names at build time; the default is `rust/fw-boot/keys/dev.pub`. The committed dev key signs lab images, and its private half is public. A `debug-lock` build fails without `BEACON_FW_KEYS`, or when the file lists the dev key.

### 10.8 Tag status LED (ADR 0127)

Rev B has one status LED (21.4); the reference kit has two, green and blue (10.4). The status LED answers two questions at the dock: is this tag transmitting, and may it go out? It is not a locating aid: an indicator LED behind a translucent shell is not visible from a boat at any useful distance, and the rider cannot see an LED on their own helmet or shoulder. What the rider needs to know comes from the buzzer (7.5).

**Status LED** (rev B's LED; the kit's green LED). Highest priority first:

| Pattern | Meaning |
| --- | --- |
| `led_fault_flashes` (3) flashes every `led_fault_period` (2 s); frames show nothing | The tag cannot do its job: not provisioned, storage unreadable (7.5, 10.6), GNSS silent (10.1), the radio failed (it resets within seconds), or a sensor fault (10.6, ADR 0129) |
| Rev B only: on while CHG says charging; frames show nothing | Charging on the dock. The kit's charger state is not on a GPIO |
| 1 flash after each transmitted frame | Running, and the frame carried `fix_valid` (6.2) |
| 2 flashes after each transmitted frame | Running, no fix |

- The flashes follow `TX_DONE`, so they show frames leaving, not only a powered tag. A relayed frame (6.7) flashes too; the fix it reports is the tag's own.
- A flash is `led_flash` (30 ms) on, then `led_gap` (200 ms) off. All four timings are `FirmwareParams` fields (initial guesses). At about 2 mA, a flash per 30 s frame averages under 5 µA, against the 46 mA session budget (10.1).

**Debug.** On the kit, the blue LED is on while the SX1262 transmits and gives one `led_flash` for each CRC-valid packet heard (SHORE, SEEN, other tags), as the modem's LEDs do (10.2). With both boards on a desk, each frame can be seen leaving one and reaching the other. Rev B has no second LED: in test mode (10.1) its status LED adds one flash for each packet heard, unless a fault or charging holds it.

The LED is not driven before the application starts, nor in soft off.

### 10.9 Tag boards (ADR 0144)

`fw-tag` runs on several boards. Two tags can differ in three ways, and each has its own mechanism:

| What differs | Mechanism |
| --- | --- |
| The PCB: pins, polarities, power sequencing, which parts exist | One module per board, `fw-tag/src/board/<name>.rs`, selected at build time by a `board-*` feature. One image and one bootloader target (10.7) per board |
| The parts fitted on one PCB (a BOM variant) | Found at boot, never a second image (ADR 0119): the GNSS receiver (10.1, ADR 0038) |
| The microcontroller | One only: the nRF52840, through `embassy-nrf`. There is no HAL of our own. A second MCU would first move the drivers onto `embedded-hal-async` and `embedded-io-async` |

**What a board module holds.** `board.rs` is the only file that names a board feature (`just fw-build` checks it); the tasks use what the selected module exports:

- `init`, which takes every peripheral, powers the board up in its own order and returns a `Board`: the button, the radio, the I2C bus, the impact interrupt, the battery ADC, the buzzer, the GNSS UART and its supply, the LEDs, and the bootloader's watchdog, which it feeds through its own waits. It also spawns the tasks only that board has (rev B: the 3V3 rail, the charger status, the self-test);
- `gnss_power_on` and `soft_off`, which answers whether the board has a soft off;
- the facts the tasks need: `NAME`, `TARGET`, `USB_MAX_POWER_MA`, `LED_ACTIVE_LOW`, `DEBUG_LED`, `BUZZER_FREQ_HZ`, `IMU_I2C_ADDR`, the impact sensor's register plan `accel`, `battery_mv`, and `Irqs`.

A part a board lacks is an `Option` in `Board` or a `false` among its facts, so a new board that forgets one does not compile.

**Pins.** A board we design names its pins by net: `just hw-pins` generates `tag_rev_b_pin!(p, EN_3V3)` from the netlist with the pin map, so the firmware holds no pin number of its own for that board. The reference kit's pins are typed in its module, each with its source in `fw_board::rak4631` (10.4). The SX1262 wiring inside the RAK4630 module is shared by every board built on it.

**Adding a board** follows procedure 17: the facts and their sources, the image target and the bootloader (10.7), the module, the `just` recipes, then a bring-up on the bench.

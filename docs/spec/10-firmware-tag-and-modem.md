## 10. Firmware (tag and modem)

Both binaries target the RAK4631 (nRF52840 + SX1262) with Embassy, lora-phy for the radio, defmt logging, and probe-rs flashing over SWD. The factory UF2 bootloader is overwritten; document how to restore it. No SoftDevice and no BLE in v0.

**Board facts to verify** (from RAK documentation and the Meshtastic RAK4631 variant; cite sources in comments): SX1262 SPI pins, NSS, BUSY, DIO1, NRESET; RF switch control (DIO2) and antenna-switch power enable; TCXO voltage on DIO3; I2C pins per WisBlock slot; the switched 3V3\_S peripheral rail enable; RAK12500 interface, reset and enable pins; RAK1904 interrupt pin; RAK18001 buzzer pin; battery voltage divider ratio.

### 10.1 `fw-tag`

| Task | Responsibility |
| --- | --- |
| `gnss` | Configure ZOE-M8Q for UBX NAV-PVT at 1 Hz; feed `Event::Fix` / `NoFix` |
| `imu` | Configure LIS3DH high-g interrupt at G\_impact; wake on INT; feed `Event::Impact` |
| `button` | Debounce; classify short, 3 s and 10 s holds; feed `Event::Button` |
| `app` | Owns `TagApp`; executes actions |
| `radio` | Transmit frames; open RX windows; feed `Event::Rx` and `Event::TxDone` |
| `buzzer` | Play patterns |
| `battery` | SAADC battery reading every 60 s; percent via a LiPo discharge curve |
| `storage` | `seq_reserved` and config in internal flash (`sequential-storage` crate) |
| `usb` | Provisioning console (below), active only when USB is connected |

**Provisioning console** over USB CDC, line-based: `id <hex>`, `key <32 hex>`, `profile wing|kite`, `zone add <lat> <lon> <radius_m>`, `zone clear`, `test on|off`, `show`. `tools/beacon-provision` wraps it and reads IDs from the deployment registry. The key sits in plain internal flash in v0 (noted in section 19).

**Test mode** beacons every 2 s with `test_mode` set, for field surveys (3% duty cycle).

**Power targets** to verify in M6: average session current ≤ 40 mA with GNSS continuous, so ≥ 12 h on a 1000 mAh LiPo. A hard power switch handles off.

### 10.2 `fw-modem`

USB CDC with the protocol from section 8; continuous RX; scheduled TX against the modem clock; duty-cycle ledger from `core::duty`; status LED for RX/TX; watchdog. It does not decode application frames.

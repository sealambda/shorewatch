# 06 — Current measurement (session target ≤ 40 mA average)

Spec 10.1: with GNSS running continuously, the average session current should be ≤ 40 mA, so a 1000 mAh LiPo lasts ≥ 12 h.

## Setup

- Put a Nordic PPK2 in ammeter mode (preferred), or a USB power meter, in series with the LiPo.
  - The USB power meter only works if you power the tag over USB, and USB keeps the USB peripheral active, which inflates the reading. Prefer the battery and the PPK2.
- Disconnect the debug probe during measurements; RTT keeps the CPU awake.
- Provision the tag (02) and place it outdoors with a GNSS fix (04).

## Steps

Record the average current over each window:

| # | Condition | Window | Expected TX rate |
| --- | --- | --- | --- |
| 1 | IDLE, fix acquired, no motion | 5 min | 1 frame / 30 s |
| 2 | RIDING (walk is not enough; carry it on a bike or in a car above 3 m/s) | 5 min | 1 frame / 15 s |
| 3 | SOS, with the modem bench tool answering `--auto-seen 1` | 2 min | 1 frame / 5 s plus RX windows |
| 4 | Test mode on | 2 min | 1 frame / 2 s |
| 5 | GNSS searching indoors, no fix | 2 min | — |

Also capture the peak current during one TX (expect roughly 110–120 mA at 22 dBm for ~62 ms) and the sleep floor between frames.

**Boosted RX gain (ADR 0122).** The tag receives with the SX1262's boosted gain (`FirmwareParams::rx_boost`, true). In case 3, zoom the PPK2 on one RX window after an SOS frame (about 1.3 s, starting 200 ms after the TX peak) and record the plateau current there, not the window average. Then set `rx_boost: false` in `rust/core/src/params.rs` (`FirmwareParams::v0`), rebuild and flash `fw-tag`, and record the same plateau again. Flash the default build back afterwards. Keep boosted gain unless it costs more than about 1 mA.

**Rev B's impact sensor (ADR 0139).** The LSM6DSVETR's accelerometer runs in normal mode at 120 Hz whenever the tag is on; DS13476 gives 100 µA typical for normal mode (`LA_IddNM`, Table 4) against about 10 µA for the LIS3DH it replaced. On rev B, report the difference in case 1 with the impact interrupt configured and with the IMU powered down (`CTRL1` = 0). If it is far above 100 µA, low-power mode 1 (`OP_MODE_XL` 100) is the next setting to try, followed by procedure 07's tap check again.

**Hardware fact H9 (RAK15001 in slot B).** Repeat case 1 with the RAK15001 removed from slot B, then compare it with the fitted reading. v0 firmware never drives the flash, so the two should match within measurement noise.

## Paste back

- The table of averages.
- The TX peak and the floor.
- Case 1 with and without the RAK15001 (H9).
- The RX-window plateau with boosted gain on and off.
- PPK2 screenshots or exported CSVs.

If case 2 is above 40 mA, also note whether the GNSS was in continuous mode (it is, in v0). Power-save modes come after this measurement (spec 7.6).

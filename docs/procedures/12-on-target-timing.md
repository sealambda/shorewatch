# 12 — On-target timing

Times two firmware paths on the nRF52840, because host benchmarks do not transfer to the Cortex-M4 (ADR 0060, spec 10.1):

- frame encode plus MIC, with the DWT cycle counter;
- the latest fix → radio handoff → `TX_DONE`, per frame.

This procedure only records the numbers. The spec sets no targets for them yet.

Run it on the reference kit (H2 assembly), and again on rev B once procedure 07 has passed. It needs the bootloader (procedure 11, `just fw-flash-boot`), the provisioned tag from 02, and the modem bench tool from 03 listening.

## Steps

1. Flash the timing build with the RTT log attached, outdoors as in procedure 04:
   ```sh
   cd rust/fw-tag && cargo run --release --features timing
   ```
   For rev B, use `cargo run --release --no-default-features --features board-rev-b,gnss-m10,timing` instead.
2. Within the first second after the `start reason` line, the log must show one line:
   ```
   timing encode+mic: 200 runs, min … max … mean … cycles, mean … us at 64 MHz
   ```
   - `timing: core peripherals already taken` means the build is wrong. Paste it and stop.
3. Leave the tag IDLE with a fix for 3 minutes, so 6 frames go out at 30 s. Each frame logs two lines:
   ```
   timing fix->handoff … ms
   timing handoff->tx_done … ms
   ```
   - `fix->handoff` is how old the latest fix is when the app hands the frame to the radio. Fixes arrive at 1 Hz, so expect 0–1000 ms. More than about 1100 ms means fixes are late or missing.
   - `handoff->tx_done` is the time through the radio task, plus SX1262 set-up, plus airtime. Expect roughly 62 ms of airtime at SF7 plus a few ms.
   - The position age the station sees at reception is the sum of the two.
4. Hold the button 3 s for SOS, and let the bench tool answer `--auto-seen 2` for 1 minute (procedure 03 step 4). This repeats step 3's lines at 5 s, with RX windows in between. Then cancel the SOS.

## Paste back

- The `timing encode+mic` line, on each board.
- Every `timing` line from steps 3 and 4.
- The board, and the `fw-tag …` version line from the start of the log.

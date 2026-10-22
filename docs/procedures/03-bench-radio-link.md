# 03 — Bench radio link: tag → modem → host, and SEEN back

Checks the full v0 radio path on the desk:

- frame format and crypto on real hardware;
- the modem's RX forwarding with RSSI and SNR, and its CRC filtering;
- scheduled TX at `rx_done` + 400 ms;
- the tag's RX window and SEEN handling (spec 7.6, 8).

## Setup

- Modem: flashed (procedure 01), antenna fitted, USB to the laptop.
- Tag: provisioned with the bench key (procedure 02), antenna fitted, about 2 m from the modem.
- **Never transmit without an antenna.** At 22 dBm this can damage the SX1262.
- ERP check (spec 5): ERP = 22 dBm + antenna gain − cable loss − 2.15 dB = ____ dBm. It must be ≤ 27 dBm.

## Steps

1. Modem status:
   ```sh
   uv run docs/procedures/tools/modem_bench.py status --port /dev/tty.usbmodemMODEM
   ```
   Expect `HELLO`, then `PONG`, then `STATUS` with `freq 869525000`, `sf 7`, `sync 0x12`.
2. Listen for 3 minutes with the tag indoors (no GNSS fix, state IDLE):
   ```sh
   uv run docs/procedures/tools/modem_bench.py listen --port /dev/tty.usbmodemMODEM \
       --key 000102030405060708090a0b0c0d0e0f --seconds 180 --csv bench-idle.csv
   ```
   Expect a `BEACON` from `src 66` (0x42) about every 30 s ± 10%:
   - `state IDLE`, `fix_age 255`, `lat 0`;
   - seq increasing by 1 each frame;
   - RSSI somewhere around −30 to −70 dBm at 2 m, SNR positive.
3. Switch the tag to test mode on its console (`test on`) and listen for 5 minutes. Frames now arrive every 2 s with `test_mode` in the flags. The modem must not reset meanwhile: no second `HELLO` in the tool and no new boot banner in the modem's RTT log. Its watchdog heartbeat comes from received packets while traffic is steady (ADR 0039 #10). Then set `test off`.
4. **SOS round trip with SEEN level 2:**
   ```sh
   uv run docs/procedures/tools/modem_bench.py listen --port /dev/tty.usbmodemMODEM \
       --key 000102030405060708090a0b0c0d0e0f --auto-seen 2 --seconds 60
   ```
   Hold the tag's button for 3 s.
   - Expect the long SOS beep and an immediate `SOS` frame, then SOS frames every ~5 s.
   - After the first one, the tool prints `-> SEEN level 2 scheduled`, then `TX_DONE` with `airtime_us 51456`.
   - The tag plays 4 short beeps once. Its next frames carry `seen` and `responder_coming` in the flags.
   - Hold the button 10 s (starting while in SOS) to cancel: one chirp, and a `BEACON` frame follows at once.
5. **Wrong key is ignored.** Run step 2 with `--key 00000000000000000000000000000000` for 60 s. Every RX must print `bad MIC (wrong key or corrupt)`, and nothing crashes.
6. **Modem rejects bad TX timing.** In the step 4 output, any `TX_REJECTED` must name a reason. Then disconnect the tool and reconnect: `HELLO` must appear again.
7. **Cancelled reception (ADR 0034).** Every TX command from the host interrupts the modem's `rx()` mid-flow, and lora-phy warns that this can lose the frame just read or wedge the radio. A TX already too late is rejected without transmitting, so it tests the interruption alone. Put the tag in test mode (`test on`), with the tag and modem 2 m apart, then:
   - **Baseline:** 5 minutes without interruptions:
     ```sh
     uv run docs/procedures/tools/modem_bench.py listen --port /dev/tty.usbmodemMODEM --seconds 300
     ```
   - **Interrupted:** 5 minutes with a late TX every 20 ms, about 50 interruptions a second:
     ```sh
     uv run docs/procedures/tools/modem_bench.py listen --port /dev/tty.usbmodemMODEM --seconds 300 --cancel-every 20
     ```
   - Each run ends with `src 66: N frames, seq a..b, M missing`. The interrupted run must miss no more than about 1 frame in 100 beyond the baseline (initial guess: at 50 interruptions a second, a processing window of about 1 ms would be hit by about 5% of frames). It must also show no second `HELLO` (the modem did not reset), and frames must keep arriving to the end (the radio did not wedge).
   - Then set `test off`. Either failure is the cue for the cancel-safe restructure in ADR 0034.

## Paste back

- The terminal output of steps 1, 4 and 5 (step 2 and 3 output can be summarised).
- `bench-idle.csv`.
- The ERP figure.
- Whether the tag beeped 4 times exactly once in step 4.
- The two summary lines of step 7 and the `late TX rejected` count.

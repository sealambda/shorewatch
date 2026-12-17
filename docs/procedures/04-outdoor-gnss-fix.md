# 04 — Outdoor GNSS fix

Checks the RAK12501 (Quectel L76K) on the reference kit (ADR 0038): its power-up, that the firmware finds it (spec 10.1), its UART configuration (RMC and GGA only, GPS + BeiDou), time to first fix, the h_acc and speed_acc the firmware derives from HDOP, and the fix fields carried on air (6.2, 7.4). Assemble the kit per H2: RAK12501 in slot A with its antenna, RAK1904 in slot C.

## Steps

1. Run the tag from the laptop with the RTT log attached (`cd rust/fw-tag && cargo run --release`) **outdoors**, with clear sky and the antenna up. The battery should be connected.
2. About 2 s after boot (the 3V3_S power cycle) the log must show the first line, and the rest about 4.5 s later:
   ```
   gnss at 9600 baud
   gnss: no answer to UBX
   gnss cfg constellations sent
   gnss cfg RMC and GGA only sent
   gnss receiver L76K
   gnss receiving
   ```
   - **The receiver is found here [HW].** The firmware first sends the MAX-M10S's configuration message three times, 1.5 s apart. The L76K must ignore it: `no answer to UBX`, then `gnss receiver L76K`. `gnss receiver MAX-M10S` on the kit means something answered UBX: stop and paste the log.
   - `gnss receiving` means RMC sentences decode, with or without a fix. `gnss silent` instead means nothing decodes: the module is unpowered, held in reset (H4), or its TX does not reach P0.15. Paste the log.
   - The L76K acknowledges nothing, so the configuration is checked from its output. Sentences it should have switched off (GSV, GSA, VTG, GLL, ZDA) first log `gnss: GSV still arriving: asking the receiver again`, and the lines from `no answer to UBX` to `gnss receiver L76K` repeat once. Paste that too. A `gnss config not applied: GSV still arriving` line in the first 30 s means the L76K did not take its PCAS sentences either time: the nRF TX → module RXD direction is broken (H5), or the M10's message upset it. Paste it.
   - Leave the tag running for 2 minutes and check that no `gnss silent` line follows `gnss receiving`: the L76K kept working after the message it does not understand.
3. Note the time from boot until frames carry `fix_valid` (a cold start can take 30–60 s). In parallel, run the modem bench tool as in procedure 03 step 2 with `--csv gnss.csv`.
4. Walk at a steady pace for 2 minutes, then stand still for 1 minute.
   - Walking speed (about 1.4 m/s) is below v_ride (3 m/s), so the tag stays IDLE. That is expected.
   - Check that `speed` follows your walking, `h_acc` is a few metres, `course` follows your heading, and `lat`/`lon` plot your route.
   - `h_acc` is HDOP × 3 m (`params::NmeaAccuracy`, an initial guess). Under open sky expect 2–4 m. A constant 255 means no GGA reaches the decoder; then the speed is ignored too and the tag can never reach RIDING. Paste the log.
   - Optional: ride a bike above 3 m/s for 30 s. The tag must switch to RIDING after about 10 s.
5. Cover the antenna with your hand or a metal box for 40 s:
   - `fix_age` grows;
   - `fix_valid` drops after about 3 s;
   - the last position is kept.

## Paste back

- The RTT log of the first 2 minutes, from `gnss at 9600 baud` on.
- The time to first fix.
- `gnss.csv`.
- If you rode a bike, the RTT `state … -> RIDING` line.

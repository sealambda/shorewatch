# 04 — Outdoor GNSS fix

Checks the RAK12501 (Quectel L76K) on the reference kit (ADR 0038): its power-up and UART configuration (RMC and GGA only, GPS + BeiDou), time to first fix, the h_acc and speed_acc the firmware derives from HDOP, and the fix fields carried on air (6.2, 7.4). Assemble the kit per H2: RAK12501 in slot A with its antenna, RAK1904 in slot C.

## Steps

1. Run the tag from the laptop with the RTT log attached (`cd rust/fw-tag && cargo run --release`) **outdoors**, with clear sky and the antenna up. The battery should be connected.
2. About 2 s after boot (the 3V3_S power cycle) the log must show:
   ```
   gnss L76K at 9600 baud
   gnss cfg constellations sent
   gnss cfg RMC and GGA only sent
   gnss receiving
   ```
   - `gnss receiving` means RMC sentences decode, with or without a fix. `gnss silent` instead means nothing decodes: the module is unpowered, held in reset (H4), or its TX does not reach P0.15. Paste the log.
   - The L76K acknowledges nothing, so the configuration is checked from its output. A `gnss config not applied: GSV still arriving` line (or GSA, VTG, GLL, ZDA) in the first 10 s means the nRF TX → module RXD direction is broken (H5). Paste it.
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

- The RTT log of the first 90 s.
- The time to first fix.
- `gnss.csv`.
- If you rode a bike, the RTT `state … -> RIDING` line.

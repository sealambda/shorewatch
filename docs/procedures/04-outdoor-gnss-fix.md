# 04 — Outdoor GNSS fix

Checks the RAK12500 configuration over I2C (UBX only, NAV-PVT at 1 Hz), time to first fix, and the fix fields carried on air (6.2, 7.4).

## Steps

1. Run the tag from the laptop with the RTT log attached (`cd rust/fw-tag && cargo run --release`) **outdoors**, with clear sky and the antenna up. The battery should be connected.
2. Within ~5 s of boot the log must show three ACKs. `NAKed` or `no ack` is a failure; paste it.
   ```
   gnss cfg 06/00 acked
   gnss cfg 06/01 acked
   gnss cfg 06/08 acked
   ```
3. Note the time from boot until frames carry `fix_valid` (a cold start can take 30–60 s). In parallel, run the modem bench tool as in procedure 03 step 2 with `--csv gnss.csv`.
4. Walk at a steady pace for 2 minutes, then stand still for 1 minute.
   - Walking speed (about 1.4 m/s) is below v_ride (3 m/s), so the tag stays IDLE. That is expected.
   - Check that `speed` follows your walking, `h_acc` is a few metres, `course` follows your heading, and `lat`/`lon` plot your route.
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

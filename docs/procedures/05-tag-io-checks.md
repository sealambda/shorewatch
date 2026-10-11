# 05 — Tag I/O checks: button, buzzer, impact, battery

## Steps

1. Run the tag with the RTT log attached, provisioned as in 02, and run the modem bench tool alongside (procedure 03, step 2). The boot log must not show `watchdog already running with another config` (ADR 0039 #7).
2. **Button** (H1). Each action below must give the log lines shown:
   - Short press (< 1 s) → `button Short`.
   - A 2 s press → no button line.
   - A 3 s hold → `button Hold3s` at 3 s, the long beep, and `state … -> SOS (SosButton)`.
   - Keep holding to 10 s → `button Hold10s`, but the state stays SOS: one press cannot raise and cancel SOS (spec 7.8).
   - Release, then hold again for 10 s → `state SOS -> STOPPED (SosCancelled)` and a chirp.
   - Five quick short presses, then a 3 s hold → five `button Short` lines, then `button Hold3s` and SOS. The log must not show `button queue full, press dropped` (ADR 0039 #3).
3. **Buzzer.** Listen for the patterns as they occur: SOS (1 long beep), SEEN level 2 (4 short beeps, procedure 03 step 4), cancel (1 chirp). Note whether each is loud enough to hear at arm's length outdoors in wind (spec 7.5).
4. **Impact** (RAK1904 in slot C, INT1 on P0.21; H2). Give the tag a sharp knock on a padded table, aiming for a short spike above 6 g. The log must show `impact N g (src …)` with N ≥ 6.
   - Gentle handling must not trigger it.
   - One knock gives one `impact` line, not a line every 200 ms, and no `INT1 high without an interrupt` (ADR 0039 #6).
   - While the tag shows `state … RIDING`, a knock followed by holding the tag still for 5 s enters PRE_ALERT (`ImpactStillness`). Getting there needs RIDING first, so outdoors at > 3 m/s is easiest. This sub-step is optional on the bench.
5. **Battery** (H3). With a multimeter on the battery terminals, compare the reading with the `battery … mV` log line, which appears every 60 s. Note both values at two charge levels if you can, for example full and after the current test in 06.

## Paste back

- The RTT log of steps 2 and 4.
- Your notes on buzzer loudness.
- The battery table:

| Multimeter (mV) | Log (mV) | Log (%) |
| --- | --- | --- |

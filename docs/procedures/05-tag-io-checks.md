# 05 — Tag I/O checks: button, buzzer, impact, battery, LEDs

## Steps

1. Run the tag with the RTT log attached, provisioned as in 02, and run the modem bench tool alongside (procedure 03, step 2). The boot log shows `start reason …` and must not show `watchdog already running with another config` (ADR 0039 #7) or `radio stalled`. Leave it running for 5 minutes in IDLE: it must not reset (no second `fw-tag` banner). That checks the 10 s watchdog against an idle radio (spec 10.6).
2. **Button** (H1). Each action below must give the log lines shown:
   - Short press (< 1 s) → `button Short`.
   - A 2 s press → `button Hold1s` (ADR 0039), and no state change outside ALERT.
   - A 3 s hold → `button Hold3s` at 3 s, the long beep, and `state … -> SOS (SosButton)`.
   - Keep holding to 10 s → `button Hold10s`, but the state stays SOS: one press cannot raise and cancel SOS (spec 7.8).
   - Release, then hold again for 10 s → `state SOS -> STOPPED (SosCancelled)` and a chirp.
   - Five quick short presses, then a 3 s hold → five `button Short` lines, then `button Hold3s` and SOS. The log must not show `button queue full, press dropped` (ADR 0039 #3).
3. **Buzzer.** Listen for the patterns as they occur: SOS (1 long beep), SEEN level 2 (4 short beeps, procedure 03 step 4), cancel (1 chirp). Note whether each is loud enough to hear at arm's length outdoors in wind (spec 7.5).
4. **Impact** (RAK1904 in slot C, INT1 on P0.21; H2). Give the tag a sharp knock on a padded table, aiming for a short spike above 6 g. The log must show `impact N g (src …)` with N ≥ 6.
   - Gentle handling must not trigger it.
   - One knock gives one `impact` line, not a line every 200 ms, and no `INT1 high without an interrupt` (ADR 0039 #6). Repeat with five hard knocks: each gives exactly one line, even one that rings. Two knocks more than 1 s apart give two lines (`impact_refractory`, spec 10.1).
   - While the tag shows `state … RIDING`, a knock followed by holding the tag still for 5 s enters PRE_ALERT (`ImpactStillness`). Getting there needs RIDING first, so outdoors at > 3 m/s is easiest. This sub-step is optional on the bench.
5. **Resume after a reset** (ADR 0039 #1, spec 7.8). With the bench tool listening:
   - Hold 3 s for SOS. Then press the RESET button on the RAK19007 (rev A: pull the battery for 2 s, then reconnect). The boot log must show `resuming SOS after PowerOn`, then `state IDLE -> SOS (Resumed)`, and the bench tool must receive an SOS frame within about 1 s of boot, its seq higher than any before the reset.
   - Pull the battery while in SOS, wait 10 s, reconnect: the same lines.
   - Hold 10 s to cancel SOS (STOPPED), then reset: the boot shows no `resuming` line, and the tag starts in IDLE. A power-on resumes only an emergency.
   - Rev A only: in SOS, dock the tag and send `off` on the console, then wake it with a 3 s hold. It must start in IDLE: soft off clears the retained state.
6. **Not ready** (ADR 0039 #5). On a tag with no key (before procedure 02, or after erasing the flash with `probe-rs erase --chip nRF52840_xxAA`), the buzzer gives 3 long beeps every 10 s until `id` and `key` are set.
7. **Battery** (H3). With a multimeter on the battery terminals, compare the reading with the `battery … mV` log line, which appears every 60 s. Note both values at two charge levels if you can, for example full and after the current test in 06.
8. **LEDs** (spec 10.8, ADR 0127). Keep the modem on the desk, and watch both boards.
   - Indoors (no fix): right after each frame, the tag's green LED gives **2** short flashes. At the same moment the tag's blue LED blinks for the transmission, and the modem's green LED blinks as it receives it.
   - With a fix (outdoors, or by a window once `fix_valid` shows in the bench tool): **1** green flash per frame.
   - When the station sends SHORE or SEEN, the tag's blue LED gives a short flash for each packet heard.
   - Not ready (as in step 6): green gives 3 flashes every 2 s, and no frame flashes.
   - GNSS silent: unplug the RAK12501 from slot A with the power off, then boot. After `gnss silent`, green gives 3 flashes every 2 s.
   - Unplug USB: the LEDs keep working on the battery.
9. **Sensor fault** (ADR 0129, spec 10.6). With the bench tool listening, as in step 5:
   - GNSS silent: with the RAK12501 out of slot A, as in step 8, boot the tag. About 10 s after `gnss silent`, at `gnss silent 4 times: re-sending the configuration`, the log must show `sensor fault Gnss: true`, and the bench tool must show `sensor_fault` on the tag's next frame. Power off, refit the RAK12501, and boot: no `sensor fault` line.
   - GNSS without a fix: with the RAK12501 fitted but its antenna unplugged, boot the tag and wait 2 minutes. The log shows no `sensor fault` line, and no frame carries `sensor_fault`: a receiver that answers without a fix is the station's `no_fix` rule (14.2), not a tag fault.
   - Accelerometer: with the RAK1904 out of slot C (power off first), boot the tag. The log must show `sensor fault Accelerometer: true` and `accelerometer not responding`, and the tag's frames carry `sensor_fault`.

## Paste back

- The RTT log of steps 1, 2, 4 and 5, and the bench tool's output for step 5.
- Whether step 6 beeps as described.
- The RTT log and the bench tool's output for step 9.
- For step 8: whether each LED pattern matched, and whether the flashes are bright enough to see indoors and in daylight.
- Your notes on buzzer loudness.
- The battery table:

| Multimeter (mV) | Log (mV) | Log (%) |
| --- | --- | --- |

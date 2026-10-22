# Bench findings to fix

Found while running procedures 01, 02, 05 and 14 on the reference kit (RAK4631 on a RAK19007, RAK1904 in slot C, no buzzer, blue pill running dap42 as the probe) on 2026-10-18. Causes marked *suspected* are not confirmed. Remove an entry once its fix has been checked on hardware.

## Firmware

1. **The tag console rejects the first command after the port opens.** Every first line after opening `/dev/ttyACM*` answers `err unknown command (try help)`, whether it is `help` or `show`. Sent again, the same line works. The `beacon tag console. Type help.` banner never shows either, because it goes out before any program opens the port. *Suspected:* the host tty echoes the queued banner back before the terminal sets raw mode, and the echo prefixes the next line. `beacon-provision` scripts and procedure 02 will hit this. Code: `rust/fw-tag/src/console.rs`.

   **Fix written, not yet checked on hardware** (ADR 0126, spec 10.3): a session per port open (DTR), with a fresh line buffer and the banner 100 ms after the open. To check, flash the tag, then:
   - open the console with `tio` (procedure 02 step 1): the banner shows, and `help` answers on the first try;
   - quit tio, open it again: the banner shows again, and `show` answers on the first try;
   - quit tio, run `just provision show --port <tag>`: it prints the report;
   - with tio open, press RESET: tio reconnects, the banner shows, and `show` answers on the first try.
2. **One knock may give two impact lines.** `impact 8 g (src 65)` at 32.481 s, then `impact 6 g (src 56)` at 32.682 s, 200 ms apart. Procedure 05 step 4 and ADR 0039 #6 require one line per knock. Earlier, a single knock gave a single `impact 7 g (src 65)`. The only spacing between impacts was the 200 ms pause after each one in `imu_task`, which matches the gap seen, so a knock that rings longer than 200 ms gave two lines.

   **Fix written, not yet checked on hardware** (spec 10.1): after an impact the interrupt is ignored for `impact_refractory` (1 s, initial guess), then cleared with one discarded `INT1_SRC` read. To check, rerun procedure 05 step 4 with its five hard knocks: one `impact` line each. Code: `rust/fw-tag/src/sensors.rs`.
3. **The resume log calls a pin reset "PowerOn".** After the RESET button (`start reason … raw: 1`, RESETPIN), the log reads `resuming SOS after PowerOn`. The behaviour is right, since spec 7.8 resumes SOS and ALERT after any reset. Only the label is wrong.

   **Fix written, not yet checked on hardware:** the line now names the start class, `resuming SOS after power-on, RESET pin, brownout or button wake`. The raw cause stays on the `start reason` line. To check, rerun procedure 05 step 5. Code: `rust/fw-tag/src/app.rs`.

## Bench setup

4. **SWD drops while the tag transmits in SOS or ALERT**, with the antenna fitted. Three RTT captures ended with `Target device did not respond to request`, each 20–60 s after entering SOS or ALERT. Captures in IDLE and STOPPED ran for minutes without a drop, and single reads between transmissions still succeed. *Suspected:* the 22 dBm transmit couples into the unshielded jumper wires. Try shorter or twisted SWD wires with a ground wire next to each signal, or a lower TX power in test mode. Until then, logging an emergency state needs re-attaching (a loop around `probe-rs attach`).

## Procedures

5. **Procedure 05 is incomplete.** Still to run:
   - the 5-minute IDLE watchdog check;
   - five taps then a 3 s hold from IDLE (it ran only while already in SOS);
   - gentle handling, which must not trigger an impact;
   - the battery table against a multimeter;
   - the buzzer checks, once a buzzer is fitted.

   Steps 2 (button), 4 (impact) and 5 (resume after RESET) gave the expected log lines. They still need Giorgio's review before 05 counts as passed.

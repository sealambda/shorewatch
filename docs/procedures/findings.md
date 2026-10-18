# Bench findings to fix

Found while running procedures 01, 02, 05 and 14 on the reference kit (RAK4631 on a RAK19007, RAK1904 in slot C, no buzzer, blue pill running dap42 as the probe) on 2026-10-18. None of these is fixed yet. Causes marked *suspected* are not confirmed. Remove an entry once its fix has been checked on hardware.

## Firmware

1. **The tag console rejects the first command after the port opens.** Every first line after opening `/dev/ttyACM*` answers `err unknown command (try help)`, whether it is `help` or `show`. Sent again, the same line works. The `beacon tag console. Type help.` banner never shows either, because it goes out before any program opens the port. *Suspected:* bytes left in the line buffer from before the port opened. `beacon-provision` scripts and procedure 02 will hit this. Code: `rust/fw-tag/src/console.rs`.
2. **One knock may give two impact lines.** `impact 8 g (src 65)` at 32.481 s, then `impact 6 g (src 56)` at 32.682 s, 200 ms apart. Procedure 05 step 4 and ADR 0039 #6 require one line per knock. Earlier, a single knock gave a single `impact 7 g (src 65)`. Repeat the knock test before changing code: a hard knock may really make two spikes. Code: `rust/fw-tag/src/sensors.rs`.
3. **The resume log calls a pin reset "PowerOn".** After the RESET button (`start reason … raw: 1`, RESETPIN), the log reads `resuming SOS after PowerOn`. The behaviour is right, since spec 7.8 resumes SOS and ALERT after any reset. Only the label is wrong. Code: `rust/fw-tag/src/app.rs:76`.

## Bench setup

4. **SWD drops while the tag transmits in SOS or ALERT**, with the antenna fitted. Three RTT captures ended with `Target device did not respond to request`, each 20–60 s after entering SOS or ALERT. Captures in IDLE and STOPPED ran for minutes without a drop, and single reads between transmissions still succeed. *Suspected:* the 22 dBm transmit couples into the unshielded jumper wires. Try shorter or twisted SWD wires with a ground wire next to each signal, or a lower TX power in test mode. Until then, logging an emergency state needs re-attaching (a loop around `probe-rs attach`).
5. **`probe-rs reset` lost a DFU request in GPREGRET.** Writing 0xB7 to GPREGRET and then running `probe-rs reset` booted the application. `probe-rs run` after the same write entered DFU mode (`gpregret b7`). The reset that `probe-rs reset` uses on the nRF52840 probably clears GPREGRET. This matters if procedure 11 or a test requests DFU this way.

## Procedures

6. **Procedures 01 and 02 assume macOS and leave out what Linux needs.**
   - Without udev rules, the tag console (`1209:0001`, group `dialout`) gives `Permission denied`. The probe-rs rules cover only the probe. The fix is a `uaccess` rule in a rules file numbered below 73: in `services.udev.extraRules` it lands in `99-local.rules` and has no effect. Alternatively, join `dialout` and log in again.
   - 01 says to install probe-rs with the official installer, but `nix develop` already provides it (ADR 0069).
   - 02 uses `brew install tio`. On Linux use `nix shell --inputs-from . nixpkgs#tio`, with the port at `/dev/serial/by-id/usb-beacon_beacon_rider_tag_tag-if00`.
7. **Procedure 01 step 1 says to wire 3V3.** For dap42, which cannot sense the target voltage, procedure 14 step 8 says to leave 3V3 unconnected. Step 1 should point there.
8. **Procedure 05 is incomplete.** Still to run:
   - the 5-minute IDLE watchdog check;
   - five taps then a 3 s hold from IDLE (it ran only while already in SOS);
   - gentle handling, which must not trigger an impact;
   - the battery table against a multimeter;
   - the buzzer checks, once a buzzer is fitted.

   Steps 2 (button), 4 (impact) and 5 (resume after RESET) gave the expected log lines. They still need Giorgio's review before 05 counts as passed.

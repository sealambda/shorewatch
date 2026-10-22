# 0034 — Firmware fixes before the first bench session

Date: 2026-10-04 · Status: Accepted. Every item is unverified on hardware until the M6 procedures run. Amended 2026-10-22: watchdog coverage of the I²C sensors and GNSS (below); a stall sets `sensor_fault` (ADR 0129).

## Context

A desk review of `fw-tag`, `fw-modem` and `fw-board` was made against the sources of the pinned crates (lora-phy 3.0.1, embassy-nrf 0.11, embassy-usb 0.6, sequential-storage 8). It found bugs that would cost bench time or lose frames on real hardware. Pins, the radio configuration (TCXO 1.8 V on DIO3, DIO2 RF switch, sync word 0x1424, PA settings), the LIS3DH registers, the SAADC, UBX and storage layout were checked and are unchanged.

## Decision

Fixed now:

| # | Problem | Fix |
| --- | --- | --- |
| 1 | In continuous RX, a header error (HeaderErr without RxDone: noise, collision, a weak frame) stayed in the IRQ snoop, so the **next good frame** failed `crc_ok()` and was dropped. That frame is often an ALERT or SOS at the coverage edge. | `RadioSnoop` judges the IRQ read that carries RxDone. It falls back to every read if none was seen, which is the old, conservative behaviour. |
| 2 | The SOS button could miss a press or release: `wait_for_any_edge` re-reads the pin when it arms, so bounce settling in between left the classifier on a stale level. | Wait for the level opposite to the last sample (`wait_for_low` / `wait_for_high` return at once if it already differs). |
| 3 | The buzzer was probably silent: `set_duty` ran while the PWM was disabled, and embassy-nrf starts the sequence only when enabled. `disable()` also keeps the last output level. | Enable, then set the duty. To stop, set duty 0 for a period, then disable, which keeps the RAK18001 pin low. |
| 4 | HELLO was sent on USB enumeration, not on port open, so procedure 03 step 6 ("reconnect: HELLO again") would fail, and RX frames queued while the port was closed arrived stale. | HELLO is sent when DTR rises (`split_with_control`), and output queued while closed is dropped. |
| 5 | The watchdog kept running under a debugger halt (embassy default `Run`): breakpoints and re-flashes over a running image reset the board. | `HaltConfig::Pause`. |
| 7 | The radio was on SPIM3, which is affected by nRF52840 erratum 198 (TX data corruption under bus contention). embassy-nrf has no workaround. | Radio moved to SPIM2, which also runs at 8 MHz. |
| — | SetSleep was sent from RX after the tag's RX window. The datasheet allows it only from standby. | Standby first. |
| — | A corrupt or newer-version config record locked every console command, leaving an SWD chip erase as the only recovery. | The console starts from an unprovisioned config, warns `config UNREADABLE`, and lets `id`/`key`/… overwrite it. `seq_reserved` is untouched. |

Known issues left open, to watch for on the bench:

- **`lora.rx()` inside `select3`** (`fw-modem/src/radio.rs`, `fw-tag/src/radio.rs`). lora-phy warns that cancelling IRQ processing mid-flow can lose the frame just read or wedge the radio. The mechanism is real, but each event is rare. A cancel-safe restructure (`wait_for_irq` in the select, processing outside it) depends on how SX1262 behaves when `rx()` re-issues SetRx with RxDone pending, and that needs hardware to verify. Bench check: procedure 03 step 7 interrupts `rx()` about 50 times a second with TX commands the modem rejects as late, while a tag beacons in test mode, and compares the frames missed against a baseline.
- **Watchdog coverage.** The tag watchdog watches the app loop and the radio, not the I²C sensors or GNSS. The modem watchdog proves that the loop runs, not that the radio still receives. The station's `radio_down` rule (ADR 0025) is the backstop for a deaf modem.
  - **Amended 2026-10-22: the I²C sensors stay outside the watchdog on purpose** (spec 10.6). No beaconing path uses the bus. embassy-nrf's `Twim` has no drop guard, so a timeout would leave EasyDMA writing into a freed buffer. And a sensor that holds SCL low survives the reset, so the boot would hang again and the tag would reboot in a loop: losing impact detection is better than losing the beacon. A stall is logged (`accelerometer stalled`), and the tag reports a sensor fault (ADR 0129). The rejected alternative was a busy mark that stops feeding the watchdog, as the radio has. It becomes safe with an I²C bus clear before `Twim::new` (9 SCL clocks, then a STOP) and a reset bounded to once per boot; revisit if the bench shows a stall.
  - **GNSS needs no heartbeat:** every wait in its loop has a time limit, and its writes do not depend on the receiver.
- **Other minor items:**
  - `rx_done_us` is taken about 0.3–1 ms after the IRQ;
  - TX goes on air about 10 ms after `tx_at_us` because of lora-phy's TCXO wait;
  - there is no lateness re-check at send time;
  - a dead SX1262 can make lora-phy panic in `add_register_to_retention_list`;
  - the modem duty ledger resets on reboot.

  None affects the 400 ms and 900 ms slots.

## Consequences

The M6 procedures now cover these fixes. 03 step 6 should show HELLO on every re-open, and 05 step 3 should beep. If either fails, start with this ADR.

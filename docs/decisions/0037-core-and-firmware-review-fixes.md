# 0037 — Core and firmware fixes from the pre-order review

Date: 2026-10-06 · Status: Accepted. Unverified on hardware until the M6 procedures run.

## Context

The rev A pre-order review (ADR 0059) also covered `beacon-core` and the tag firmware. It found these problems, each confirmed with a test:

- **A false UBX header could hide every fix for minutes.**
  - The streaming parser followed any 16-bit length and rejected an oversize message only after reading it to the end.
  - After lost bytes (a dropped I2C chunk on the WisBlock, a UART overrun on rev A), the parser can resync on a `B5 62` inside a payload and read a random length.
  - At about 100 B/s of NAV-PVT, a length near 0xFFFF swallows about 11 minutes of fixes. The tag then sees no fix while the rider is riding: STOPPED after 30 s, then PRE_ALERT and ALERT (spec 7.4).
- **`state_age` after a console reload.** `TagApp::new` takes no time, so the state clock started at `Instant::ZERO`. Rebuilt at uptime T (spec 10), the app reported a `state_age` (6.2) of T until its first state change.
- **The duty ledger's guarantee needs monotonic time.** ADR 0004's "never under-counts" holds only if call times never go backwards; this was not written down. Every caller already uses a monotonic clock.
- **Rev A's QSPI flash idled with floating inputs.** After the boot self-test parks the flash in deep power-down, embassy-nrf's QSPI driver drop left SCK and IO0–IO3 floating. The flash's 0.3 µA figure assumes no floating input.
- **The NFC pins.** `nfc-pins-as-gpio` was enabled for both boards, though only the WisBlock buzzer needs P0.09; spec 21.7 says rev A leaves UICR.NFCPINS at its default.
- **The buzzer pin was driven high at the end of every sound (both boards).** ADR 0034's fix sets duty 0 for one period before disabling the PWM. It used `DutyCycle::normal(0)`, but in embassy-nrf 0.11 a normal-polarity output is "high if the counter is at or above the duty value", so duty 0 is high for the whole period. That puts at least 1 ms of DC through the buzzer after each sound. On rev A the pin is the MOSFET gate, so 190–275 mA flows: VSYS across the MLT-8540H's 16 Ω coil, which is rated 100 mA. An executor stall, such as an NVMC page erase, stretches it.
- **Rev A's GNSS switch turned itself half on at boot.** The firmware enabled the 3V3 LDO while GNSS_EN_N still floated. While the rail ramps, the switch's 10 nF gate-drain capacitor holds the gate low, and the 1 MΩ pull-up needs about 10 ms to lift it. The new power-up simulation shows GNSS_3V3 reaching 1.8–2.8 V across the AO3401A threshold spread. The firmware then switched the receiver off and on again. So the MAX-M10S, which has no reset line on rev A, never had a clean start from 0 V. ADR 0059 adds a gate-source capacitor so the board holds the switch off by itself.
- **Rev A enabled 3V3 without checking VDD.** `embassy_nrf::init` only warns when UICR.REGOUT0 already holds a value it cannot program to 3.3 V. A module flashed without the UICR erase would then run the 3V3 domain's I/O into nRF pins rated VDD + 0.3 V.
- **The USB descriptor declared 100 mA** while rev A charges in USB500 mode, up to 500 mA.
- **Under a debugger, `off` ends in a watchdog reset.** System OFF is only emulated while a debugger is connected, and the 10 s watchdog keeps running, so procedure 07's off-current step could not work with the probe attached.

## Decision

- **The UBX parser caps a length at 512 bytes (`ubx::MAX_SKIP_LEN`).**
  - Genuine longer messages, up to 512 bytes, are still skipped whole.
  - A longer length counts as an error, and the parser resyncs at once; the high length byte may start the next header.
  - The firmware also resets the parser whenever `GNSS_SILENCE` passes without a fix.
- **`TagApp` starts its state clock at the first event it handles**, not at `Instant::ZERO`. The API is unchanged. The simulator and replay build their apps at scenario start, so their results are unchanged.
- **`duty` documents the monotonic-time precondition** in the module and on `record`.
- **The rev A self-test owns the flash pins.** After deep power-down it holds them at the rails for the program's life:
  - CS high;
  - SCK and IO0–IO1 low;
  - IO2 (WP#) and IO3 (HOLD#) high.

  Soft off still disconnects them with every other pin.
- **`nfc-pins-as-gpio` is part of the `board-wisblock` feature only.**
- **Each sound ends with one period at `DutyCycle::inverted(0)`**, which is low for the whole period, then the PWM is disabled and the pin falls back to its GPIO idle level, low.
- **Rev A boot order:**
  1. Check that VDD is 3.3 V (`power::vdd_is_3v3`: REGOUT0 in high-voltage mode). If it is not, log the error and go to soft off with 3V3 unpowered.
  2. Drive GNSS_EN_N high for `GNSS_GATE_SETTLE_MS` (5 ms, five gate time constants).
  3. Enable the 3V3 LDO.

  With ADR 0059's capacitor this is a second guard, not the only one. `hw/beacon_hw/sim.py` simulates the rail power-up with the pin driven and floating, and `just hw-check` requires the switch to stay below 0.1 V in both cases.
- **Rev A declares 500 mA** in its USB descriptor; the WisBlock build keeps 100 mA.
- **Procedure 07 measures off current with the probe detached** and the board power cycled, which takes the chip out of debug mode. It reads the wake logs by re-attaching afterwards.

## Consequences

- At most 512 bytes, about 5 s of NAV-PVT, are lost to one false header, instead of up to 64 KiB.
- Procedure 07's self-test log is unchanged. The session current, procedure 06 run on rev A, no longer includes a floating-input term for the flash.
- At boot, GNSS_EN_N sources about 3 µA through 100 kΩ + 1 MΩ into the still-unpowered 3V3 rail for 5 ms. That is 15 nC into the rail's 20 µF or more, under 1 mV.
- Booting takes 5 ms longer on rev A.

# 0039 — Power of Ten review: core and firmware

Date: 2026-10-11 · Status: Proposed. The fixes land in batches, and every firmware item is unverified on hardware until the M6 procedures run. The station half is ADR 0075.

## Context

Holzmann's ten rules for safety-critical code (NASA/JPL, 2006) were applied to `beacon-core` and `fw-*` with the critical profile: literal rules, 60-line functions. ADR 0060's amendment set the bar: a tag can save a life, and a field fix is hard.

- **Baseline.** `just ci` green, pedantic clippy at zero, mutants with 4 documented survivors.
- **Scanner (heuristic):**
  - 284 findings, 10 functions over 60 lines;
  - 0.08 assertions per function against a target of 2;
  - no `unsafe`: it is forbidden in `core` and `fw-board`, and denied in `fw-tag` and `fw-modem`.
- **The review** traced every outside input (radio, modem serial, GNSS, console, IMU, battery, flash) and every call that can fail. It was made against the pinned crates' sources (lora-phy 3.0.1, embassy-nrf 0.11, panic-probe 1.0, cortex-m-rt 0.7.7, sequential-storage 8.0.2).

**One finding shapes the rest: every firmware fault path ends in a reset, and a reset forgets the emergency.** The paths are a watchdog reset, a panic (panic-probe, then HardFault, then the watchdog) and a brownout during a 22 dBm TX at low battery. `TagApp::new` starts in IDLE, so an SOS or ALERT is lost on reboot.

The generic advice for Rust is always-on assertions and overflow checks. Here that would only add resets, so it waits until state survives a reset.

## Findings

Ranked by consequence. "Owner" means the fix needs a decision or a real limit from Giorgio (spec 19). Batch 1 fixes need no decision.

| # | Finding | Where | Status |
| --- | --- | --- | --- |
| 1 | **A reset clears SOS and ALERT.** After a reboot the tag is IDLE: 30 s interval, first TX anywhere in [0, 30 s], no RX windows, SEEN flags lost. A brownout on the first SOS TX loses the SOS entirely; the station has never heard it. | `core/src/tag.rs` `TagApp::new`, `state.rs` `Machine::new`; no retained state anywhere | Owner: what survives a reset and where. GPREGRET survives watchdog and soft resets, flash survives a brownout. Spec 7 and core API change |
| 2 | **The watchdog cannot see radio faults.** lora-phy waits on DIO1 and BUSY with no timeout. A missed DIO1 hangs `lora.tx()` until the 4-deep `RADIO_CMD` blocks the app and `APP_ALIVE` goes stale: about 60 s silent in SOS, then finding 1. Persistent `Err` from `prepare_for_tx` or `tx` is logged and dropped, so the watchdog stays fed while the tag is silent indefinitely. `fatal()` parks the task. | `fw-tag/src/radio.rs` `transmit`, `fatal`; lora-phy `iv.rs` | Owner: the TX timeout margin over airtime, and how many consecutive errors trigger a radio re-init. Then a radio-progress heartbeat in the watchdog condition |
| 3 | **An SOS press can be dropped.** Button events go through `try_send` into the 16-slot `APP_EVENTS`. Hold3s is sent once per press, so a full queue loses the SOS with no feedback beep. The queue fills while the app is blocked (finding 2) or flooded (finding 6). | `fw-tag/src/io.rs`, `shared.rs` `post` | Batch 1 |
| 4 | **The seq reservation counts before it is durable.** `seq_reserved` advances in RAM, and after 3 failed writes TX continues (ADR 0033). After the next reboot the tag restarts up to 1023 seqs below what the station has seen, and the station's window (64 behind, kept in SQLite) rejects every frame as `TooOld`: up to about 85 min of SOS at 5 s. A 40 s watchdog reset loop burns 1024 seqs per boot and exhausts 2^24 in about 7.6 days, and `SeqExhausted` silences the tag even in SOS. | `core/src/tag.rs` `transmit`; `fw-tag/src/app.rs` `persist` | Owner: revisit ADR 0033. Options: retry the write before every TX until it succeeds, or jump seq forward by about 2^19 after an unconfirmed reservation (the station accepts jumps up to 2^20) |
| 5 | **A non-operational tag is silent.** Any load failure (no storage, unreadable config or seq, not provisioned) leaves the tag in `Loaded::Idle` until a console RELOAD, with only a defmt log. A rider can go out with a dead tag. | `fw-tag/src/app.rs` `load` | Owner: a buzzer pattern |
| 6 | **A latched IMU interrupt can storm.** LIR is on; if the INT1_SRC read fails, the result is discarded and INT1 stays high. The task then posts `Impact` every 200 ms: false PRE_ALERT and ALERT, and a full event queue (finding 3). | `fw-tag/src/sensors.rs` `imu_task` | Batch 1 |
| 7 | **Panic and watchdog.** A panic before the watchdog starts hangs forever. `Watchdog::try_new` failing is not logged. There is no flip-link, so a stack overflow corrupts `.bss` silently. The watchdog allows up to 40 s (`APP_ALIVE_MAX_AGE_S` 30 plus 10), against 10 s in spec 10.6. | `fw-tag/src/main.rs` | Batch 1: log the watchdog error. Owner: the 40 s. flip-link and a panic handler that saves state and resets come with finding 1 |
| 8 | **The M10 configuration is never re-applied.** `configure()` runs once, into RAM and BBR. If the receiver resets without V_BCKP it falls back to NMEA, which `M10::push` ignores, so the tag has no fix and SOS frames carry no position. | `fw-tag/src/sensors.rs` `gnss_task` | Suspicion. Owner: is V_BCKP supplied on rev A? Fix: re-run the bounded `configure()` after K silences |
| 9 | **NMEA speed overflow.** `fixed(s, 3)? * 1852` is unchecked. A knots field of 13 or more digits with a valid checksum panics on the host and wraps in firmware to a plausible wrong speed. | `core/src/nmea.rs` `parse_rmc` | Batch 1, through `clippy::arithmetic_side_effects` in core so siblings are found too |
| 10 | **Modem.** A `prepare_for_rx` error retries every 100 ms with the heartbeat fed and a LOG per pass, so the modem is deaf and the watchdog never fires (ADR 0034 knew the heartbeat proves only the loop). CONFIG is dropped with a LOG when `RADIO_CMD` is full, and the host re-sends CONFIG only on HELLO. | `fw-modem/src/radio.rs` `run`, `usb.rs` | Heartbeat on progress and re-init after N errors: with finding 2. The station half (verify the modem's config) is ADR 0075 |

Questions about behaviour rather than defects, for Giorgio:

- A short press in ALERT cancels it (`state.rs`). A wave or a strap knock on an unconscious rider could do that.
- 60 s of motion clears ALERT, and a dragging kite moves.
- A dead battery ADC reads 0 %, which counts as critical, not unknown.

Checked and fine:

- Time arithmetic is saturating `u64` throughout.
- The COBS deframer, `unframe`, `parse_raw`, `frame::decode` (MIC first, constant-time compare), the UBX parser, the replay window and the duty ledger are all bounded.
- Float-to-int `as` saturates.
- sequential-storage repairs torn writes.
- One 10 s hold cannot both raise and cancel SOS.
- A BufferedUarte overrun clears on read.

## Scanner classification

- **R2, 26 non-terminating loops:** all are embassy task loops, `fatal` park loops or the `system_off` `wfe`. Each gets a `p10: allow R2 -- embassy task` deviation, and the tag `radio_task` and both `fatal`s become `-> !`, so the compiler proves they cannot return. The 4 "unproven bounds" are bounded by time or by a returned count.
- **R3, 30 allocations after init:** false positives. These are fixed-capacity `ArrayVec`, parser and array pushes. There is no allocator.
- **R4, 10 functions over 60 lines:**
  - Split first: `fw-tag` `main` (224 lines, mostly `cfg`) and the modem's `run` (142).
  - The others get deviations: tag `handle` and `transmit`, ubx `push`, the modem protocol, the console, the power self-test, the modem's `main`, `gnss_task`.
- **R7, 35 discarded results:**
  - 13 `fx.push` in `state.rs` (at most 3 effects per step, capacity 6) and 12 in `ActionBuf` are safe today but unproven. They get a compile-time or test bound.
  - LED, console text and greeting writes only lose a blink or reply text.
  - The INT1_SRC read is finding 6.
- **R5, density 0.08:** real, but see the Context. The assertion policy (compile-time capacity proofs, plus `debug_assert!` exercised by tests, sim and fuzz) is decided after finding 1.

## Decision

Fix in batches, one rule per module, each with a failing test where a host test can reach the code. Firmware-only fixes are marked "builds, unverified on hardware" and get a procedure step.

1. **Batch 1, no owner decision:** 3, 6, 9 (with the lint), and the watchdog error log from 7.
2. **After the owner decides:** 1, then the assertion policy and the panic handler, then 2 and 10, then 4, 5 and 8.
3. **Last:** the deviations and the R4 splits.

## Consequences

Spec 19 lists the open items and the owner questions. The improvement log below is filled in as batches land.

### Improvement log

**Batch 1 (2026-10-11).**

- **#9, NMEA speed overflow.** A test with a 13-digit knots field panicked with "attempt to multiply with overflow" before the fix. The speed is now `checked_mul` and `checked_add`, and an out-of-range speed is a malformed line, as one beyond `u32` already was.
  - `nmea.rs` denies `clippy::arithmetic_side_effects`. Its 17 sites are checked or saturating; `utc` keeps plain arithmetic under an `expect`, with the bound in the reason. `digit` and `unhex` use `char::to_digit`.
  - The other 80 hits in core follow module by module. The lint moves to `Cargo.toml` when the last module is clean.
- **#3, SOS press dropped.** Presses now have their own 4-deep `BUTTON` queue, which the app reads before `APP_EVENTS`, also while unprovisioned.
  - The button task still never blocks. Awaiting a full queue would let a release and a re-press during the wait read as one long hold, which emits `Hold10s` and cancels the SOS.
  - Limit: while the app itself is stuck (finding 2), a press still waits until the watchdog resets the tag, and finding 1 then applies.
  - Builds, unverified on hardware: procedure 05 step 2.
- **#6, IMU interrupt storm.** An impact is posted only when `INT1_SRC` reads back with IA set (`fw_board::lis3dh::impact_fired`, tested).
  - A failed read is retried every 200 ms. The latch holds the impact, so a transient error loses nothing.
  - After 3 consecutive failures (`INT1_SRC_READ_ATTEMPTS`, an initial guess) the accelerometer is reconfigured, which clears the latch. That loses the pending impact, and crash detection falls back to the plain STOPPED → PRE_ALERT path (spec 7.4).
  - Builds, unverified on hardware: procedure 05 step 4.
- **#7, partly.** A watchdog that cannot be configured is now logged as an error (procedure 05 step 1).

**Batch 1, the lint through the rest of core (2026-10-11).** `clippy::arithmetic_side_effects` is now `deny` in `core/Cargo.toml`. It replaces the module-level attribute in `nmea.rs`, and the integration tests allow it.

- **`Instant` and `Duration`.** Their operators already saturate, so `clippy.toml` lists them in `arithmetic-side-effects-allowed`. That clears 11 of the 74 sites.
- **Two real overflows, each with a test that failed first:**
  - `sched::responder_tx_at` computed `2 * slot_jitter + 1`. `slot_jitter` comes from config. Every RNG divisor in `sched.rs` is now a `NonZeroU64`, so the type shows it is not zero.
  - `airtime` overflowed for payloads of 2^30 bytes at SF12, and 2^62 bytes at any SF. It now counts any length above 65535 as 65535. LoRa's own limit is 255, so no real length changes, and the arithmetic stays bounded.
- **The other sites:**
  - Counters and offsets bounded by a buffer are `saturating_*`: `buf`, `ubx`, `frame`, the `modem_proto` writer and reader, and the tag's seq and duty conversions.
  - Proven bounds take an `#[expect]` whose reason states the bound: the COBS loops, the replay window, the speed filter's ring, the duty ledger's divisors, and the airtime formula.
  - `crypto::hex_nibble` uses `char::to_digit`.
  - No new error variant, and no change on valid input: `just vectors-check` is clean.
- **Checks.**
  - cargo-mutants over the 11 touched modules: 837 mutants, 746 caught, 88 unviable.
    - The 3 missed are ADR 0060's documented `frame.rs` survivors.
    - The `cut /= 1` mutant that ADR 0060 recorded as a timeout no longer exists, because the loop now uses `saturating_sub`.
  - 30 s of fuzzing per decoder (`frame`, `modem`, `ubx`): about 18 M runs, no crash.

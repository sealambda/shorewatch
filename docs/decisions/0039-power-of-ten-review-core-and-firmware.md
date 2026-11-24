# 0039 — Power of Ten review: core and firmware

Date: 2026-10-11 · Status: Accepted 2026-10-12 by Giorgio. Every finding is fixed in code (2026-10-11); procedure 05 steps 2, 4 and 5 ran on the reference kit on 2026-10-18 and are under review (`docs/procedures/findings.md`); every other firmware item is unverified on hardware until the M6 procedures run. The station half is ADR 0075. Amendment proposed by ADR 0114: the retained state byte also carries the alert reason (spec 10.6).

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
| 1 | **A reset clears SOS and ALERT.** After a reboot the tag is IDLE: 30 s interval, first TX anywhere in [0, 30 s], no RX windows, SEEN flags lost. A brownout on the first SOS TX loses the SOS entirely; the station has never heard it. | `core/src/tag.rs` `TagApp::new`, `state.rs` `Machine::new`; no retained state anywhere | Fixed: flash item, key 3 (spec 7.8, 10.6) |
| 2 | **The watchdog cannot see radio faults.** lora-phy waits on DIO1 and BUSY with no timeout. A missed DIO1 hangs `lora.tx()` until the 4-deep `RADIO_CMD` blocks the app and `APP_ALIVE` goes stale: about 60 s silent in SOS, then finding 1. Persistent `Err` from `prepare_for_tx` or `tx` is logged and dropped, so the watchdog stays fed while the tag is silent indefinitely. `fatal()` parks the task. | `fw-tag/src/radio.rs` `transmit`, `fatal`; lora-phy `iv.rs` | Fixed: TX and prepare limits, re-init after 3 errors, radio-progress watchdog |
| 3 | **An SOS press can be dropped.** Button events go through `try_send` into the 16-slot `APP_EVENTS`. Hold3s is sent once per press, so a full queue loses the SOS with no feedback beep. The queue fills while the app is blocked (finding 2) or flooded (finding 6). | `fw-tag/src/io.rs`, `shared.rs` `post` | Fixed (batch 1): own `BUTTON` queue |
| 4 | **The seq reservation counts before it is durable.** `seq_reserved` advances in RAM, and after 3 failed writes TX continues (ADR 0033). After the next reboot the tag restarts up to 1023 seqs below what the station has seen, and the station's window (64 behind, kept in SQLite) rejects every frame as `TooOld`: up to about 85 min of SOS at 5 s. A 40 s watchdog reset loop burns 1024 seqs per boot and exhausts 2^24 in about 7.6 days, and `SeqExhausted` silences the tag even in SOS. | `core/src/tag.rs` `transmit`; `fw-tag/src/app.rs` `persist` | Fixed: re-request before every TX, step 64 (ADR 0033 amendment) |
| 5 | **A non-operational tag is silent.** Any load failure (no storage, unreadable config or seq, not provisioned) leaves the tag in `Loaded::Idle` until a console RELOAD, with only a defmt log. A rider can go out with a dead tag. | `fw-tag/src/app.rs` `load` | Fixed: `Pattern::NotReady` |
| 6 | **A latched IMU interrupt can storm.** LIR is on; if the INT1_SRC read fails, the result is discarded and INT1 stays high. The task then posts `Impact` every 200 ms: false PRE_ALERT and ALERT, and a full event queue (finding 3). | `fw-tag/src/sensors.rs` `imu_task` | Fixed (batch 1) |
| 7 | **Panic and watchdog.** A panic before the watchdog starts hangs forever. `Watchdog::try_new` failing is not logged. There is no flip-link, so a stack overflow corrupts `.bss` silently. The watchdog allows up to 40 s (`APP_ALIVE_MAX_AGE_S` 30 plus 10), against 10 s in spec 10.6. | `fw-tag/src/main.rs` | Fixed: log, 10 s watchdog, panic resets, flip-link |
| 8 | **The M10 configuration is never re-applied.** `configure()` runs once, into RAM and BBR. If the receiver resets without V_BCKP it falls back to NMEA, which `M10::push` ignores, so the tag has no fix and SOS frames carry no position. | `fw-tag/src/sensors.rs` `gnss_task` | Fixed: configuration re-sent after 4 silent periods |
| 9 | **NMEA speed overflow.** `fixed(s, 3)? * 1852` is unchecked. A knots field of 13 or more digits with a valid checksum panics on the host and wraps in firmware to a plausible wrong speed. | `core/src/nmea.rs` `parse_rmc` | Fixed (batch 1), with `arithmetic_side_effects` denied in core |
| 10 | **Modem.** A `prepare_for_rx` error retries every 100 ms with the heartbeat fed and a LOG per pass, so the modem is deaf and the watchdog never fires (ADR 0034 knew the heartbeat proves only the loop). CONFIG is dropped with a LOG when `RADIO_CMD` is full, and the host re-sends CONFIG only on HELLO. | `fw-modem/src/radio.rs` `run`, `usb.rs` | Fixed: heartbeat on radio progress, re-init after 3 errors |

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

Every finding is fixed in code and builds, with host tests where a host test can reach it; the table's Status column says how. The owner decisions below hold. The R2 deviations are in the code, the modem's `run` is split, and the tag's `main` carries an R4 deviation.

Still open:

- **Hardware.** Procedure 05 steps 2, 4 and 5 ran on the reference kit on 2026-10-18 with the expected log lines, and are under review (`docs/procedures/findings.md`). Steps 1 and 6 have not run.
- **Known ceilings.** A brownout while STOPPED comes back IDLE. A flash that fails every write until a reset still costs, after it, as many rejected frames as the tag sent while it failed.
- **R4.** Of the other functions the classification listed for a deviation (tag `handle` and `transmit`, ubx `push`, the modem protocol, the console, the power self-test, the modem's `main`, `gnss_task`), none carries one yet.
- **R5.** The assertion policy beyond `Effects::emit`'s `debug_assert!` is not written down.

### Owner decisions (2026-10-11)

Giorgio took the proposed defaults. Two changed on contact with the code, as noted.

- **#1, resume after a reset.** The state lives in a flash item (key 3), written whenever the retained state changes, before the transmission that follows (spec 7.8, 10.6).
  - **Flash only, not GPREGRET.** GPREGRET would cover watchdog and soft resets only, and a later field-update bootloader (ADR 0053) is likely to read it for its own DFU flags. Flash covers every reset, brownout included, and a write is small and rare: it changes on entering or leaving a session or an emergency and on a new SEEN level.
  - **What resumes.** ALERT and SOS after any start but a VBUS wake. STOPPED (for RIDING, STOPPED and PRE_ALERT) only after a fault reset, because after a power-on the tag cannot tell a brownout from tomorrow morning. Ceiling: a brownout while STOPPED comes back IDLE.
  - **The panic handler** resets at once; flip-link turns a stack overflow into a fault.
- **#2, radio.** TX limit 2 × airtime + 500 ms, prepare limit 500 ms, a re-init after 3 consecutive errors, all in `FirmwareParams`. The watchdog also requires the radio to be idle or within 5 s of starting its current operation.
- **#4, seq.** The tag re-requests an unconfirmed reservation before every transmission (ADR 0033 amendment), and the step drops from 1024 to 64 (spec 6.5).
  - **Dropped: the jump after an unconfirmed reservation.** It needs a mark that survives the reset without flash, which means GPREGRET, which the bootloader point above rules out. A transient failure now heals at the next transmission. A flash that fails every write until a reset still costs, after it, as many rejected frames as the tag sent while it failed.
- **#5.** "Not ready": 3 long beeps every 10 s while the tag cannot beacon (spec 7.5). The resonant buzzers have one pitch, so "low" was dropped.
- **#7.** A wedged tag resets within 10 s (spec 10.6).
- **#8.** Rev A has V_BCKP on 3V3 (`hw/beacon_hw/tag.py`), so the risk is low. The GNSS task re-sends its configuration after 4 silent periods anyway.
- **Behaviour.**
  - **ALERT OK.** It now takes a 1–3 s hold, released. "A deliberate hold" could not be the 10 s cancel hold: holding passes 3 s first and raises SOS. A short press still cancels PRE_ALERT, which has not been broadcast.
  - **Motion no longer clears ALERT;** `t_alert_clear` and `ClearedByMotion` are gone.
  - **The battery.** A reading below 2500 mV is sent as unknown (255). No new on-air fault flag: 255 already means unknown, and a flag would bump the frame version.

## History

The plan as reviewed (2026-10-11): batch 1 without an owner decision (3, 6, 9 with the lint, and the watchdog error log from 7); after the owner decided, 1, then the assertion policy and the panic handler, then 2 and 10, then 4, 5 and 8; the deviations and the R4 splits last. Firmware-only fixes are marked "builds, unverified on hardware" and get a procedure step. The log records each batch as it landed.

### Improvement log

**Batch 1 (2026-10-11).**

- **#9, NMEA speed overflow.** A test with a 13-digit knots field panicked with "attempt to multiply with overflow" before the fix. The speed is now `checked_mul` and `checked_add`, and an out-of-range speed is a malformed line, as one beyond `u32` already was.
  - `nmea.rs` denies `clippy::arithmetic_side_effects`. Its 17 sites are checked or saturating; `utc` keeps plain arithmetic under an `expect`, with the bound in the reason. `digit` and `unhex` use `char::to_digit`.
  - The other 80 hits in core follow module by module. The lint moves to `Cargo.toml` when the last module is clean.
- **#3, SOS press dropped.** Presses now have their own 4-deep `BUTTON` queue, which the app reads before `APP_EVENTS`, also while unprovisioned.
  - The button task still never blocks. Awaiting a full queue would let a release and a re-press during the wait read as one long hold, which emits `Hold10s` and cancels the SOS.
  - Limit: while the app itself is stuck (finding 2), a press still waits until the watchdog resets the tag, and finding 1 then applies.
  - Seen on the reference kit (procedure 05 step 2, 2026-10-18), under review.
- **#6, IMU interrupt storm.** An impact is posted only when `INT1_SRC` reads back with IA set (`fw_board::lis3dh::impact_fired`, tested).
  - A failed read is retried every 200 ms. The latch holds the impact, so a transient error loses nothing.
  - After 3 consecutive failures (`INT1_SRC_READ_ATTEMPTS`, an initial guess) the accelerometer is reconfigured, which clears the latch. That loses the pending impact, and crash detection falls back to the plain STOPPED → PRE_ALERT path (spec 7.4).
  - Run on the reference kit (procedure 05 step 4, 2026-10-18): one knock could give two impact lines; the `impact_refractory` fix is not yet rechecked (`docs/procedures/findings.md`, item 2).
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

**Owner decisions (2026-10-11).** Builds and host tests green; every firmware item is unverified on hardware until procedure 05 steps 1, 2, 5 and 6 run.

- **#1, resume.** `Machine::resume` and `Machine::retained` in core; `TagApp::resume`, and `Action::Retain` emitted when the retained state changes and again before every `Transmit` until `TagApp::retained_written` confirms it, as for the seq (a failed SOS-entry write must not leave the next brownout to lose the SOS). `Retained::after` applies the start rule. The firmware reads POWER.RESETREAS once in `main`, keeps the record under key 3, writes back the filtered state at load, and clears it before soft off.
  - Tests: a resumed SOS transmits at once with its SEEN and impact flags; a resumed session waits in STOPPED; RIDING and STOPPED never rewrite the record; `Retain` precedes the transmission and follows SEEN levels; an unwritten record is requested before every transmission until the flash recovers; the start table; the record's CRC.
  - The panic handler resets at once instead of panic-probe's HardFault and watchdog; a nested panic skips the log. flip-link is in the dev shell and links fw-tag: the stack now ends at 0x20000000, below `.bss`.
- **#2, radio.** `with_timeout` around `prepare_for_tx`, `tx` and `prepare_for_rx`; a re-init through `LoRa::init` after 3 consecutive errors; a failed re-init parks the task busy. The watchdog checks the radio's busy age. `radio_task` and `fatal` are `-> !` in both firmwares.
- **#4, seq.** `TagApp::persisted` confirms a write. Until then each `Transmit` follows a repeated `Persist`; a test fails the flash for an SOS's first 4 transmissions and checks the request before each, and none after recovery. `SEQ_RESERVE_STEP` is 64.
- **#5.** `Pattern::NotReady`, 3 × 600 ms.
- **#7.** The hardware timeout is 5 s and the feed's stall limit 5 s. The application age is kept in wrapping `u32` milliseconds, since the M4 has no 64-bit atomics.
- **#8.** The GNSS task re-sends its configuration after 4 consecutive silent periods.
- **#10, modem.** The heartbeat now comes only from radio progress: a successful RX set-up, a received packet or a completed TX. Under steady traffic RX is never set up again, so a set-up alone would starve it. 3 failed set-ups re-initialise the SX1262.
- **Behaviour.**
  - `Press::Hold1s` comes from the button classifier on a release between 1 s and 3 s; tests cover both bounds and the debounce at 3 s.
  - The ALERT motion clear is removed, and the transition tests now check that an hour of riding leaves ALERT standing.
  - `percent_from_mv` returns 255 below `BATTERY_FLOOR_MV`.
- **`Effects`** holds `MAX_EFFECTS_PER_STEP` (4): a press gives at most 3 effects, an automatic transition 2, plus one pre-alert buzz. Pushes go through `emit`, whose `debug_assert!` the transition, property and simulator tests exercise. `ActionBuf` pushes already return `BufferFull`.
- **Checks.** `just vectors-check` clean, since no frame byte changed. `just regression` passes every threshold, including with ALERTs that no longer clear on motion.

**Deviations and splits (2026-10-11).**

- **R2.** Every firmware `loop` carries a `p10: allow R2` comment with its reason: task loops for the firmware's life, park loops that wait for the watchdog, per-connection USB loops, `wait_ack` under its caller's timeout, and the System OFF `wfe`. The tag `radio_task` and both `fatal`s are `-> !`, and so are the modem's `radio_task`, `run` and `fatal`.
- **R4.**
  - The modem's `run` went from 142 to 74 lines. Bring-up, RX set-up with the re-init, frame forwarding, CONFIG and TX admission are now functions. The rest is the select loop, with a `p10: allow R4` deviation.
  - The tag's `main` is not split. It is a linear bring-up that moves pins out of `p`, under board features, and helpers would only thread those pins through their signatures. It carries the deviation instead.


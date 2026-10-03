# 0030 — Firmware stack, crate split and pinned versions

Date: 2026-10-03 · Status: Accepted

## Context

Spec 10 asks for Embassy, lora-phy, defmt and probe-rs on the RAK4631, with no SoftDevice. Hardware-independent logic should be testable without a board.

## Decision

- **Three crates**, all outside the host workspace (`rust/Cargo.toml` excludes them), each with its own `Cargo.lock`:
  - `fw-board`: a `no_std` library holding the pin facts (`rak4631.rs`, every fact sourced), plus all hardware-independent logic.
    - The logic covers the button classifier, battery curve, buzzer tables, provisioning console, config record, LIS3DH register plan, u-blox DDC helpers, modem TX admission and the SPI snooping device.
    - It builds for the host (`cargo test`, 32 tests) and for `thumbv7em-none-eabihf`.
    - Feature `lora` adds the shared SX1262 construction helpers (lora-phy).
  - `fw-modem` and `fw-tag`: the binaries. Each has `.cargo/config.toml` (target, `probe-rs run --chip nRF52840_xxAA`), `memory.x` and `build.rs`.
- **Versions** (resolved and locked; caret requirements in `Cargo.toml`):
  - embassy-nrf 0.11.0 (`nrf52840`, `time-driver-rtc1`, `time`, `gpiote`, `defmt`; the tag adds `nfc-pins-as-gpio`)
  - embassy-executor 0.10.0 (`platform-cortex-m`, `executor-thread`)
  - embassy-time 0.5.1, embassy-sync 0.8.0, embassy-usb 0.6.0, embassy-embedded-hal 0.6.0
  - lora-phy 3.0.1
  - sequential-storage 8.0.2
  - defmt 1.1, defmt-rtt 1.3, panic-probe 1.0
  - cortex-m 0.7.9 (`critical-section-single-core`), cortex-m-rt 0.7.7
- **API differences from the spec's assumptions.** We follow the crates:
  - embassy-executor 0.10 task functions return `Result<SpawnToken, SpawnError>`. A `spawn!` macro logs failures instead of unwrapping.
  - `rand_core` 0.10 `Rng` is implemented by `fw_board::rng::SplitMix64`, which is seeded from the nRF RNG. embassy-nrf only implements rand_core 0.6.
  - `sequential-storage` 8 needs `Cache::new_uncached()`; `Uncached` alone is not a `CacheImpl`.
- **Lints.** As in `beacon-core`, clippy denies `unwrap_used`, `expect_used` and `panic` in all firmware code. `unsafe_code` is denied (`forbid` in `fw-board`).
- **USB IDs.** USB uses the pid.codes test VID:PID 1209:0001. A registered PID is needed before units leave the lab.
- **Flashing.** probe-rs over SWD with a Raspberry Pi Debug Probe or RAKDAP1. This overwrites the factory UF2 bootloader and SoftDevice; the restore path is `docs/procedures/01-flashing.md`.

## Consequences

`cargo test` in `rust/fw-board` exercises everything that does not need silicon. The binaries are checked by building and running clippy, and on hardware by Giorgio through the M6 procedures.

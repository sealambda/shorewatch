# 0005 — Core API shape, time base and pinned crates

Date: 2026-10-03 · Status: Accepted

## Decision

- **Time:** `Instant` and `Duration` are u64 milliseconds with saturating arithmetic. The modem protocol keeps its u64 microsecond clock, and the duty ledger works in microseconds.
- **TagApp API** (spec 9 sketch, adjusted as the spec allows):
  - `Event` gains `Battery { percent }`.
  - `Action` gains the informational `StateChanged` and `SeenAccepted`.
  - `TagApp::new` returns `Result` and rejects non-tag IDs.
  - `handle` returns `Err(SeqExhausted)` once the sequence space is used up; actions already pushed stay valid.
  - Callers run `handle` at least once per second and at `next_tx_at()`.
- **Randomness:** `rand_core` 0.10 deprecates `RngCore` in favour of `Rng`. Core takes `&mut impl rand_core::Rng`.
- **Crypto:** RustCrypto `aes` 0.9, `ctr` 0.10 and `cmac` 0.8, all on `cipher` 0.5. CTR uses `Ctr32BE` with the spec 6.4 counter block. Its last byte starts at 1, so it matches the one-byte block index for up to 255 blocks, and v0 bodies are a single block.
- **Pinning:** `rust-toolchain.toml` pins Rust 1.99.0 with the `thumbv7em-none-eabihf` target. Cargo.lock is committed for the host workspace and each firmware crate.
- **Lints:** `beacon-core` denies `unwrap_used`, `expect_used` and `panic` and warns on `indexing_slicing`; tests opt out explicitly.
- **COBS:** a run of 254 non-zero bytes at the end of a message gets a trailing `0x01` code byte. That is valid COBS and decoders accept it. No v0 message is long enough to hit this.

## Consequences

`beacon-core` builds for `thumbv7em-none-eabihf` with no allocator. The same API serves the simulator, which drives hundreds of tags synchronously.

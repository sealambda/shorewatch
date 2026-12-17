# 0100 — Crates or our own code: what was measured and what changed

Date: 2026-10-11 · Status: Accepted (Giorgio asked for the swaps and fixes, 2026-10-11). Since 2026-12-16 every tag image links both GNSS receivers (ADR 0038), so `just fw-build` no longer checks that the M10 image links nothing of `nmea`

## Context

Most of `beacon-core` and `fw-board` is hand-written, and no ADR recorded whether a community crate was considered: spec 9 said "minimal parser" and the code followed. Giorgio asked which modules should use a crate instead and which are distinctive enough to publish. The hard limit is firmware flash: a swap may not grow either tag image or the modem image.

Each candidate was wired into the real firmware, built (release, fat LTO, `opt-level = "s"`, `thumbv7em-none-eabihf`) and compared on whole-image flash (vectors + `.text` + `.rodata` + `.data`). Baselines: fw-tag `board-wisblock,gnss-l76k` 150,584 B, fw-tag `board-rev-a,gnss-m10` 153,216 B, fw-modem 61,280 B. Decoders were also run against our test corpus, the fuzz seeds and random input.

| Module | Incumbent | Flash if swapped | Finding |
| --- | --- | --- | --- |
| `nmea` | `nmea` 0.8.0, `nmea0183` 0.6.0 (plus four smaller no_std crates) | +23,300 B / +25,960 B | Every no_std crate parses floats (ADR 0038). Both credible ones pass NaN, inf, lat 91°, minutes ≥ 60 and negative speed through as data; `nmea0183` ignores RMC status V and has no `$` resync. `tiny-nmea` panicked on 71% of random inputs |
| `ubx` | `ublox` 0.10.0 | +2,700 B (parser only), +8,740 to +41,500 B (with its CFG-VALSET) | It lacks the two M10 SBAS keys we set, its VALSET encoder is one match arm per 609 keys, and three checksum-valid CFG-VALGET frames panic its iterator. Its parser rescans a failed frame, which exposed our resync loss (ADR 0101) |
| `buf::ArrayVec` | `heapless::Vec` 0.9 (already linked) | −448 / −448 / −4 B | Same semantics, raw slots instead of `[Option<T>; N]` |
| `crypto::verify_mic` | `digest::Mac::verify_truncated_left` (already linked through `cmac`) | not measured, no new code | Constant-time compare from the RustCrypto crates instead of a hand-written fold |
| `fw-board::text::TextBuf` | `heapless::String` | +16 / +32 / 0 B | Drops an oversize write whole; ours truncates on a character boundary |
| `airtime` | `lora-modulation` 0.1.5 (already linked) | +88 / +96 / −172 B | Disagrees on 1.23 M of 2.46 M parameter sets: it truncates the symbol time to whole µs, returns one payload symbol group for a zero-length payload at SF11/12, and fixes bandwidth to an enum |
| COBS in `modem_proto` | `cobs` 0.5.1, `corncobs` 0.1.4 | +8 to +252 B | They change frozen bytes (below) |
| CRC-16 in `modem_proto` | `crc` 3.4 | −8 to +516 B | Identical output, no smaller |
| `duty`, `replay`, `geo`, `time`, `fw-board` RNG, button, console, LIS3DH, battery, config | various | — | The candidates need `std` or a global time driver, panic on overflow (`fugit`), poll at a fixed rate, or add flash |

Serde is not needed in the firmware. It is in the firmware lockfile only as a transitive dependency, and postcard for the config record would change a frozen flash format.

Two findings were in our own code:

- **The provisioning console linked float parsing.** `console::parse_e7` parsed `zone add` coordinates as `f64`. That parse is the only one in the firmware and links about 12 KB of `core::num::dec2flt` (symbol size).
- **No vector covers the COBS tail case.** When a message ends in exactly 254 non-zero bytes, our encoder writes a trailing `0x01` group (256 bytes) where canonical COBS stops at 255. Both decode to the same message, and the station's Elixir encoder matches ours, so it is part of the frozen modem format. The crates above write the canonical form, and no committed vector would have caught a swap to them.

## Decision

- **`buf::ArrayVec` becomes `heapless::Vec`.** `beacon-core` depends on `heapless` 0.9 (no default features); `buf.rs` keeps the `ArrayVec` name as an alias so call sites do not churn, and `drain()` becomes `drain(..)`.
- **`crypto::verify_mic` uses `Mac::verify_truncated_left`.** The `mic.len() != MIC_LEN` guard stays: the crate accepts tags of 1 to 16 bytes, and without the guard a 1-byte MIC would pass one time in 256.
- **Console coordinates are parsed as integers.** `geo::parse_deg_e7` reads `[+-]digits[.digits]` into 1e-7 degrees, rounding half away from zero at the eighth decimal. The NMEA parser's integer decimal helper moves to `geo` and both use it there, so the M10 image still links nothing of `nmea` (ADR 0038; `just fw-build` checks it). Exponents, `inf` and `NaN` are no longer accepted; spec 10.3 already says decimal degrees, and `beacon-provision` writes `{:.7}`.
- **A modem vector covers the 254-byte COBS tail.** The format is unchanged, so no version bump; the vector pins it.
- **Everything else stays.** The table above is the record of why. `nmea` is the one module that would be worth publishing on its own; `duty` would fit lora-rs better than a crate of its own. Neither is published: the licence stays closed (ADR 0002).
- **Upstream reports are written down, not sent.** `docs/upstream.md` lists each bug report and contribution with its reproduction. Nothing goes out until Giorgio decides.

## Consequences

- Flash, measured at equal build paths: fw-tag `board-wisblock,gnss-l76k` 150,640 → 132,632 B (−18,008 B), fw-tag `board-rev-a,gnss-m10` 153,320 → 136,392 B (−16,928 B), fw-modem 61,392 B (unchanged). Most of it is the float parsing the console no longer links.
- `beacon-core` gains `heapless` (with `hash32`, `stable_deref_trait` and `byteorder`) on the host side too; the firmware already linked it.
- `fw-board/src/snoop_spi.rs` stays until lora-phy releases lora-rs #487 and #495 (both merged on main, unreleased: crates.io has 3.0.1 from July 2024). See `docs/upstream.md`.
- A later swap candidate needs the same evidence: a whole-image flash delta on all three images, and a differential run against our decoder.

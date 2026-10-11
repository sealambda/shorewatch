# Upstream: reports and contributions we could send

Found while measuring crates against our own code (ADR 0100). **Nothing here has been sent.** Each item goes out only when Giorgio decides, and a pull request goes through git-ops like any other. The licence is still closed (ADR 0002), so offering our code needs a licence decision first.

Inputs in `f("…")` form below are NMEA bodies framed with a correct checksum and `\r\n`.

## lora-rs (lora-phy, lora-modulation)

Repository: <https://github.com/lora-rs/lora-rs>.

1. **Ask for a lora-phy release.** crates.io still has 3.0.1 (2024-07-11). Main has merged:
   - #487 (2026-09-23): `rx()` returns `RadioError::CrcError` / `HeaderError` instead of the frame;
   - #489 (2026-09-23): a bad frame in an RX window is a window timeout (LoRaWAN adapter only);
   - #495 (2026-10-06): packet RSSI/SNR in quarter dB.

   Our stake: `fw-board/src/snoop_spi.rs` exists only to see CRC errors and packet status through lora-phy 3.0.1, and it depends on lora-phy's internal `[Write, Read, Read]` SPI sequence. After the release, delete it and use embassy-embedded-hal's `SpiDevice`. Our RX loops must then treat `Err(CrcError | HeaderError)` as "drop and re-arm", never as fatal, so a corrupt frame cannot end an ALERT or SOS RX window early.
2. **Comment on issue #409** ("Access to CRC error state", still open) that #487 resolves it.
3. **Bug: `lora-modulation` 0.1.5 `time_on_air_us`.** Compared with the Semtech formula across 2.46 M parameter sets (10 bandwidths, SF5–12, CR 4/5–4/8, 5 preambles, both header modes, 3 LDRO modes), 1.23 M differ:
   - **The symbol time is truncated to whole µs before multiplying.** Every bandwidth that is not a whole number of kHz (7.81, 10.42, 15.63, 20.83, 31.25, 41.67, 62.5 kHz) comes out short.
   - **`div_ceil` of a numerator ≤ 0 returns 1, not 0.** A zero-length payload at SF12, BW125, CR 4/5, preamble 8, explicit header, CRC on, LDRO on gives 827,392 µs; the formula gives 663,552 µs (8 payload symbols, not 13).
   - **To ask, not a bug:** automatic LDRO switches on at a symbol time ≥ 16,384 µs; our spec 5 uses a symbol time above 16 ms. They disagree at SF8 / 15.63 kHz.
   - **Feature request:** the CRC flag is hard-coded on, the preamble and length are `u8`, and the bandwidth is an enum, so it cannot serve a simulator that takes any `bw_hz`.

   Repro: our `beacon_core::airtime::airtime_us` and the formula in spec 5. The spec values agree for our own configurations (SF7/BW125: 25 B = 61,696 µs, 19 B = 51,456 µs).
4. **Possible contribution: a duty-cycle ledger.** `lorawan-device` and lora-phy have no duty-cycle enforcement, and no `no_std` crate keeps a rolling one-hour airtime window. `beacon_core::duty` (about 100 lines of logic, 61 buckets, `next_allowed`, never under-counts with monotonic time) could be offered to lora-rs. Needs a licence decision.

## ublox-rs (`ublox` 0.10.0)

Repository: <https://github.com/ublox-rs/ublox>. We stay on our own parser (ADR 0100: +2,700 B at least), but these would help everyone on an M10:

1. **Missing M10 keys.** `CfgVal` has no `SIGNAL_SBAS_ENA` (0x10310020) or `SIGNAL_SBAS_L1CA_ENA` (0x10310005), both in UBX-21035062 R03 section 6. `CfgVal` is a closed `non_exhaustive` enum, so there is no way round it: ask for the two keys and for a raw key/value item.
2. **Code size of `CfgValSetBuilder::extend_to`.** It is one match arm per key, 609 of them: 38,910 B on thumbv7em at `opt-level = "s"` with fat LTO, none of it prunable. Encoding a `CfgVal` as key plus raw bytes would make it a few hundred bytes.
3. **`extend_to` panics on a short buffer and corrupts a non-empty one.** It writes `out[4]` and `out[5]` unchecked (`cfg_val.rs:17`), so an output under 6 bytes panics; given a buffer that already holds bytes (`aaaaaa`), it writes the length into the wrong place (`aaaaaa b50a008a…`).
4. **`CfgValGetResponse::cfg_data()` panics on receiver data.** Each of these checksum-valid frames panics while iterating:
   - an L key with value 2 (`unreachable!`): `b562068b090001000000010073100221be`
   - a U4 key with one value byte (index out of bounds): `b562068b09000100000001005240002eb9`
   - an E1 stop-bits value of 9 (`unreachable!`): `b562068b09000100000002005220091887`
5. **Choosing which packets the parser recognises.** Its matcher validates the length of every known packet, and MON-VER validation links `from_utf8`. A feature or user-defined protocol listing only NAV-PVT and ACK would cut most of the +2,700 B.
6. **To mention, not a bug:** with `FixedBuffer<1024>`, a false header claiming 1,000 or 5,000 bytes cost all ten following NAV-PVT fixes in our test (with 128 bytes it kept all ten). A cap on the followed length below the buffer size, as ours does, would help.

Not worth offering: key-width checks. Upstream already checks them at compile time; our runtime check only matters because our keys are plain constants.

## NMEA crates

We stay on our own parser (ADR 0100: +23 KB at least). Reports worth filing, safety-relevant first:

- **`nmea0183` 0.6.0: RMC status is ignored.** `f("GNRMC,120000.000,V,4609.0,N,00921.0,E,1.0,0.0,091026,,,A,V")` (status V, no fix) is reported as a valid fix because only the mode field is read.
- **`nmea0183` 0.6.0: no resync.** A truncated sentence, one without a checksum, or a CR-only ending also loses the next good sentence.
- **`nmea` 0.8.0 and `nmea0183` 0.6.0: float fields are not validated.** Both pass these through as positions:
  - `46nan` minutes → latitude NaN; a caller's `as i32` turns that into a valid fix at latitude 0: `f("GNRMC,120000.000,A,46nan,N,00921.0,E,1.0,0.0,091026,,,A,V")`
  - `46inf` minutes, `461e1` exponents, negative minutes `46-5.0`;
  - minutes ≥ 60 (`4660.00000`), latitude 91° (`9100.00000`), longitude 181° (`18100.0`);
  - course 360.0, negative speed, speed `9999999999999.999` knots.
- **`nmea` 0.8.0: framing is lenient.** It accepts a 3-character checksum (`$GPTXT,01,01,02,MA=CASIC*272`), a control byte under a valid checksum, mode `AA`, 300 satellites, and lines up to 102 characters (NMEA 0183 caps them at 82 with CR LF).
- **`nmea` 0.8.0: rejects sentences receivers send.** A GGA with every field empty (`f("GNGGA,,,,,,,,,,,,,,")`, an L76K cold start), an RMC with an empty status, and the leap second `235960.500`.
- **`tiny-nmea` 0.1.0 panics on almost any input.** `unwrap` on a non-hex checksum (`lib.rs:15`) and `len() - 4` underflow on short input; the empty string panics. 3,539,132 of 5,000,000 fuzzed inputs panicked.

**Possible contribution: publish `beacon_core::nmea` as its own crate.** It is the one module that is clearly different from what exists: integer-only (exact to 1e-7°), every field range-checked, byte streaming with `$` resync, about 2.2 KB in the image, fuzzed and property-tested against a float oracle. Its limit: it decodes RMC, GGA and TXT and only classifies other sentences. To split it out, `Rmc::to_fix`, `hdop_from` and `GGA_MAX_AGE_MS` (the only users of `Fix` and `params::NmeaAccuracy`) stay in `beacon-core`; the parser, the field parsers, `write_sentence` and the property tests move. Needs a licence decision.

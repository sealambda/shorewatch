# 0101 — The UBX parser rescans a failed frame

Date: 2026-10-11 · Status: Accepted (Giorgio asked for the fix, 2026-10-11). Amends ADR 0037. Unverified on hardware until the M6 procedures run.

## Context

ADR 0037 capped a UBX length at 512 bytes (`MAX_SKIP_LEN`): above it the header is false and the parser resyncs at once; up to it the parser follows the length, and skips the frame whole if it is longer than it keeps (`MAX_PAYLOAD`, 100 bytes).

Comparing our parser with `ublox` 0.10.0 (ADR 0100) showed the gap that leaves. After lost bytes, a `B5 62` inside a payload read as a header with a length up to 512 swallows the real frames behind it, and each one is lost:

| False length | NAV-PVT fixes kept of the next 10 |
| --- | --- |
| 100 | 8 |
| 300 | 6 |
| 511 | 4 |
| above 512 | 10 |

At 1 Hz that is up to 6 s without a fix after one UART overrun on rev A, a fifth of the 30 s STOPPED timer (spec 7.4). `ublox` keeps all ten: it buffers the frame and, when it fails, rescans the buffered bytes after the false sync.

## Decision

- **The parser keeps the bytes of the frame it is reading**, from its `0xB5`, at most one whole frame: `MAX_PAYLOAD` + 8 bytes.
- **A frame that fails is rescanned from the byte after its `0xB5`.** It fails on a bad checksum, or at once when the length is above `MAX_PAYLOAD`, since such a frame can never be delivered. Each failure counts in `errors`, as before.
- **`MAX_SKIP_LEN` goes.** Genuine messages longer than `MAX_PAYLOAD` (NAV-SAT, MON-VER; neither is enabled, spec 21.5) are no longer skipped whole: their bytes are scanned like any other. A frame inside such a payload decodes only if its own Fletcher checksum holds.
- **`push` still takes one byte and returns at most one message.** When a rescan finds a message with bytes still behind it, those bytes are scanned on the next `push`. A second message recovered from the same rescan therefore comes out with the next byte: a few milliseconds later while the receiver is sending, or with the next epoch, about 1 s, if it has gone quiet.

## Consequences

- A frame behind a false header comes out when the false frame fails, at most `MAX_PAYLOAD` + 8 bytes after the false sync. While NAV-PVT keeps flowing that is a few milliseconds; if the receiver goes quiet first, the frame waits for the next epoch's first bytes, about 1 s. Before this ADR it was lost.
- RAM: the parser holds 109 bytes of frame instead of a 100-byte payload.
- CPU: each byte can be scanned again once per false sync before it, at most `MAX_PAYLOAD` + 8 times. Only lost bytes cause rescans. The scan loop in `push` is bounded by a decreasing measure, stated in the code (Power of Ten rule 2, ADR 0039).
- Mutation testing on the change: 50 caught, 0 missed, 2 timeouts. Both timeouts break that measure (`drop_front` made a no-op, and `<` made `<=` in the loop condition), so the tests hang instead of failing.
- The guarantee is now "a false header loses no frame that starts after its `0xB5`". `rust/core/src/ubx.rs` tests it for false lengths of 0 to 600, 0x7FFF and 0xFFFF; `core/tests/props.rs` tests it after arbitrary garbage and a false header of any length, and the `ubx` fuzz target covers arbitrary input.
- The firmware still resets the parser after `GNSS_SILENCE` (ADR 0037); the reset drops any bytes waiting to be rescanned.

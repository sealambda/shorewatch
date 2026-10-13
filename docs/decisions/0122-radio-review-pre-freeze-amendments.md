# 0122 — Radio review, before the freeze: a "resolved remotely" flag, an extension type, a repeated first distress frame, boosted RX

Date: 2026-10-13 · Status: Accepted 2026-10-13 by Giorgio (the section 25 recommendations) · Amends spec 6.1, 6.2, 6.6, 7.6, 7.8, 10 and 14.2 under [0111](0111-v0-open-until-a-frame-leaves-ci.md)

## Context

The radio protocol review (spec 25) listed what is free to change only until v0 freezes at the first M6 flash, and what is cheapest to change before M6:

- **A forged or mistaken SEEN level 3 cancels a real SOS (25.2 F8).** Any holder of the community key can send one. The tag leaves SOS or ALERT (7.2), and the station auto-resolves its alert with "SOS cancelled or resolved on tag" (14.7). Neither the operator nor the station can tell that resolution from the rider's own cancel.
- **The 4-bit message type has ten free values** (6.1). An open protocol (25.6) would run out of them.
- **The first frame of an emergency is lost about one time in five at 30 riders** [calc, pure ALOHA], and the next one comes 5 s later.
- **The downlink is about 10 dB weaker than the uplink (25.2 F1).** Part of that is the tag receiving without the SX1262's boosted gain.

## Decision

### A "resolved remotely" flag (flags bit 6)

- **The tag** sets `resolved_remotely` when a SEEN level 3 ends its SOS or ALERT (7.2 row 3).
  - It sends the flag in every following frame. It clears it on entering ALERT, SOS or IDLE.
  - It does not clear on RIDING or STOPPED, because the resolution itself lands there. The next beacon can be up to 15 s away, and frames get lost, so the flag must outlive the first state change.
  - It is not retained across a reset (10.6), because the station latches it (below).
- **The station** latches a `remote_resolution` condition per emergency episode (ADR 0071):
  - it raises one when a frame with the flag arrives and this station did not send SEEN level 3 in the episode the tag has just left;
  - the condition holds until the tag starts a new episode or an operator resolves it, so the alert never clears itself;
  - level ALERT, "SOS or ALERT resolved by another device: confirm with the rider or the boat".
- **A legitimate level 3 from a mobile responder raises it too.** That is accepted: the operator should know a rescue was closed elsewhere, and v0 has no RIB.

### An extension message type

Type 0xF is reserved: a later version puts the real type in the next byte. Receivers already drop an unknown type, so this costs no code. Types 0x6–0xE stay plainly reserved.

### The first emergency frame goes out twice

- After a transmission sent at once on entering or resuming SOS or ALERT (7.6), the tag schedules one repeat:
  - at the first frame's start + airtime + `rx_close_after` (the end of its RX window) + a uniform delay of up to `emergency_repeat_spread`;
  - `emergency_repeat_spread` is 1 s (*initial guess*), so at SF7 the repeat starts 1.56–2.56 s after the first.
- The repeat never falls inside the tag's own RX window, so it cannot cut off a SEEN in the shore, mobile or relay slot (7.6).
- It is skipped when the first frame was already acknowledged (`seen_received`).
- It follows the duty ledger like any frame. The normal interval follows it.

### Boosted RX gain on the tag

`FirmwareParams::rx_boost`, true (*initial guess*), is about 3 dB on the downlink. Procedure 06 measures its current; set it false if it costs more than about 1 mA.

### Decided not to do now

- **Congestion back-off (25.3 I5).** In the 30-rider wind drop (40 runs), about 27 tags per run reach ALERT. ALERT detection p95 is 10.4 s, SEEN round trip p95 15.2 s, and positions are fresher than 30 s for 96.9 % of rider time. With no stranded rider cancelling: 10.7 s, 16.1 s and 96.9 % [sim]. The channel holds at 30 riders, so back-off waits for capacity work.
- **Station TX power stays 14 dBm** for v0 and the pilot, inside the module's assessment (22.2). Most of the 10 dB comes back from boosted RX on the tag, the modem at the mast top (no coax) and mast height. M8 measures the downlink margin. 22 dBm comes with the station's own EN 300 220 test, if M8 shows unacknowledged riders inside the riding area.
- **Manufacturer ID blocks and a keyless distress type** are not frame bytes (25.7). The licence of an open specification is decided with ADR 0002. Until a second maker appears, the manufacturer keeps the registry (ADR 0051).

## Alternatives

- **Accept SEEN level 3 only from shore stations.** It stops a mistaken RIB resolution, not a forged one: a forger with the community key uses a station ID.
- **SEEN level 3 never ends the emergency on the tag.** The owner kept "SEEN level 3 resolves" (7.2). A tag that keeps sending SOS after the rescue costs airtime and a cancel on the boat.
- **The station rule follows the current frame instead of latching.** Alerts auto-resolve when their condition disappears (14.7), so the alert would close at the tag's next state change, possibly before anyone looked.
- **Bit 7, or a body byte.** Bit 6 is the next free one. ADR 0114 noted that bits 6–7 were the last free flag bits; bit 7 is now the last.
- **Repeat 0.5–1.5 s after the first frame**, as spec 25 first wrote. That overlaps the mobile (+900 ms) and relay (+1300 ms) slots, and the tag's radio ends its RX window early for a new command (`rx_window` in `fw-tag/src/radio.rs`).

## Consequences

- **Format.** A new flag bit is an amendment in place under ADR 0111: every committed vector stays valid, because bit 6 was 0. One new vector: a STOPPED BEACON with `resolved_remotely`. `Flags::DEFINED`, both station codecs, `check_vectors.py` and the bench tool accept bit 6.
- **Airtime.** The repeat adds one frame per emergency episode.
- **Code.** `core` (flags, the state machine, the scheduler, the parameters), `fw-tag` (boosted RX), the station (frame flags, a Tracker latch, the rule), vecgen and the vectors.
- **Tests.** A named test for the flag in `transitions.rs` (row 3). Repeat tests in `tag_app.rs`: its timing, skipped when acknowledged, none after a cancel.
- **Procedure 06** gains an RX-current step with boosted gain on and off.

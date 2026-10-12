# 0114 — The alert reason rides in the high nibble of the `state` byte

Date: 2026-10-12 · Status: Proposed · Amends spec 6.2 under [0111](0111-v0-open-until-a-frame-leaves-ci.md), and the retained state of [0039](0039-power-of-ten-review-core-and-firmware.md)

## Context

A station that sees a PRE_ALERT or an ALERT knows the state but not why the tag escalated. Today there are two causes, the stop timer and an impact, and the `impact_detected` flag hints at the second. Pluggable detectors (ADR 0115) add capsize and, with a pressure sensor, submersion. The operator needs to know which one fired: a capsized dinghy calls for a different boat and a different hurry than a wing rider who has stopped. New sports must never change the protocol to say so.

The `state` byte (6.2) uses the values 0–5. Today every decoder (`State::from_u8`, both station codecs and `check_vectors.py`) rejects a value above 5.

## Decision

- **`state` byte = reason × 16 + state.** The low nibble is the state, unchanged. The high nibble is the reason:

  | Value | Reason | Sent in |
  | --- | --- | --- |
  | 0 | none, or not reported | every state; always outside PRE_ALERT, ALERT and SOS |
  | 1 | `stopped_timeout` | PRE_ALERT, ALERT |
  | 2 | `impact` (impact then stillness, or impact then loss of fix, ADR 0008) | PRE_ALERT, ALERT |
  | 3 | `capsize` (ADR 0116) | PRE_ALERT, ALERT |
  | 4 | `submersion` (pressure sensor, ADR 0119) | PRE_ALERT, ALERT |
  | 5 | `manual` | SOS |
  | 6–15 | reserved | |

- **The reason is set when the escalation starts** (entering PRE_ALERT, or SOS) and carried into ALERT. It is cleared on IDLE, ACTIVE (today RIDING) and STOPPED. A rider who cancels a pre-alert and later escalates again gets the new detector's reason.
- **Receivers** read the state from the low nibble and reject a state above 5, as before. They accept any reason. They show a reserved reason as "reason *n*" and never drop the frame for it: a newer tag must not go silent on an older station.
- **`impact_detected` stays.** It means something else: an impact happened and the tag has not ridden since. The reason says what started the current escalation. A rider who crashed, cancelled the pre-alert and then sat still past `T_prealert` sends reason `stopped_timeout` with `impact_detected` set. Both are useful evidence.
- **The retained state** (10.6) stores the whole on-air byte, so a resumed ALERT keeps its reason. The record keeps its length. A record written before this change reads as reason 0.

## Alternatives

- **A 15th body byte for the reason.** It is the clearest layout, and it costs no airtime: a 26-byte frame takes the same symbols as a 25-byte one at SF7, SF8 and SF9 (spec 5 formula: ⌈224/28⌉ = 8 = ⌈216/28⌉ at SF7). But it changes every frame length, every buffer and every vector, and a RELAY of distress becomes 40 bytes. The nibble keeps all of them, and 6–15 leave room for ten more detectors. If the reasons ever outgrow the nibble, the extra byte is the fallback.
- **Flags bits 6–7.** Only four values, and they are the last free flag bits.
- **The station infers the reason.** It can guess a stop timer from speed history, but it cannot see a capsize or a pressure step. This is the case the reason exists for.
- **A reason only in ALERT.** PRE_ALERT already shows as WATCH at the station (14.2). Knowing the reason then gives the operator the minutes the cancel window buys.

## Consequences

- **Every committed vector stays valid.** Their `state` bytes are 0–5, that is reason 0, and reason 0 is legal in every state (ADR 0111). New cases come with the code: PRE_ALERT `stopped_timeout` (0x13), ALERT `impact` (0x24), SOS `manual` (0x55), an ALERT with reserved reason 15 (accepted), and a state of 6 with reason 0 (rejected).
- The tag fills the reason from the cause the machine already records (`Cause::StopTimer`, `Cause::ImpactStillness`), so wing and kite need no detector refactor to send it.
- **Station:** the decoded frame carries `reason`, the tag-alert and tag-pre-alert cards name it ("ALERT: capsized"), and the marker's icon follows it (14.4). `alerts.rule` is unchanged.
- **Replay** (spec 13) lists the reason of every alert, so the Pareto sweep can be split per detector.
- Spec 6.2, 6.6, 7.8, 10.6, 13, 14.2, 14.4, 17 and README.

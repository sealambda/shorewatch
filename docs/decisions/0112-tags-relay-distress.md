# 0112 — Tags listen and relay distress (mayday relay)

Date: 2026-10-12 · Status: Proposed, amended 2026-10-15 (History) · Reverses the spec 2 non-goal "tags relaying for each other" and amends the spec 2 principle "Tags only broadcast", spec 15 rule 6, spec 7.6 and 10.6 (RX only in windows), and ADR 0006 (the twin's `GET /state` reports relays)

## Context

A rider in trouble at the edge of coverage, or behind a headland, is the case the system handles worst: lost contact is the only alarm, and it says nothing about the rider's state. Often another rider nearby is still in range. Giorgio ranked "tags relay distress" first in the multi-sport review.

Spec 2 lists "tags relaying for each other" as a v0 non-goal and says "Tags only broadcast". Spec 15 rule 6 reserves message type 0x4 RELAY for a mobile responder rebroadcasting a tag the shore has lost, "specified later". Tags receive only in RX windows after their own ALERT or SOS frames (7.6), and the 10.6 watchdog treats a radio operation older than 5 s as wedged.

## Decision

### Who relays what

- **Tags receive continuously** in every state while the battery is at or above `critical_battery_pct` (5%). Below it they go back to RX windows after their own emergency frames, and do not relay. Transmissions interrupt reception. The radio task restarts RX at least every 30 s, as the modem does (10.5), so the watchdog sees progress.
- **Only distress is relayed**: SOS frames and BEACON frames in state ALERT. Never other BEACONs, never PRE_ALERT. Nothing floods.
- **Only while unacknowledged.** A tag relays tag X only while:
  - X's frames lack `seen_received`;
  - and it has not heard a SEEN for X in the last `relay_ack_hold` (30 s, initial guess). A SEEN that never reached X therefore stops relays only for that long.
- **Relayers.** A tag relays only when:
  - it is not in ALERT or SOS itself: its own frames come first;
  - it has heard the distress frame directly, not through a RELAY, unless a second hop is allowed (below).
- **One hop.** `relay_hop_limit` is 1. The format allows `hops` = 2, and receivers accept it, but tags do not relay a RELAY yet: a second hop has no acknowledgement path. The second relayer never hears X, so it cannot time the relay slot, and the first relayer would hear the station's SEEN only inside a RELAY. When that path is specified, a tag that heard X only through a RELAY with `hops` = 1 may relay it at `hops` = 2, up to a configurable limit of 2. The inner frame is always the original, never a nested RELAY.
- **Any device may relay.** Tags, mobile responders and future devices all use the same frame. Shore stations do not relay.

### When it transmits

- **Listen for the answer first.** A candidate relayer waits until X's RX window has closed: the frame's `rx_done` + 1500 ms (7.6). The station's SEEN goes out at + 400 ms and a mobile's at + 900 ms. A relayer that hears either knows X was heard, and does not relay.
- **Random backoff with suppression.** It then waits a uniform random delay in [0, `relay_backoff_max`) (2 s, initial guess). It cancels if, before its turn, it hears any of:
  - a RELAY of the same (`src_id`, `seq`);
  - a SEEN for X;
  - a frame of X carrying `seen_received`.
  With ADR 0113, a tag that hears the station draws from the first half of the range, so a covered relayer usually wins.
- **Rate limit per source.** At most one relay of X per `relay_min_interval` (15 s, initial guess), against X's 5 s distress interval. The duty ledger can refuse a relay. A refused relay is dropped, not deferred: a later frame of X carries a newer position.

### Acknowledgements go back

- The tag whose RELAY a shore station or mobile responder answered relays that SEEN once. It knows the SEEN is the answer to its own RELAY: the SEEN's `target_seq` is the seq of X's frame it last relayed. Suppression usually leaves one relayer per frame of X, so usually one tag passes the SEEN back; in a dense crowd it does not (Open). It sends it in the **relay slot**: X's next frame's `rx_done` + 1300 ms ± 50 ms. That is after the station (+ 400 ms) and mobile (+ 900 ms) slots, so it collides with neither. The frame takes about 72 ms at SF7 and ends before X's RX window closes at + 1500 ms. If X's next frame already carries `seen_received`, it sends nothing.
- **X accepts a relayed SEEN.** The SEEN inside a RELAY passes the same checks as a direct one (7.8): the inner sender must be a shore station or a mobile responder. A relayed SEEN keeps its `responder_kind`, because the relayer only carries it. Kind 3 (rider tag) stays reserved.

### The relaying rider is told

The relaying tag plays `NearbyDistress` on its first relay of X (2 long beeps, initial guess), and again at most every 60 s while it keeps relaying X. The vibration motor joins once its driver lands (ADR 0119). Showing the bearing on a phone or watch comes later, over BLE, and has to be squared with ADR 0052 ("BLE never carries safety traffic") first.

### The RELAY frame (type 0x4, spec 6.7)

```
header (7, cleartext): ver_type = 0x04, src_id = the relayer, seq = the relayer's seq
body (encrypted):      hops u8 | rssi_dbm i8 | snr_db_x4 i8 | inner frame, verbatim
MIC (4)
```

- **Inner frame.** The original SOS, ALERT BEACON or SEEN, byte for byte, with its own header and MIC. A RELAY of distress is 39 bytes (82.2 ms at SF7), and a RELAY of a SEEN is 33 bytes (71.9 ms).
- **`rssi_dbm` and `snr_db_x4`** say how well the relayer heard the inner frame. Both saturate.
- **Receivers:**
  - verify the wrapper's MIC, then the inner frame's MIC;
  - drop a RELAY whose inner frame is not one of the three kinds above, or is itself a RELAY;
  - dedupe on the inner (`src_id`, `seq`), so the original and every copy count once.
- **Encrypting the body as well**, inner frame included, keeps one codec path for every type. It costs no extra byte.

### Seq gaps

Relays use the relayer's own seq. Receivers count every frame accepted from a sender, RELAYs included, when they compute seq gaps (weak link 14.7, survey `seq_gap` 14.8). So a relay fills the relayer's sequence instead of looking like a lost beacon. A lost relay is a real loss on that link, but the gap cap counts beacons, so it is counted only within the cap: relay losses are undercounted, the safe side for an INFO rule.

### At the station

- **The RELAY is the relayer's frame.** It updates R's replay window, last seen and link statistics. It carries no state, so R's expected interval (ADR 0090) follows R's newest frame that does.
- **The inner frame is X's frame.** It updates X's replay window, state, position, rules and silence clock. It carries the label "via R" with R's RSSI and SNR, and adds nothing to X's link history: it says nothing about X's own link.
- **The survey export** keeps only direct frames.
- **The Responder answers a relayed distress** exactly as a direct one, at the RELAY's `rx_done` + 400 ms, targeting X's inner seq.

## Alternatives

- **Rebroadcast the original bytes unchanged.** This is the simplest option, and the replay window already dedupes. But receivers could not tell a relay from the original. Link statistics would be credited to the wrong link, and with no hop count, two relayers could ping-pong a frame.
- **SX1262 duty-cycled RX (preamble sniffing).** It would cut the RX current several-fold. But it needs a preamble longer than the sniff period on every frame, so it changes the radio settings and the airtime of all traffic. Revisit if the measured RX current hurts the battery target.
- **Relay only by mobile responders** (the old rule 6). A RIB comes only after an alarm, and the case here is the one where the shore raised none.
- **Every relayer of X passes the SEEN back, with a random backoff.** The relay slot has no room for one: it must follow the mobile slot (+ 900 ms) and end before X's RX window closes (+ 1500 ms). Without a backoff the copies collide (History).
- **Keep relaying after the acknowledgement.** The station would keep getting positions of a tag it cannot hear, at the cost of continuous relay traffic during the rescue. Left as an open question (spec 19).

## Consequences

- **Power.** Continuous RX costs the SX1262's receive current, 4.6 mA in DC-DC mode at 125 kHz (Semtech SX1261/2 datasheet, IDDRX), plus the TCXO. Budget 5–7 mA. The session target in 10 grows from ≤ 40 mA to ≤ 46 mA, about 21 h on 1000 mAh, which is still above the 12 h floor. Unverified until procedure 06 measures it.
- **Downlink almost free.** The 20.6 downlink no longer needs its own RX window after every beacon: tags already listen.
- **FANET coexistence.** One radio hears one configuration at a time. Hearing FANET as well (ADR 0120) would mean time-sharing RX, and that time would be taken from relay listening.
- **Simulator.** Tag-to-tag links at water height, with both antennas low and mount loss at both ends, modelled in batch mode and the twin. A scenario has a distressed tag out of station range and a rider in range of both. Regression rows cover relay success and the channel load relays add (spec 16).
- **Schedule.** The protocol and the core logic are reopened in M1, the simulator in M2, the station in M5, and the firmware lands in M6. M6 is a [HW] milestone, so this adds scope to the bench. The codec must land before the first M6 flash (ADR 0111).
- **Spec changes:** 2, 6.1, 6.6, 6.7, 7.5, 7.6, 7.8, 7.9, 9, 10.1, 10.6, 11, 14, 15, 16, 17, 19 and 20.6.

## Open: suppression in a dense crowd

The `relay-mass-event` simulation (spec 11.9, 16) shows that suppression fails when many covered relayers hear X. About 20 tags drew from the same 1 s half of the backoff, and nine relayed X's frame within 250 ms of each other. Their 82 ms RELAYs overlapped, so no tag heard a clean one to cancel on. All of them then held the station's answer and passed it back in the same slot, where the copies collided at X. X stayed unacknowledged for up to minutes, and relays filled up to 2.5% of channel time in the worst of 20 runs, against the 2% row in spec 16 (about 1.2% pooled over the runs).

Candidates, none adopted. Each touches ADR 0113's "covered goes first":
- **Weakest first:** a backoff ordered by the RSSI at which the relayer heard X, plus a little jitter. Contenders spread out by distance, and a far relayer, which extends coverage most, goes first. Meshtastic orders its rebroadcasts the same way.
- **Listen before talk** (spec 25.3 I6): defer while a preamble is on air.
- **A wider window,** bounded by X's 5 s interval: the RX window closes at + 1.5 s, so the backoff can grow to about 3 s.
- **Relay with a probability** below 1 when many tags are in range.
- **Pass the SEEN back until acknowledged,** as ADR 0009 does for responders. One trial run cut the worst run to 2.05% and most SEENs reached X within 30 s. But the same holders still collide in the same ±50 ms slot, so it eases the symptom, not the cause.

Relay timing is tag behaviour, not frame bytes, so a field update can change it after v0 freezes (ADR 0053). Until a candidate is chosen, the channel-load row is report only.

## History

- 2026-10-15: amended after the `relay-mass-event` simulation. In a crowd, X's frames are relayed in turn by different tags, because each one waits `relay_min_interval` before relaying X again. When every tag that had relayed X passed the station's SEEN back, their copies collided at X in the fixed relay slot. X stayed unacknowledged for minutes, and relays took up to 4.9% of channel time in the worst run, against the 2% row. Now only the relayer whose RELAY was answered, the one whose last relayed seq matches `target_seq`, passes the SEEN back. That brought the worst run to 2.5%; the rest is the open question above.

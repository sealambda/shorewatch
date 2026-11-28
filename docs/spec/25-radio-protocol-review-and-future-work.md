## 25. Radio protocol: review findings and future work

A review of the radio protocol (2026-10-13): how well it uses LoRa, the alternatives, capacity, range, how to stress-test it, and what an open protocol would take. **Only what an ADR adopts is decided.** ADR 0122 adopted I2, I4, I13 and I15, and decided against I5 and I3 for now (marked below). The rest is the backlog, and section 19 points here.

Every number carries its source:
- **[sim]**: `beacon-sim` with its initial guesses (ADR 0010, 0013);
- **[calc]**: a hand calculation, with the formula given;
- **[unmeasured]**: an estimate, to be confirmed on hardware (M6, M8).

### 25.1 What holds up

- **The sub-band.** 869.40–869.65 MHz is the only EU 868 MHz band with 500 mW ERP and a 10 % duty cycle. LoRaWAN's default channels at 868.1–868.5 MHz allow 25 mW and 1 %.
- **SF7.** Inside 3 km the channel runs out of time long before the link runs out of margin (ADR 0010). A higher SF only adds airtime.
- **ALOHA with capture, confirmed by hand [calc].** 30 riders at 15 s offer G = 30 × 61.7 ms / 15 s = 0.123. Pure ALOHA gives e^(−2G) = 0.78, and the simulator's capture rule lifts it to 0.85 [sim].
- **Answer until acknowledged (ADR 0009).** It cut SEENs by 99 % in the wind-drop scenario. It is the most important MAC rule so far.
- **Fixed responder slots** (+400, +900 and +1300 ms, ±50 ms) and **position age as the gate** (ADR 0013), not per-frame delivery.
- **The format is not the bottleneck.** Almost every capacity lever in 25.3 is timing or station-side and changes no frame byte. Only the items in 25.7 need a decision before v0 freezes when the first unit leaves the lab (ADR 0111).

### 25.2 Findings

**F1. The downlink is the weaker link, by about 10 dB [calc].**
- The station transmits at 14 dBm, to stay inside the RAK4631 module's assessed 13.26 dBm (22.2), against the tag's 22 dBm.
- The tag's SX1262 receives without boosted gain (`sx1262_config(false)` in `fw-tag/src/radio.rs`). The modem receives with it. Boosted gain is worth about 3 dB; its current cost is +0.7 to +2 mA depending on the source, so check the Semtech datasheet before deciding.
- In the "likely" row of F3, the uplink allows about 140 dB of path loss and the downlink about 130 dB: about 11 km against 6 km over flat water.
- SEEN, SHORE, "covered" (7.10) and relay ranking (7.9) all ride on the downlink. Riders between about 3 and 5 km would be heard but never acknowledged.

**F2. The mass event, not steady riding, sets the capacity [calc].** Success per frame is e^(−2G), with G = N × airtime / interval.

| Load, one channel, SF7, 25-byte frames | G | Frames through |
| --- | --- | --- |
| 30 riders at 15 s | 0.12 | 0.78 (0.85 with capture [sim]) |
| 10 tags in ALERT at 5 s | 0.12 | 0.78 |
| 30 tags in ALERT at 5 s | 0.37 | 0.48, before SEENs, relays and the other riders' beacons |
| 30 tags in ALERT at 5 s, at SF9 | 1.23 | 0.08 |

There is a positive feedback loop here:
1. More alerts mean shorter intervals.
2. Shorter intervals mean more collisions.
3. More collisions mean lost contact on bystanders, which means more station alarms.

**F3. Range over water [calc].** These are two-ray plane-earth figures, PL = 40 log10(d) − 20 log10(h_t · h_r), capped at the radio horizon 4.12 (√h_t + √h_r) km. Inputs:
- the station mast is 12 m with a 3 dBi antenna and 1.5 dB of cable;
- the tag transmits at 22 dBm into SF7, with a sensitivity of −124.5 dBm.

The wearable's total loss (body, enclosure, polarisation) is the largest unknown [unmeasured].

| Tag loss (antenna, body, polarisation) | Head height (1 m): 15 dB margin / fringe | In water (0.3 m): 15 dB margin / fringe |
| --- | --- | --- |
| −3 dB (the simulator's mount loss) | 6.2 / 14.6 km | 3.4 / 8.0 km |
| −8 dB (likely) | 4.6 / 11.0 km | 2.5 / 6.0 km |
| −15 dB (flat tag, cross-polarised, on the body) | 3.1 / 7.3 km | 1.7 / 4.0 km |

- **Mast height is the cheapest lever, and it helps both directions.** Over water every figure scales with √h_t, so doubling the mast is worth about 6 dB. A 50 m hillside site roughly doubles every figure.
- **SF12 buys about 2× range** at 1.48 s of airtime. That suits a rare distress frame, never beacons.
- **On Lake Como, terrain binds first.** The section 12 run gives a maximum covered distance of 6.5–7.7 km on the placeholder sites.
- **Water** [calc, rough]:
  - Sea water attenuates 868 MHz by roughly 10 dB per centimetre, so `submerged = "drop"` fits the coast.
  - Fresh water loses roughly 4 dB per 10 cm, so a tag a few centimetres under a lake's surface may still get frames through.

**F4. Capacity belongs to a channel within the station's hearing range, not to an area.**
- Everything the station hears loads the channel: neighbouring deployments, visitors (ADR 0051) and Meshtastic nodes.
- A second station on the same channel adds receive diversity, not capacity.
- On one channel at 15 s, about 30–40 riders meet spec 16's 95 % position-age target; 45 riders drop to 94 % [sim].

**F5. The coverage tool barely sees the rider's height on the Como sites.**
- On flat water, `p526.path_loss_db` matches plane-earth within 3 dB for 0.3–1.8 m riders at 1–6 km (check of 2026-10-13). So the model itself handles low antennas.
- The `site-a` run, however, gives a median RSSI of −83.2 dBm at 0.3 m against −82.7 dBm at 1.8 m. Flat water would predict about 15 dB between them.
- The cause is unknown. Suspects:
  - `rx_ground = "dem"` reading the Copernicus DEM over the lake;
  - a least-squares smooth-Earth fit over valley profiles that gives the rider a large effective height.
- Until it is explained, treat the in-water coverage figures as optimistic.

**F6. The simulator disagrees with spec 5, and errs both ways.**
- **Other SFs and bandwidths are treated as orthogonal (11.7).** Real rejection is finite, so a strong interferer on another SF or bandwidth still destroys frames.
- **Meshtastic.** Its EU_868 default is LongFast: SF11, BW250, 869.525 MHz, over our whole channel. A 60-byte packet takes about 0.6 s [calc].
  - The simulator's background traffic is a generic co-channel frame of 100 ms, at a rate of 0 by default.
  - Under the orthogonality rule above, LongFast would count as harmless.
- **MeshCore.** Community sources put its EU/UK "narrow" preset at 869.618 MHz, 62.5 kHz, SF8. That is next to the upper 125 kHz channel of the sub-band. Unverified against its firmware.
- **Fading is optimistic for consecutive losses.** By default, shadowing is drawn independently per frame. Body shadowing, however, follows the rider's heading: a chest tag on a reach away from the station is shadowed for minutes. Lost contact and position age measure exactly those runs of losses.
- **Path loss is pessimistic at short range.** The `log_distance` default (n = 2.8) gives about 11 dB more loss at 3 km than plane-earth.
- **Mount loss.** The 3 dB mount loss may be optimistic against the 5–15 dB that F3 brackets.

**F7. Relay and SHORE existed only in the spec at the review.** Closed since in `core` and the simulator (ADRs 0112, 0113; spec 17 M1 and M2): the three relay rows of spec 16 run. `fw-tag`'s continuous reception and the bench relay check are M6 work.

**F8. A forged SEEN level 3 cancels a real SOS.** Answered by ADR 0122: the `resolved_remotely` flag and a latched station alert.
- Any holder of the community key can send one. Until access-port protection is on (20.8), that includes anyone with a lost tag.
- The tag then leaves SOS or ALERT (7.2).
- The station cannot tell that resolution from the rider's own cancel.

**F9. Jamming goes undetected.**
- A €10 module at its duty cap, or a continuous carrier, takes out the single channel.
- The station would see only mass lost contact.
- STATUS (8) reports CRC errors but not the noise floor or how busy the channel is.

**F10. The station has one modem.** It is a single point of failure for the receive path, and the only radio for SEEN and SHORE.

### 25.3 Improvement ideas

Ordered by cost. None of them changes a frame byte, except I13 and I15.

| # | Idea | Gain | Cost |
| --- | --- | --- | --- |
| I1 | Station antenna: higher gain, higher mast, the modem at the mast top on USB or Ethernet (no coax) | Both directions. About +6 dB per doubling of mast height [calc]; 1–4 dB of cable loss saved | Hardware. A higher-gain antenna can leave the module's assessment (22.2) |
| I2 | Boosted RX gain on the tag. **Adopted (ADR 0122)** | About +3 dB downlink | +0.7 to +2 mA (check the datasheet) |
| I3 | Station TX power 14 → 22 dBm. **Not for v0 (ADR 0122):** only with the station's own test, if M8 shows unacknowledged riders | +8 dB downlink. ERP stays ≤ 27 dBm with a 3 dBi antenna | The station needs its own EN 300 220 test (22.2) |
| I4 | Send the first frame of SOS or ALERT twice, the repeat after the first frame's RX window (0.5–1.5 s apart would overlap the mobile and relay slots). **Adopted (ADR 0122, 7.6)** | First-frame miss at 30 riders falls from about 22 % to about 5 % [calc], and the copies land at different wave phases | One parameter, one frame per episode |
| I5 | Congestion back-off: tags measure how busy the channel is, and stretch non-distress intervals when it is congested. **Not yet (ADR 0122):** in the 30-rider wind drop, about 27 tags per run reach ALERT and positions stay fresher than 30 s for 96.9 % of rider time [sim] | Breaks the F2 feedback loop. Local and deterministic | `core::sched`; needs continuous RX (ADR 0112) |
| I6 | Listen before talk: defer a transmission while a preamble is on air | Fewer collisions between riders within about 1–1.5 km of each other | Free once tags receive continuously. No duty-cycle exemption is assumed |
| I7 | Noise-floor and channel-busy reporting in STATUS, and a station alert "channel jammed or congested" | Answers F9 | Modem `GetRssiInst` sampling; a station rule |
| I8 | A second station modem: space or polarisation diversity (ADR 0082) | Answers F10 and part of F1. A natural home for I10 or I11 | One more RAK4631 or rev B (ADR 0121) |
| I9 | GNSS-timed slots: transmit only on slot boundaries of GNSS time | Slotted ALOHA, e^(−G) instead of e^(−2G): about ×2 capacity [calc] | `core::sched`. Tags without a fix fall back to ALOHA; ALERT and SOS stay unslotted or get reserved slots |
| I9b | Slots derived from the ID (about 200 slots of 75 ms per 15 s) | Close to collision-free for about 200 riders per channel [calc] | Slot clashes between roaming tags need a rule; the station could hand out slots in SHORE, at the cost of the stateless principle |
| I10 | A second 125 kHz channel: 869.4625 and 869.5875 MHz both fit the sub-band | ×2 capacity | Two station modems or an SX1302 concentrator; the RIB needs two radios too. Today's 869.525 MHz overlaps both, so the default moves first (25.8, ADR 0131) |
| I11 | A calling channel and a working channel, as on marine VHF (Ch16): distress, SEEN, SHORE and relays on one, routine beacons on the other. Tags listen only on the calling channel | Mass-event beacons never collide with an SOS. The calling channel can run a slower SF for range at little capacity cost | The largest change: tag radio config per frame type, two station radios. Simulate first: the simulator already separates frequencies |
| I12 | A long preamble on distress and SEEN frames only, with tags sniffing (SX126x duty-cycled RX) | Could bring the relay's 5–7 mA of RX current down to about 1 mA [unmeasured] | ADR 0112 rejected sniffing because every frame would grow. Only the rare frames would. Check that a receiver set for 8 symbols takes a longer preamble |
| I13 | A "resolved remotely" flag (flags bit 6). **Adopted (ADR 0122, 6.2, 14.2)** | Answers F8: the station sees a resolution it did not send | A frame-byte change, free while v0 is open |
| I14 | Faster beacons: SF6/BW125 (36 ms) or SF7/BW250 (31 ms) | ×1.7–2 capacity, for 2.5–3 dB of sensitivity [calc] | The SX1302 datasheet lists SF5–SF12 demodulators (how they are split is unclear); BW250 fills the whole sub-band and overlaps Meshtastic fully |
| I15 | An extension message type: 0xF means "the next byte is the type". **Adopted (ADR 0122, 6.1)** | The 4-bit type space never runs out (25.6) | A frame-byte rule, free while v0 is open |
| I16 | Transmit on surfacing: hold a distress frame until the antenna is out of the water, within a bound. **Dropped (ADR 0139)**: no barometer to tell when it is | More frames survive a crash in waves | Needed a pressure sensor |
| I17 | An 869 MHz SAW or cavity filter in front of the station modem | Protects against nearby LTE-800 handsets and other blockers [unmeasured risk] | €20–60 |
| I18 | An SX1302 concentrator at the station (RAK2287 or RAK5146 on the Pi) | Eight channels and every SF at once: the clean route to I10, I11 and I14 | A C HAL under Nerves; a new modem behind the section 8 protocol. No capacity without a channel plan; two modems first (25.8, ADR 0131) |
| I19 | A station-side bridge to a local Meshtastic mesh, on its own modem | Alerts reach responders' Meshtastic handsets | Post-v0; outbound only, never on the safety path |

**Not worth doing:**
- **Shaving bytes.** At SF7 one 5-symbol step holds about 3.5 bytes, about 5 ms of 61.7 ms. A 26-byte frame costs exactly the airtime of today's 25.
- **Per-tag power control.** Equal received powers defeat capture.
- **SF12 for beacons.** 1.48 s of airtime fills the 10 % budget at a 15 s interval.

### 25.4 Why not Meshtastic or LoRaWAN

Recorded so that the question is not reopened without new facts.

**Meshtastic.**
- **Airtime.** The EU default LongFast (SF11/BW250) takes about 10× our airtime per position packet.
- **Flooding.** Managed flooding with hop limit 3 multiplies every packet by its rebroadcasters. Thirty riders at 15 s would saturate the channel several times over, with every node near its 10 % cap.
- **Integrity.** Default channels are AES-CTR with no integrity check, and unsigned packets are accepted by default, so anyone with the channel key can forge an SOS. Firmware 2.8 added optional AES-CCM channels and signed broadcasts; both are opt-in.
- **No determinism.** It has no slotted acknowledgement path, and no deterministic core or simulator to verify the safety behaviour against.
- **Licence.** Its firmware is GPL-3.0 (checked 2026-10-13). Our firmware is MPL-2.0 (ADR 0002), so no Meshtastic code goes into it: that firmware would become GPL. A station-side bridge talks to Meshtastic over its published protocol rather than copying its code, which Sealambda could not offer under the station's commercial licence.
- **What it offers.** The RAK4631 is its flagship board. A station-side bridge (I19) is a reasonable extra.

**LoRaWAN.** It does not need a cloud: ChirpStack runs offline. Its 13 bytes of overhead match our 11. The real objections:
- **Per-device session keys and joins** stop "any receiver with the key decodes": a RIB or another spot cannot decode a tag it never joined. ADR 0051 must keep that possible.
- **Power and duty.** The default channels allow 25 mW at 1 % duty. An SOS every 5 s takes 1.2 %.
- **Downlink.** Class A windows and the gateway's own duty cycle make SEENs expensive.
- **No peer relay.** TS011 Relay is heavy.

**Take the gateway hardware, not the MAC:** an SX1302 concentrator (I18).

### 25.5 Stress testing

Simulation first, then the bench, then the spot. The [HW] steps become procedures in `docs/procedures/` when they are scheduled.

1. **Simulator** (no hardware):
   - Sweep up to 200 riders under both capture rules, `sum` and `preamble_lock`, to bracket the bench's answer.
   - A mass-ALERT scenario: 30 tags in ALERT within a minute.
   - A babbling tag that transmits at its 10 % cap. **Done** (`babble`, 11.2): one babbler takes the other 29 riders from 0.971 to 0.924 of riding time with a fresh position (spec 16).
   - Slow shadowing on by default, with mount loss depending on the rider's heading against the bearing to the station (F6).
   - A realistic Meshtastic background: about 0.6 s frames with finite rejection between SFs and bandwidths (F6).
   - The relay rows of spec 16. **Done** (11.9).
2. **Capture bench [HW, M6], procedure 15.** Two transmitters through a combiner and step attenuators into one modem, with start offsets scheduled on the modems' own clocks (`modem_bench.py capture`; instead of GPIO triggers. Against the twin's virtual modems the pairs land within about 1 ms of the requested offset; the procedure checks that on hardware). Measure:
   - the capture threshold against power difference and arrival offset: this decides between `sum` and `preamble_lock`, the biggest unknown in ADR 0010;
   - sensitivity per SF;
   - rejection of a LongFast interferer, from a third board running Meshtastic.
3. **Real load without 30 tags [HW].**
   - **Test mode** (2 s, 7.8): 6 tags give G ≈ 0.185, about the load of 45 riders at 15 s.
   - **Modems as load generators.** The modem's scheduled TX (8) can play frames for virtual tags, so the twin can drive several real modems as emitters, an extension of `sim hil`. It takes several modems: one radio never collides with itself, and each is capped at 10 %. Radiate only within that cap, or conducted into attenuators.
4. **Spectrum survey at the spot [HW].** Run `rtl_power` on an RTL-SDR across 869.4–869.65 MHz through a busy day. The result sets `background_rate_hz` and checks the MeshCore claim in F6.
5. **Field survey [HW, M8].**
   - Range runs by boat with the tag at helmet, vest and in-water heights.
   - Repeated dunks.
   - Alternating SF7 and SF10 frames into two station modems, to measure what SF buys at the edge.
   - The survey export (14.8) gives the path-loss fit, and the downlink margin is measured too (F1).

### 25.6 An open protocol, in the spirit of FANET

The aim: other makers' devices could send and receive this protocol, and any receiver could hear a rider in distress, as FANET does for paragliders. The licences allow it: the specification and test vectors are CC-BY-4.0, and `beacon-core` is Apache-2.0 (ADR 0002).

**What FANET does.** From its published `protocol.txt` (fanet-stm32):
- **Radio:** 868.2 MHz, SF7, BW250, sync word 0xF1, at 14 dBm and under 1 % duty.
- **Messages are cleartext.** An optional 4-byte signature over a pre-shared key authenticates them.
- **Addresses** are a 1-byte manufacturer ID plus a 2-byte device ID. Two manufacturer IDs are left for unregistered devices, which pick a random ID and check the channel for clashes.
- **Forwarding** is controlled by a Forward bit in the header.
- **Its weaknesses:**
  - it has no version field ("this would take too much space");
  - it carries no licence statement;
  - it does not say who allocates manufacturer IDs.
- **What openness bought it:** the Open Glider Network's community receivers.

**What this protocol already has:**
- a version nibble (6.1);
- the frozen-bytes rule (ADR 0111);
- JSON test vectors with an independent Python checker (6.6), which is a ready-made conformance suite;
- receivers that decode unassigned IDs instead of dropping them (`IdKind::Unassigned` in `frame.rs`).

**Tensions an open protocol must resolve:**

1. **Privacy against openness.** Routine positions are continuous location data on identifiable riders, many of them minors (20.7). They stay encrypted. Distress is the case for openness: anyone's receiver should be able to show a rider in trouble. That is the same requirement as ADR 0051's v1 key scheme, in which an offline station decodes an SOS from a tag it has never seen.
2. **Authenticity for strangers.** A receiver without the key cannot check a MIC. Options:
   - accept cleartext distress unauthenticated and show it as "unverified": a missed SOS costs more than a forged one;
   - per-device signatures: an Ed25519 signature makes an SOS frame about 89 bytes, 154 ms at SF7 [calc], which is acceptable for rare frames only;
   - public keys from the global registry, cached by stations while online.
3. **ID allocation.** 0x100000–0xEFFFFF is unassigned today. Receivers decode those IDs, but several rules act on the kind of sender read from its ID range:
   - a SEEN is accepted only from a station or mobile ID (7.8);
   - a SHORE is accepted only from a station ID (6.8);
   - only tag frames are relayed (7.9).

   So a device in an unassigned block would decode and then be ignored on every one of those paths. Manufacturer blocks must keep the kind derivable from the ID: for example, sub-ranges per manufacturer and per kind, or a kind field. A self-assigned range, as in FANET, clashes with replay windows keyed by `src_id`.
4. **Type space.** Four bits with ten types free. The extension type (I15) keeps it open.
5. **PHY identity.**
   - The private sync word 0x12 is the default of most hobby LoRa networks.
   - An open protocol publishes its PHY, and could take a distinct sync word, as FANET's 0xF1. Semtech guarantees separation only for some values, so check before choosing.
   - The PHY may also change with I10, I11 or I14. Publish it after those are settled.
6. **The MAC is part of the protocol.**
   - A third-party device that ignores the intervals, the duty ledger, the slots or the relay rules (7.6, 7.9) breaks capacity for everyone.
   - So the published protocol must make those rules normative, not just the bytes.
   - The conformance suite should check behaviour too: for example a scheduler trace against the duty ledger.
7. **Licence and governance.**
   - The specification and test vectors are CC-BY-4.0, `beacon-core` Apache-2.0 and the firmware MPL-2.0 (ADR 0002).
   - Someone must keep the manufacturer and message-type registry and the version rules.
   - Do better than FANET: state the licence (done), the registry and the version rule.
8. **Neighbours.** A station could listen to FANET on a second modem (20.6, ADR 0120). FANET's Ground Tracking messages carry status codes, distress among them, so a pilot down in the lake could appear on the map. Tags never speak FANET (ADR 0120).

### 25.7 Before v0 freezes (settled by ADR 0122)

Each of these changes a frame byte or a frozen rule, and is free only until the first unit leaves the lab (ADR 0111):

1. The "resolved remotely" flag (I13, F8).
2. The extension type 0xF (I15).

These change the tag's behaviour, not its bytes, but are cheapest before M6:

3. Sending the first distress frame twice (I4).
4. Congestion back-off (I5): not yet, see I5.
5. Boosted RX gain (I2).

**Not frame bytes, so they can wait:**
- **Manufacturer ID blocks (25.6, tension 3).** What a range means is a table in the receivers (`IdKind`), not a byte on air. Tag firmware updates carry a new table (ADR 0053). Decide the layout when a second maker appears.
- **A type for distress that receivers without the key can read (25.6, tensions 1 and 2).** Types 0x6–0xE are free and nothing competes for them, and a new type is additive. Decide it with the v1 key scheme (ADR 0051), which must already let an offline station decode an SOS from a tag it has never seen. With a key per operator it is also the only offline path between operators: tags switch to it when their own operator does not answer (25.9, ADR 0137).

### 25.8 Two modems or a concentrator (ADR 0131, proposed)

**The channel arithmetic.**
- The 500 mW sub-band (869.40–869.65 MHz) holds exactly two 125 kHz channels: 869.4625 MHz and 869.5875 MHz.
- The default, 869.525 MHz, spans 869.4625–869.5875 and overlaps both. A two-channel plan (I10, I11) therefore moves the default first, which is cheap only before units leave the lab.
- ADR 0131 proposes 869.4625 MHz, clear of MeshCore's reported narrow preset at 869.618 MHz (F6, unverified).

**A concentrator does not add capacity by itself.** An SX1302 or SX1303 hears up to 8 channels and every SF on each at once. While every tag sends on one channel at one SF, it hears what one SX1262 hears. Capacity comes from the tags' channel plan (I9, I10, I11), and the station's radios only keep up with it.

| | 2–3 SX1262 modems (I8) | SX1302/SX1303 concentrator (I18) |
| --- | --- | --- |
| Channels | 2: all the 500 mW sub-band holds | 8, with every SF on each |
| Software | `fw-modem`, section 8 and the twin unchanged | A bridge running `sx1302_hal` or ChirpStack Concentratord, speaking an extended section 8 |
| Host | Any, including the console (ADR 0130) | Linux |
| F10, one radio | Answered | Not answered, unless a modem stays beside it |
| F9, jamming | I7 in `fw-modem` | Possibly the listen-before-talk variant's spectral scan (unverified for the RAK5146) |
| Transmit | One modem sends, the others keep listening | Half-duplex: a SEEN deafens every channel |

**Other sub-bands.**
- Outside 869.40–869.65 MHz, EU channels allow 25 mW or less at 1 % or 0.1 % (ERC/REC 70-03, figures unverified).
- 25 mW is 13 dB less: about half the range over water [calc]. Routine beacons there would halve the distance at which lost contact works.
- Other regions (US915) need different concentrator and tag hardware, and their own certification.

**If a concentrator comes**, the section 8 protocol grows additively:
- RX gains the frequency and the SF;
- a channel plan sits beside CONFIG;
- TX gains a frequency and an SF;
- STATUS reports duty per sub-band.

The bridge extends the chip's 32-bit microsecond timestamps to the u64 modem clock, and the duty ledger becomes per sub-band in the modem and the tags. The simulator comes first: a concentrator receiver, and finite SF rejection (F6).

### 25.9 Several stations and operators on one lake (ADR 0137)

Each operator has its own community key (6.4). Its stations and tags hold only that key. Who answers a distress follows GMDSS: the station whose area it is answers first, and the others step back. Nothing here waits on the internet, and no frame byte changes yet.

**Between stations of one operator** (they can all read the frame; implemented, 14.10). Every rule reads only the frame, so stations that cannot reach each other still reach the same answer:
- **Areas of responsibility.** Each station has an area: a polygon in its configuration, with no default, drawn by the operator. A station holds every area of its operator, and areas do not overlap. An operator gives areas to all its stations or to none, and a station rejects a partial set when it loads. With none, every station answers as for "no position" below; for a single station that is today's behaviour.
- **The position** is the frame's own, even with `fix_valid` = 0: such a frame still carries the last known position (6.2).
- **Position in its own area:** the station answers in the usual slot, + 400 ms.
- **Position in another station's area:** the station defers. Operator levels 2 and 3 go out at once in the deferred slot. For level 1 it answers only a frame without `seen_received` whose `state_age` is at least `seen_defer_s` (10 s, initial guess), and then in the deferred slot, + 650 ms ± 50 ms. That slot fits between the station slot and the mobile slot (7.6), so the owning station and a deferring one never collide. A station that first hears a tag already a minute into an unanswered ALERT steps in at once.
- **No position, or outside every area:** the frame carries no position (`lat` = `lon` = 0 with `fix_valid` = 0, 6.2), or its position falls in no area. Every station that hears it answers at once, in its configured `no_position_slot` (+ 400 or + 650 ms). Two stations get two slots; with more, the extra ones rely on capture.
- **Coordination.** The station that acknowledges coordinates the incident: normally the area's owner, or a deferring station that had to step in.
- **Online (not yet built).** Stations of one operator share the frames they verify, plus receive time, RSSI and SNR, and drop duplicates by (`src_id`, `seq`). Each station shows which of them hear the tag and which is coordinating. A station without the link behaves exactly as above.

**Between operators** (neither can read the other's frames; waits for the open type's bytes):
- **Closed loop, then open loop.** A tag in ALERT or SOS first sends under its operator's key. If `seen_received` is still 0 after `open_distress_after_s` (60 s, initial guess), it sends its ALERT and SOS frames as the open distress type (25.7), which any receiver can read. It keeps doing so until it leaves ALERT or SOS, and the first frame after that is also open, so every station that raised an alarm sees it end (a self-cancel). This waits for the open distress type, which comes with the v1 key scheme.
- **What the open type must keep:** the operator's MIC and the flags (`seen_received`, `responder_coming`, `resolved_remotely`). The tag's own stations still verify it, answer it with SEENs and coordinate through it, so going open never cuts the tag off from its operator.
- **A receiver of another operator** shows an open distress as *unverified*, sounds its alarm, and never answers it over the air: it holds no key the tag trusts. Its help is a boat.
- **Possible now, with station work but no format change:** the type nibble is cleartext, so another operator's station could show "SOS from tag 0x…, position unreadable" with RSSI. Today it drops the frame when the MIC fails (6.4) and shows nothing. An ALERT is a BEACON whose state is encrypted, so it stays invisible until the open type exists.
- **No relaying between operators.** A tag cannot verify another operator's inner MIC, so it does not relay those frames (7.9).

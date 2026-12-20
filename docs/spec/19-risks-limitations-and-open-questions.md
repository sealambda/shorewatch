## 19. Risks, limitations and open questions

The main technical risk is an antenna at or under the water losing frames, which the M8 float test measures as early as possible. Every other risk has a known mitigation.

| Risk or limitation | Impact | Mitigation |
| --- | --- | --- |
| Antenna at or under the water loses most frames | Core concept | M8 float test as early as possible; compare helmet, vest and board mounts; lost-contact rule as a backstop |
| Shared community key allows forged frames | False alerts possible | Accepted for v0; per-device keys and a station key table in v1 |
| Key stored in plain internal flash | Key extractable from a lost tag | Accepted for v0; enable nRF52840 access-port protection before units leave the lab (spec 20.8), a secure element later |
| One channel limits capacity | Roughly tens of riders per spot: a station position younger than 30 s for 97% of riding time at 30 riders and 94% at 45 (ADR 0010, 0013). Community growth hits this first | v0 and the pilot target a school with ≤ 30 tags (Giorgio, 2026-10-04), so capacity work (listen-before-talk with SX1262 CAD, a longer RIDING interval, several channels or an SX1302 concentrator) is post-v0. A mass event (many tags in ALERT at 5 s) is the dimensioning case; options are sized in 25.2 and 25.3. A concentrator adds nothing without a channel plan, and 869.525 MHz blocks a second channel in the sub-band (25.8, ADR 0131) |
| The station host is a single point of failure for the alarm | A dead Pi, SD card or BEAM silences the shore: `radio_down` and `storage_down` are raised by the host itself | Nerves' read-only root, the startup guard and a permanent `:station` (ADR 0108); after v0, the console as station modem sounds SOS and ALERT itself when the host falls silent (20.9, ADR 0130) |
| The station's Wi-Fi offers itself as the phones' internet gateway | Phones may route everything to a network without internet and lose their cellular data, so operators leave the network | `StationFw.Boot` hands out the access point as the router. Without the router option, iOS usually keeps cellular as its default route; Android varies [unverified]. Procedure 13 checks phones with and without it (M8, ADR 0130) |
| Roaming tags reach stations that lack their key or are offline | A visiting rider's SOS goes unheard | v0 is a single deployment. Each operator keeps its own key (6.4), so another operator's station never reads routine frames. Today it drops them unseen. It could show that an SOS-type frame arrived, with station work, until tags send unanswered distress as the open type (25.9, ADR 0137). The v1 key scheme must let an offline station decode an SOS from a tag it has never seen (ADR 0051) |
| Visiting tags lack the spot's launch zones | Pre-alerts on a foreign beach | Before tags roam, zones come from the spot, at check-in or over the downlink (ADR 0051) |
| Gamification rewards risk-taking | A safety product pushes riders beyond their level | Reward time on the water and progression; no open speed or distance-from-shore rankings (spec 20.7) |
| Location data of identifiable riders, many of them minors | GDPR and Swiss FADP obligations | Opt-in, retention limits, pseudonymous IDs, aggregate-only public views. Consent and retention are open questions below |
| Sub-band shared with Meshtastic's EU default | Extra collisions | Background traffic in the simulator, which cannot yet represent LongFast (25.2 F6); check local traffic during M8 |
| Rustler NIF cross-compiling for Nerves | Station build friction | Pure Elixir codec fallback validated by test vectors |
| BLE maturity in embedded Rust | Delays BLE on tags and the RIB | Choose between S140 (`nrf-softdevice`) and the SoftDevice Controller with TrouBLE (`nrf-sdc`) before the first unit leaves the lab, because the choice fixes the flash layout (ADR 0052, 0053) |
| Own radio device needs RED conformity before sale, rental or loan | Cannot sell, rent or lend tags; the school pilot is a grey zone | Self-declared CE with harmonised standards on rev B, about €10–30k at a lab pending quotes. The module saves RF design and possibly the BLE test, but not the LoRa test. EN 18031-2 and the CRA are designed into the firmware. Pilot as a supervised pre-production validation, or after CE (section 22, ADR 0058) |
| A wearable intended for under-14s becomes a CRA "important" product from Dec 2027 | Notified body needed for junior use | Decide the intended use (22.5) |
| LoRa antenna cross-polarised to the station's vertical whip when the tag is worn flat | Several dB to 10+ dB lost, unmeasured | M8 compares a flat and an upright tag; a horizontal second station antenna on a second modem as the station-side remedy (spec 23.4, ADR 0082) |
| Cells allow charging only to 45 °C; the board's NTC allows 50 °C | A cell charged above its rating in hot sun | Keep docked tags out of the sun; rev C retunes the TS divider (spec 23.5) |
| A wet USB-C port docked under 5 V | Contact corrosion, a tag that stops charging | Undocked, no contact is biased (checked in spec 23.9); rinse and dry before docking; the panel-mount receptacle is a cheap swap (ADR 0080) |
| A firmware swap or revert copies every ACTIVE page | Seconds of radio silence (estimated 15–30 s, measured in procedure 11). A revert after a reset on the water would be silent for that long | Updates happen on the dock; a trial confirms within seconds of being healthy, and on health alone if it booted undocked (10.7) |
| The bootloader checks an image only when it receives it, not before each swap | An application that is taken over could mark its own unsigned image for a swap | The ACL blocks every application write to BOOT, STATE and ACTIVE, so only the bootloader marks a swap; a BLE update path adopts embassy-boot's bootloader-side check (ADR 0102) |
| An application can still write UICR | A broken image could, for example, lower REGOUT0 and keep a rev B tag in soft off until an SWD erase | Accepted: UICR bits only clear, and every image is signed and tested |
| Continuous reception for the relay (ADR 0112) | 5–7 mA more per tag; relays add channel load in a mass event | Budgeted (≤ 46 mA, about 21 h on 1000 mAh); relays only for unacknowledged distress, with suppression and a per-source rate limit; the spec 16 load row; reception stops below critical battery |
| Not a certified distress device | Liability | UI and product copy say "awareness tool, call 112 in an emergency", and "not an avalanche transceiver; never use it for avalanche safety" (ADR 0120) |

**Known issues (review of 2026-10-04, not yet fixed)**

- **Station, M8 appliance on hardware:** `station_fw` builds and boots in QEMU (ADR 0108), but nothing has booted it on a Pi yet. Procedure 13 checks the access point, `rescue.local`, the modem, a restart and a card burnt without a key. The relay and an RTC wait for their parts.
- **Simulator** (ADR 0011, 0016):
  - per-frame shadowing and order-agnostic capture are still the defaults; a slow correlated shadowing component and a preamble-lock capture rule exist as options and wait for M8 survey and M6 bench data;
  - the pickup is not modelled, so a crash, or an injected SOS the rider does not cancel, never ends;
  - riders who drift ashore keep their tags on, so their later false pre-alerts are an upper bound;
  - HIL frames reach twin hosts one airtime (62 ms at SF7) after they arrive; the clock offset compensates.
  - a station decode refreshes a tag's position age even when the replay window drops the frame, so `flash_fail` runs overstate freshness after the reset (11.2).
- **Station, memory in the soak (2026-10-22):** `just soak` passes, but BEAM memory grows by about 6–7 MB per simulated hour (100 → 144 MB over 8 h), and none of it is in processes, binaries or ETS: it is `:system`. The likely cause is SQLite, which exqlite allocates through the BEAM, inside the soak's single sandbox transaction, an artefact of the test. Unconfirmed: check it on the Pi (procedure 13) by watching `:erlang.memory(:system)` over a day, or with a soak outside the sandbox.
- **Station, replay windows not restored at start-up:** the Tracker logs an error and starts every tag with a fresh window, so frames from before the restart would be accepted again (spec 6.5). Failing closed would make the station refuse every tag, SOS included, until someone resets it. Which is right is Giorgio's call (ADR 0060 amendment).
- **Station, Content-Security-Policy in report-only mode:** every page sends `content-security-policy-report-only` with a self-only policy (`StationWeb.Router`). Chrome loads every page with no violation, including the basemap, the MapLibre worker and the LiveView socket (2026-10-12). Before the header switches to enforcing, Giorgio opens each page in desktop Safari and on the operator's iPhone or iPad with Web Inspector, and checks the console for `[Report Only]` lines, with an ALERT sounding. Then Sobelow's `Config.CSP` ignore goes too (ADR 0060).
- **Firmware:** `lora.rx()` is cancelled inside `select3`, the watchdog misses hung sensor tasks, and there are timestamp offsets. See ADR 0034. Everything in ADR 0034 is unverified until the M6 procedures that check it have run.

**Known issues (Power of Ten review of 2026-10-11, ADR 0039 and 0075)**

Decision-free fixes land in batches and are logged in those ADRs. These wait for a decision:

- **Tag, resume after a reset is only partly seen on hardware** (ADR 0039 #1, procedure 05 step 5). On the reference kit, SOS resumed after the RESET pin (2026-10-18, under review); resume after a brownout or power loss is unverified. A brownout while STOPPED still comes back IDLE: a power-on cannot be told from a brownout, so only ALERT and SOS resume after one.
- **Tag, radio recovery is unverified on hardware** (ADR 0039 #2): the time limits, the re-init after 3 errors and the radio stall check in the watchdog.
- **Tag, a flash that fails every write until a reset:** after the reset the station drops the tag's frames as old for as many frames as it sent while the flash failed, every write beeping meanwhile (ADR 0039 #4, ADR 0033 amendment). A transient failure heals at the next transmission. The same flash failure leaves an emergency unretained, so a reset after it starts IDLE.

**Open questions**

- [ ] Candidate station sites on upper Lake Como: coordinates, mounting height, power available
- [ ] Sample GPX/FIT sessions and one phone sensor log from a ride
- [ ] Acceptable false-alarm targets (sections 13 and 16), and whether the report-only submerged-SOS row (ADR 0016: 0.919 within 15 s, 0.967 SEEN within 30 s) gets a threshold
- [ ] Conformity: the manufacturer's entity (Swiss or Italian), first market, pilot form, riders under 14, lab budget (section 22.9, ADR 0058)
- [ ] Reflow: Economic PCBA at 255 ± 5 °C is proposed, with the four parts it is too hot or too costly for soldered by hand (21.6, ADR 0124). Two parts JLC places have no published limit: FL1 (the GNSS SAW; its maker's B4327 stops at 250 °C) and U3 (the RAK4630). Giorgio asks Qualcomm and RAK. If FL1 cannot take 260 °C: change the filter (TA0757A is rated for it, with about 5 dB less rejection at 869 MHz) or order Standard? JLCPCB is also asked where Economic's tooling holes go, since every corner is taken (21.6)
- [ ] Murata's terms say its parts "shall not be used" in disaster-prevention equipment, with an indemnity. Rev B carries the Murata NTC (R1) and bias-T inductor (L1, not fitted); the GNSS SAW was chosen from EPCOS partly for this (ADR 0124). Do Murata parts stay on the tag?
- [ ] Docked tags stay awake, supervise the charge through CE and run a dock self-test; `off` on the dock takes effect when the tag is lifted (ADR 0125, proposed)
- [ ] Rider-data consent and retention: the station keeps `positions` for 7 days (14.5, ADR 0029), but community features need an opt-in and retention policy, especially for minors (spec 20.7). Deferred while the system is a prototype (Giorgio, 2026-10-05); it must be decided before units leave the lab (spec 20.8). Related: should the survey export (14.8, ADR 0041) refuse to run when no operator PIN is set? Today anyone on the station Wi-Fi can download it, as they can already watch the live map
- [ ] Shore places on the map: should the spot file have a casualty handover point (where the ambulance meets the RIB) and, where the law sets them, swimming or no-wake bands along the shore? Both are specific to the site and not in OpenStreetMap (ADR 0086)
- [ ] Form factor (flat or upright) and LoRa antenna part, from the M8 enclosure checks (spec 23.4, 23.11)
- [ ] Should the bootloader accept owner-signed images? Giorgio leans towards yes. The firmware's licence (MPL-2.0, ADR 0002) no longer forces either answer, so it is a product choice (spec 23.7)
- [ ] Production image-signing key: who holds it, where (an offline machine or a hardware token), and a second key for rotation (ADR 0102)
- [ ] Flash layout: 448 KiB for the application, with a swap of every page on each update and revert (ADR 0102). Confirm, or trade application space for swap time, once procedure 11 has measured it
- [ ] The simulator's function-level cast `expect`s also hide any lossy cast added there later: accept, or narrow them (ADR 0060 amendment)

**Open questions from the multi-sport review (2026-10-12, ADRs 0111–0120)**

- [ ] Relay after the acknowledgement (ADR 0112): relays stop once the distressed tag is acknowledged, so a station that cannot hear it gets no newer position during the rescue. Keep it so, or relay one frame per minute until SEEN level 3?
- [ ] Relay suppression in a dense crowd (ADR 0112, open): about 20 covered relayers in the same 1 s backoff relay the same frame together, so their RELAYs, and then the SEENs they pass back, collide. Relays reach about 2.5% of channel time in the worst `relay-mass-event` run, against the 2% target. Weakest-first backoff, listen before talk, a wider window or probabilistic relaying?
- [ ] Should IDLE tags relay? A tag left switched on at the beach or on a moored boat is a good relay and costs nothing on the water. ADR 0112 says yes: every state but ALERT and SOS
- [ ] The relaying rider's cue: 2 long beeps (and the vibration motor on rev B), and nothing else? Peer rescue is common in wind sports, but the cue must not read as an order to go
- [ ] Tell the rider when the tag is out of station range (not covered, ADR 0113)? A cue on every edge-of-range rider could fire all afternoon, as weak link would have (ADR 0092). Options: nothing (v0 default), a cue only after `n` minutes uncovered, or a cue only in PRE_ALERT ("the station may not hear you")
- [ ] Dinghy hull mount (ADR 0116): transom or deck (under water when turtled) or mast (under water in any capsize)? Decided from a float and capsize test on a school boat
- [ ] Dinghy escalation (ADR 0116): confirm WATCH at 60 s and ALERT at 180 s for a capsize, and the faster turtle path (WATCH at 20 s, ALERT at 60 s). Should `stopped_timeout` stay off for dinghies?
- [ ] The dinghy pilot: is it the sailing school's fleet, and does it replace or follow the May–June 2027 school pilot?
- [ ] Crew tags on children (ADR 0116): a crew tag worn by under-14s makes the tag a wearable for them, the CRA "important" case (22.5). Hull tags only for the pilot, or decide the intended use first?
- [ ] Swim buoy (ADR 0117): can a swimmer hear the pre-alert from a buoy behind their head, and reach back to cancel it? If not, the profile is lost contact and SOS only. Also confirm the speeds and `T_prealert` of the windsurf, SUP, kayak and rowing profiles, or send tracks for replay
- [ ] Event tracking (ADR 0118): is it wanted, for which events (school regattas, swim races), and who would build and run the separate app? Race data on minors falls under the same consent and retention question as community features
- [ ] A profile's required sensor missing at boot (ADR 0119): the tag keeps beaconing without that detector. Should it also tell the rider (a distinct beep) and the station (there is no on-air flag for it today)? Answered for the accelerometer, missing at boot or stalled on the water: the tag sets `sensor_fault` and shows the LED fault pattern, and the station raises a WATCH, so a bad tag is not handed out and one on the water can be checked from the RIB (Giorgio, 2026-10-22; ADR 0129). Other sensors follow when a profile needs them (M9)
- [ ] Rev B as a modem (ADR 0121): should the rev B board, once through bring-up, replace the reference kit as the station modem? And is a converted tag at the mast top on a USB extension acceptable as the field spare, or should the school keep a dedicated spare modem?

**Open questions from the receiver and capacity review (2026-10-23, ADRs 0130, 0131)**

Before the pilot:
- [ ] The default channel: move from 869.525 to 869.4625 MHz before units leave the lab, so that a two-channel plan (I10, I11) never needs a fleet migration (25.8, ADR 0131)?
- [ ] The station's Wi-Fi gateway: stop handing out the access point as the router, if procedure 13 shows phones keep cellular without it (ADR 0130)?
- [ ] A second station modem: only for M8's polarisation comparison (23.4), or permanent, against F10 (ADR 0131)?
- [ ] The pilot site:
  - mains power and internet at the school;
  - client isolation on its Wi-Fi;
  - who watches the board, and where: hut, beach or water;
  - whose phones, and roughly how many iPhones against Androids;
  - a RIB out during lessons, and a phone aboard?

Before the console or the RIB app:
- [ ] May a receiver other than the station hold the community key, protected like a tag's (20.8)? The console's backup alarm and a RIB that decides alerts alone need it (ADR 0130)
- [ ] 20.3 wording: "BLE never carries the alarm path. It may mirror safety state to a viewer" (ADR 0130)?
- [ ] The console: one product replacing the station modem, or a second product (ADR 0130)?

Post-v0, before a deployment beyond about 30 tags:
- [ ] The channel plan: I9 slots first, then I11; I10 not preferred, because a relay and a single-radio RIB would hear only half the fleet (ADR 0131)
- [ ] A concentrator only if two channels are not enough (25.8). If it comes: ChirpStack Concentratord or `sx1302_hal` directly, and that library's licence, since it would ship in the product

**Open questions from coverage planning (2026-11-06, ADR 0134)**

- [ ] Legal review before the planner goes public, by a lawyer for the EU, Italy and Switzerland. Neither the EU Product Liability Directive (2024/2853) nor Swiss product liability law lets a disclaimer limit liability to an injured person. What limits it is a product presented honestly and installations measured, not estimated (12.2). The review covers the planner's page and terms, the layer's label, sales copy (never "covers your whole spot") and the intended-use statement (ADR 0120). It belongs with the licence decision before any paid pilot (ADR 0002)

**Open questions from the radio protocol review (2026-10-13, section 25)**

- [ ] An open protocol in the spirit of FANET: the specification and test vectors are CC-BY-4.0 and `beacon-core` is Apache-2.0 (ADR 0002); the manufacturer keeps the registry until a second maker appears (ADR 0051); keyless distress is decided with the v1 key scheme (25.6, ADR 0122)

**Open questions from several stations and operators (2026-11-06, ADR 0137)**

- [ ] Areas of responsibility: who draws each operator's polygons, and do neighbouring operators agree on theirs?
- [ ] `open_distress_after_s`: 60 s is a guess. ITU sets no closed-to-open timer; reported national MOB practice is 5–10 min, far slower than a lake rescue needs
- [ ] May a station of another operator acknowledge an open distress over the air? Today no: no key the tag trusts, and a forged acknowledgement would silence an alert
- [ ] Should tags relay another operator's open distress, unverified? It extends reach but amplifies forgeries
- [ ] Forwarding frames to the tag's own operator over the internet needs a directory from tag ID to operator, which the global registry (ADR 0051) does not hold today

<details>
<summary>Answered questions (40), with where each answer is recorded</summary>

- [x] Field station host for M8? Nerves (`station_fw`); NixOS with `nixosModules.station` for hosts with a disk and an operator (Giorgio, 2026-10-10; ADR 0069)
- [x] Which sport profile comes first (wing or kite)? Wing (ADR 0002)
- [x] Repository host and CI: `sealambda/shorewatch` on GitHub, history published as it is; the same jobs run locally (Giorgio, 2026-11-28; ADR 0002)
- [x] Licence: one per part, CC-BY-4.0 spec, Apache-2.0 core and tools, MPL-2.0 firmware, CERN-OHL-W-2.0 hardware, AGPL-3.0-only station; Sealambda GmbH holds the copyright; contributions under a CLA (Giorgio, 2026-11-28; ADR 0002)
- [x] Product name? Shorewatch; `beacon` stays the internal codename (Giorgio, 2026-11-08; ADR 0002)
- [x] Who allocates device IDs? The manufacturer, from one global registry. Riders may own tags and schools may rent them out (ADR 0051)
- [x] BLE? Part of the product from the first unit that leaves the lab (ADR 0052)
- [x] Growth hardware? Fitted from the bench build on, idle in v0 (ADR 0054); on the rev B board (ADR 0055)
- [x] Custom PCB from the start? Yes; rev B is the bench board (Giorgio, 2026-10-06; ADR 0055)
- [x] GNSS? MAX-M10S now, with the MAX footprint and UART so a MAX-M10N or MAX-M11N drops in later (Giorgio, 2026-10-06; 21.5)
- [x] Power off? Soft off, only while docked (Giorgio, 2026-10-06; ADR 0057)
- [x] Charger thermal vias: U1's exposed pad has four 0.3 mm vias inside its paste opening (21.8, ADR 0063). They are tented on the bottom, and TI's RGT0016C land pattern accepts vias under paste that are "filled, plugged or tented" (note 5), so no paid via-in-pad option is needed (ADR 0059). JLCPCB's view is still welcome with the reflow question (procedure 09)
- [x] Two data paths and a field-update bootloader? Yes (ADR 0050, 0053)
- [x] Charging and data connector? Sealed USB-C (Giorgio, 2026-10-08), on a port board that carries the CC pull-downs, so rev B is unchanged (ADR 0080, amended)
- [x] Battery? A standard 1000–1100 mAh LiPo pouch (503450 or 603450), replaceable by the end user with one common tool (Giorgio, 2026-10-08; ADR 0081)
- [x] Mount? A flat tag with a camera-style 1/4"-20 socket on a captive A4 nut, outside the seal, plus strap bars on the long sides that also take a rope loop, with no weak link against kite lines: the tag is as flat as possible, as a camera is (Giorgio, 2026-10-08, socket 2026-10-13; spec 23.8)
- [x] What survives a tag reset, and where? The retained state in flash, written on each change: ALERT and SOS resume after any start but docking, a session as STOPPED after a fault reset (Giorgio, 2026-10-11: the proposed defaults; spec 7.8, ADR 0039)
- [x] The tag radio's TX limit and re-init? 2 × airtime + 500 ms, a re-init after 3 consecutive errors (Giorgio, 2026-10-11; spec 10.6)
- [x] Seq durability? Re-request an unconfirmed reservation before every TX, with a step of 64; no jump (Giorgio, 2026-10-11; ADR 0033 amendment)
- [x] A buzzer pattern for a tag that cannot beacon? 3 long beeps every 10 s (Giorgio, 2026-10-11; spec 7.5)
- [x] ALERT cancel and motion? OK takes a 1–3 s hold, released; motion never clears ALERT (Giorgio, 2026-10-11; spec 7.2, 7.8)
- [x] A dead battery ADC? Below 2500 mV reads unknown (Giorgio, 2026-10-11; spec 7.8)
- [x] Is V_BCKP supplied to the MAX-M10S on rev B? Yes, from 3V3 (21.5); the firmware also re-sends the configuration after 4 silent periods (ADR 0039 #8)
- [x] Watchdog? A wedge resets within 10 s (Giorgio, 2026-10-11; spec 10.6)
- [x] The station's interim alarm: every page repeats ALERT and SOS every 5 s until acknowledged, a siren for SOS, with a banner while the browser blocks sound (Giorgio took the defaults, 2026-10-11; ADR 0085)
- [x] What the station does when its database cannot be written: alerts and the alarm live in memory, writes are best-effort, a `storage_down` ALERT sounds until a write succeeds, and the Responder answers within its stored reservation (Giorgio took the defaults, 2026-10-11; ADR 0077)
- [x] In production, a missing `BEACON_MODEM` refuses to boot. The station polls STATUS every 30 s, re-sends CONFIG on a mismatch and raises `radio_down` after two in a row, and reopens a link silent past `radio_down_after_s` (Giorgio took the defaults, 2026-10-11; ADR 0078)
- [x] The survey export's maximum time range: 24 h, `from` required, streamed in a WAL read transaction (Giorgio took the defaults, 2026-10-11; ADR 0079)
- [x] The HIL modem reader thread kept the serial port open after the twin stopped: fixed before M7, the twin now stops and joins it. It mattered only in-process, as in the tests: `sim hil` ends on Ctrl-C, which closes the port anyway (2026-10-12; ADR 0060)
- [x] Does lab hardware reflashed with every change freeze protocol v0? No: v0 freezes when the first unit leaves the lab (Giorgio, 2026-10-22; ADR 0111). The reference kit has run v0 on the bench since 2026-10-18
- [x] A babbling tag (11.2): the station raises `flooding` at WATCH so the operator can call the rider in; the freshness row stays report-only, since the simulator does not model the call-in (Giorgio, 2026-10-22; ADR 0129)
- [x] A dead GNSS (`gnss_dead`, 11.2) was invisible to the station. A dead receiver from boot left the tag IDLE all session, with only SOS working; one dying on the water gave a false ALERT in 16 of 20 runs. Both now: the tag sets `sensor_fault` when the receiver falls silent, and the station raises `no_fix` after 10 minutes of frames without a fix. The stopped timer stays (Giorgio, 2026-10-22; ADR 0129)
- [x] Runtime data for the planner: none. It is precomputed and served from our own host (Giorgio, 2026-11-06)
- [x] Publishing the engine: fine either way (Giorgio, 2026-11-06). The data notices are in 12.2: Copernicus WorldDEM-30 with its no-liability sentence, OpenStreetMap under the ODbL with the water masks offered on request
- [x] Where the planner lives: `web/planner/` in this repository, a monorepo that can hand parts out later (Giorgio, 2026-11-06)
- [x] Before the first M6 flash: the "resolved remotely" flag and the extension type 0xF, both adopted. Manufacturer ID blocks and a type for keyless distress are not frame bytes and wait (Giorgio took the recommendations, 2026-10-13; 25.7, ADR 0122)
- [x] Before M6: the first distress frame repeated after its RX window, and boosted RX gain on tags, adopted; congestion back-off not yet, because the 30-rider wind drop holds without it (2026-10-13; ADR 0122)
- [x] Station TX power: 14 dBm for v0 and the pilot, the downlink recovered with boosted RX, a mast-top modem and mast height; 22 dBm only with the station's own EN 300 220 test, if M8 shows unacknowledged riders (2026-10-13; ADR 0122)
- [x] Keys: one per operator, even on a shared lake (Giorgio, 2026-11-06)
- [x] Pin GitHub Actions to commit hashes? Yes: the repository requires it, and zizmor checks it (ADR 0060 amendment, Giorgio, 2026-11-28)

</details>

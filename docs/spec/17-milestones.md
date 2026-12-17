## 17. Milestones

M0–M5 need no hardware and fit October–December 2026. Bench work (M6–M7) started on the WisBlock reference kit in October 2026 and moves to the rev B boards in January 2027, field days in April 2027, and a pilot at one school in May–June 2027. M9, sport profiles beyond wing and kite (section 24), follows M8. Durations assume one developer working with Claude Code.

Each gate is a go/no-go: don't buy bench hardware until the twin demo runs offline, and don't start the pilot until the mount is chosen from float-test data.

### M0 — Repo, specs, test vectors (≈ 1 week)

- [x] Monorepo per section 4; `CLAUDE.md` from section 1; this spec split into `docs/spec/`
- [x] `rust-toolchain.toml`, `flake.nix` (ADR 0069), `justfile`, CI skeleton green
- [x] `tools/vecgen` writes `spec/test-vectors/v0.json`

Acceptance: `just ci` passes locally and in CI; vectors committed.

### M1 — Core crate (≈ 2 weeks)

- [x] Modules from section 9: frame, crypto, geo, airtime, duty, sched, state, params, ubx, modem\_proto, replay
- [x] `TagApp` event → actions API
- [x] Tests: vectors, proptest round trips, one test per transition row, airtime ≈ 61.7 ms for 25 bytes at SF7/BW125
- [x] Relay (ADR 0112), before the first M6 flash (ADR 0111): the RELAY codec and its vectors (6.7), and the `relay` module driven by `TagApp` (7.9), with a test per 7.9 rule
- [x] SHORE (ADR 0113): the codec and its vectors (6.8), and covered in `TagApp` (7.10)
- [x] Alert reason (ADR 0114): the `state` nibbles in the codec and its vectors, the reason in `TagApp` and the retained state, and in replay output

Acceptance: `cargo test -p beacon-core` green; `beacon-core` builds for `thumbv7em-none-eabihf`. (The crate directory is `rust/core/`; the package is named `beacon-core`, ADR 0001.)

### M2 — Simulator, batch mode (≈ 2 weeks)

- [x] Channel model, collisions with capture, duty cycle, scenarios, synthetic tracks
- [x] `sim batch` and `sim sweep` with JSON/CSV output; `analysis/plots.py`
- [x] ALOHA sanity scenario within ±5% of theory
- [x] Relays (ADR 0112): tag-to-tag links, relays in batch and twin, the `relay-out-of-range` and `relay-mass-event` scenarios, and the spec 16 relay rows (11.9); stations send SHORE

Acceptance: capacity curves produced; ADR fixing SF and beacon intervals.

### M3 — Coverage pipeline (≈ 1 week, parallel to M2)

- [x] DEM fetch, propagation tool per the section 12 decision rule, rasters and overlays
- [x] `raster` model in the simulator
- [x] Shore sweep ranking candidate sites (12.2)
- [x] `beacon-coverage` engine with its Python build, checked against `p526.py` by path vectors and grid parity; the pipeline and the sweep run on it (12.2)
- [x] Its station NIF build: `Station.Coverage` computes and caches the layer (12.2)
- [x] Coverage layer in Setup and `antenna_above_water_m` in the spot file (12.2); not needed for acceptance
- [ ] [HW] The layer on the Pi and the acceptance boat run (procedure 16)

Acceptance: coverage comparison of Giorgio's candidate sites; ADR ranking them. Needs input: the site list.

### M4 — Event replay and tuning (≈ 1–2 weeks)

- [x] GPX and FIT importers, labelling tool, `sim replay`, parameter sweep and Pareto plot
- [ ] Phone-log importer (needs a sample log)

Acceptance: ADR with thresholds per sport profile. Needs input: rider tracks and one phone log.

### M5 — Station MVP and real-time twin (≈ 3 weeks)

- [x] Station modules from section 14 on a laptop: NIF, SQLite, LiveView pages, console alarm
- [x] `sim twin` with pseudo-terminals and control interface; `rib-cli`
- [x] End-to-end tests: 30 tags; SOS → operator Responding → `responder_coming` visible in the tag's next frames; `wind_drop` → Drifting; `kill` → Lost contact; virtual RIB dispatch
- [x] `Station.Shore` sends the SHORE beacon (ADR 0113)
- [x] Alert reason (ADR 0114) in both codecs, the alert cards and the marker icons
- [x] Relayed frames (ADR 0112): RELAY unwrapping in both codecs, "via" in the drawer and card, `frames.via_id` (14.9); end to end, an SOS out of station range reaches the station through a relaying tag and the SEEN goes back through it
- [x] Silent tags (ADRs 0090–0092): `battery` → low battery INFO → WATCH below 5% → lost contact with the battery in its evidence; `ride_out` → weak link → lost contact with both search hypotheses drawn; a stale mark before lost contact

Acceptance: `just twin` runs the full demo with the network disconnected.

### M6 — Rev B board and firmware bring-up \[HW\] (≈ 4 weeks)

The bench hardware is the custom rev B board (section 21, ADR 0055), plus one WisBlock reference kit that becomes the station modem.

- [x] `hw/` toolchain and the rev B netlist, with the design rules and the GNSS soft-start simulation green (`just hw-check`)
- [x] Layout in KiCad 10: DRC clean, netlist parity, JLCPCB Gerbers, BOM and corrected pick-and-place (`just hw-fab`, ADR 0062); rev B laid out by hand and ordered instead (ADRs 0066, 0067), rev A's board retired (ADR 0104), and the firmware's names follow (ADR 0105)
- [ ] Pre-order validation of rev B's schematic and PCB against the datasheets (spec 21.10, ADR 0123): `hw/validation/REPORT.md` says ready to order, or Giorgio accepts its open findings
- [ ] Giorgio reviews the board in KiCad and JLCPCB's placement preview (procedure 09, rev B)
- [ ] Order (Giorgio): 5 rev B boards, once the firmware is tested on the reference kit, the validation report is accepted and the reflow question in section 19 is settled (ADR 0123); the reference kit comes first
- [ ] `fw-modem` on the reference kit: CONFIG, TX, RX, STATUS over USB; receives a WisBlock tag on the move (Giorgio, reported 2026-11-24)
- [ ] `fw-tag` continuous reception and relay (7.9, 10.6, ADR 0112). This adds scope to the bench: a three-tag relay check (one tag shielded from the station) and the receive current in procedure 06
- [x] `fw-tag` on rev B: the changes in 21.7 (`board-rev-b`, ADR 0036); builds, unverified on hardware
- [x] `fw-tag` on the reference kit with the RAK12501 (L76K) prototype GNSS: NMEA decoding and the two receivers (ADR 0038); runs on the kit since 2026-10-18 (procedures 01, 02, 05 and 14, `docs/procedures/findings.md`); the L76K gives fixes on the move (Giorgio, reported 2026-11-24)
- [ ] Outdoor GNSS fix on the reference kit (procedure 04); a tag on the move sends fixes to a modem (Giorgio, reported 2026-11-24)
- [ ] [HW] The GNSS receiver found at boot (10.1, ADR 0038): the kit's L76K ignores the M10's first message and is configured after it (procedure 04 step 2); an M10 is found on rev B (procedure 07 step 4)
- [ ] Bring-up of the rev B boards (procedure 07): rails, self-test, GNSS, charger, soft off
- [x] `fw-boot`: embassy-boot with USB DFU, signed images, rollback and DFU mode without the application (spec 10.7, ADR 0102); builds for every target and boots the tag firmware on the reference kit (procedure 01, 2026-10-18); DFU, signed updates and rollback are unverified until procedure 11
- [ ] Bootloader and field updates on hardware (procedure 11): refusals, rollback, power loss mid-swap, swap time
- [ ] Rev B as a modem (ADR 0121), before any rev B unit leaves the lab: image target 4, the rev B bootloader accepting targets 2 and 4, the `board-rev-b` build of `fw-modem` with its first-boot key wipe; on the bench, convert a tag to a modem and back, and check the station decodes through it and the tag's sequence continues
- [ ] Procedures:
  - rev B bring-up: rails, REGOUT0 and soft off;
  - bench radio link;
  - outdoor GNSS fix;
  - current measurement;
  - on-target timing: the DWT cycle counter, read through probe-rs, times frame encode plus MIC, and GNSS fix to TX. Host benchmarks do not transfer to the Cortex-M4 (ADR 0060 amendment; procedure 12, written)

Acceptance:
- Giorgio runs the procedures.
- Real tag frames are decoded by the station through the real modem.
- Average session and soft-off currents are recorded.

### M7 — Hardware-in-the-loop (≈ 1 week)

- [ ] `sim hil` bridge: one real tag plus virtual tags on one dashboard

Acceptance: the M5 end-to-end suite passes with one real tag on the desk.

### M8 — Field kit and calibration \[HW\] (≈ 2 weeks + field days)

- [ ] `station_fw` Nerves image: access point, mDNS, GPIO alarm. It builds for rpi4 (ADR 0108, `just station-fw`) and boots in QEMU (`just station-fw-qemu-check`); booting it on a Pi is procedure 13
- [ ] Tag test mode and a station survey export (CSV: time, tag position, distance to station, RSSI, SNR, seq gaps, and the operator's condition marks; 14.8)
- [ ] `analysis/calibrate.py` fits n, σ, mount loss and submersion loss from survey CSVs and updates scenario defaults
- [ ] Procedures: range run from a boat; float test with the tag on helmet, vest shoulder and board
- [x] Enclosure model, interference and float checks (`just hw-enclosure`, spec 23.12, ADR 0084)
- [ ] USB-C port board (spec 23.6), then enclosure prototypes and the enclosure checks of spec 23.9: port bias, USB-C charging, seal, float, LoRa and GNSS in the enclosure, buzzer, LED, button
- [ ] Phones on the station's Wi-Fi (proposed, ADR 0130). A `station_fw` setting for the access point's gateway, and procedure 13 steps that check \[HW\]:
  - an iPhone and an Android, with and without the gateway: does cellular keep working?
  - which address works: `rescue.local` through the access point's DNS, `rescue.local` through mDNS, or `192.168.4.1`;
  - that a reloaded viewer stays silent until tapped, recorded as not an alarm
- [ ] Two station modems (proposed, ADR 0131): one frame heard by both is kept once with the best RSSI and SNR, and `radio_down` is raised per modem. It serves the polarisation comparison (spec 23.4) and answers F10
- [ ] The default channel moved to 869.4625 MHz, if Giorgio takes ADR 0131: spec 5, `beacon_core::params`, the scenarios and `just vectors`

Acceptance: calibrated channel parameters committed; ADR choosing the mounting location, the form factor and the LoRa antenna (spec 23.11); regression thresholds revised.

### M9 — Sport profiles and the dinghy pilot (≈ 3 weeks + pilot, after M8)

Wing and kite do not wait for this milestone: it starts once M8 has tuned their parameters. Firmware reaches tags by field update (ADR 0053).

- [ ] Generic escalation machine and the `detect` module (ADR 0115, 24.1–24.2); every 7.2 transition test passes unchanged on wing and kite; RIDING renamed ACTIVE (value 1), the station showing the profile's label
- [ ] `sim replay --detector` (spec 13)
- [ ] Profiles in provisioning (10.3) and the config record, with its version bumped (10.6)
- [ ] Station rules parameterised per profile (`devices.profile`, 24.2)
- [ ] Capabilities from the boot self-test (`caps`, ADR 0119); the `Haptic` output (buzzer and vibration motor)
- [ ] Dinghy (ADR 0116): the `capsize` detector, `level`, the `dinghy` and `dinghy_crew` profiles, the station's `separation` rule and pairing in Setup, the `dinghy-capsize` and `dinghy-separation` scenarios with report-only rows
- [ ] Parameter profiles (ADR 0117): windsurf, SUP, kayak (with the turtle path of `capsize`), rowing, and last `swim_buoy`; per-rider mounts in the simulator (11.10) and the `swim-buoy` scenario with its report-only row
- [ ] Procedure: hull-mount float and capsize test on a school dinghy (upright, 90°, turtled), with the link to the station \[HW\]
- [ ] Pilot: the sailing school fleet on the spot's station (Giorgio) \[HW\]

Acceptance: the M1–M5 suites pass unchanged on wing and kite, and each new detector has its own tests and a replay.


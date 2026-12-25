# Architecture decision records

One short record per decision, numbered in order. Format: context, decision, consequences. Change the spec in `docs/spec/` first, then the code, then add or supersede an ADR here. The spec says what holds now; read an ADR when the spec or a code comment cites it.

An ADR is for a decision with a real alternative that someone might come back to. A revert, rename or fix updates the status line of the ADR it touches instead of adding a new one. When an ADR is amended, rewrite its decision to the current state and keep the history at the end, under the same number.

| ADR | Title | Status |
| --- | --- | --- |
| [0001](0001-core-crate-name.md) | `core` crate is packaged as `beacon-core` | Accepted |
| [0002](0002-project-metadata.md) | Licence per part (CC-BY-4.0 spec, Apache-2.0 core, MPL-2.0 firmware, CERN-OHL-W-2.0 hardware, AGPL-3.0-only station), CLA, repository host, first profile, name (Shorewatch) and codename | Accepted, amended 2026-11-28 |
| [0003](0003-tag-state-machine-clarifications.md) | Tag state machine clarifications | Accepted |
| [0004](0004-bucketed-duty-ledger.md) | Bucketed, conservative duty-cycle ledger | Accepted |
| [0005](0005-core-api-and-dependencies.md) | Core API shape, time base and pinned crates | Accepted |
| [0006](0006-twin-interface-contract.md) | Digital-twin interface contract | Accepted; amendment (0112, 0113: relays and covered in `GET /state`) proposed |
| [0007](0007-coverage-raster-contract.md) | Coverage raster contract | Accepted |
| [0008](0008-impact-then-lost-fix-is-stillness.md) | Impact followed by loss of fix counts as stillness | Accepted |
| [0009](0009-responders-answer-until-acknowledged.md) | Responders answer until acknowledged | Accepted |
| [0010](0010-spreading-factor-and-beacon-intervals.md) | Spreading factor and beacon intervals (M2) | Accepted |
| [0011](0011-simulator-modelling-assumptions.md) | Simulator modelling assumptions | Accepted |
| [0012](0012-twin-rib-cli-and-hil-implementation.md) | Twin, rib-cli and HIL bridge implementation | Accepted |
| [0013](0013-position-age-gates-regression.md) | Position age gates the delivery regression | Accepted |
| [0014](0014-spot-water-from-the-basemap.md) | Spot water from the basemap | Accepted |
| [0015](0015-global-tag-ids-and-visitors-in-the-simulator.md) | Global tag IDs and visiting tags in the simulator | Accepted |
| [0016](0016-simulator-model-gaps.md) | Simulator model gaps: incident ends, HIL on air, pessimistic SOS, channel options | Accepted |
| [0017](0017-simulator-review-fixes.md) | Simulator review fixes: interference by channel, one radio per node, one raster sampler | Accepted |
| [0020](0020-station-serial-transport.md) | Station serial transport (circuits_uart, smoke test) | Accepted |
| [0021](0021-station-alert-semantics.md) | Station alert semantics | Accepted |
| [0022](0022-station-codec-backends.md) | Station codec backends (NIF and pure Elixir) | Accepted |
| [0023](0023-station-clock-and-persistence.md) | Station clock scaling and write batching | Accepted |
| [0024](0024-station-restart-recovery.md) | Station restart recovery and listening-time lost contact | Accepted |
| [0025](0025-radio-down-alert.md) | Radio-down alert and deaf time | Accepted |
| [0026](0026-frames-without-position.md) | Frames without a position (no fix since boot) | Accepted |
| [0027](0027-drifting-from-positions.md) | Drifting is computed from positions | Accepted |
| [0028](0028-offline-basemap.md) | Offline basemap | Accepted |
| [0029](0029-position-retention.md) | Positions are kept 7 days | Accepted |
| [0030](0030-firmware-stack.md) | Firmware stack and versions | Accepted |
| [0031](0031-modem-firmware-behaviour.md) | Modem firmware behaviour | Accepted |
| [0032](0032-tag-slot-plan.md) | Tag WisBlock slot plan (reference kit only since 0055; RAK12501 in A, RAK1904 in C since 0038) | Proposed |
| [0033](0033-tag-storage-and-provisioning.md) | Tag storage and provisioning | Accepted; amendment (confirmed reservations, step 64) accepted |
| [0034](0034-firmware-review-before-bench.md) | Firmware fixes before the first bench session | Accepted |
| [0035](0035-reg0-output-voltage.md) | The firmware sets the nRF52840 REG0 output to 3.3 V | Accepted |
| [0036](0036-rev-a-firmware-port.md) | Rev A firmware port: board features, the M10 over UART at 9600 baud, soft off | Accepted; amended by 0105 and 2026-12-01 (9600 baud, flash ID checked) |
| [0037](0037-core-and-firmware-review-fixes.md) | Core and firmware fixes from the pre-order review: UBX resync, state clock, flash pins, buzzer idle, rev A boot order | Accepted |
| [0038](0038-rak12501-l76k-gnss.md) | RAK12501 (Quectel L76K) GNSS on the reference kit; the receiver, L76K or MAX-M10S, is found at boot and every image carries both | Accepted; amended 2026-12-16 (found at boot, no longer a cargo feature) |
| [0039](0039-power-of-ten-review-core-and-firmware.md) | Power of Ten review: core and firmware (a reset forgets the emergency) | Accepted; amendment (0114: the reason in the retained state) proposed |
| [0040](0040-coverage-propagation-tool.md) | Coverage propagation tool: P.526 delta-Bullington | Accepted |
| [0041](0041-station-survey-export.md) | Station survey export and condition marks | Accepted |
| [0050](0050-two-data-paths.md) | Two data paths: LoRa for safety, the dock and BLE for the rest | Accepted |
| [0051](0051-global-ids-and-roaming-tags.md) | Manufacturer-allocated global IDs; tags work at any spot | Accepted |
| [0052](0052-ble-is-a-product-radio.md) | BLE is a product radio | Accepted |
| [0053](0053-field-update-bootloader.md) | Field-update bootloader and a fixed storage region | Accepted; amendment (ADR 0102) proposed |
| [0054](0054-growth-hardware.md) | Growth hardware: log flash, BLE antenna, sealed connector, evaluation tag | Superseded in part by 0055 and 0080 |
| [0055](0055-custom-boards-from-the-bench.md) | Custom boards from the bench: rev A replaces the WisBlock tags | Accepted |
| [0056](0056-rev-a-parts-and-power.md) | Rev A parts and power architecture | Accepted |
| [0057](0057-soft-off.md) | Soft off instead of a hard power switch | Accepted |
| [0058](0058-conformity-strategy.md) | Conformity strategy: self-declared CE, module kept, 22 dBm kept | Proposed |
| [0059](0059-rev-a-pre-order-fixes.md) | Rev A pre-order fixes: charger EN1, module VBUS, charger capacitors, barometer strap, SOS button ESD, GNSS switch at power-up | Accepted; amended 2026-12-05 (EN1 through 200 kΩ), 2026-12-17 (10 µF rated 25 V) |
| [0060](0060-quality-tooling.md) | Quality tooling: coverage, mutation testing, lint and audit | Accepted, with its amendments |
| [0061](0061-hardware-as-code.md) | Hardware as code: SKiDL netlist, datasheet part tables, checks and ngspice | Accepted |
| [0062](0062-pcb-layout-pipeline.md) | PCB layout pipeline: scripted placement, Freerouting, a kept board file, DRC and parity in CI | Superseded by 0104 |
| [0063](0063-in2-3v3-plane.md) | In2 is the 3V3 plane; locked fan-out, escapes and stubs before routing | Accepted; amended by 0104 |
| [0064](0064-layout-freshness-and-fab-outputs.md) | Layout freshness: position parity, a layout-input digest, the CPL from the board | Superseded by 0104 |
| [0065](0065-generated-schematic.md) | A generated, labels-only schematic, checked against the netlist and by ERC | Accepted; amended by 0103, 2026-11-28 (fixed release date in the title block) and 2026-11-29 (author); placement and symbols superseded by 0141 |
| [0066](0066-rev-b-board-owned-layout.md) | Tag rev B: a compact layout owned by the board file | Accepted; amended by 0104 |
| [0067](0067-order-rev-b.md) | Order files come from rev B | Accepted; amended by 0104 |
| [0068](0068-ci-without-schedule.md) | CI runs on pushes and pull requests, not on a schedule | Accepted |
| [0069](0069-nix-toolchain-and-station-package.md) | Nix for the toolchain, the station package and NixOS deployment | Accepted |
| [0070](0070-no-database-write-on-the-seen-path.md) | No database write on the SEEN path | Accepted |
| [0071](0071-emergency-episodes.md) | Emergency episodes: an operator's level belongs to the emergency it was given for | Accepted |
| [0072](0072-radio-down-across-restarts.md) | Radio down clears only on proof, and survives restarts | Accepted |
| [0073](0073-operator-view-fixes.md) | Operator view: last seen in real time, a chime on every page, a PIN that fails closed | Accepted |
| [0074](0074-shorewatch-day-chart-operator-view.md) | Shorewatch: a day-chart operator view with short tails and shape-coded levels | Accepted; layout amended by 0128 |
| [0075](0075-power-of-ten-review-station.md) | Power of Ten review: station | Accepted |
| [0076](0076-launch-zone-and-shore-rules.md) | Launch zones count as inside the boundary; ashore away from launch is a WATCH | Accepted |
| [0077](0077-storage-down.md) | A database that cannot be written never stops alerting | Accepted |
| [0078](0078-modem-verification.md) | The station checks the modem's settings, recycles a silent link, and needs a modem in production | Accepted |
| [0079](0079-survey-export-range.md) | The survey export covers at most 24 hours and is streamed | Accepted |
| [0080](0080-sealed-usb-c.md) | Sealed USB-C for charging and data | Accepted; amendment (port board) proposed |
| [0081](0081-battery.md) | A standard 1000–1100 mAh LiPo pouch, replaceable by the end user | Accepted |
| [0082](0082-antennas.md) | Internal antennas on U.FL: a flexible LoRa dipole, a BLE flex antenna, a passive GNSS patch | Partly accepted; final LoRa antenna open until M8 |
| [0083](0083-enclosure-and-mount.md) | Enclosure: a screwed shell with an O-ring, three standard openings, a 1/4"-20 camera socket, CAD as code | Accepted in part; amended 2026-10-13 (flat shell, socket, strap bars) |
| [0084](0084-enclosure-cad-as-code.md) | Enclosure CAD as code: build123d, a board read from the KiCad file, and a float check | Accepted |
| [0085](0085-repeating-browser-alarm.md) | The browser repeats the alarm until it is acknowledged | Accepted |
| [0086](0086-shore-and-traffic-on-the-map.md) | Shore and traffic on the map: ferry routes, marinas, slipways, ferry piers | Accepted |
| [0090](0090-battery-escalation-and-interval-aware-lost-contact.md) | Low battery escalates to WATCH below critical; lost contact counts expected beacons | Accepted |
| [0091](0091-stale-tags-and-where-to-look.md) | Stale tags, lost-contact evidence, and where to look (kept riding, drifting) | Accepted |
| [0092](0092-weak-link-warning.md) | Weak-link warning (INFO), and silent-tag scenarios in the simulator | Accepted |
| [0093](0093-durable-seq-reservation.md) | The station's seq reservation commits with `synchronous=FULL`, so a power cut cannot roll it back (amends 0070, 0077) | Accepted |
| [0100](0100-crates-or-our-own-code.md) | Crates or our own code: `heapless::Vec`, the RustCrypto MIC compare, integer console coordinates; the rest measured and kept | Accepted |
| [0101](0101-ubx-rescans-a-failed-frame.md) | The UBX parser rescans a failed frame (amends 0037) | Accepted |
| [0102](0102-bootloader-implementation.md) | Bootloader: embassy-boot, USB DFU, a signed image with its target and version, and SWD owned by the bootloader (amends 0053) | Accepted; amendment (0121: the rev B bootloader takes both roles) proposed |
| [0103](0103-schematic-sheets-rails-and-wires.md) | The generated schematic: three A4 sheets, power symbols, and parts wired to their pins (amends 0065) | Accepted; placement superseded by 0141 |
| [0104](0104-retire-rev-a-layout.md) | Rev A's board and generated layout pipeline are retired; the hardware works on rev B (supersedes 0062, 0064) | Accepted |
| [0105](0105-firmware-names-rev-b.md) | The firmware names the custom board rev B; the image format and its target code 2 are unchanged | Accepted |
| [0106](0106-self-hosted-runner.md) | CI runs on the repository's self-hosted runner (amends 0002) | Superseded: runner removed, back to `ubuntu-24.04` |
| [0108](0108-nerves-station-appliance.md) | The Nerves station appliance: the NIF on the Pi, rpi4, per-unit settings at burn time, relay pins in config | Accepted in part; the rest Proposed |
| [0109](0109-times-age-local-and-utc.md) | Alert and log times show the age, the viewer's local clock and UTC | Accepted; amended by 0128 |
| [0110](0110-twin-modem-faults.md) | The twin breaks its virtual modems on command: reboot, deaf, hang, garble (amends 0006) | Accepted in part; the rest Proposed |
| [0111](0111-v0-open-until-a-frame-leaves-ci.md) | Protocol v0 stays open until a unit speaking it leaves the lab (bench hardware does not count); until then it is amended in place | Accepted |
| [0112](0112-tags-relay-distress.md) | Tags listen and relay unacknowledged distress, one hop, with suppression (reverses the spec 2 non-goal; amends spec 15 rule 6) | Proposed; amended 2026-10-15 (only the answered relayer passes the SEEN back); open: suppression in a dense crowd |
| [0113](0113-shore-beacon.md) | The station sends a periodic SHORE beacon (type 0x5): relay priority and a covered state on the tag | Proposed |
| [0114](0114-alert-reason-in-the-state-byte.md) | The alert reason rides in the high nibble of the `state` byte (stopped, impact, capsize, submersion, manual) | Proposed |
| [0115](0115-detectors-and-sport-profiles.md) | Detectors feed one escalation machine; a sport profile is detectors, parameters and a mount (spec 24; refactor in M9) | Proposed |
| [0116](0116-dinghy-profile.md) | Dinghy profile: a capsize detector on the hull, receiver-side separation from a paired sailor tag | Proposed |
| [0117](0117-other-water-profiles.md) | Windsurf, SUP, kayak and rowing are parameter profiles; swimmers carry the tag on the tow buoy | Proposed |
| [0118](0118-event-tracking-is-a-separate-app.md) | Event tracking is a separate app reading the station's data, never inside the station or on LoRa | Proposed |
| [0119](0119-one-board-variants-and-capabilities.md) | One board assembled as variants; capabilities found at boot; no submersion sensing (0139); sealed charging stays USB-C (0080) | Proposed |
| [0120](0120-land-air-and-snow-are-non-goals.md) | Mountain and forest sports, paragliding and avalanche rescue are non-goals | Proposed |
| [0121](0121-rev-b-as-a-modem.md) | Rev B runs as a modem too: image target 4, a rev B bootloader that takes both roles, the key wiped on conversion (amends 0102) | Proposed |
| [0122](0122-radio-review-pre-freeze-amendments.md) | Before the freeze: a `resolved_remotely` flag latched by the station, type 0xF reserved for extension, the first emergency frame repeated after the RX window, boosted RX on the tag; no congestion back-off yet, station stays 14 dBm | Accepted |
| [0123](0123-hardware-stack-review-and-pre-order-validation.md) | Hardware stack review: keep SKiDL, KiCad 10, Konnect and our checks; rev B ordered only after the firmware is tested on WisBlock and the schematic and PCB are validated against datasheets; design blocks and Freerouting 2.5 deferred to rev C; no atopile | Accepted |
| [0124](0124-rev-b-validation-fixes.md) | Rev B fixes from the validation: a GNSS SAW filter (EPCOS B4300 behind a 47 pF block), CE on P0.09 with a pull-down, 2.2 Ω on the nRF VBUS, the LED placed by a JLC pad map, QSPI pins accepted with firmware mitigations; 3.3 V rail kept and Standard PCBA proposed | Accepted (two items proposed) |
| [0125](0125-docked-tags-stay-awake.md) | Docked tags stay awake: charge supervised through CE, a dock self-test, `off` taken when lifted from the dock | Proposed |
| [0126](0126-console-session-per-port-open.md) | The tag console starts a session when the host opens the port (DTR): fresh line buffer, banner 100 ms later unless the host spoke first | Accepted |
| [0127](0127-tag-status-led.md) | The tag's status LED: 1 or 2 flashes per frame sent (fix or not), 3 every 2 s on a fault, steady while charging on rev B; the kit's blue LED shows TX and RX; no strobe | Accepted |
| [0128](0128-shorewatch-board-and-trouble-in-view.md) | Shorewatch as a who-is-out board beside a map that keeps trouble in view: the map follows the fleet, edge pins, a key of what is on the map, detail one tap away, Board and Map views on a phone (amends 0074, 0109) | Proposed |
| [0129](0129-faulty-tags-show-themselves.md) | Faulty tags show themselves: `sensor_fault` (flags bit 7) with the LED fault pattern and a station WATCH; a `flooding` WATCH for a tag sending duplicates; a `no_fix` WATCH, and the GNSS in `sensor_fault` | Accepted |
| [0130](0130-receivers-beyond-the-pi.md) | Receivers beyond the Pi: the shore station stays Linux; one microcontroller console after v0 (station modem with a backup alarm, RIB console, pop-up station); the rules move into `beacon-core`; phones are viewers, never the alarm; network modes for viewers; the kiosk optional | Proposed |
| [0131](0131-channel-plan-before-a-concentrator.md) | Capacity: the tags' channel plan first (I9, then I11), two station modems before a concentrator, the default channel moved to 869.4625 MHz before units leave the lab | Proposed |
| [0132](0132-emerge-field-solver-for-the-gnss-feed.md) | The EMerge field solver checks the GNSS feed's impedance from the board's own gaps, offline and outside `ci`; LoRa-to-GNSS coupling stays a bench test | Proposed |
| [0133](0133-path-traced-readme-renders.md) | README renders: Blender Cycles (5.3.0 or newer, Homebrew, outside Nix) on KiCad's GLB of a board copy with real part models (RAKwireless's RAK4630, LCSC models with EasyEDA's watermark stripped), fetched once and never committed; outside `ci`, which flags them stale from an input stamp | Proposed |
| [0134](0134-one-coverage-engine.md) | One coverage engine in Rust (`beacon-coverage`) for Python (pyo3, maturin) and the station NIF, `p526.py` kept as its reference through vectors; browsers only show images; a shore sweep for M3, a cached coverage layer in Setup only, a precomputed self-hosted planner in `web/planner/`; site height above the water; no GNSS on the modem for it (amends 0040) | Proposed |
| [0135](0135-twin-follows-the-station.md) | The twin's station follows Setup: `sim twin --terrain` computes station rasters with `beacon-coverage` from the station's own coverage assets; a `station … at` control command moves a receiver; `mix station.twin` forwards spot changes; scenarios unchanged | Proposed |
| [0136](0136-state-age-scale-and-state-since.md) | `state_age` on a two-step scale to 6 h 45 min; the station keeps when each state started and logs `tag_state` events | Accepted |
| [0137](0137-gmdss-rules-for-several-stations-and-operators.md) | Several stations and operators on one lake, after GMDSS: a key per operator; areas of responsibility, with the owning station answering and the others deferring to a + 650 ms slot; a tag unanswered for `open_distress_after_s` switches to the open distress type (closed then open loop, as for DSC man-overboard devices). Areas and deferral implemented; open distress waits for the v1 key scheme | Accepted |
| [0138](0138-twin-demo-under-process-compose.md) | The twin demo runs under process-compose: the twin and each station (IEx, `mix station.twin --attach`) in a terminal of their own, the stations started once the twin answers; tests keep starting the twin from the station's VM | Proposed |
| [0139](0139-one-imu-no-barometer.md) | One IMU on rev B: the LSM6DSVETR (Economic PCBA) raises the impact interrupt; the LIS2DH12 and the SPA06-003 barometer are removed with their references retired, and submersion sensing is dropped | Accepted; removal pending confirmation |
| [0140](0140-drc-at-jlc-limits.md) | DRC never runs looser than JLCPCB's capabilities: Board Setup plus `tag-rev-b.kicad_dru`, each custom rule with a planted-fault test; silkscreen to pad at 0.10 mm (JLC trims to 0.15 mm), copper to edge 0.4 mm for V-cut rails, mask web 0.13 mm with J3's U.FL opening allowed | Silkscreen to pad accepted; the rest proposed |
| [0141](0141-schematic-drawn-from-a-layout.md) | The schematic drawn from a hand-written layout (`schematic_layout.py`) with KiCad's own symbols for every part but the six IC boxes, whose pins face what they connect to; titled Shorewatch; tag.py stays the circuit, parity and ERC the gate | Accepted; NRF_RESET's "io" role proposed; amended 2026-11-29 (every IC pin drawn, none stacked) |
| [0142](0142-ground-stitching-rule.md) | Every point of an outer GND pour within 8 mm (initial guess, stub resonance above BLE) of a GND via, measured along the copper on zones refilled from a copy; only vias count, no accepted exceptions | Accepted; amended 2026-12-01 (the module keepouts allow vias and pours) |
| [0143](0143-gnss-vio-link-l76k.md) | A 0 Ω link (R20) on the GNSS V_IO pin, left out to fit a Quectel L76K, whose pin 7 must float; C13 removed; a supply pin behind a 0 Ω link counts as decoupled | Accepted |
| [0144](0144-tag-boards-are-modules.md) | A tag board is one module of `fw-tag` selected by feature, its pins named by net where we design the board; BOM variants are found at boot; no HAL of our own until a second microcontroller | Accepted |
| [0145](0145-lockfiles-pin-manifests-give-lower-bounds.md) | Lockfiles pin exact versions, one beside every PEP 723 script; manifests give lower bounds (`>=` in Python), upper only for a known-breaking major; `just audit` adds `uv audit` | Accepted |

Take the next free number. Parallel branches that pick the same number renumber at merge.

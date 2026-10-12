# Architecture decision records

One short record per decision, numbered in order. Format: context, decision, consequences. Change the spec in `docs/spec/` first, then the code, then add or supersede an ADR here.

| ADR | Title | Status |
| --- | --- | --- |
| [0001](0001-core-crate-name.md) | `core` crate is packaged as `beacon-core` | Accepted |
| [0002](0002-project-metadata.md) | Licence, repository host, first profile, codename | Accepted |
| [0003](0003-tag-state-machine-clarifications.md) | Tag state machine clarifications | Accepted |
| [0004](0004-bucketed-duty-ledger.md) | Bucketed, conservative duty-cycle ledger | Accepted |
| [0005](0005-core-api-and-dependencies.md) | Core API shape, time base and pinned crates | Accepted |
| [0006](0006-twin-interface-contract.md) | Digital-twin interface contract | Accepted |
| [0007](0007-coverage-raster-contract.md) | Coverage raster contract | Accepted |
| [0008](0008-impact-then-lost-fix-is-stillness.md) | Impact followed by loss of fix counts as stillness | Accepted |
| [0009](0009-responders-answer-until-acknowledged.md) | Responders answer until acknowledged | Accepted |
| [0010](0010-spreading-factor-and-beacon-intervals.md) | Spreading factor and beacon intervals (M2) | Accepted |
| [0011](0011-simulator-modelling-assumptions.md) | Simulator modelling assumptions | Accepted |
| [0012](0012-twin-rib-cli-and-hil-implementation.md) | Twin, rib-cli and HIL bridge implementation | Accepted |
| [0013](0013-position-age-gates-regression.md) | Position age gates the delivery regression | Accepted |
| [0014](0014-spot-water-from-the-basemap.md) | Spot water from the basemap | Proposed |
| [0015](0015-global-tag-ids-and-visitors-in-the-simulator.md) | Global tag IDs and visiting tags in the simulator | Proposed |
| [0016](0016-simulator-model-gaps.md) | Simulator model gaps: incident ends, HIL on air, pessimistic SOS, channel options | Proposed |
| [0017](0017-simulator-review-fixes.md) | Simulator review fixes: interference by channel, one radio per node, one raster sampler | Accepted |
| [0020](0020-station-serial-transport.md) | Station serial transport (circuits_uart, smoke test) | Accepted |
| [0021](0021-station-alert-semantics.md) | Station alert semantics | Accepted |
| [0022](0022-station-codec-backends.md) | Station codec backends (NIF and pure Elixir) | Accepted |
| [0023](0023-station-clock-and-persistence.md) | Station clock scaling and write batching | Accepted |
| [0024](0024-station-restart-recovery.md) | Station restart recovery and listening-time lost contact | Accepted |
| [0025](0025-radio-down-alert.md) | Radio-down alert and deaf time | Accepted |
| [0026](0026-frames-without-position.md) | Frames without a position (no fix since boot) | Accepted |
| [0027](0027-drifting-from-positions.md) | Drifting is computed from positions | Accepted |
| [0028](0028-offline-basemap.md) | Offline basemap | Proposed |
| [0029](0029-position-retention.md) | Positions are kept 7 days | Accepted |
| [0030](0030-firmware-stack.md) | Firmware stack and versions | Accepted |
| [0031](0031-modem-firmware-behaviour.md) | Modem firmware behaviour | Accepted |
| [0032](0032-tag-slot-plan.md) | Tag WisBlock slot plan (reference kit only since 0055; RAK12501 in A, RAK1904 in C since 0038) | Proposed |
| [0033](0033-tag-storage-and-provisioning.md) | Tag storage and provisioning | Accepted; amendment (confirmed reservations, step 64) accepted |
| [0034](0034-firmware-review-before-bench.md) | Firmware fixes before the first bench session | Accepted |
| [0035](0035-reg0-output-voltage.md) | The firmware sets the nRF52840 REG0 output to 3.3 V | Accepted |
| [0036](0036-rev-a-firmware-port.md) | Rev A firmware port: board features, the M10 over UART, soft off | Accepted |
| [0037](0037-core-and-firmware-review-fixes.md) | Core and firmware fixes from the pre-order review: UBX resync, state clock, flash pins, buzzer idle, rev A boot order | Accepted |
| [0038](0038-rak12501-l76k-gnss.md) | RAK12501 (Quectel L76K) GNSS on the reference kit, receivers by feature | Accepted |
| [0039](0039-power-of-ten-review-core-and-firmware.md) | Power of Ten review: core and firmware (a reset forgets the emergency) | Proposed; owner decisions taken 2026-10-11 |
| [0040](0040-coverage-propagation-tool.md) | Coverage propagation tool: P.526 delta-Bullington | Accepted |
| [0041](0041-station-survey-export.md) | Station survey export and condition marks | Proposed |
| [0050](0050-two-data-paths.md) | Two data paths: LoRa for safety, the dock and BLE for the rest | Accepted |
| [0051](0051-global-ids-and-roaming-tags.md) | Manufacturer-allocated global IDs; tags work at any spot | Accepted |
| [0052](0052-ble-is-a-product-radio.md) | BLE is a product radio | Accepted |
| [0053](0053-field-update-bootloader.md) | Field-update bootloader and a fixed storage region | Accepted; amendment (ADR 0102) proposed |
| [0054](0054-growth-hardware.md) | Growth hardware: log flash, BLE antenna, sealed connector, evaluation tag | Superseded in part by 0055 and 0080 |
| [0055](0055-custom-boards-from-the-bench.md) | Custom boards from the bench: rev A replaces the WisBlock tags | Accepted |
| [0056](0056-rev-a-parts-and-power.md) | Rev A parts and power architecture | Accepted |
| [0057](0057-soft-off.md) | Soft off instead of a hard power switch | Accepted |
| [0058](0058-conformity-strategy.md) | Conformity strategy: self-declared CE, module kept, 22 dBm kept | Proposed |
| [0059](0059-rev-a-pre-order-fixes.md) | Rev A pre-order fixes: charger EN1, module VBUS, charger capacitors, barometer strap, SOS button ESD, GNSS switch at power-up | Proposed |
| [0060](0060-quality-tooling.md) | Quality tooling: coverage, mutation testing, lint and audit | Proposed; amendments (Credo, Sobelow, mix_audit; the rejected tools, measured; the life-safety bar; mutants on the diff, in CI) proposed |
| [0061](0061-hardware-as-code.md) | Hardware as code: SKiDL netlist, datasheet part tables, checks and ngspice | Accepted |
| [0062](0062-pcb-layout-pipeline.md) | PCB layout pipeline: scripted placement, Freerouting, a kept board file, DRC and parity in CI | Superseded by 0104 |
| [0063](0063-in2-3v3-plane.md) | In2 is the 3V3 plane; locked fan-out, escapes and stubs before routing | Accepted; amended by 0104 |
| [0064](0064-layout-freshness-and-fab-outputs.md) | Layout freshness: position parity, a layout-input digest, the CPL from the board | Superseded by 0104 |
| [0065](0065-generated-schematic.md) | A generated, labels-only schematic, checked against the netlist and by ERC | Accepted; amended by 0103 |
| [0066](0066-rev-b-board-owned-layout.md) | Tag rev B: a compact layout owned by the board file | Accepted; amended by 0104 |
| [0067](0067-order-rev-b.md) | Order files come from rev B | Accepted; amended by 0104 |
| [0068](0068-ci-without-schedule.md) | CI runs on pushes and pull requests, not on a schedule | Accepted |
| [0069](0069-nix-toolchain-and-station-package.md) | Nix for the toolchain, the station package and NixOS deployment | Proposed |
| [0070](0070-no-database-write-on-the-seen-path.md) | No database write on the SEEN path | Accepted |
| [0071](0071-emergency-episodes.md) | Emergency episodes: an operator's level belongs to the emergency it was given for | Proposed |
| [0072](0072-radio-down-across-restarts.md) | Radio down clears only on proof, and survives restarts | Accepted |
| [0073](0073-operator-view-fixes.md) | Operator view: last seen in real time, a chime on every page, a PIN that fails closed | Accepted |
| [0074](0074-shorewatch-day-chart-operator-view.md) | Shorewatch: a day-chart operator view with short tails and shape-coded levels | Proposed |
| [0075](0075-power-of-ten-review-station.md) | Power of Ten review: station | Proposed |
| [0076](0076-launch-zone-and-shore-rules.md) | Launch zones count as inside the boundary; ashore away from launch is a WATCH | Accepted |
| [0077](0077-storage-down.md) | A database that cannot be written never stops alerting | Accepted |
| [0078](0078-modem-verification.md) | The station checks the modem's settings, recycles a silent link, and needs a modem in production | Accepted |
| [0079](0079-survey-export-range.md) | The survey export covers at most 24 hours and is streamed | Accepted |
| [0080](0080-sealed-usb-c.md) | Sealed USB-C for charging and data | Accepted; amendment (port board) proposed |
| [0081](0081-battery.md) | A standard 1000–1100 mAh LiPo pouch, replaceable by the end user | Accepted |
| [0082](0082-antennas.md) | Internal antennas on U.FL: a flexible LoRa dipole, a BLE flex antenna, a passive GNSS patch | Proposed |
| [0083](0083-enclosure-and-mount.md) | Enclosure: a screwed shell with an O-ring, three standard openings, the GoPro-style mount, CAD as code | Accepted in part |
| [0084](0084-enclosure-cad-as-code.md) | Enclosure CAD as code: build123d, a board read from the KiCad file, and a float check | Accepted |
| [0085](0085-repeating-browser-alarm.md) | The browser repeats the alarm until it is acknowledged | Accepted |
| [0086](0086-shore-and-traffic-on-the-map.md) | Shore and traffic on the map: ferry routes, marinas, slipways, ferry piers | Proposed |
| [0090](0090-battery-escalation-and-interval-aware-lost-contact.md) | Low battery escalates to WATCH below critical; lost contact counts expected beacons | Proposed |
| [0091](0091-stale-tags-and-where-to-look.md) | Stale tags, lost-contact evidence, and where to look (kept riding, drifting) | Proposed |
| [0092](0092-weak-link-warning.md) | Weak-link warning (INFO), and silent-tag scenarios in the simulator | Proposed |
| [0093](0093-durable-seq-reservation.md) | The station's seq reservation commits with `synchronous=FULL`, so a power cut cannot roll it back (amends 0070, 0077) | Accepted |
| [0100](0100-crates-or-our-own-code.md) | Crates or our own code: `heapless::Vec`, the RustCrypto MIC compare, integer console coordinates; the rest measured and kept | Accepted |
| [0101](0101-ubx-rescans-a-failed-frame.md) | The UBX parser rescans a failed frame (amends 0037) | Accepted |
| [0102](0102-bootloader-implementation.md) | Bootloader: embassy-boot, USB DFU, a signed image with its target and version, and SWD owned by the bootloader (amends 0053) | Proposed |
| [0103](0103-schematic-sheets-rails-and-wires.md) | The generated schematic: three sheets, power symbols, and wires where a part has one neighbour (amends 0065) | Accepted |
| [0104](0104-retire-rev-a-layout.md) | Rev A's board and generated layout pipeline are retired; the hardware works on rev B (supersedes 0062, 0064) | Accepted |
| [0105](0105-firmware-names-rev-b.md) | The firmware names the custom board rev B; the image format and its target code 2 are unchanged | Accepted |
| [0106](0106-self-hosted-runner.md) | CI runs on the repository's self-hosted runner (amends 0002) | Superseded by 0107 |
| [0107](0107-hosted-runners-again.md) | CI back on GitHub-hosted runners: the self-hosted runner is gone (supersedes 0106) | Accepted |

ADR number ranges while workstreams run in parallel: 0010–0019 simulator and twin, 0020–0029, 0070–0079, 0085, 0086 and 0090–0099 station, 0030–0039 firmware, 0040–0049 analysis (coverage, replay tooling, calibration), 0050–0059 product and platform (identity, radios, field updates, growth hardware), 0060–0069 developer tooling and quality, 0080–0089 enclosure, antennas, battery and connectors, 0100–0109 dependencies and upstream (crates against our own code), the bootloader (0102) once 0030–0039 and 0050–0059 were full, and the schematic, rev A's retirement and the firmware's rev B names (0103–0105) and the CI runner (0106, 0107) once 0060–0069 were.

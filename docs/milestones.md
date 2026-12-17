# Milestones and demo commands

The plan is [spec 17](spec/17-milestones.md). Each milestone ends with green tests and a demo command, listed here. "Done" means implemented and passing in CI. Milestones marked [HW] close when their [procedures](procedures/README.md) have been run on the bench.

## M0: repo, specs, test vectors

Done.

- `just conformance` checks that the committed vectors are current and pass in Rust, in both station codecs and in an independent Python implementation.

## M1: core crate

Done, with the relay, the SHORE beacon and the alert reason (ADRs 0112–0114).

- `just test-core` runs the `beacon-core` tests (one per 7.2 transition row, one per 7.9 relay rule, proptests, vectors) and builds the crate for `thumbv7em-none-eabihf`.

## M2: simulator, batch mode

Done, with tag-to-tag links, relays and SHORE (ADR 0112). SF7 and a 15 s riding interval are settled (ADR 0010), and the regression gates on position age (ADR 0013).

- `just sweep` writes `results/sweep.csv` and `results/capacity.html`.
- `just regression` runs the spec 16 check that gates every push.

## M3: coverage pipeline

The pipeline, the shore sweep and the station's estimated coverage layer in Setup are done, on the Rust engine `beacon-coverage` (spec 12.2). Next: ranking the real candidate sites, then the layer on the Pi and the acceptance boat run (procedure 16).

- `just coverage` writes `analysis/out/summary.md`, GeoTIFFs, PNG overlays and KML.
- `just coverage-sweep` writes `analysis/out/sweep/sweep.csv`, `.geojson` and `.png`: the shore ranked, with a second station.
- `just coverage-assets`, then `just twin` and Setup → *Station position and estimated coverage*.

## M4: event replay and tuning

GPX/FIT replay, labelling and the Pareto sweep are done. Next: phone-log importers and the thresholds ADR, from recorded sessions.

- `just gen-tracks && just replay results/synthetic-tracks results/synthetic-tracks`

## M5: station MVP and real-time twin

Done, with relayed frames, the SHORE beacon and the alert reason (ADRs 0112–0114).

- `just station-setup` (online, once), then `just twin` serves the offline dashboard at http://localhost:4000 against the twin at 20×. Type `sos 7`, or `battery 9 3` and `ride_out 5` for silent tags, or `modem 0xF00001 deaf 300` to break the station's modem.
- `just twin scenarios/e2e/relay-out-of-range.toml`, then `sos 1`: the SOS card says "via" rider 2, the rider the station can hear.
- `just twin-stations` runs two stations of one operator on one twin, with dashboards at http://localhost:4000 and :4001, each answering distress in its own area (ADR 0137).
- `just e2e` runs the end-to-end suite.

## M6: custom board and firmware bring-up [HW]

Rev B is laid out by hand (ADR 0066), reviewed pin by pin against the datasheets (ADRs 0059, 0123) and chosen for the order (ADR 0067). The firmware is ported to it (spec 21), and its WisBlock build has been tested since 2026-10-18: on the bench ([findings](procedures/findings.md)), and with a tag on the move sending GNSS positions to a modem over LoRa. Next: the JLCPCB order (procedure 09) and bring-up (procedure 07).

- `just hw-check` checks the rev B board: rules, ngspice, DRC, netlist parity, schematic parity and ERC, JLC CPL offsets.
- `just hw-schematic` writes the read-only KiCad schematic (`hw/tag/tag-rev-b.kicad_sch`, PDF in `hw/out/`).
- `just hw-fab` writes rev B's JLCPCB order files.
- `just hw-route` runs the pinned, offline Freerouting on a DSN exported from the board.
- `just fw-build` builds the bootloader for every target, the modem and both tag boards, and checks that only `fw-tag/src/board.rs` names a board feature (spec 10.9). Each tag image finds its GNSS receiver at boot (the kit's RAK12501; rev B's MAX-M10S or an L76K; ADR 0038).
- `just fw-sign tag` builds and signs a tag image for the bootloader, and `just fw-update tag` sends it over USB DFU (procedure 11).

## M7: hardware in the loop

`sim hil` is implemented and tested against a pseudo-terminal. Next: acceptance with a real tag.

- `cargo run -p beacon-sim --bin sim -- hil --modem /dev/ttyACM0 <scenario>`

## M8: field kit and calibration [HW]

`analysis/calibrate.py` is tested on synthetic surveys, and the station exports surveys with condition marks (ADR 0041). The Nerves image for a Pi 4 builds and boots in QEMU; its boot on hardware is procedure 13 (ADR 0108).

- `just station-fw-qemu-check` boots the image in QEMU and checks it.
- `just twin scenarios/upper-como-survey.toml`, then Setup → Survey → Download CSV. `cd analysis && uv run python calibrate.py <csv>` recovers the scenario's n = 3.0 and σ = 6 dB (ADR 0041).

## M9: sport profiles and the dinghy pilot

Designed in spec 24 (ADR 0115).

## Other commands

- Provisioning a tag: `just provision --help` (registry and USB console, spec 10.3).
- Roaming tags (ADR 0051, 0015): `just sim-batch scenarios/upper-como-visitors.toml 20` puts visiting tags on the spot and reports them under `visitors` in `results/batch/summary.json`.

# [HW] procedures

Procedures for tasks that need physical hardware (spec 1, 17 M6). Claude writes the code and the steps. **Giorgio runs them and pastes the requested output back.** Nothing here is marked as passed until that output has been reviewed.

| # | Procedure | Milestone | Status |
| --- | --- | --- | --- |
| 00 | [Hardware facts to verify](00-hardware-facts.md) | M6 | Awaiting Giorgio |
| 01 | [Flashing over SWD and restoring the UF2 bootloader](01-flashing.md) | M6 | Awaiting Giorgio |
| 02 | [Provisioning a tag](02-provisioning.md) | M6 | Awaiting Giorgio |
| 03 | [Bench radio link: tag → modem → host, SEEN back](03-bench-radio-link.md) | M6 | Awaiting Giorgio |
| 04 | [Outdoor GNSS fix](04-outdoor-gnss-fix.md) | M6 | Awaiting Giorgio |
| 05 | [Tag I/O checks: button, buzzer, impact, battery](05-tag-io-checks.md) | M6 | Awaiting Giorgio |
| 06 | [Current measurement (≤ 40 mA session target)](06-current-measurement.md) | M6 | Awaiting Giorgio |
| 07 | [Tag bring-up, rev B board](07-rev-b-bring-up.md) | M6 | Awaiting boards |
| 08 | [Ordering rev A at JLCPCB](08-ordering-rev-a.md) | M6 | Superseded by 09 (ADR 0067) |
| 09 | [Ordering rev B at JLCPCB](09-ordering-rev-b.md) | M6 | Awaiting Giorgio |
| 10 | [Station on a NixOS host](10-nixos-station.md) | M5 | Awaiting Giorgio |
| 11 | [Bootloader and field updates](11-bootloader-and-field-updates.md) | M6 | Awaiting Giorgio |
| 12 | [On-target timing](12-on-target-timing.md) | M6 | Awaiting Giorgio |
| 13 | [Field station on a Raspberry Pi 4 (Nerves)](13-nerves-station.md) | M8 | Awaiting Giorgio |
| 14 | [A blue pill as the SWD probe, flashed through an FT2232H](14-bluepill-cmsis-dap-probe.md) | M6 | Awaiting Giorgio |
| 15 | [Capture bench: which frame survives a collision](15-capture-bench.md) | M6 | Awaiting a third radio |
| 16 | [Coverage layer on the Pi, and the acceptance boat run](16-coverage-on-the-pi-and-boat-run.md) | M3, M8 | Awaiting Giorgio |

Open bench findings, to fix later: [findings.md](findings.md).

Tools:

- `probe-rs` installed as described in 01.
- [`tools/modem_bench.py`](tools/modem_bench.py) talks to a real `fw-modem`, decodes tag frames with the community key, and can answer SOS or ALERT with SEEN. `just conformance` checks it against `spec/test-vectors/` (`modem_bench.py check`). It also drives the capture bench (15), and `--cancel-every` interrupts the modem's reception (03 step 7). Run it with `uv run docs/procedures/tools/modem_bench.py --help`.

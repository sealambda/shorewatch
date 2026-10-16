## 16. Testing, CI and regression thresholds

Every push runs host tests, firmware builds, cross-language conformance and an accelerated end-to-end twin run. So does the scenario regression, which fails the build if it misses its thresholds.

**Test layers**

- **Rust host:** `cargo nextest run` for `core` and `sim`, and `cargo test --doc` for the doctests nextest does not run. Use proptest for codec round trips and state-machine invariants, for example: SOS is never left without a 10 s hold or SEEN level 3; scheduled airtime never exceeds the duty-cycle budget. Every decoder of outside bytes takes arbitrary input without panicking (section 9).
- **Transition coverage:** every row of the section 7.2 table has a named test.
- **Firmware:** both binaries build for `thumbv7em-none-eabihf`; clippy denies `unwrap`, `expect`, `panic` and lossy casts without a reason in `core` and firmware.
- **Conformance:** `spec/test-vectors/v0.json` is checked by `core` and by the station codec.
- **Station:** `mix test`, including integration tests through an in-process fake modem.
- **End to end:** the station runs against `sim twin` at 20× speed and asserts alerts, SEEN round trips and the virtual-RIB dispatch. It also breaks the station's modem (11.8) and asserts the station's reaction: after a `reboot` it puts its own radio settings back on the modem, raises no radio down and still answers the next SOS through the restarted modem clock; `deaf` and `hang` raise radio down, hold lost contact and resolve once the modem is back; under `garble` frames keep flowing and the decode errors are counted.

**Quality gates** (ADR 0060 and its amendments)

- **Lint:** clippy, with the `pedantic` group on in every crate, and rustdoc deny warnings; the station and its tests compile with warnings as errors, pass `mix format --check-formatted`, Credo (strict), Sobelow and Dialyzer; the browser code is strict TypeScript, checked by `tsc --noEmit` and biome; Python passes `ruff check` with the rule set in `ruff.toml` and `ruff format --check`. `just lint-repo` checks what no language job owns: unused Rust dependencies (`cargo-shear`), every feature combination of `core` (`cargo-hack`), the workflows (`actionlint`, `zizmor`), shell scripts (`shellcheck`) and Nix files (`nixfmt`, `deadnix`, `statix`). `just check` runs every lint and format check without tests.
- **Coverage:** `just test-cov` measures Rust per package, the station and the Python tools. It fails when `beacon-core` line coverage, the station total or the Python total drops below its floor. A floor sits a little below the measured value and is only ever raised.
- **Mutation testing:** `just mutants-diff` runs `cargo-mutants` on the `beacon-core` lines changed since `origin/main`, in minutes. CI runs it only when triggered by hand (`gh workflow run mutants --ref <branch>`): once per stack, on its top branch, against `main`. It fails on a missed or timed-out mutant. Kill every survivor with a test, or record why it is equivalent. The full run, `just mutants`, takes about an hour and stays local: run it before a release or a hardware milestone (ADR 0060).
- **Fuzzing:** `just fuzz` runs `cargo-fuzz` (libFuzzer) for a time box on each outside-byte decoder in `core`: OTA frames, modem messages, UBX and NMEA. Seeds come from the test vectors, and the targets recompute the MIC and checksums so mutated input reaches the parsers behind them. It stays out of CI, because a time box has no pass or fail: run it after changing a decoder, and turn every crash into a regression test in `core`.
- **Audit:** `just audit` checks every Rust lockfile for RustSec advisories, unknown sources and duplicate versions (`cargo-deny`), the station for retired and vulnerable Hex packages, and the station's npm lockfile (`npm audit`). Licences are not checked until the project's own licence is decided (ADR 0002).

**Scenario regression thresholds** (fixed seeds; initial targets, revised after M4 and M8)

| Check | Scenario | Threshold |
| --- | --- | --- |
| Station position age | 30 riders, 15 s interval, SF7, riding tags within 3 km | The station holds a position younger than 30 s for ≥ 95% of riding time (ADR 0013). Per-frame delivery is reported, not gated (it was ≥ 85%, ADR 0010) |
| SOS detection | SOS from a tag in line of sight, ≤ 2 km from the station when it presses SOS, not continuously submerged | Decoded within 15 s in ≥ 99% of runs |
| SEEN round trip | Same | Delivered to the tag within 30 s of the SOS in ≥ 95% of runs |
| SOS detection and SEEN round trip, submerged (pessimistic) | Same, but the antenna is intermittently submerged after the first SOS frame (crash submersion model) | **Report only**: no threshold until Giorgio sets one (spec 19, ADR 0016) |
| Lost-contact false alarms | Baseline scenario, no incidents | ≤ 1 WATCH per 10 rider-hours |
| Virtual RIB | Crash scenario with dispatch | Reaches within 20 m of the target using RF frames only |
| Relay success (ADR 0112) | `relay-out-of-range`: SOS from a tag the station cannot hear, with one rider within 300 m who is in range of both (11.9) | The station decodes the SOS through a relay within 30 s in ≥ 95% of runs; the SEEN reaches the distressed tag through the relayer within 60 s of the SOS in ≥ 90% |
| Relay channel load (ADR 0112) | `relay-mass-event`: 30 riders, 5 SOS within a minute out of station range, in a crowd | The station position-age row still holds for the other riders. Relay airtime, as a share of the event's channel time in the worst run, is **report only** against a 2% target: it reaches about 2.5%, because suppression fails in a dense crowd (ADR 0112, open) |
| No relay without distress (ADR 0112) | Baseline scenario, no incidents | Zero relays |
| Capsize (ADR 0116) | `dinghy-capsize` | **Report only** until the M9 pilot sets thresholds: capsizes over 60 s that reach PRE_ALERT, false ALERTs per boat-hour |
| Separation (ADR 0116) | `dinghy-separation` | **Report only**: time to WATCH after going overboard, false separation alerts per boat-hour |
| Swim buoy (ADR 0117) | `swim-buoy` | **Report only**: false pre-alerts per swimmer-hour, time to ALERT after the swimmer stops |

Report-only rows print as `INFO` lines in `sim regress` and never fail it. The relay rows run on `relay-out-of-range`, `relay-mass-event` and the baseline (11.9). A rider blocked from every station by the scenario is left out of the position-age row: the station has no view of it to age. A report-only line also gives the RELAY frames per run when two riders can relay (`relay-out-of-range-two`).

**CI jobs** (GitHub Actions on GitHub-hosted `ubuntu-24.04` runners, ADR 0002): `rust-host`, `rust-fw`, `station`, `conformance`, `analysis`, `hardware`, `e2e-twin`, `scenario-regression`, `coverage`, `repo-lint`, `nix` and `audit` on every push to `main` and every pull request. Nothing runs on a schedule (ADR 0068).

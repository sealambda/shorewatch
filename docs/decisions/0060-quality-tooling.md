# 0060 — Quality tooling: coverage, mutation testing, lint and audit

Date: 2026-10-06, amended 2026-10-10, 2026-10-11 and 2026-11-28 · Status: Accepted 2026-10-12 by Giorgio, with its amendments. Fixed 2026-10-12: the twin stops and joins the HIL modem reader, which polls, so the serial port closes with the twin (verified on a pty)

This is the decision as it stands. The original text, its measurements and each amendment follow under [History](#history).

## Context

The bar is life-safety embedded software, not SaaS (Giorgio, 2026-10-10). A tag or station can end up deployed remotely, with little chance of a fix on site, and someone in a tight spot may depend on it. A check that can catch one real defect is worth its churn. A lint that is noise in one crate is switched off there, with a reason, rather than rejected everywhere.

## Decision

- **Coverage.** `just test-cov` runs `cargo llvm-cov nextest` for Rust, `mix test --cover` for the station and `pytest-cov` for the Python tools. Each has a floor a little below the measured value, only ever raised: `core_line_floor` in the justfile (`beacon-core` only), `test_coverage.summary.threshold` in `station/mix.exs`, `tool.coverage.report.fail_under` in `analysis/pyproject.toml`. Code tests cannot reach is not measured (NIF stubs, UART and GPIO modules, the twin launcher, test support; `plots.py` and `signal_server_compare.py`).
- **Mutation testing.**
  - `just mutants` runs `cargo-mutants` on `beacon-core`, locally, before a release or a hardware milestone and after changing tests in a way a diff cannot see.
  - `just mutants-diff [base]` mutates only the `core` lines changed since `base` (default `origin/main`). In CI it is `mutants.yml`, run by hand (`gh workflow run mutants --ref <branch>`) once per stack, on the top branch. Nothing enforces the run.
  - A missed or timed-out mutant is killed with a test or recorded as equivalent, with the reason, in `rust/.cargo/mutants.toml`. The documented survivors stay out of `exclude_re` on purpose.
  - Mutants use cargo's test runner, not nextest, and the default `PROPTEST_CASES`.
- **Rust lint.**
  - Pedantic clippy in every crate (`core`, `sim`, `tools`, the firmware crates, `fuzz`, `beacon_nif`), fatal through `-D warnings`. A local suppression is `#[expect(lint, reason = "…")]`, never `#[allow]`. One crate-wide allow: `cast_precision_loss` in `sim`.
  - The cast lints (`cast_possible_truncation`, `cast_sign_loss`, `cast_possible_wrap`) in `core` and the firmware crates. `must_use_candidate` is kept.
  - rustdoc denies warnings.
  - `cargo hack clippy` over core's feature powerset, on the host and on `thumbv7em-none-eabihf`, and clippy on `fw-board`'s thumb build, so the `unwrap`, `expect` and `panic` denies hold in the configurations that ship.
- **Station lint** (`just station-lint`): `mix format --check-formatted`; compile and test with `--warnings-as-errors`; Credo `--strict` (complexity ceiling 12, plus `UnsafeToAtom` on `lib/`); Sobelow `exit: "low"`; Dialyzer with a cached PLT and `:error_handling`, `:extra_return`, `:missing_return`, `:underspecs` and `:unmatched_returns`; the browser code in TypeScript, checked by `tsc --noEmit` (`strict`, `noUncheckedIndexedAccess`, `exactOptionalPropertyTypes`), and `biome ci`. The NIF crate is formatted, clippy-linted and audited.
- **Python lint.** `ruff check` with the rule set in `ruff.toml` (including `RUF100` and `SIM115`), and `ruff format --check`.
- **Repo lint** (`just lint-repo`, in `just ci` and the `repo-lint` job): cargo-shear on every Rust crate, actionlint, zizmor (every action pinned to a commit hash, `.github/zizmor.yml`), shellcheck, nixfmt, deadnix and statix.
- **Arbitrary input.** Every outside-byte decoder in `core` gets property tests on stable Rust in every run, and `just fuzz` runs cargo-fuzz locally on a pinned nightly (`rust/fuzz/`, seeds from `spec/test-vectors/`). The fuzzer stays out of CI, because a time box gives no pass or fail.
- **Tests run on cargo-nextest**, each recipe followed by `cargo test --doc`.
- **Audit** (`just audit`, online, its own CI job, not in `just ci`): cargo-deny (advisories, bans, sources) on every Rust lockfile, `mix hex.audit`, `mix deps.audit`, the unused-lock check and `npm audit` of the browser bundle. `bare-metal` (RUSTSEC-2026-0110) is accepted, because `cortex-m` 0.7 pulls it into all of Embassy. So is the unmaintained `chrono` (RUSTSEC-2026-0543): only host tools use it, and `fitparser` needs it.
- **Fast gate.** `just check` runs every lint and format check without tests.
- **Tools** come from `flake.nix` (ADR 0069). Tests that read files outside `rust/` honour `BEACON_REPO_ROOT`.

## Not adopted

| Tool | Why not |
| --- | --- |
| Licence checks | Waiting on the project licence (ADR 0002) |
| `arithmetic_side_effects` | The codec relies on wrapping and saturating arithmetic; debug-build property tests catch an accidental overflow |
| typos | 198 hits, no real typo |
| ty (Python types) | Pre-1.0; revisit at 1.0 |
| Credo optional checks | Style, apart from `UnsafeToAtom` (adopted) |
| gitleaks | Nothing in the tracked tree |
| cargo-semver-checks, Miri | No published API; `core` forbids `unsafe` |
| criterion | Host numbers don't transfer to the Cortex-M4; the `timing` build times firmware paths with the DWT cycle counter (procedure 12) |
| A commit hook | Commits go through `git-ops`; a slow hook slows each one |
| pip-audit | Offline developer tools that never ship |

## Open

- The station's Content-Security-Policy is report-only until Safari is checked; then it is enforced and Sobelow's `Config.CSP` ignore goes (spec 19).
- Whether the station should refuse to start when the Tracker cannot restore its replay windows (spec 19).
- [HW]-style check: no test drives a browser, so someone has to look at the map and listen for the chime.

## History

The original decision (2026-10-06) and each amendment, as written. Where they disagree with the sections above, the sections above hold.

### Original context (2026-10-06)

CI ran tests, rustfmt and clippy. Nothing measured how much of the code those tests exercise, or whether they would notice a change in behaviour.

- **The station** was tested but neither format-checked nor compiled with warnings as errors.
- **The Python tools** had no linter.
- **Dependencies** were never checked against security advisories.

The first measurements (2026-10-06, before the tests added with this ADR):

| Area | Line coverage | Notes |
| --- | --- | --- |
| `beacon-core` | 93.1% | |
| `beacon-sim` | 86.1% | `regress.rs` (the nightly gate), `sweep.rs` and `main.rs` at 0% |
| `beacon-tools` | 18.2% | the three binaries ran only outside `cargo test` |
| Station | 75.2% | 79.8% without hardware-only modules and NIF stubs |

Line coverage says what ran, not what was checked. A full `cargo-mutants` run on `beacon-core` took 20 minutes:

| Mutants | Count |
| --- | --- |
| Generated | 1,088 |
| Caught | 781 |
| Missed (no test noticed the change) | 194 |
| Timed out (counted as caught) | 11 |
| Did not compile | 102 |

That is 80% of the testable mutants caught. The 194 missed mutants are spread over `frame.rs` (58), `tag.rs` (31), `state.rs` (17), `modem_proto.rs` (17), `airtime.rs` (14), `ubx.rs` (11) and smaller files. They include:

- in `Keys::verify_mic`, replacing `|` with `^` survived;
- in `Position::has_position` (ADR 0026), replacing `||` with `&&` survived.

### Original decision (2026-10-06)

- **Coverage.** `just test-cov` uses `cargo-llvm-cov` for Rust, reported per package, `mix test --cover` for the station and `pytest-cov` for the Python tools. Each has a floor:
  - `core_line_floor` in the justfile, for `beacon-core` only;
  - `test_coverage.summary.threshold` in `station/mix.exs`;
  - `tool.coverage.report.fail_under` in `analysis/pyproject.toml`.

  Each floor sits a little below the measured value, because random proptest cases and test order move it slightly. Floors are only ever raised. Modules that tests cannot reach are not measured: the NIF stubs, the UART and GPIO hardware modules, the twin launcher (`just e2e`) and test support in the station; `plots.py`, a script with its own dependencies, and `signal_server_compare.py`, which needs Docker, in the Python tools.
- **`analysis/coverage` is renamed `analysis/radio_coverage`** (Giorgio, 2026-10-06). The old name shadowed coverage.py, so `pytest-cov` could not import the package it measured. The `just coverage` and `just dem` recipes keep their names.
- **Mutation testing.** `just mutants` runs `cargo-mutants`, by default on `beacon-core`. It is too slow for CI. Run it after changing `core`, and either kill every surviving mutant with a test or record why it is equivalent (`rust/.cargo/mutants.toml`).
- **Lint.**
  - rustdoc denies warnings.
  - The station must pass `mix format --check-formatted` and compile with `--warnings-as-errors`.
  - Python must pass `ruff check` with an explicit rule set in `ruff.toml` (pyflakes, pycodestyle errors, import order, bugbear, pyupgrade) and `ruff format --check` (Giorgio, 2026-10-06). The first `ruff format` rewrote 22 files and changed no behaviour.
  - `just check` runs every lint and format check without tests, as a fast gate before pushing.
- **Audit.** `just audit` runs `cargo-deny` (advisories, bans, sources) on all four Rust lockfiles, plus `mix hex.audit` and the unused-lock check.
  - It is online, so it is a separate CI job and not part of `just ci`. (It also ran nightly until ADR 0068.)
  - The deprecated `bare-metal` (RUSTSEC-2026-0110) is accepted, because `cortex-m` 0.7 pulls it into all of Embassy.
- **Pins.**
  - `cargo-llvm-cov`, `cargo-deny` and `ruff` are pinned in `.tool-versions`.
  - The `llvm-tools` component is added to `rust-toolchain.toml`.
  - `cargo-mutants` is pinned inside `just mutants`. It has no prebuilt macOS arm64 binary, and listing it in `.tool-versions` would compile it in every CI job.
- **Repo root.** Tests that read files outside `rust/` (vectors, scenarios) honour `BEACON_REPO_ROOT`. Tools that test a copy of `rust/`, such as cargo-mutants, need it. Without the variable, nothing changes.

### Not adopted, for now (2026-10-06)

- **Licence checks** (`cargo deny check licenses`). The allow-list follows from the project's own licence, which is still open (ADR 0002).
- **Others:**
  - Credo: Elixir style.
  - Dialyzer: Elixir 1.20's compiler type checks plus warnings-as-errors cover the main gain.
  - Sobelow: Phoenix security lint.
  - cargo-fuzz: needs nightly; proptest covers the codec.
  - cargo-nextest.
  - typos and actionlint.
  - Pedantic clippy: churn.
  - A git hook: commits go through `git-ops`, and a slow hook would slow each one.

### Original consequences (2026-10-06)

- CI gains two jobs, `coverage` (with HTML reports as artifacts) and `audit`. The station and analysis jobs gain their lint steps.
- A test that only executes code no longer raises the bar much. Mutants and floors make a missing assertion visible.

### Results of the first round (2026-10-06)

| Area | Line coverage before → after | Tests |
| --- | --- | --- |
| `beacon-core` | 93.1% → 99.7% (floor 98) | 121 → 207 |
| `beacon-sim` | 86.1% → 92.9% | + CLI, regression-gate and vecgen tests |
| `beacon-tools` | 18.2% → 66.4% | `vecgen --check` now runs in `cargo test` |
| Station | 79.8% → 90.5% (floor 88) | 76 → 197 |
| Python tools | 78% → 92% (floor 90) | 43 → 46: `spot.py` 50% → 98%, end to end on a synthetic extract |

- **Mutants in `beacon-core`.** Missed mutants fell from 194 to 14. A full re-run (`just mutants`, 13 min) tested 1,079 mutants: 970 caught, 1 timed out, 103 did not compile, and only the five documented below were missed.
  - Nine are equivalent and excluded in `rust/.cargo/mutants.toml`, with reasons.
  - Five are left visible. Two depend on `PROTOCOL_VERSION == 0` and become real at v1, two are constant expressions with the same value, and one differs only in float rounding.
  - The `verify_mic` gap was real. Before, only a proptest caught it, about once in 256 runs.
- **Nightly gate.** `sim regress` is now tested both ways: it passes on the committed scenarios, and every gating row fails when its scenario is broken on purpose.
- **`rib-cli` and `beacon-provision`** still show 0%. Their tests drive the binary or the library, but a killed child process writes no coverage data.
- **Station bugs found and fixed,** each with a test that failed before the fix:
  - **Hung Radio.** A Radio process too busy to answer made the station deaf, but never raised `radio_down` (ADR 0025). The fallback health had no `link_down_since`, so the 30 s threshold never elapsed. It now counts from the start of the deaf period.
  - **Tracker crash.** `Tracker` loaded replay windows before flushing `Store`. After a Tracker crash, window updates still held in `Store` were lost, and a replayed frame was accepted and answered. It now flushes first.
- **Found and recorded, not fixed.** Codec error-atom differences (ADR 0022), position retention against spec 14.5, and the oversize-TX error: spec 19, known issues. All three have since been fixed (ADR 0022 amendment, ADR 0029, spec 14.7). Also, `TagStats::tx_deferred_duty` counted retry attempts, about one a second, rather than deferrals. Only the metric was affected, and it now counts each held-back transmission once.

### Amendment (2026-10-10): Credo, Sobelow and mix_audit

Giorgio asked for static analysis in the station. This reverses part of "Not adopted" above. Dialyzer, pedantic clippy and a commit hook stay out, for the reasons given there.

- **Credo** runs `--strict` (`station/.credo.exs`, `strict: true`).
  - The first run found 19 issues: 7 nested-module aliases, 1 single-clause `with`, 1 nesting too deep and 10 functions over the default cyclomatic complexity of 9. The first three kinds were fixed.
  - The complexity ceiling is set to 12, the existing maximum. The two functions above it carry an inline exception with the reason. `StationWeb.Present.tag_row/3` is a flat field map where every `f && f.x` counts as a branch. `Station.Rules.radio_health/1` is the radio-down logic pinned by ADR 0025's tests, and it is not restructured for a metric.
- **Sobelow** runs with `exit: "low"` (`station/.sobelow-conf`). It found 11 issues:
  - Each code-level false positive has an inline `sobelow_skip` with its reason: send_file paths confined by `Path.safe_relative/1` or fixed by config, the LiveView upload temp file, and a content type taken from a fixed map.
  - The download pipeline gained `protect_from_forgery`. It serves only a GET, so nothing changes, but the pipeline no longer depends on that staying true.
  - Three config-level checks are ignored. `Config.HTTPS`: plain HTTP is the design (spec 14.6). `Config.CSWH`: `check_origin` is set in `runtime.exs`, which Sobelow does not read. `Config.CSP`: a real gap, recorded in spec 19.
- **mix_audit** (`mix deps.audit`) checks Hex packages against known vulnerabilities in `just audit`, next to `mix hex.audit`.
- **`beacon_nif`** is a standalone crate outside the `rust/` workspace, so no recipe checked it. It is now formatted (the first `cargo fmt` changed only layout), linted with clippy and audited with cargo-deny, using `rust/deny.toml`.
- `just station-lint` runs Credo, Sobelow and the NIF crate's checks. `just lint` and `just station-test` (and so the CI `station` job) call it.

### Amendment (2026-10-10): the rejected tools, measured

Giorgio asked for a review of what this ADR left out, and of tools it never considered. Each was run on the repo as it stands, and kept or dropped on what it found, not on its reputation.

**Corrections to the text above.**
- `.tool-versions` no longer exists. ADR 0069 moved every tool into `flake.nix`, cargo-mutants included, so the "Pins" bullet is historical.
- "proptest covers the codec" was only partly true:
  - `frame::decode` and the NMEA and UBX framers got arbitrary bytes, but only up to 64 bytes, and modem messages go up to `MAX_RAW`.
  - The UBX and NMEA checksums stop random bytes before the payload and field parsers, so those parsers had never seen garbage.

#### Adopted

- **Arbitrary input for every outside-byte decoder** (spec 9).
  - New properties:
    - modem messages of every type up to `MAX_RAW`, through `parse_raw`, the deframer and `unframe`;
    - UBX NAV-PVT and ACK payloads inside valid frames;
    - GGA and RMC sentences with one garbage field and a valid checksum.
  - No panic in 100,000 cases each.
  - They run on stable Rust in every CI run. The fuzzer below explores further, locally.
- **Cast lints in `core` and the firmware crates**: `cast_possible_truncation`, `cast_sign_loss`, `cast_possible_wrap`.
  - Ten hits in `core` and two in `fw-board`; none was a bug.
  - Sign reinterpretations now say so with `cast_signed()` or `cast_unsigned()`.
  - The saturating float conversions and the duty-ledger slot carry an `allow` with the reason.
- **`just lint-repo`** runs locally, in `just ci` and in a new `repo-lint` CI job:
  - **cargo-shear** found six unused dependencies, all removed: `cipher` in `core`, `hex` and `libc` in `sim`, and `embedded-storage`, `embedded-storage-async` and `rand_core` in `fw-tag`. `cortex-m-rt` (both firmware crates) and `cortex-m` (`fw-modem`) are needed without a `use`, so they are listed as ignored.
  - **cargo-hack** checks every feature combination of `core`: all of them on the host, and all without `std` on `thumbv7em-none-eabihf`. All pass today, and a `serde`-without-`std` break would now fail CI.
  - **actionlint** found nothing.
  - **zizmor** found two real issues:
    - jobs had the default token permissions, now `contents: read`;
    - `actions/checkout` left the token in `.git`, now `persist-credentials: false`.

    Its `unpinned-uses` audit wants commit-hash pins. The project pins the newest full version tag, so `.github/zizmor.yml` accepts tag pins. Hash pinning is an open question for Giorgio (spec 19).
  - **shellcheck** (one script), **nixfmt**, **deadnix** and **statix**. deadnix found one unused lambda argument in `flake.nix`.
- **Station tests with warnings as errors** (`mix test --warnings-as-errors`). `mix compile` never covered the `.exs` test files. They are clean today.
- **Credo `UnsafeToAtom` on `lib/`.** Atoms are never collected, so an atom made from serial or HTTP input could fill the table and stop the VM. No hit in `lib/` today; tests may still use `String.to_atom`.
- **ruff `RUF100` and `SIM115`.**
  - `RUF100` removed 8 `noqa` comments that suppressed nothing.
  - `SIM115` found the bench tool `modem_bench.py` writing its CSV through an 8 KB buffer until Ctrl-C, so a pulled cable lost the last rows. It is now line-buffered.
  - `hw/kicad/pcb_build.py` and `pcb_finish.py` are exempt from `SIM115`: the layout digest hashes them (ADR 0064), so even a lint fix would mark the board stale. *Deleted with rev A's pipeline (ADR 0104), and the exemption with them.*
- **`npm audit`** of the station's browser bundle (MapLibre, PMTiles, the Protomaps styles) in `just audit`. The browser bundle is the only shipped lockfile that was not audited.
- **cargo-nextest** runs the Rust tests in every recipe, `fw-board` and coverage (`cargo llvm-cov nextest`) included. The host workspace's 370 tests take 10 s instead of 21.5 s (warm, three runs each), because each test is its own process and test binaries run in parallel. Nextest does not run doctests, so each recipe follows it with `cargo test --doc`. `just mutants` keeps cargo's runner: measured in the next amendment, nextest was slower and caught nothing more.
- **cargo-fuzz**, local only (`just fuzz`), in `rust/fuzz/` with its own lockfile. The property tests above never got past the UBX and NMEA checksums until their strategies were rebuilt by hand. A coverage-guided fuzzer finds those paths by itself, and it keeps finding new ones as the decoders change.
  - Four targets, one per outside-byte decoder: `frame`, `modem`, `ubx`, `nmea`. Seeds come from `spec/test-vectors/` plus one valid UBX and NMEA message each (`rust/fuzz/seed.py`).
  - `frame` decodes each input twice, once as received and once with the MIC recomputed. `nmea` feeds the raw stream, then each line again as a sentence body with a valid checksum.
  - Reach test: a `panic!` placed behind the MIC and behind the NMEA coordinate range check was hit within a 60 s run.
  - First runs: 60 s per target, about 49 million inputs in all, no crash.
  - Nightly 2026-10-01 is pinned in a separate `fuzz` dev shell, so the default shell and CI stay on stable. `just lint-repo` checks formatting, clippy and unused dependencies for the crate on stable, and `just audit` runs cargo-deny on its lockfile.
  - It stays out of CI because a time box gives no pass or fail.
- **Mutants, re-run** on `beacon-core` after these changes: 1,300 mutants. Two new survivors, both in `ubx.rs`:
  - The skip limit `len > MAX_SKIP_LEN` against `>=`: the test at exactly 512 bytes now hides a frame in the payload, which would decode if the header were dropped.
  - `cfg_valset`'s scratch size `4 + 64 * 8` against `4 * 64 * 8`: 64 items of key + `U4` fit exactly, so the larger buffer is equivalent and excluded.

  Four survivors stay visible: the two `PROTOCOL_VERSION` ones, `1 << 0` against `1 >> 0`, and `normalize_lon`'s `d + 180` against `d - 180`, which differ only in float rounding under `% 360`. One mutant still times out (`cut /= 1` in the `LOG` truncation loop never ends). Run on a busy machine, two more mutants hit the timeout; one of them was the `normalize_lon` survivor.

#### Still not adopted, with the measurement

| Tool | What it found | Why not |
| --- | --- | --- |
| Dialyzer | 53 s with a cold PLT. 7 warnings because Mix is missing from the PLT, and 1 real one: an unreachable `segments([], _)` clause in `Rules.Engine`, now deleted | Adopted in the next amendment, with a cached PLT |
| Pedantic clippy, whole group | 276 (`core`), 628 (`sim`), 580 (`tools`), 136 of them `must_use_candidate` | Adopted in the next amendment |
| `arithmetic_side_effects` | 91 sites in `core` | The codec relies on wrapping and saturating arithmetic. The property tests run in debug, where overflow panics, so they would catch an accidental overflow |
| typos | 198 hits, 0 real typos: register names (`THS`), `hte`/`thr` (heights, thresholds), German and Italian in `hw/research/`, and `tio` | A growing allow-list with nothing to catch |
| ty (Python types, 0.0.x) | 4 in `analysis/` (one worth a look: `float(p.get("lat"))` on a GPX point without `lat`), 96 in `hw/`, mostly missing stubs for SKiDL and build123d | Pre-1.0, so the noise outweighs the findings. Revisit at 1.0 |
| Credo optional checks | 318 `Specs`, 185 `UnusedVariableNames`, 86 `ImplTrue`, about 45 `ABCSize`, 19 `PassAsyncInTestCases`, nothing in `DuplicatedCode` | Style. Only `UnsafeToAtom` guards against a failure, and it is adopted above |
| biome (JS) | 3 style warnings in 517 lines | Adopted in the next amendment, with the code moved to TypeScript |
| gitleaks | Hits only in vendored `deps/` and the dev and test `secret_key_base` | Nothing in the tracked tree |
| Licence checks | — | Still waiting on the project licence (ADR 0002) |
| cargo-semver-checks, Miri | — | No published API (`publish = false`); `core` forbids `unsafe` |
| A commit hook | — | As before |
| pip-audit for the Python tools | — | Offline developer tools that never ship |

### Amendment (2026-10-10): the life-safety bar

Giorgio overruled three verdicts in the table above (pedantic clippy, Dialyzer and biome) and asked for the browser code in TypeScript. The bar is life-safety embedded software, not SaaS. A tag or station can end up deployed remotely, with little chance of a fix on site. The device is not an official rescue device, but someone in a tight spot may depend on it. A check that can catch one real defect is worth its churn. A lint that is noise in one crate is switched off there, with a reason, rather than rejected everywhere.

#### Pedantic clippy, in every crate

- `pedantic = { level = "warn", priority = -1 }` in every crate's `[lints.clippy]`: `core`, `sim`, `tools`, the three firmware crates, `fuzz` and `beacon_nif`. CI's `-D warnings` makes it fatal. Individual lints override the group.
- **868 hits**, counted once per crate, lint and source position over the twelve configurations CI builds:

  | Crate | Hits |
  | --- | --- |
  | `core` | 264 |
  | `sim` | 406 |
  | `tools` | 46 |
  | `fw-board` | 121 |
  | `fw-tag` | 17 |
  | `fw-modem` | 6 |
  | `beacon_nif` | 7 |
  | `fuzz` | 1 |

  The figures above (276, 628, 580) linted each package's workspace dependencies too, and counted lib and test targets twice. The firmware crates had never been measured.
- **How they were resolved:**
  - 429 by `cargo clippy --fix`.
  - 26 by proper nouns in `rust/clippy.toml` (`doc-valid-idents`: LoRa, BeiDou, SX126x and others).
  - 413 by hand: 81 literal separators (24-bit IDs grouped as kind byte, then index: `0xF0_0001`), 71 `# Errors` sections, and code edits.
- **Suppressions.** A local suppression is `#[expect(lint, reason = "…")]`, never `#[allow]`, so one that stops firing fails the build. There are 60, mostly the cast lints and `too_many_lines` in the simulator, `too_many_lines` on CLI dispatch, and `struct_excessive_bools` where the flags are independent facts.
  - A function-level cast `expect` on a large simulator function also hides any lossy cast added there later.
- **One crate-wide allow** (Giorgio, 2026-10-10): `cast_precision_loss` in `sim`, 74 hits. Each converts a count, an index or a timestamp to `f64` for statistics, and precision is lost only above 2^53. `core` and the firmware keep the lint.
- **`must_use_candidate`** (265 hits) is kept. An ignored return value is the defect class this ADR cares about. Core's 136 new `#[must_use]` found no ignored result downstream.
- **What it found:**
  - **`rib-cli` panicked at start-up** when the monotonic clock was under 2 s old, because `Instant::now() - Duration::from_secs(2)` underflowed. It now falls back to `now`.
  - **A scenario could wrap its background airtime.** `background_airtime_ms * 1000` became a `u32` of µs, so a value of 4,294,968 ms or more turned into a short burst. `Scenario::validate` now rejects it, with a test.
  - **The HIL modem reader thread is detached.** It keeps the serial port open after the twin stops, until the modem next sends a byte. Fixed 2026-10-12 (status line).
- **Gates that never ran.** CI ran clippy on neither `core` without `std` nor the firmware target: `lint-repo` used `cargo hack check`, and `fw-test` only built `fw-board` for thumb. So even the existing `unwrap`, `expect` and `panic` denies were not enforced in the configurations that ship. `lint-repo` now runs `cargo hack clippy` over core's feature powerset on the host and on `thumbv7em-none-eabihf`, and `fw-test` runs clippy on `fw-board`'s thumb build with `lora`. All of them are clean.
- **Behaviour.** `just vectors-check` stays clean.

#### Dialyzer, with a cached PLT

- `dialyxir` 1.4.8, as a dev and test dependency. It runs as `MIX_ENV=test mix dialyzer` in `just station-lint`, so CI reuses the test build.
- Mix and ExUnit are in the PLT, which lives in `station/priv/plts/` (gitignored). The CI `station` job caches that directory, keyed on `flake.lock` (OTP and Elixir) and `station/mix.lock`.
- Cold 41 s, warm 3 s.
- **Flags.**
  - The default set is clean.
  - `:error_handling`, `:extra_return`, `:missing_return` and `:underspecs` are also clean and are on. The last three are clean largely because few functions have a `@spec` (Credo counts 318 without one). They will start firing as specs are added.
  - `:unmatched_returns` found 44 ignored results. It is on (Giorgio, 2026-10-10), so every result is now matched, handled, or discarded on purpose with `_ =`:
    - **26 discarded on purpose.** PubSub broadcasts on the single-node `:pg` adapter, the name cache refresh, closing a read-only file or a port that is about to be released, and killing a twin that may already have exited.
    - **18 asserted or handled.** A LiveView that fails to subscribe now crashes and remounts instead of silently missing alerts. The same applies to the tick timers, the ETS table and the twin's `Task` and `:inets`.
- **What it found:**
  - **Withdrawing a mark that was already gone gave the operator no feedback** (`SurveyLive`). The page now says so, with a test that failed before the fix.
  - **`Survey.void_mark/2` returned `:ok` even if writing the event failed,** so a mark could look withdrawn when it was not. It now asserts the write, as `add_mark/2` does. This was found while fixing the previous item.
  - **The Tracker swallowed a failure to restore the replay windows at start-up** (`rescue _ -> :ok`). It now logs an error. Whether the station should refuse to start instead is open (spec 19).
  - **The roster's name refresh hid database errors,** leaving stale rider names. It now logs them.
  - **`mix station.twin` ignored a failure to delete a stale twin database,** which then rejects every tag as a replay. It now stops with an error.
- The packaged release fetches prod dependencies only, so the `fetchMixDeps` hash did not move.

#### TypeScript and biome for the browser code

- **The conversion.** `app`, `chime` and `map_hook` are now `.ts`. esbuild strips the types without checking them, so `tsc --noEmit` checks them in `station-lint`. TypeScript 7 comes from the Nix shell.
- **`tsconfig.json`** turns on `strict`, `noUncheckedIndexedAccess` (the counterpart of `indexing_slicing`), `exactOptionalPropertyTypes` and `verbatimModuleSyntax`. `any` and `!` are not used.
- **Types.**
  - Server payloads are typed from the Elixir that builds them.
  - `MapHook` is a class extending LiveView's `ViewHook`, so a typo in a field name no longer passes as `any`.
  - `phoenix`, `phoenix_html`, the colocated hooks and `vendor/topbar` ship no types. Minimal shims declare what is used.
  - No npm package was added, so the npm lockfile and its Nix hash are unchanged.
- **biome 2.5.15** (`station/assets/biome.json`): recommended rules, plus the formatter. `just station-lint` runs `biome ci`, and `just fmt` formats with it. The CSS formatter is off, because it would split the one-line `@apply` rules. `just station-test` runs `npm ci` first, since `tsc` reads MapLibre's types from `node_modules`.
- **What the conversion found.** None of these came from the tools themselves: tsc and biome found style issues only. They came from the review that typing forced.
  - **The alert chime could stay silent for the whole session.** A browser `AudioContext` created before any click starts suspended, and the code reused it. So an alert before the first click silenced every later one. The chime now resumes the context.
  - **The map could draw the previous rider's track under a newly selected rider.** This happened when the server sent no track for that rider. The track now has to belong to the selected rider.
  - **A dead `removed` branch in the tags handler** was deleted; the server never sent it.
- **[HW]-style check for Giorgio.** No test drives a browser, so someone has to look at the map and listen for the chime: selecting a rider, the SOS pulse, and the chime after the first click.

#### Measured, not adopted

- **cargo-mutants on nextest.** It caught exactly the same mutants as cargo's runner, but was slower:

  | Sample | Mutants | cargo | nextest |
  | --- | --- | --- | --- |
  | `state.rs` | 106 | 7 min 8 s | 9 min |
  | `sched.rs` + `time.rs`, run order swapped | 52 | 83 s | 145 s |

  Its build step per mutant is about 2.5 times slower. `just mutants` keeps cargo (Giorgio, 2026-10-10). `--test-tool nextest` remains available on demand.
- **criterion.** The host workloads are fast: `sim regress` takes 9 s and `sim sweep` 15 s, on a busy machine. The code whose speed matters runs on the Cortex-M4, where host numbers don't transfer. Nextest runs criterion benches once each, as tests, and measures nothing. Not adopted (Giorgio, 2026-10-10).
  - Instead, a planned [HW] task will time the firmware paths on the board with the DWT cycle counter through probe-rs: frame encode plus MIC, and GNSS fix to TX.

#### Mutants after these changes

- `just mutants` on `beacon-core` tested 1,292 mutants: 1,155 caught, 131 did not compile, 1 timed out (`cut /= 1`, as before) and 5 missed.
  - Four are the documented survivors.
  - The fifth, first seen in this run, was equivalent: `2 + 2` against `2 * 2` in `MAX_RAW`, where `*` binds first and the sum stays 271. The constant now reads `1 + 8 + 4 + 1 + …`, and its ten mutants are all caught or do not compile.
- The run took 2 h 13 min against 13 min before: about 4 s to build and 3 s to test each mutant. The unmutated baseline was as slow (4 s and 2 s), so the mutants are not the cause. A macOS first-run scan of each fresh test binary explained part of an earlier slowdown; the rest is not yet explained.

### Amendment (2026-10-11): mutants on the diff, in CI

#### Where the time goes

A full `just mutants` run builds and tests each mutant one after the other. The run after ADR 0039's arithmetic batch tested 837 mutants in 52 min, about 3.7 s each:

- About 1 s to rebuild `beacon-core` and relink its seven test binaries.
- About 2.4 s for `tests/props.rs`: proptest in a debug build. Every other test binary finishes in under 0.05 s.
- The 2 h runs of the previous amendment were the macOS first-run scan. With the terminal listed under Developer Tools, per-mutant test time is back to the baseline's.

#### Decision

- **`just mutants-diff [base] [args]`** mutates only the `beacon-core` lines changed since `base` (default `origin/main`), through `cargo mutants --in-diff`, with 4 jobs by default. On ADR 0039's arithmetic commits that is 66 mutants in 60 s, against 52 min for a full run of the same files.
- **CI runs it on every pull request**, against the pull request's base, with 2 jobs on the 4-vCPU runner.
  - A missed or timed-out mutant fails the job. Kill it with a test, or add it to `rust/.cargo/mutants.toml` with the reason it is equivalent.
  - A pull request that touches no `core` lines tests nothing and passes.
- **No nightly full run.** ADR 0068 removed the schedule because a run on unchanged code repeats the last result. Every change to `core` now reaches `main` through a pull request whose diff was mutated.
- **The full run stays local:** `just mutants -j 4`, before a release or a hardware milestone, and after changing tests in a way that a diff cannot see.
- `PROPTEST_CASES` stays at its default under mutants. Fewer cases would roughly halve the time per mutant, but `props.rs` kills mutants that no other test catches.

#### Consequences

- A direct push to `main`, with no pull request, gets no mutants job. Branch protection, or a `just mutants-diff` before pushing, covers that.
- The documented survivors stay out of `exclude_re`, so a pull request that edits one of their lines fails until someone looks at it again. That is the intent: the `PROTOCOL_VERSION` pair stops being equivalent as soon as the version changes.
- The `cut /= 1` timeout recorded above is gone: since ADR 0039's arithmetic batch the loop uses `saturating_sub`, which cargo-mutants does not rewrite into an endless loop.

### Amendment (2026-10-11): mutants by hand, once per stack

Running `mutants-diff` on every pull request was still too slow: each layer of a stack paid for it, and every push ran it again.

- **The job moves to its own workflow, `mutants.yml`, triggered only by `workflow_dispatch`.** `gh workflow run mutants --ref <branch>` mutates the `beacon-core` lines changed between `main` (the `base` input) and that branch.
- **Run it once per stack, on the top branch, against `main`.** That diff holds the `core` changes of every layer. Finding the top of a stack automatically would need a pull-request API query on every run; a manual trigger needs none.
- This replaces "CI runs it on every pull request" in the previous amendment. The rest of that amendment stands.

#### Consequences

- Nothing enforces the run. A change to `core` can reach `main` without its diff being mutated: the reviewer asks for a run, or the author runs `just mutants-diff` locally.
- A manual run reports on its commit, not as a required pull-request check.

### Amendment (2026-11-28): actions pinned to commit hashes, and the first CI audit

The repository now requires a full commit hash in every `uses:`, so a workflow that names a tag fails at startup. This settles the open question in spec 19.

- **Every action is pinned to the commit of its newest full version tag, with that tag in a comment** (`actions/checkout@<sha> # v7.0.1`). `.github/zizmor.yml` sets `unpinned-uses` to `hash-pin` for every owner, GitHub's own included.
- **The first CI run of `just audit` failed on advisories that were already there.** `heapless` 0.9.3 had nine soundness advisories (RUSTSEC-2026-0574 to 0582), fixed in 0.9.4. `embassy-usb`'s default `usbd-hid` feature pulled an unfixed `heapless` 0.8 into the firmware; no firmware uses HID, so every firmware crate turns `embassy-usb`'s default features off. `plug`, `phoenix`, `phoenix_live_view` and `db_connection` move to their fixed patch releases. `chrono` is accepted (above).
- **`hw-check` takes `just` from PyPI** (`uvx --from rust-just==1.58.0`) instead of `taiki-e/install-action`, which is not on the repository's allowed-actions list.

#### Consequences

- A moved tag no longer changes what CI runs. An update is a new hash, and the comment must name the tag that points to it.

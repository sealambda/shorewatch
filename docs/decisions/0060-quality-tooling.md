# 0060 — Quality tooling: coverage, mutation testing, lint and audit

Date: 2026-10-06 · Status: Proposed

## Context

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

## Decision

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

## Not adopted, for now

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

## Consequences

- CI gains two jobs, `coverage` (with HTML reports as artifacts) and `audit`. The station and analysis jobs gain their lint steps.
- A test that only executes code no longer raises the bar much. Mutants and floors make a missing assertion visible.

## Results of the first round (2026-10-06)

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

## Amendment (2026-10-10): Credo, Sobelow and mix_audit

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

## Amendment (2026-10-10): the rejected tools, measured

Giorgio asked for a review of what this ADR left out, and of tools it never considered. Each was run on the repo as it stands, and kept or dropped on what it found, not on its reputation.

**Corrections to the text above.**
- `.tool-versions` no longer exists. ADR 0069 moved every tool into `flake.nix`, cargo-mutants included, so the "Pins" bullet is historical.
- "proptest covers the codec" was only partly true:
  - `frame::decode` and the NMEA and UBX framers got arbitrary bytes, but only up to 64 bytes, and modem messages go up to `MAX_RAW`.
  - The UBX and NMEA checksums stop random bytes before the payload and field parsers, so those parsers had never seen garbage.

### Adopted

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
  - `hw/kicad/pcb_build.py` and `pcb_finish.py` are exempt from `SIM115`: the layout digest hashes them (ADR 0064), so even a lint fix would mark the board stale.
- **`npm audit`** of the station's browser bundle (MapLibre, PMTiles, the Protomaps styles) in `just audit`. The browser bundle is the only shipped lockfile that was not audited.
- **cargo-nextest** runs the Rust tests in every recipe, `fw-board` and coverage (`cargo llvm-cov nextest`) included. The host workspace's 370 tests take 10 s instead of 21.5 s (warm, three runs each), because each test is its own process and test binaries run in parallel. Nextest does not run doctests, so each recipe follows it with `cargo test --doc`. `just mutants` keeps cargo's runner, because its speed with nextest was not measured.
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

### Still not adopted, with the measurement

| Tool | What it found | Why not |
| --- | --- | --- |
| Dialyzer | 53 s with a cold PLT. 7 warnings because Mix is missing from the PLT, and 1 real one: an unreachable `segments([], _)` clause in `Rules.Engine`, now deleted | One dead clause in 56 modules. Elixir 1.20's checks cover the rest, and CI would need a PLT cache in the Nix job |
| Pedantic clippy, whole group | 276 (`core`), 628 (`sim`), 580 (`tools`), 136 of them `must_use_candidate` | Churn. Its three cast lints are adopted above |
| `arithmetic_side_effects` | 91 sites in `core` | The codec relies on wrapping and saturating arithmetic. The property tests run in debug, where overflow panics, so they would catch an accidental overflow |
| typos | 198 hits, 0 real typos: register names (`THS`), `hte`/`thr` (heights, thresholds), German and Italian in `hw/research/`, and `tio` | A growing allow-list with nothing to catch |
| ty (Python types, 0.0.x) | 4 in `analysis/` (one worth a look: `float(p.get("lat"))` on a GPX point without `lat`), 96 in `hw/`, mostly missing stubs for SKiDL and build123d | Pre-1.0, so the noise outweighs the findings. Revisit at 1.0 |
| Credo optional checks | 318 `Specs`, 185 `UnusedVariableNames`, 86 `ImplTrue`, about 45 `ABCSize`, 19 `PassAsyncInTestCases`, nothing in `DuplicatedCode` | Style. Only `UnsafeToAtom` guards against a failure, and it is adopted above |
| biome (JS) | 3 style warnings in 517 lines | Too little code to justify a linter |
| gitleaks | Hits only in vendored `deps/` and the dev and test `secret_key_base` | Nothing in the tracked tree |
| Licence checks | — | Still waiting on the project licence (ADR 0002) |
| cargo-semver-checks, Miri | — | No published API (`publish = false`); `core` forbids `unsafe` |
| A commit hook | — | As before |
| pip-audit for the Python tools | — | Offline developer tools that never ship |

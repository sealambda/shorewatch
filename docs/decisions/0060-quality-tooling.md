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

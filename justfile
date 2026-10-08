# Wind-sports rescue beacon — task runner. `just --list` for everything.

set shell := ["bash", "-euo", "pipefail", "-c"]

m := "--manifest-path rust/Cargo.toml"

# Test-coverage floors (ADR 0060): a little below the measured values, so
# random proptest cases and test order do not flake them. Raise, never lower.
core_line_floor := "98"

default:
    @just --list

# Full local CI: every job that runs on push, except the online `audit`.
ci: rust-host conformance fw-build station-test analysis-test hw-check e2e test-cov

# Format check, clippy and tests for the host workspace (core, sim, tools).
rust-host:
    cargo fmt {{m}} --all --check
    cargo clippy {{m}} --workspace --all-targets -- -D warnings
    RUSTDOCFLAGS="-D warnings" cargo doc {{m}} -q --workspace --no-deps
    cargo test {{m}} --workspace
    cargo build {{m}} -p beacon-core --target thumbv7em-none-eabihf

# Test vectors: committed files are current and pass an independent implementation.
conformance: vectors-check
    cargo test {{m}} -p beacon-core --test vectors
    uv run --python 3.12 spec/test-vectors/check_vectors.py
    just _mix-bootstrap
    cd station && mix deps.get --quiet && mix test test/station/codec_conformance_test.exs

# Regenerate spec/test-vectors/*.json (bump the protocol version if bytes change).
vectors:
    cargo run {{m}} -q -p beacon-tools --bin vecgen

# Fail if the committed vectors differ from what vecgen produces.
vectors-check:
    cargo run {{m}} -q -p beacon-tools --bin vecgen -- --check

# Run beacon-core tests only (M1 acceptance).
test-core:
    cargo test {{m}} -p beacon-core
    cargo build {{m}} -p beacon-core --target thumbv7em-none-eabihf

# Format Rust (host and firmware), Elixir and Python.
fmt:
    cargo fmt {{m}} --all
    for c in fw-board fw-tag fw-modem; do (cd rust/$c && cargo fmt); done
    cd station && mix format
    ruff format .

# Fast gate before pushing: formatting and lints in every language, no tests.
check: lint
    cargo fmt {{m}} --all --check
    for c in fw-board fw-tag fw-modem; do (cd rust/$c && cargo fmt --check); done
    cd station && mix format --check-formatted
    ruff format --check .

# Lints only: clippy, rustdoc, Elixir warnings-as-errors and ruff.
lint:
    cargo clippy {{m}} --workspace --all-targets -- -D warnings
    RUSTDOCFLAGS="-D warnings" cargo doc {{m}} -q --workspace --no-deps
    cd station && MIX_ENV=test mix compile --warnings-as-errors
    ruff check .

# --- Quality (ADR 0060) -----------------------------------------------------

# HTML reports: rust/target/llvm-cov/html/index.html, station/cover/ and analysis/htmlcov/.
# Test coverage with floors: Rust (floor on beacon-core), the station and the Python tools.
test-cov: _mix-bootstrap
    cd rust && cargo llvm-cov --workspace --html
    cd rust && cargo llvm-cov report --summary-only --package beacon-core --fail-under-lines {{core_line_floor}}
    cd station && mix deps.get --quiet && mix test --cover
    cd analysis && uv run pytest -q --cov --cov-report=term --cov-report=html

# Reports land in rust/mutants.out/; other crates: `just mutants -p beacon-sim -f world.rs`.
# Mutation testing (slow). A clean beacon-core run exits non-zero: 5 documented survivors, 1 expected timeout (ADR 0060).
mutants *args="-p beacon-core":
    cd rust && BEACON_REPO_ROOT="{{justfile_directory()}}" mise exec cargo:cargo-mutants@27.1.0 -- cargo mutants {{args}}

# Security advisories, crate sources and duplicate versions for every lockfile, plus retired Hex packages. Online.
audit: _mix-bootstrap
    cd rust && for c in Cargo.toml fw-board/Cargo.toml fw-tag/Cargo.toml fw-modem/Cargo.toml; do cargo deny --manifest-path $c check advisories bans sources; done
    cd station && mix deps.get --quiet && mix hex.audit && mix deps.unlock --check-unused

# --- Firmware (M6) ---------------------------------------------------------

# Host tests and lint for hardware-independent firmware logic.
fw-test:
    cd rust/fw-board && cargo fmt --check && cargo test && cargo clippy --all-targets -- -D warnings && cargo build --target thumbv7em-none-eabihf --features lora

# Build and lint the modem and the tag firmware for both tag boards (thumbv7em-none-eabihf; spec 21.7).
fw-build: fw-test
    cd rust/fw-modem && cargo fmt --check && cargo clippy --release -- -D warnings && cargo build --release
    cd rust/fw-tag && cargo fmt --check && cargo clippy --release -- -D warnings && cargo build --release
    cd rust/fw-tag && cargo clippy --release --no-default-features --features board-rev-a -- -D warnings && cargo build --release --no-default-features --features board-rev-a

# Flash the modem over SWD and stream RTT logs [HW] (docs/procedures/01-flashing.md).
fw-flash-modem:
    cd rust/fw-modem && cargo run --release

# Flash a tag over SWD and stream RTT logs [HW] (docs/procedures/01-flashing.md).
fw-flash-tag:
    cd rust/fw-tag && cargo run --release

# Flash a rev A tag board over SWD (Tag-Connect) and stream RTT logs [HW] (docs/procedures/07-rev-a-bring-up.md).
fw-flash-tag-rev-a:
    cd rust/fw-tag && cargo run --release --no-default-features --features board-rev-a

# --- Hardware (spec 21) -----------------------------------------------------

# Fail unless kicad-cli is the pinned KiCad 10.0.6 (Homebrew does not pin it; spec 4).
hw-tools:
    cd hw && uv run python -m beacon_hw tools

# Tag rev A: design rules, generated files current, ngspice soft start, PCB DRC and netlist parity, schematic parity and ERC, JLC CPL offsets.
hw-check: hw-tools
    cd hw && uv run python -m beacon_hw check
    cd hw && uv run pytest -q

# Build, autoroute (pinned Freerouting, fetched once online) and finish hw/tag/tag-rev-a.kicad_pcb; review before keeping.
hw-layout: hw-tools
    cd hw && uv run python -m beacon_hw layout

# Online: recompute the JLCPCB CPL rotation and centroid offsets from EasyEDA footprints (hw/parts/jlc_cpl.toml).
hw-jlc:
    cd hw && uv run python -m beacon_hw jlc

# JLCPCB order files for rev B in a fresh hw/out/fab/: zipped Gerbers and drill, BOM, corrected CPL (docs/procedures/09).
hw-fab: hw-tools
    cd hw && uv run python -m beacon_hw fab

# Regenerate rust/fw-board/src/tag_rev_a.rs (pin map and straps) from the board.
hw-pins:
    cd hw && uv run python -m beacon_hw pins

# Regenerate the symbol library and the read-only schematic hw/tag/tag-rev-a.kicad_sch, plus its PDF in hw/out/ (ADR 0065).
hw-schematic: hw-tools
    cd hw && uv run python -m beacon_hw schematic

# Tag enclosure (spec 23, ADR 0084): STEP and STL of base and lid, renders and the float report in hw/out/enclosure/.
hw-enclosure:
    cd hw && uv run python -m beacon_hw enclosure

# Regenerate hw/tag/review.md: every part's pins and every net's members.
hw-review:
    cd hw && uv run python -m beacon_hw review

# --- Station (M5) ----------------------------------------------------------

# Station: deps, DB, assets (build-time downloads only).
station-setup: _mix-bootstrap
    cd station && mix setup

# Station tests: conformance (both codecs), rules, integration via the fake modem, LiveView.
station-test: _mix-bootstrap
    cd station && mix deps.get --quiet && mix format --check-formatted
    cd station && MIX_ENV=test mix compile --warnings-as-errors && mix test

# Station against the Python fake twin on a real pty (needs uv).
station-test-pty:
    cd station && mix test --include fake_twin

# Offline map assets: basemap extract, glyphs and sprites (online, once; ADR 0028).
basemap *args:
    cd station && scripts/fetch_basemap.sh {{args}}

# Run the station dashboard (BEACON_MODEM=<port> to attach a modem).
station:
    cd station && mix phx.server

# M5 demo: offline dashboard at http://localhost:4000 vs `sim twin` at 20x, riders under synthetic names; type `sos 7`, `kill 12`, `wind_drop`.
twin scenario="scenarios/upper-como-30-riders-wind-drop.toml" speed="20":
    cd station && mix station.twin ../{{scenario}} --speed {{speed}} --demo-names

# End to end (spec 16): station vs the real twin at 20x (SOS round trip, lost contact, drifting, RIB).
e2e: _mix-bootstrap
    cargo build -q --release --manifest-path rust/Cargo.toml -p beacon-sim
    cd station && mix deps.get --quiet && mix test.e2e

# Fresh Elixir installs have no Hex/rebar; install them without prompting.
_mix-bootstrap:
    mix local.hex --force --if-missing >/dev/null
    mix local.rebar --force --if-missing >/dev/null

# --- Analysis (M3, M4 labelling, M8 calibration) ----------------------------

# Python lint, format check and analysis tests (offline).
analysis-test:
    ruff check .
    ruff format --check .
    cd analysis && uv run pytest -q

# Download and mosaic the Copernicus DEM for the spot (internet, once).
dem:
    cd analysis && uv run python -m radio_coverage.fetch_dem --config radio_coverage/coverage.toml

# Coverage rasters, overlays, KML and summary (placeholder sites until the real list arrives).
coverage: dem
    cd analysis && uv run python -m radio_coverage.run

# Spot geometry: water from the basemap (needs `just basemap`), plus the station spot file (ADR 0014).
spot file="scenarios/upper-como/spot.placeholder.toml":
    cd analysis && uv run python spot.py ../{{file}}

# Regenerate the synthetic raster fixtures used by the simulator's raster reader.
coverage-fixtures:
    cd analysis && uv run python -m radio_coverage.make_fixture

# --- Simulator (M2, M4 replay, M5 twin) -------------------------------------

# Simulator and tools tests (channel, collisions, ALOHA, twin, rib-cli, replay, HIL, provisioning).
sim-test:
    cargo test --manifest-path rust/Cargo.toml -p beacon-sim -p beacon-tools

# Monte Carlo batch: per-run JSON + summary (spec 11.3).
sim-batch scenario="scenarios/upper-como-30-riders-wind-drop.toml" runs="200":
    cargo run -q --release --manifest-path rust/Cargo.toml -p beacon-sim --bin sim -- batch {{scenario}} --runs {{runs}} --out results/batch

# M2 demo: capacity sweep (riders x interval x SF) to CSV, plus capacity curves.
sweep:
    cargo run -q --release --manifest-path rust/Cargo.toml -p beacon-sim --bin sim -- sweep --out results/sweep.csv
    uv run --python 3.12 analysis/plots.py results/sweep.csv --out results/capacity.html

# Nightly scenario regression against the spec 16 thresholds (fixed seeds).
regression:
    cargo run -q --release --manifest-path rust/Cargo.toml -p beacon-sim --bin sim -- regress --json results/regress.json

# Twin only (no station): prints pty paths and the control URL.
twin-sim scenario="scenarios/upper-como-30-riders-wind-drop.toml" speed="1.0":
    cargo run -q --release --manifest-path rust/Cargo.toml -p beacon-sim --bin sim -- twin {{scenario}} --speed {{speed}} --log

# Virtual RIB attached to a twin RIB pty (spec 11.4, 15).
rib pty control id="0xF10001":
    cargo run -q --release --manifest-path rust/Cargo.toml -p beacon-tools --bin rib-cli -- --pty {{pty}} --control {{control}} --id {{id}} --auto

# Replay GPX/FIT sessions through the real state machine (spec 13).
replay tracks labels="":
    cargo run -q --release --manifest-path rust/Cargo.toml -p beacon-sim --bin sim -- replay --tracks {{tracks}} {{ if labels != "" { "--labels " + labels } else { "" } }}

# Synthetic GPX sessions + labels for replay development.
gen-tracks:
    cargo run -q --release --manifest-path rust/Cargo.toml -p beacon-sim --bin sim -- gen-tracks --out results/synthetic-tracks

# Provisioning: registry + tag console (spec 6.1, 10.3). `just provision --help`.
provision *args:
    cargo run -q --manifest-path rust/Cargo.toml -p beacon-tools --bin beacon-provision -- {{args}}

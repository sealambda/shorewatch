# Wind-sports rescue beacon — task runner. `just --list` for everything.

set shell := ["bash", "-euo", "pipefail", "-c"]

m := "--manifest-path rust/Cargo.toml"

# Test-coverage floors (ADR 0060): a little below the measured values, so
# random proptest cases and test order do not flake them. Raise, never lower.
core_line_floor := "98"

default:
    @just --list

# Full local CI: every job that runs on push, except the online `audit`.
ci: rust-host conformance fw-build station-test analysis-test lint-repo hw-check e2e regression test-cov

# Format check, clippy and tests for the host workspace (core, sim, tools).
rust-host:
    cargo fmt {{m}} --all --check
    cargo clippy {{m}} --workspace --all-targets -- -D warnings
    RUSTDOCFLAGS="-D warnings" cargo doc {{m}} -q --workspace --no-deps
    cargo nextest run {{m}} --workspace
    cargo test {{m}} -q --workspace --doc
    cargo build {{m}} -p beacon-core --target thumbv7em-none-eabihf

# Test vectors: committed files are current and pass an independent implementation.
conformance: vectors-check
    cargo nextest run {{m}} -p beacon-core --features fw-verify --test vectors
    uv run --python 3.12 spec/test-vectors/check_vectors.py
    uv run --python 3.12 docs/procedures/tools/modem_bench.py check
    just _mix-bootstrap
    cd station && mix deps.get --quiet && mix test test/station/codec_conformance_test.exs

# Regenerate spec/test-vectors/*.json (bump the protocol version if bytes change).
vectors:
    cargo run {{m}} -q -p beacon-tools --bin vecgen
    uv run --python 3.12 spec/test-vectors/coverage_vectors.py

# Fail if the committed vectors differ from what vecgen produces.
vectors-check:
    cargo run {{m}} -q -p beacon-tools --bin vecgen -- --check
    uv run --python 3.12 spec/test-vectors/coverage_vectors.py --check

# Run beacon-core tests only (M1 acceptance).
test-core:
    cargo nextest run {{m}} -p beacon-core --features fw-verify
    cargo test {{m}} -q -p beacon-core --doc
    cargo build {{m}} -p beacon-core --target thumbv7em-none-eabihf

# Format Rust (host and firmware), Elixir and Python.
fmt:
    cargo fmt {{m}} --all
    for c in rust/fw-board rust/fw-boot rust/fw-tag rust/fw-modem rust/fuzz station/native/beacon_nif; do (cd $c && cargo fmt); done
    cd station && mix format
    cd station/assets && biome check --write --linter-enabled=false .
    ruff format .

# Fast gate before pushing: formatting and lints in every language, no tests.
check: lint
    cargo fmt {{m}} --all --check
    for c in rust/fw-board rust/fw-boot rust/fw-tag rust/fw-modem rust/fuzz station/native/beacon_nif; do (cd $c && cargo fmt --check); done
    cd station && mix format --check-formatted
    ruff format --check .

# Lints only: clippy, rustdoc, Elixir warnings-as-errors, the station's static analysis, ruff and the repo lints.
lint: station-lint lint-repo
    cargo clippy {{m}} --workspace --all-targets -- -D warnings
    RUSTDOCFLAGS="-D warnings" cargo doc {{m}} -q --workspace --no-deps
    cd station && MIX_ENV=test mix compile --warnings-as-errors
    ruff check .

# Station static analysis (ADR 0060 amendment): Credo, Sobelow, Dialyzer (PLT in station/priv/plts), tsc and biome on the browser code, and format plus clippy on the NIF crate.
station-lint:
    cd station && mix credo && mix sobelow --quiet && MIX_ENV=test mix dialyzer
    cd station/assets && tsc -p . && biome ci .
    cd station/native/beacon_nif && cargo fmt --check && cargo clippy --all-targets -- -D warnings

# --- Quality (ADR 0060) -----------------------------------------------------

# Lints no language job owns: unused Rust dependencies, clippy on every feature combination of core
# (std does not exist on the firmware target), workflows, shell scripts and Nix files.
lint-repo:
    for c in rust rust/fw-board rust/fw-boot rust/fw-tag rust/fw-modem rust/fuzz station/native/beacon_nif; do (cd $c && cargo shear); done
    cd rust/fuzz && cargo clippy -q --all-targets -- -D warnings
    cargo hack clippy {{m}} -q -p beacon-core --feature-powerset -- -D warnings
    cargo hack clippy {{m}} -q -p beacon-core --feature-powerset --exclude-features std --target thumbv7em-none-eabihf -- -D warnings
    actionlint
    zizmor --offline --quiet .github/workflows
    shellcheck station/scripts/*.sh
    nixfmt --check flake.nix nix/*.nix
    deadnix --fail flake.nix nix
    statix check .
    reuse lint
    cd rust && for c in Cargo.toml fw-board/Cargo.toml fw-boot/Cargo.toml fw-tag/Cargo.toml fw-modem/Cargo.toml fuzz/Cargo.toml ../station/native/beacon_nif/Cargo.toml; do cargo deny --manifest-path $c check licenses; done

# HTML reports: rust/target/llvm-cov/html/index.html, station/cover/ and analysis/htmlcov/.
# Test coverage with floors: Rust (floor on beacon-core), the station and the Python tools.
test-cov: _mix-bootstrap
    cd rust && cargo llvm-cov nextest --workspace --html
    cd rust && cargo llvm-cov report --summary-only --package beacon-core --fail-under-lines {{core_line_floor}}
    cd station && mix deps.get --quiet && mix test --cover
    cd analysis && uv run pytest -q --cov --cov-report=term --cov-report=html

# Reports land in rust/mutants.out/; other crates: `just mutants -p beacon-sim -f world.rs`.
# Mutation testing (about an hour; add -j 4). A clean beacon-core run exits non-zero: 4 documented survivors (ADR 0060).
mutants *args="-p beacon-core":
    cd rust && BEACON_REPO_ROOT="{{justfile_directory()}}" cargo mutants {{args}}

# Mutants on the beacon-core lines changed since `base` only, in minutes. CI runs it when triggered by hand (ADR 0060).
mutants-diff base="origin/main" *args="-j 4":
    mkdir -p rust/target && git diff --relative=rust {{base}}... -- rust/core > rust/target/mutants.diff
    cd rust && BEACON_REPO_ROOT="{{justfile_directory()}}" cargo mutants -p beacon-core --in-diff target/mutants.diff {{args}}

# Local only, as a time box has no pass or fail for CI. A crash lands in
# rust/fuzz/artifacts/<target>/: turn it into a regression test in core.
# Coverage-guided fuzzing of core's outside-byte decoders, on the pinned nightly (ADR 0060).
fuzz seconds="60" *targets="frame modem ubx nmea fwimage":
    uv run --python 3.12 rust/fuzz/seed.py
    cd rust/fuzz && for t in {{targets}}; do nix develop "{{justfile_directory()}}#fuzz" -c cargo fuzz run "$t" -O -- -max_total_time={{seconds}}; done

# Security advisories, crate sources and duplicate versions for every lockfile, retired and vulnerable Hex packages, and npm advisories for the station's browser bundle. Online.
audit: _mix-bootstrap
    cd rust && for c in Cargo.toml fw-board/Cargo.toml fw-boot/Cargo.toml fw-tag/Cargo.toml fw-modem/Cargo.toml fuzz/Cargo.toml ../station/native/beacon_nif/Cargo.toml; do cargo deny --manifest-path $c check advisories bans sources; done
    cd station && mix deps.get --quiet && mix hex.audit && mix deps.audit && mix deps.unlock --check-unused
    cd station/assets && npm audit --omit=dev

# --- Firmware (M6) ---------------------------------------------------------

# Host tests and lint for hardware-independent firmware logic.
fw-test:
    cd rust/fw-board && cargo fmt --check && cargo nextest run && cargo test -q --doc && cargo clippy --all-targets -- -D warnings && cargo clippy --target thumbv7em-none-eabihf --features lora,boot -- -D warnings && cargo build --target thumbv7em-none-eabihf --features lora,boot

# Build and lint the bootloader for every target, the modem and the tag firmware for both tag boards
# (thumbv7em-none-eabihf; spec 10.7, 21.7). Each tag build must link its own GNSS receiver and none of
# the other's (ADR 0038); the cross pairings are linted so a receiver swap stays one feature.
fw-build: fw-test fw-boot-build
    cd rust/fw-modem && cargo fmt --check && cargo clippy --release -- -D warnings && cargo build --release
    cd rust/fw-modem && for f in boot-test-hang boot-test-no-confirm boot-test-acl boot-test-old; do cargo clippy --release --features $f -- -D warnings; done
    cd rust/fw-tag && cargo fmt --check
    just _fw-tag board-wisblock,gnss-l76k nmea ubx
    just _fw-tag board-rev-b,gnss-m10 ubx nmea
    cd rust/fw-tag && for f in board-wisblock,gnss-m10 board-rev-b,gnss-l76k; do cargo clippy --release --no-default-features --features $f -- -D warnings; done
    cd rust/fw-tag && for f in board-wisblock,gnss-l76k,timing board-rev-b,gnss-m10,timing; do cargo clippy --release --no-default-features --features $f -- -D warnings; done && cargo build --release --features timing

# Lint and build fw-tag with `features`; fail unless the binary links beacon_core::`linked`
# and nothing of beacon_core::`absent`. The names come from the v0-mangled symbols in .debug_str.
_fw-tag features linked absent:
    #!/usr/bin/env bash
    set -euo pipefail
    cd rust/fw-tag
    cargo clippy --release --no-default-features --features {{features}} -- -D warnings
    cargo build --release --no-default-features --features {{features}}
    tools="$(dirname "$(ls "$(rustc --print sysroot)"/lib/rustlib/*/bin/llvm-objcopy)")"
    strs="$(mktemp)"
    trap 'rm -f "$strs"' EXIT
    "$tools/llvm-objcopy" --dump-section .debug_str="$strs" target/thumbv7em-none-eabihf/release/fw-tag /dev/null
    count() { tr '\0' '\n' < "$strs" | grep -c "11beacon_core${#1}$1" || true; }
    linked=$(count {{linked}}); absent=$(count {{absent}})
    echo "fw-tag {{features}}: {{linked}} $linked symbols, {{absent}} $absent"
    if [ "$linked" -eq 0 ] || [ "$absent" -ne 0 ]; then echo "fw-tag {{features}} must link {{linked}} and not {{absent}}" >&2; exit 1; fi

# Each build must link within BOOT (84 KiB, memory.x); a debug-lock build must refuse to build without
# BEACON_FW_KEYS or with the dev key, and builds with a throwaway key.
# Lint and build the bootloader for every target, and its debug-lock guards (spec 10.7).
fw-boot-build:
    #!/usr/bin/env bash
    set -euo pipefail
    cd rust/fw-boot
    cargo fmt --check
    for t in tag-wisblock tag-rev-b modem; do
        cargo clippy --release --no-default-features --features target-$t -- -D warnings
        cargo build --release --no-default-features --features target-$t
    done
    if cargo build -q --release --features debug-lock 2>/dev/null; then echo "debug-lock built without BEACON_FW_KEYS" >&2; exit 1; fi
    if BEACON_FW_KEYS=keys/dev.pub cargo build -q --release --features debug-lock 2>/dev/null; then echo "debug-lock built with the dev key" >&2; exit 1; fi
    keys="$(mktemp -d)"
    trap 'rm -rf "$keys"' EXIT
    (cd "{{justfile_directory()}}" && cargo run -q {{m}} -p beacon-tools --bin beacon-fwsign -- keygen --out "$keys/ci" >/dev/null)
    BEACON_FW_KEYS="$keys/ci.pub" cargo clippy --release --features debug-lock -- -D warnings

# target: tag-wisblock, tag-rev-b or modem. Only BOOT is written; STATE, the application and the tag's storage stay.
# Flash the bootloader over SWD, once per board [HW] (spec 10.7, procedure 11).
fw-flash-boot target="tag-wisblock":
    cd rust/fw-boot && cargo build --release --no-default-features --features target-{{target}}
    probe-rs download --chip nRF52840_xxAA rust/fw-boot/target/thumbv7em-none-eabihf/release/fw-boot
    probe-rs reset --chip nRF52840_xxAA

# app: tag, tag-rev-b or modem; features: extra cargo features (the modem's boot-test-*); key: the dev key by default.
# Build and sign an application image into rust/target/fw/ (spec 10.7).
fw-sign app="tag" features="" key="rust/fw-boot/keys/dev.seed":
    #!/usr/bin/env bash
    set -euo pipefail
    case "{{app}}" in
        tag) dir=fw-tag; feats=board-wisblock,gnss-l76k ;;
        tag-rev-b) dir=fw-tag; feats=board-rev-b,gnss-m10 ;;
        modem) dir=fw-modem; feats= ;;
        *) echo "app must be tag, tag-rev-b or modem" >&2; exit 2 ;;
    esac
    feats="$(echo "$feats,{{features}}" | sed 's/^,//; s/,$//')"
    (cd "rust/$dir" && cargo build --release --no-default-features ${feats:+--features "$feats"})
    tools="$(dirname "$(ls "$(rustc --print sysroot)"/lib/rustlib/*/bin/llvm-objcopy)")"
    mkdir -p rust/target/fw
    "$tools/llvm-objcopy" -O binary "rust/$dir/target/thumbv7em-none-eabihf/release/$dir" "rust/target/fw/{{app}}.bin"
    cargo run -q {{m}} -p beacon-tools --bin beacon-fwsign -- sign --key "{{key}}" --image "rust/target/fw/{{app}}.bin" --out "rust/target/fw/{{app}}.signed.bin"

# The running firmware detaches into the bootloader, which checks the image and swaps it in on trial.
# Sign an application and send it over USB DFU [HW] (spec 10.7, procedure 11).
fw-update app="tag" features="" key="rust/fw-boot/keys/dev.seed":
    just fw-sign "{{app}}" "{{features}}" "{{key}}"
    cp "rust/target/fw/{{app}}.signed.bin" "rust/target/fw/{{app}}.dfu"
    dfu-suffix -v 1209 -p 0001 -a "rust/target/fw/{{app}}.dfu"
    dfu-util -d 1209:0001 -a 0 -D "rust/target/fw/{{app}}.dfu"

# Flash the modem over SWD, behind the bootloader (just fw-flash-boot modem), and stream RTT logs [HW] (procedure 01).
fw-flash-modem:
    cd rust/fw-modem && cargo run --release

# Flash a tag over SWD, behind the bootloader (just fw-flash-boot), and stream RTT logs [HW] (procedure 01).
fw-flash-tag:
    cd rust/fw-tag && cargo run --release

# Flash a rev B tag board over SWD (Tag-Connect), behind the bootloader (just fw-flash-boot tag-rev-b), and stream RTT logs [HW] (procedure 07).
fw-flash-tag-rev-b:
    cd rust/fw-tag && cargo run --release --no-default-features --features board-rev-b,gnss-m10

# --- Hardware (spec 21) -----------------------------------------------------

# Fail unless kicad-cli is the pinned KiCad 10.0.8 (Homebrew does not pin it; spec 4).
hw-tools:
    cd hw && uv run python -m beacon_hw tools

# Tag rev B: design rules, generated files current, ngspice soft start, PCB DRC and netlist parity, schematic parity and ERC, JLC CPL offsets.
hw-check: hw-tools
    cd hw && uv run python -m beacon_hw check
    cd hw && uv run pytest -q
    cd hw && uv run python -m beacon_hw images-stale  # last: only render (heavy) once the board passes

# Ground stitching alone (spec 21.8, ADR 0142): refill a copy, list pour farther than STITCH_MM from a GND via, draw the map to hw/out/stitching.png.
hw-stitching: hw-tools
    cd hw && uv run python -m beacon_hw stitching

# Route a Specctra DSN exported from rev B's board with the pinned, offline Freerouting (fetched once online); import the SES in KiCad.
hw-route dsn ses:
    cd hw && uv run python -m beacon_hw route "{{absolute_path(dsn)}}" "{{absolute_path(ses)}}"

# Online: recompute the JLCPCB CPL rotation and centroid offsets from EasyEDA footprints (hw/parts/jlc_cpl.toml).
hw-jlc:
    cd hw && uv run python -m beacon_hw jlc

# JLCPCB order files for rev B in a fresh hw/out/fab/: zipped Gerbers and drill, BOM, corrected CPL (docs/procedures/09).
hw-fab: hw-tools
    cd hw && uv run python -m beacon_hw fab

# Regenerate rust/fw-board/src/tag_rev_b.rs (pin map and straps) from the board.
hw-pins:
    cd hw && uv run python -m beacon_hw pins

# Regenerate the symbol library and the read-only schematic hw/tag/tag-rev-b.kicad_sch, plus its PDF in hw/out/ (ADR 0065).
hw-schematic: hw-tools
    cd hw && uv run python -m beacon_hw schematic

# Tag enclosure (spec 23, ADR 0084): STEP and STL of base and lid, tag-assembly.step with rev B for FreeCAD, renders and the float report in hw/out/enclosure/.
hw-enclosure: hw-tools
    cd hw && uv run python -m beacon_hw enclosure

# Online, once per checkout: fetch the 3D models rev B's footprints reference into hw/.cache/3d/ (never committed, ADR 0133), and write the board's model lines if they differ (KiCad closed).
hw-models:
    cd hw && uv run python -m beacon_hw models

# README images (ray-traced board, copper of each side, enclosure closed and open) in docs/images/. Not in ci (render bytes vary); hw-check flags them stale via docs/images/inputs.sha256, after its design checks and tests pass.
hw-images: hw-tools
    cd hw && uv run python -m beacon_hw images

# Rev B in each of JLC's seven solder mask colours, angled and from the top, on one sheet: hw/out/images/colours/sheet.png (ADR 0133). For choosing the order's colour; not committed.
hw-colours: hw-tools
    cd hw && uv run python -m beacon_hw colours

# GNSS feed impedance with the EMerge field solver (ADR 0132): hw/validation/sim/gnss_feed_z0.md. About 3 minutes; not in ci.
hw-em:
    uv run --locked --script hw/validation/sim/gnss_feed_z0.py

# Regenerate hw/tag/review.md: every part's pins and every net's members.
hw-review:
    cd hw && uv run python -m beacon_hw review

# --- Station (M5) ----------------------------------------------------------

# Station: deps, DB, assets (build-time downloads only).
station-setup: _mix-bootstrap _nerves-bootstrap
    cd station && mix setup
    cd station_fw && mix deps.get

# Station tests: conformance (both codecs), rules, integration via the fake modem, LiveView; static analysis first.
station-test: _mix-bootstrap
    cd station && mix deps.get --quiet && mix format --check-formatted
    cd station/assets && npm ci --no-audit --no-fund --silent
    just station-lint
    cd station && MIX_ENV=test mix compile --warnings-as-errors && mix test --warnings-as-errors
    just station-fw-test

# The field firmware's host tests: settings, access point, secret (ADR 0108).
station-fw-test: _nerves-bootstrap
    cd station_fw && mix deps.get --quiet && mix format --check-formatted && mix test --warnings-as-errors

# The field firmware (spec 14.6, ADR 0108): once and online, the rpi4 system and toolchain.
station-fw-setup: _mix-bootstrap _nerves-bootstrap
    cd station_fw && MIX_ENV=prod MIX_TARGET=rpi4 mix deps.get

# Build the field station's firmware for a Pi 4 into station_fw/_build/rpi4_prod/nerves/images/.
station-fw:
    cd station && MIX_ENV=prod mix assets.deploy
    cd station_fw && MIX_ENV=prod MIX_TARGET=rpi4 mix firmware

# Burn it to a microSD card with this unit's BEACON_* settings from the environment [HW] (procedure 13).
station-fw-burn:
    cd station_fw && MIX_ENV=prod MIX_TARGET=rpi4 mix burn

# The same firmware booted in QEMU (ADR 0108): http://127.0.0.1:8080, ssh -p 10022 127.0.0.1, Ctrl-A X quits.
# BEACON_* as for a burn, defaulting to the test-vector key. Online the first time: the QEMU system.
station-fw-qemu: _station-fw-qemu
    cd station_fw && BEACON_KEY=${BEACON_KEY:-000102030405060708090A0B0C0D0E0F} BEACON_STATION_ID=${BEACON_STATION_ID:-0xF00001} nix develop ..#nerves-qemu -c scripts/qemu

# Boot checks in QEMU: the station starts from its burnt settings, keeps its secret across a reboot, and stays down without a key.
station-fw-qemu-check: _station-fw-qemu
    cd station_fw && nix develop ..#nerves-qemu -c scripts/qemu-check

# The QEMU system ships OTP 28, so its own shell builds it (flake.nix: nerves-qemu).
_station-fw-qemu: _nerves-bootstrap
    cd station && MIX_ENV=prod mix assets.deploy
    cd station_fw && nix develop ..#nerves-qemu -c bash -c 'export MIX_ENV=prod MIX_TARGET=qemu_aarch64 && mix deps.get --quiet && mix firmware'

_nerves-bootstrap:
    mix archive | grep -q nerves_bootstrap || mix archive.install hex nerves_bootstrap "~> 1.17" --force

# Station against the Python fake twin on a real pty (needs uv).
station-test-pty:
    cd station && mix test --include fake_twin

# Offline map assets: basemap extract, glyphs and sprites (online, once; ADR 0028).
basemap *args:
    cd station && scripts/fetch_basemap.sh {{args}}

# Run the station dashboard (BEACON_MODEM=<port> to attach a modem).
station:
    cd station && mix phx.server

# M5 demo under process-compose (ADR 0138): `sim twin` at 20x and the station in IEx, each in its own terminal, riders under synthetic names.
# Dashboard at http://localhost:4000; type `sos 7`, `kill 12`, `wind_drop` in the twin's terminal (Tab focuses it, Ctrl-A Esc leaves). `rib` starts from the TUI.
twin scenario="scenarios/upper-como-30-riders-wind-drop.toml" speed="20": _twin-build
    SCENARIO="{{scenario}}" SPEED="{{speed}}" process-compose up --port 7701

# Several stations of one operator (14.10, ADR 0137): one twin, a dashboard per station at http://localhost:4000 and :4001.
twin-stations scenario="scenarios/two-stations/two-stations.toml" speed="20": _twin-build
    SCENARIO="{{scenario}}" SPEED="{{speed}}" process-compose up --port 7701 twin station station-2

# Build before process-compose starts, so a first build or a compile error shows in this terminal.
_twin-build: _mix-bootstrap
    cargo build -q --release {{m}} -p beacon-sim -p beacon-tools
    cd station && mix compile

# End to end (spec 16): station vs the real twin at 20x (SOS round trip, lost contact, drifting, RIB).
e2e: _mix-bootstrap
    cargo build -q --release --manifest-path rust/Cargo.toml -p beacon-sim
    # The second station of the two-station test runs as a dev VM (ADR 0137).
    cd station && mix deps.get --quiet && MIX_ENV=dev mix compile && mix test.e2e

# Soak (spec 16): a school day of twin time against the station, a fault an hour; about 24 min, not in CI. hours=1 for a quick look.
soak hours="8" speed="20": _mix-bootstrap
    cargo build -q --release --manifest-path rust/Cargo.toml -p beacon-sim
    cd station && mix deps.get --quiet && BEACON_SOAK_HOURS={{hours}} BEACON_SOAK_SPEED={{speed}} mix test.soak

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

# Shore sweep: candidate station sites along the water, ranked, with a second station (spec 12.2; about 3 min).
coverage-sweep: dem
    cd analysis && uv run python -m radio_coverage.sweep

# The station's coverage assets next to the basemap: DEM, water mask and band limits (spec 12.2).
# `just coverage-assets lake-como` covers the whole lake (scenarios/lake-como); a missing DEM is fetched once.
coverage-assets area="":
    cd analysis && uv run python -m radio_coverage.station_assets {{ if area != "" { "--area " + area } else { "" } }}

# Spot geometry: water from the basemap (needs `just basemap`), plus the station spot file (ADR 0014).
spot file="scenarios/upper-como/spot.placeholder.toml":
    cd analysis && uv run python spot.py ../{{file}}

# Regenerate the synthetic raster fixtures used by the simulator's raster reader.
coverage-fixtures:
    cd analysis && uv run python -m radio_coverage.make_fixture

# --- Simulator (M2, M4 replay, M5 twin) -------------------------------------

# Simulator and tools tests (channel, collisions, ALOHA, twin, rib-cli, replay, HIL, provisioning).
sim-test:
    cargo nextest run {{m}} -p beacon-sim -p beacon-tools
    cargo test {{m}} -q -p beacon-sim -p beacon-tools --doc

# Monte Carlo batch: per-run JSON + summary (spec 11.3).
sim-batch scenario="scenarios/upper-como-30-riders-wind-drop.toml" runs="200":
    cargo run -q --release --manifest-path rust/Cargo.toml -p beacon-sim --bin sim -- batch {{scenario}} --runs {{runs}} --out results/batch

# M2 demo: capacity sweep (riders x interval x SF) to CSV, plus capacity curves.
sweep:
    cargo run -q --release --manifest-path rust/Cargo.toml -p beacon-sim --bin sim -- sweep --out results/sweep.csv
    uv run --python 3.12 analysis/plots.py results/sweep.csv --out results/capacity.html

# Scenario regression against the spec 16 thresholds (fixed seeds).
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

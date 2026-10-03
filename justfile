# Wind-sports rescue beacon — task runner. `just --list` for everything.

set shell := ["bash", "-euo", "pipefail", "-c"]

m := "--manifest-path rust/Cargo.toml"

default:
    @just --list

# Full local CI: every job that runs on push.
ci: rust-host conformance

# Format check, clippy and tests for the host workspace (core, sim, tools).
rust-host:
    cargo fmt {{m}} --all --check
    cargo clippy {{m}} --workspace --all-targets -- -D warnings
    cargo test {{m}} --workspace
    cargo build {{m}} -p beacon-core --target thumbv7em-none-eabihf

# Test vectors: committed files are current and pass an independent implementation.
conformance: vectors-check
    cargo test {{m}} -p beacon-core --test vectors
    uv run --python 3.12 spec/test-vectors/check_vectors.py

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

# Format all Rust code.
fmt:
    cargo fmt {{m}} --all

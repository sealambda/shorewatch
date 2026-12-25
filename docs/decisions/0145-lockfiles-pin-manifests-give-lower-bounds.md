# 0145 — Lockfiles pin exact versions; manifests give lower bounds

Date: 2026-12-20 · Status: Accepted (Giorgio, 2026-12-20: "fix everything to use the lower bound") · Spec 1, 16

## Context

Spec 1 said "Pin versions". Rust read that as ranges in `Cargo.toml` (`"0.9"`, `"1"`) plus a committed `Cargo.lock`. Python read it as `==` in `hw/pyproject.toml`, `analysis/pyproject.toml` and the PEP 723 script headers, on top of `uv.lock`. Pinning twice gained nothing and had costs:

- `uv lock --upgrade` could not move anything, so every upgrade was a hand edit;
- five of the six PEP 723 scripts had no lock, so their transitive dependencies resolved afresh on every machine;
- `just audit` checked no Python at all.

## Decision

- **Lockfiles pin.** `Cargo.lock`, `mix.lock`, `package-lock.json`, `uv.lock` and one `<script>.py.lock` beside every PEP 723 script are committed. The `just` recipes run scripts with `uv run --locked`; without it, uv still uses the lock.
- **Manifests give lower bounds** at the version in use: Cargo's default caret requirement, `>=` for Python. An upper bound only where a newer major version is known to break, with a comment saying why.
- **Tools outside every lockfile** (KiCad and Blender, from Homebrew) follow the same rule: the code checks a minimum. CI's KiCad container tag is the exact version, kept at that minimum so CI tests it.
- **What to upgrade:** `uv tree --outdated --depth 1` in a Python project, with `--script <file>` for a script. `uv lock --upgrade` (or `--upgrade-package <name>`) moves the lock within the bounds; then the tests and the scripts' own checks decide, as `gnss_feed_z0.py`'s did when EMerge 3 removed an argument.
- **Advisories:** `just audit` runs `uv audit --locked` on `hw`, `analysis` and every locked script, next to cargo-deny, mix and npm.

## Alternatives

- **`==` in the manifests as well (the old reading):** reproducible, but the lock already is, and it blocks `uv lock --upgrade`.
- **Compatible-release caps everywhere (`~=`, `<next major`):** stops surprise majors, but it caps packages that would have upgraded cleanly. The lock already stops surprises until someone runs `--upgrade`, and the tests check that run.
- **Dependabot version-update pull requests:** one bot pull request per package. Dependabot's alerts stay on (ADR 0068) and drove the last Python bump; `uv tree --outdated` lists the rest on demand.

## Consequences

- `uv lock --upgrade` can now take majors (skidl 3, plotly 7, pandas 3 on 2026-12-20): upgrade one project at a time and run its tests.
- The first `uv audit` found 13 advisories in cryptography 46.0.3, in `check_vectors.py`, `modem_bench.py` and `fake_twin.py`; all three moved to 51.0.1, which raised their lower bound.
- `uv audit` is experimental in uv 0.12; the recipe passes `--preview-features audit-command`.
- `rust/coverage/pyproject.toml` is a library built into `analysis` and keeps its unbounded `numpy`.

# 0106 — CI runs on the repository's self-hosted runner

Date: 2026-10-12 · Status: Superseded 2026-10-12: the runner was removed, so every job is back on `ubuntu-24.04` under ADR 0002, without the `chown` and `/dev/kvm` steps below (Giorgio: "remove the runs on local thing - we got rid of the local runner"). Accepted earlier the same day (Giorgio: "fix all the jobs in the 3 open PRs to run on self-hosted github runners (already configured them)"). Amended ADR 0002.

## Context

ADR 0002 kept the workflow host-agnostic, on GitHub's `ubuntu-24.04` images. The repository now has its own runner, `rescue-beacon`, labelled `self-hosted`, `Linux`, `X64`. Unlike a hosted image, its workspace and `HOME` persist between jobs.

## Decision

- **Every job** in `ci.yml` and `mutants.yml` runs on `[self-hosted, Linux, X64]`.
- **`hardware`** runs in the KiCad image as root. A last `if: always()` step hands the workspace and `HOME` back to the runner's user, because otherwise the next job's checkout cannot clean root-owned files.
- **`nix`** keeps the udev rule for `/dev/kvm`, but skips it when the runner's user can already write `/dev/kvm`, so a prepared runner's host config is left alone.
- **`cachix/install-nix-action`** stays. It does nothing when Nix is already installed.

## Runner prerequisites

These belong to the runner, not the workflow:

- Docker, usable by the runner's user, for `hardware`.
- `/dev/kvm` and `kvm` in Nix's `system-features`, for `nix`. Without them, passwordless sudo is needed for the udev fallback.
- If Nix is preinstalled, `experimental-features = nix-command flakes` in its `nix.conf`. Otherwise the action installs Nix with sudo.

The repository is private, so pull requests from forks cannot run code on the runner. Revisit this before the repository goes public.

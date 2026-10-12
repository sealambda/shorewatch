# 0107 — CI back on GitHub-hosted runners

Date: 2026-10-12 · Status: Accepted (Giorgio: "remove the runs on local thing - we got rid of the local runner", 2026-10-12). Supersedes ADR 0106; ADR 0002 applies again.

## Context

ADR 0106 moved every job to the self-hosted runner `rescue-beacon`. That runner has been removed, so jobs labelled `[self-hosted, Linux, X64]` stay queued and never run.

## Decision

- **Every job** in `ci.yml` and `mutants.yml` runs on `ubuntu-24.04` again.
- **`hardware`** drops the `chown` step: a hosted runner's workspace does not outlive the job.
- **`nix`** always installs the KVM udev rule, as before ADR 0106.

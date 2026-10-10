# 0068 — CI runs on pushes and pull requests, not on a schedule

Date: 2026-10-10 · Status: Accepted

## Context

The workflow ran on a nightly cron as well as on every push. The cron re-ran every job, not only `scenario-regression` and `audit`. `scenario-regression` uses fixed seeds, so on unchanged code a nightly run repeats the last push's result. It takes about 2.5 minutes, less than `e2e-twin` or `coverage`. The workflow also ran twice for every pull request branch, once for the push and once for the pull request.

## Decision

- **No schedule.** `scenario-regression` runs on every push, next to the other jobs, and joins `just ci`.
- **`audit` runs on every push only.** Advisories published between pushes surface on the next push. GitHub's Dependabot alerts (a repository setting, no workflow) can cover the gap if that ever matters.
- **Triggers:** pushes to `main`, pull requests and manual dispatch. A new push to a pull request cancels the run in progress; runs on `main` are never cancelled.
- **`hardware` job:** the `kicad/kicad` image has no `curl`, which mise-action needs, so the job installs it. mise installs only `just` there, because nothing else in `.tool-versions` is needed for `hw-check`.

## Consequences

- A regression in a scenario threshold fails the push that caused it rather than the next morning.
- A branch pushed without a pull request gets no CI run. Run `just ci` locally, or dispatch the workflow by hand.

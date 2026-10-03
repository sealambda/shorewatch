# 0004 — Bucketed, conservative duty-cycle ledger

Date: 2026-10-03 · Status: Accepted

## Context

Tags and the modem must keep ≤ 10% airtime over a rolling hour (sections 5, 7.6, 8). An exact ledger stores every transmission for an hour. That is up to about 7000 entries for a busy modem, too much RAM for a no-alloc, fixed-size structure on the nRF52840.

## Decision

`core::duty::DutyLedger<N>` sums airtime into N buckets of window/(N−1). The default is 61 buckets of 60 s. Reported usage is the sum of the last N buckets, which always covers the full rolling window. The ledger can therefore over-count by up to one bucket of traffic, but never under-counts. `next_allowed` returns the earliest bucket boundary at which a transmission fits.

## Consequences

- The "never exceeds the budget in any rolling hour" invariant holds by construction; proptests check it directly and through `TagApp`.
- A sender close to the cap may be held back up to 60 s longer than an exact ledger would. That is irrelevant at the tags' normal ≤ 1.5% load.
- The ledger uses about 1 KB of RAM (61 × 16 bytes).

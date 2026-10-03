# 0002 — Licence, repository host, first profile, codename

Date: 2026-10-03 · Status: Accepted (answers from Giorgio, section 19 open questions)

## Decision

- **Licence:** closed for now. No `LICENSE` file; every crate has `publish = false` and no `license` field; the Elixir app has no licence metadata. Decide before any paid pilot.
- **Repository host and CI:** local only for now. The GitHub Actions workflow in `.github/workflows/` is written but assumes no particular owner; the same jobs run locally through `just ci`.
- **First sport profile:** wing. `SportProfile::Wing` is the default, and M4 tuning starts with wing sessions.
- **Codename:** keep `beacon` (packages `beacon-core`, `beacon-sim`, `beacon-tools`; the Elixir app is `station`).

## Still open

Station sites (M3), rider tracks and a phone sensor log (M4), and the false-alarm targets (sections 13 and 16).

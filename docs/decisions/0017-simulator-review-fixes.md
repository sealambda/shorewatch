# 0017 — Simulator review fixes: interference by channel, one radio per node, one raster sampler

Date: 2026-10-06 · Status: Accepted

## Context

A review of the simulator found three places where it did not model what the spec describes:

- **Interference ignored the channel.** A receiver only decoded frames on its own channel, but every overlapping frame counted as interference, whatever its frequency or spreading factor. Default scenarios put all traffic on one channel, so batch results are unaffected. In the twin, though, a host that reconfigures its modem would have jammed receivers on the old channel.
- **A twin RIB had two radios' worth of air time.** Its autopilot checked the host's scheduled transmissions but kept its own busy list and duty ledger, and the host's admission checked neither. So the two could overlap on one radio and together exceed the 10% duty cycle.
- **The Python reference sampler differed from the simulator** at the raster's edges and next to no-data. It clamped to the edge pixel where `Raster::sample` returns NaN. Next to NaN it took the rounded nearest pixel, which can itself be NaN, where Rust takes the valid neighbour with the largest weight. That sampler writes the expected values in the fixtures Rust is tested against (ADR 0007).

## Decision

- **Frames interfere only on the same frequency, bandwidth and spreading factor** (`world::interferes`):
  - a different sync word still interferes;
  - other spreading factors are treated as orthogonal.
- **A twin node's internal responder uses its modem's busy list and duty ledger**, so the autopilot and the host share one radio state.
- **`raster_io.bilinear` follows `Raster::sample` exactly.** The fixtures gain a check point whose nearest pixel is NaN, verified in both languages.

## Consequences

- Batch and regression results are unchanged.
- Inter-SF interference is optimistic for a much stronger interferer. No scenario mixes spreading factors.

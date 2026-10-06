# 0012 — Twin, rib-cli and HIL bridge implementation

Date: 2026-10-03 · Status: Accepted (implements ADR 0006)

## Decision

- **Pseudo-terminals.**
  - `openpty` via `nix`. The slave is put in raw mode (`cfmakeraw`), so no echo, CR/LF translation or signals touch the binary protocol.
  - The twin keeps the slave fd open, so the master never sees a hang-up when hosts come and go.
  - The master is non-blocking: when no host reads, output is dropped, like a USB CDC device with no host attached. The twin never stalls on a slow host.
- **Threads.**
  - One reader thread per pty. It polls, deframes, checks the CRC and parses (`HostMsg`).
  - A tiny_http control thread.
  - One main loop that owns the `World`. Before handling each host message, it advances the simulation to the current twin time, then flushes modem output at once.
  - That keeps host turnaround far below the 20 ms of wall time that the 400 ms shore slot represents at 20× speed.
- **Clock.** Simulation µs = wall time elapsed × speed. `pause` and `resume` freeze and rebase this clock: the twin stops entirely. PONG returns the clock's current µs.
- **Virtual modem.**
  - CONFIG is validated with `RadioConfig::is_valid`, and invalid configs are logged and ignored.
  - A valid CONFIG takes effect on air (2026-10-05): a twin modem hears only frames on its configured frequency, SF, bandwidth and sync word, and transmits with its configured modulation and power. A station that sends the wrong CONFIG therefore goes deaf in the e2e test, as it would on hardware (`tests/twin.rs::a_modem_on_the_wrong_channel_hears_nothing`).
  - TX is checked, in order, for too late (beyond the tolerance), bad config, busy (overlaps an already scheduled TX) and the duty cap (`beacon_core::duty`, charged when the request is accepted).
  - HELLO is queued at start-up; hosts must not wait for it (ADR 0006).
- **rib-cli** is a separate binary in `rust/tools` that reuses `beacon_sim::rib::Responder` and the pty helpers.
  - It uses the control port only for its own GNSS (`GET /rib/<id>`) and helm (`POST /rib/<id>/steer`).
  - A manual acknowledgement ("r") is sent on the target's next received frame, so it lands in that tag's RX window.
  - `--seq-file` persists a 1024-ahead reservation, as tags do (6.5).
- **HIL bridge (`sim hil`).**
  - It runs in real time only.
  - Frames from the real modem are injected into every twin receiver with the real RSSI and SNR, bypassing the channel model. *Amended by ADR 0016: real frames are now transmissions on the twin's channel, so they collide with virtual traffic.*
  - The real tag's ID must not clash with a virtual rider number.
  - SEENs for real tags are captured when a host *requests* them, and sent to the real modem at `tx_at = twin tx time + (real rx_done − twin rx time)` of that tag's last frame, so the real tag's RX window is hit.

## Consequences

- The twin and HIL bridge are tested without hardware. Ptys stand in for both the host side and the "real modem" side (`rust/sim/tests/{twin,hil}.rs`, `rust/tools/tests/rib_cli.rs`).
- The M7 acceptance run ("the M5 end-to-end suite passes with one real tag on the desk") is a [HW] task. It needs Giorgio and a real modem and tag.

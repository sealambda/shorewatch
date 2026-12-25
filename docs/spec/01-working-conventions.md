## 1. Working conventions

This spec defines v0 of the system. It is implemented milestone by milestone (section 17), and everything stays testable without hardware until M6. `CLAUDE.md` at the repository root is the short form of these rules for the coding agent that writes much of the code.

- **Order.** Work in milestone order. Each milestone ends with green tests and a one-line demo command recorded in the README.
- **Source of truth.** `docs/spec/` is authoritative. Change the spec first, then the code, and record each decision as a short ADR in `docs/decisions/NNNN-title.md`. An ADR is for a decision with a real alternative someone might come back to; a revert, rename or fix updates the status line of the ADR it touches instead. The spec says what holds now: read an ADR when the spec or a code comment cites it.
- **Frozen bytes.** A format freezes when a unit that speaks it leaves the lab (a field day, a school, any rider), or its vectors are used outside this repository. Lab hardware reflashed with every change does not freeze it (Giorgio, 2026-10-22). After that, any change to an over-the-air or modem format bumps its version field and regenerates the test vectors. Until then the format is amended in place, additively where possible, so the committed vectors stay valid until the code lands (ADR 0111). The over-the-air and modem protocols v0 are open until the first unit leaves the lab.
- **\[HW\] tasks** need physical hardware. The code comes with a step-by-step procedure in `docs/procedures/`. A person runs it on the hardware and reports the output, and only then does the task count as passed. A task is never marked as passed from the code alone.
- **Parameters, not decisions.** Values marked *initial guess* go in config, never hard-coded. They get tuned in M4 and M8.
- **Offline by design.** No cloud services, no runtime internet dependencies, no CDN assets. The station must work with the network cable unplugged.
- **Determinism.** `core` takes clock, RNG and I/O through traits, holds no global state, and never panics on firmware paths (return `Result`).
- **Dependencies.** Lockfiles pin exact versions and are committed, one beside every PEP 723 script too. Manifests give the version in use as a lower bound, with an upper bound only where a newer major version is known to break (ADR 0145). If a crate's API differs from what this spec assumes, follow the crate and note it in an ADR.
- **Hardware facts.** Take pins, TCXO voltage and RF-switch details from RAK's documentation and existing open-source board definitions (for example Meshtastic's RAK4631 variant and RadioLib examples). Cite the source in a code comment.
- **Ask, don't guess,** for station sites, rider data, naming and licensing (section 19).

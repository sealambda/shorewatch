# 0111 — Protocol v0 stays open until a frame leaves CI

Date: 2026-10-12 · Status: Proposed · Amends spec 1 ("Frozen bytes") and `CLAUDE.md`

## Context

The multi-sport review (ADRs 0112–0120) changes the over-the-air protocol: tags relay distress (0112), stations send a beacon (0113), and the `state` byte carries an alert reason (0114). Spec 1 and `CLAUDE.md` say that any change to an over-the-air or modem format bumps its version field. The review brief asks first whether v0 is still unfrozen, meaning no firmware or vectors have been used outside CI, and lets that decide between amending v0 and bumping the version.

What the repository shows on 2026-10-12:

- **No firmware has run on hardware.** Rev B is not ordered (spec 17, M6). `fw-tag` and `fw-boot` "build, unverified on hardware". `fw-modem` on the reference kit is unchecked. No procedure output has been pasted, and no commit records a bench session.
- **No vectors are used outside this repository.** `spec/test-vectors/v0.json` is read only by `beacon-core`, the two station codecs and `check_vectors.py`, all in CI.
- **The station has run only against the twin.** `station_fw` has booted only in QEMU (ADR 0108).

So no v0 frame exists anywhere outside CI, and no receiver that would misread a changed frame exists either.

## Decision

- **A format freezes when a frame in it leaves CI**: firmware that speaks it runs on any hardware, the bench included, or its vectors are used outside this repository. From then on any change bumps its version field and regenerates the vectors, as before.
- **Until then a format is amended in place.** Amendments are additive where possible, so the committed vectors stay valid and `just vectors-check` stays clean until the code lands. New vector cases are listed in the spec and generated with the code.
- **Today the over-the-air protocol v0 and the modem protocol v0 are open.** The signed-image format 1 already has its own rule: it freezes when units leave the lab (spec 10.7).
- **Consequence for the schedule.** The v0 amendments of ADRs 0112–0114 must be implemented before the first M6 flash. If the bench starts first, they become protocol version 1, with a bump and new vectors.

**Alternative: bump to version 1 now.** It costs little while nothing is deployed: no receiver needs to read both versions. But it renames the vectors file, the section and every "v0" reference for no receiver's benefit. It also leaves `v1` meaning both a protocol version and the product release that brings per-device keys (spec 6.6, 20.2). The brief's own test lets v0 be amended, and an additive amendment keeps every committed vector valid.

## Consequences

- Spec 1 and `CLAUDE.md` ("Frozen bytes") state the freeze point.
- Spec 6 says v0 is open and freezes at the first M6 flash.
- Spec 19 asks Giorgio to confirm that no kit was flashed outside the repo, and whether lab hardware reflashed with every change should count as leaving CI. If it should not, the freeze point moves to the first unit that leaves the lab (spec 20.8).

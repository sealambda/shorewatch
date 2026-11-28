# 0058 — Conformity strategy: self-declared CE with harmonised standards, module kept, 22 dBm kept

Date: 2026-10-06 · Status: Proposed (needs Giorgio's answers to spec 22.9); amended 2026-11-28 (board revisions, see History)

## Context

Giorgio, 2026-10-06: avoid certification "as much as possible", and use a ready-made module if that helps. The research is in `hw/research/2026-10-06-conformity-eu.md` and `-ch-it.md`; the analysis is spec 22.

Key facts:
- **Selling, renting and free loans all count as making available** (RED Art. 2(1)(9), Blue Guide §2.2, FAV Art. 2(1)(f)).
- **The RAK4630's certificate cannot carry the tag's LoRa compliance.** It is RAK's Module B certificate, assessed at 13.26 dBm with a 3 dBi antenna against EN 300 220-2 V3.2.1, which was never OJ-cited. The tag runs 22 dBm with its own antenna, which EG 203 367 §6.1 treats as a reason to re-assess.
- **Self-declaration (Module A) is open** whenever OJ-cited harmonised standards are applied in full (RED Art. 17(3)–(4)).
- **RED Art. 3(3)(e) applies to the wearable tag until 10 Dec 2027.** EN 18031-2 is self-declarable unless a "no password" option exists. The CRA follows from 11 Dec 2027: default class, or Class I if intended for under-14s.

## Decision (proposed)

- **Self-declared CE (Module A)** for every requirement, with harmonised standards applied in full. No notified body.
- **Keep the RAK4630.** It removes RF design risk and makes a first-pass result likely. It may also let the BLE results carry over when BLE stays inside the module's assessed power and antenna gain, which is unverified for the IPEX build.
- **Keep 22 dBm.** The LoRa test (EN 300 220-2 V3.3.1) is needed at any power, so lower power buys nothing.
- **Test the sold version (rev C) at an accredited lab,** about €10–30k one-off pending two or three quotes, with own pre-compliance scans on rev B.
- **For the field days and the pilot on Lake Como:** an Italian sperimentazione (spec 22.6).
- **Firmware meets EN 18031-2 and the CRA by design:**
  - authenticated provisioning, with no password-less option;
  - per-device keys and access-port protection;
  - signed updates;
  - vulnerability handling.
- **Firmware also enforces the RF-exposure exclusion:** ≤ 10 % airtime over any 6 minutes, which keeps the average at or below 20 mW.

## Consequences

- Spec 20.8 gains the conformity items; spec 19's RED risk row points to section 22.
- Open, pending Giorgio:
  - the manufacturer's entity, which decides whether an EU operator and an EPR representative are needed in Italy;
  - the first market;
  - the form of the pilot;
  - riders under 14;
  - the lab budget.

## History

- 2026-11-28: the board revisions moved on by one. Rev A was retired (ADR 0104) and rev B became the bench board ordered before the float test, so the pre-compliance scans move to rev B and the sold, lab-tested version to rev C, which follows the float test (spec 21.1). The decision first named rev A for the scans and rev B for the lab.

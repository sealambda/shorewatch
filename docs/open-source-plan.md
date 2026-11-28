# Open-source release plan

Draft, 2026-11-08. This is a working checklist and is not committed. Commit it if you want it in history, and delete it once the repo is public.

## Decisions taken (2026-11-08)

| Question | Decision |
| --- | --- |
| Licence | Strong copyleft. Software under GPL-3.0-or-later, hardware (`hw/`) under CERN-OHL-S-2.0 |
| Copyright holder | Sealambda |
| Git history | Publish as-is: no rewrite, no squash |
| Built with AI | Own it openly: one README paragraph, `CLAUDE.md` stays, CONTRIBUTING.md is for people |

**Still open. Answer these before step 1.**

1. **GPL-3.0-or-later or GPL-3.0-only?** The draft README just says "GPL-3.0". "-or-later" is the usual default.
2. **Which files get which licence.** The decision covers software and hardware, but not three other parts:
   - **The protocol spec and test vectors.** The open-protocol aim of spec 25.6 (other makers implementing it) argues for permissive terms: for example CC-BY-4.0 for `docs/` and CC0 for `spec/test-vectors/`. GPL on a spec does little and may put implementers off.
   - **The `hw/beacon_hw/` Python tooling.** It is software, so it is probably GPL. The design files it generates are CERN-OHL-S.
   - **Images in `docs/images/`.** Probably CC-BY-4.0.

   Write the answer into NOTICE. The README already points there.
3. **Copyright holder's rights.** Commits are authored by Giorgio personally. Confirm that Sealambda holds the rights, through employment or an assignment, so that "Copyright © 2026 Sealambda" is accurate.
4. **AGPL for the station?** The station serves its UI over a network. AGPL-3.0 would force anyone who runs a modified station as a service to publish their changes. Recommendation: plain GPL, because the station runs on a local Wi-Fi, not as a hosted service.
5. **DCO or CLA?** Under GPL with a DCO (sign-off only), Sealambda cannot relicense or dual-license outside contributions later. A CLA keeps that option but puts off contributors. Recommendation: DCO, unless a commercial dual licence is planned.
6. **Public name: decided, Shorewatch** (ADR 0002, 2026-11-08). `beacon` stays the internal codename. Still to do:
   - check trademarks (EUIPO, Swiss IGE) and search results. The Sea Watch Foundation may run a citizen-science programme of that name;
   - rename the GitHub repository to `shorewatch` when it goes public. GitHub redirects the old URL.
7. **GitHub owner:** `borgoat` or a `sealambda` org.

## Step 1: blockers before flipping the repo public

**Licence and metadata**

- [ ] Add `LICENSE` (GPL-3.0 text) and `hw/LICENSE` (CERN-OHL-S-2.0 text).
- [ ] Add `NOTICE`. It must cover:
  - the ODbL data: `scenarios/**/*.geojson` and `station/priv/spot/*.geojson`;
  - the Atkinson Hyperlegible Next font (OFL, its licence file is already present);
  - `station/assets/vendor/topbar.js` (MIT);
  - the heroicons (MIT);
  - InSpice (GPLv3, hw tooling only);
  - the GPL source-offer duty for shipped Nerves `.fw` images (`nerves_system_rpi4`, `nerves_system_br`).
- [ ] Add licence metadata:
  - `license = "GPL-3.0-or-later"` in the Rust workspace;
  - `licenses:` in `station/mix.exs` and `station_fw/mix.exs`;
  - the `analysis/` and `hw/` pyproject files;
  - `rust/deny.toml`, so our own crates pass and the "licence still open" comment goes.

**Spec first (CLAUDE.md)**

- [ ] Amend ADR 0002 in place: licence, copyright holder, repository host, and the history kept. Rewrite the decision to its current state and put the history at the end.
- [ ] Update every place that still says "closed" or "Giorgio's call":
  - spec 19 (open questions);
  - spec 25.4, the Meshtastic licence bullet. GPL no longer conflicts, so reusing Meshtastic code becomes possible;
  - spec 25.6;
  - `docs/upstream.md`.

**GPLv3 and the signed bootloader: needs an ADR before any unit leaves the lab**

Tags handed to riders or schools are "User Products". GPLv3 §6 then requires the *Installation Information*: a way for the owner to install a modified firmware. The bootloader accepts only signed images (spec 10.7, ADR 0102), and access-port protection is planned (spec 20.8). Pick one of these:

- an owner-enrollable signing key;
- a documented unlock that wipes the community key before it accepts a foreign image;
- publishing the production key (this defeats the purpose).

This also touches the CE file (spec 22).

**Provenance and personal paths**

- [ ] Footprint provenance. `SPA06-003.kicad_mod` is gone with the barometer (ADR 0139). `DFN1006-3L_H5VU13U.kicad_mod` is an `easyeda2kicad` import of LCSC C20615795, as spec 21 records; whether EasyEDA's terms allow redistribution is still open, and regenerating it would change the validated rev B board. `Filter_1411-5_1.4x1.1mm` and `U.FL_Hirose_U.FL-R-SMT-1_Vertical` carry `generator "pcbnew"` and look like copies from KiCad's stock library (CC-BY-SA 4.0 with an exception): confirm, and credit them in NOTICE if so.
- [x] Remove `/Users/borgoat` paths (2026-11-28). They stay in git history, which is published as it is:
  - untrack `.mcp.json`, or make its path relative and optional;
  - strip the path from `hw/validation/out/netlist.xml`, or regenerate it.

**Hygiene**

- [x] Add `.agents/`, `.claude/` and `skills-lock.json` to `.gitignore` (2026-11-28). `docs/figures/tag-anatomy` no longer exists.
- [x] Clean the root (2026-11-24):
  - `rescue-beacon-implementation.md` deleted (superseded; history keeps it);
  - `PCB_VALIDATION_PLAN.md` moved to `hw/validation/`, its framing replaced with a plain statement of the review method.
- [x] Spec 01 retitled "Working conventions" and the file renamed (2026-11-24).
- [ ] Optional: reduce `CLAUDE.md` to a short pointer to spec 01, and add `AGENTS.md` as a symlink.
- [x] Make `just check` green: `ruff format` failed on `hw/beacon_hw/__main__.py` since 0b0dd72 (fixed by 2d9a537; green 2026-11-28).
- [ ] Fix doc rot the reviewers found:
  - [x] the 10 Ω → 2.2 Ω leftover in spec 23.6, and the same label in `hw/validation/ARCHITECTURE.md` (2026-11-24);
  - [x] the "rev A pre-scan" wording in spec 22.7 (2026-11-28): taken from spec 21.1, rev B is pre-scanned and rev C, after the float test, is certified; ADR 0058 amended;
  - [x] broken rendering in spec 19 (2026-11-24).
- [x] Spec 19 and 22.9 are titled "Open questions", and the index pages no longer name who runs what (2026-11-24). The other mentions of Giorgio stay: they attribute decisions.

**Community files**

- [ ] `CONTRIBUTING.md`, written for people (2026-11-28, all but the DCO sign-off, which waits for question 5). It should cover:
  - setup and its real cold-start cost, with Nix as the only supported path;
  - how outside PRs meet the spec-first rule: the maintainer writes the ADR, and contributors only touch `docs/spec/` when behaviour changes;
  - DCO sign-off;
  - AI-assisted contributions: welcome, disclosed, held to the same tests;
  - the [HW] rule: hardware results come only from a person who ran the procedure;
  - `just vectors-check`;
  - good first areas: simulator fault scenarios, station UI and accessibility, fuzz targets, M4 replay importers, splitting `station-setup` so the twin doesn't pull Nerves, silencing the Elixir "quoted keyword" warnings.
- [x] `SECURITY.md`: private reporting through GitHub security advisories. Scope: frame crypto and forgery, the bootloader and image signing, the station's web UI. Known accepted v0 risks (shared key, key in plain flash) are linked so they aren't reported again. Written 2026-11-28. GitHub enables private reporting only on a public repo: switch it on in the settings right after going public.
- [ ] `CODE_OF_CONDUCT.md` (Contributor Covenant 2.1). It needs an enforcement contact: which address?
- [x] `.github/ISSUE_TEMPLATE/` (bug, simulator scenario, hardware finding, field report), a PR template ("spec or ADR updated? `just vectors-check` clean?") and `CODEOWNERS`. Done 2026-11-28; issue forms render only once they are on `main`.

**CI and publishing**

- [ ] Pin GitHub Actions by commit SHA. Workflows are already secret-free with read-only permissions.
- [x] Merge `adr-0137-several-stations` to `main`, then push **only** `main` (and any tags). The other local branches stay local. Checked 2026-11-28: nothing on that branch is missing from `main`, and GitHub has only `main` and open PR branches.
- [ ] After the push, make sure CI goes green on GitHub's runners before announcing anything.
- [ ] Set the repo description, topics (`lora`, `wingfoil`, `kitesurfing`, `rust`, `embedded`, `elixir`, `phoenix-liveview`, `open-hardware`, `search-and-rescue`), a social preview image, and enable Discussions. Description, topics and Discussions set 2026-11-28; the social preview image is web-UI only.

## Step 2: README polish

- [x] A full dashboard screenshot with the map (`docs/images/station-dashboard.webp`, 2026-11-08). It was taken from `just twin` after `sos 7`, in a windowed Chrome driven through the DevTools protocol. Headless Chrome on macOS never repaints MapLibre. The capture is not scripted, so redo it by hand when the UI changes.
- [ ] Optional: a 15-second GIF of SOS → Responding → "tag confirms help is coming".
- [ ] A photo of a real tag on a helmet or vest, as soon as one exists.
- [ ] Publish Gerbers, BOM, CPL and STEP as release assets for each hardware revision. `hw/out/` is untracked, so builders currently need Nix, KiCad 10 and ngspice to get the fab files.
- [ ] Approve the promises the README makes for you (rewritten 2026-11-24, shorter and without the status warning box):
  - "we are looking for one or two schools to pilot it alongside their normal safety cover";
  - the roadmap in Status: first boards, bring-up, float and range tests, a pilot with a school;
  - "per-device keys are planned for v1";
  - the "Was this built with AI?" paragraph.
- [ ] The README links to `CONTRIBUTING.md` and `SECURITY.md` (both written 2026-11-28). It has no licence section until the licence is recorded in ADR 0002.
- [ ] A one-page "Running it at a spot" guide for operators. It should cover:
  - the minimum hardware (siren, UPS);
  - crew roles;
  - the VHF handover with distance, bearing and position age;
  - a pre-session check (radio up, test SOS answered);
  - a laminated rider card explaining the beeps.

## Step 3: product issues the reviewers raised

These don't block publishing the repo, but they should be fixed before any shadow pilot. Each one is a spec change plus an ADR. Only the first has been checked against the spec in this session. Verify the others before acting.

1. **The automatic "seen".** The station answers every SOS or ALERT with SEEN level 1 before any person acts (spec 14.3, `docs/spec/14-station-software.md:59`). The tag beeps "seen". A rider may stop signalling, believing a person knows. Options:
   - a distinct "received by station" pattern that riders are taught to read as such;
   - level 1 sent only after a person taps Seen.
2. **No position the boat can use.** The rider panel shows distance and bearing from the station but no coordinates or accuracy (`h_acc` is received but not shown) and no copy button.
3. **Alarm gaps.**
   - "Seen" on any phone silences the alarm for the whole station.
   - An acknowledged alert never re-sounds if nobody taps Responding.
   - A tag whose battery died in SOS powers back up in SOS (spec 7.8): a ghost SOS at the morning briefing.
4. **Wind lulls.** A mass pre-alert when the wind drops. Teachers asked for a "lesson" or quiet mode.
5. **Antenna retention.** Three U.FL connectors held with Kapton tape (spec 23.4), and nothing detects a LoRa antenna that has popped off. The simulator gates on a 3 dB mount loss, while spec 25 F3 calls 8 dB likely.
6. **Thermal.** The charger's NTC measures the board, not the cell (`hw/validation/REPORT.md` F-054). The SLA resin softens at 53 °C.
7. **Channel.** 869.525 MHz is Meshtastic's EU default channel.

## Step 4: launch

- **Two steps.** Make the repo public quietly as soon as step 1 is done, as an honest prototype. Save the loud announcement (Show HN, Hackaday, wing and kite forums, r/Wingfoil, LoRa and Meshtastic communities, the FANET maintainers about an open distress protocol) for the **first real data**: a packet over the air, then a float test and a boat run with RSSI against distance. Every reviewer said the same thing: a video of a tag in a lake earns more trust than any amount of spec.
- **Wording.** In every post, lead with the honest status line from the README.
- **Ready answers.** The README FAQ covers the questions the reviewers asked most often:
  - why not AIS MOB, a PLB, inReach, a phone, Meshtastic or LoRaWAN;
  - water testing;
  - what "seen" means;
  - false alarms;
  - station failure;
  - legality;
  - forgery;
  - visiting riders;
  - AI use;
  - the licence.

## Appendix: what the reviewers said (2026-11-08)

Six read-only reviews: five personas and one release audit.

| Reviewer | Verdict | Biggest asks |
| --- | --- | --- |
| Ruthless HN reader | "65k lines of carefully specified, simulator-verified software for a radio link that has never carried a single real packet" | An honest status box, a comparison with AIS/PLB/inReach/Meshtastic, a licence, a GIF, cost per tag |
| Greybeard RF engineer | A careful paper design. The netlist is better checked than most, but nothing is built or measured | Measured RSSI at 0.3 m, S11 in the shell, a pressure-pot test, a fix for antenna retention, fab files per release |
| Wing-foil instructor | "A nice drawing of a yellow brick" until it survives a 25-knot afternoon on a student's helmet | A photo of it being worn, plain "what happens", price, a quiet mode for lulls, a siren not a browser tab |
| Club safety officer | Engineering is thorough; as a rescue tool it is a pre-pilot prototype. Run it as a shadow only | The automatic "seen" and the missing coordinates; re-alarm; an SOP; a UPS; reframe the disclaimer as intended use |
| Would-be contributor | Serious engineering, but an outsider can't contribute yet | A licence, CONTRIBUTING for people, a tidy root, a lighter path to the twin, labelled issues |
| Release audit | No real secrets in the tree or in history. The dev signing key and AES test keys are labelled public on purpose | A licence, footprint provenance, local paths, push only `main` |

The first two verdicts don't match the bench record. Since 2026-10-18 the firmware has run on WisBlock hardware, and a tag on the move has sent its GNSS positions over LoRa to a modem (reported 2026-11-24). The README's Status section says so.

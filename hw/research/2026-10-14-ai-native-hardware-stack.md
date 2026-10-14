# The AI-Native Hardware Stack, October 2026: A Software Engineer's Manual for Electronics, PCB Design and Manufacturing

**Bottom line: KiCad 10 is the hub. Generate the netlist from code (SKiDL today, atopile for new projects), let Claude Code drive layout through an MCP server (Konnect) inside a tight render→DRC→fix loop, and push everything else into CI with KiBot, KiKit and KiRI. AI is now good enough to draft whole simple boards, but compact, professional layouts still come from *constraints you write down*, not from autorouters or "one-shot" agents.**

## TL;DR

- **Recommended stack (open-source first):** SKiDL 2.3 or atopile 0.15 (netlist-as-code) → KiCad 10.0.7 (EDA hub) → Konnect (AGPL-3.0, beta) or kicad-mcp-pro (MIT) as Claude Code's hands → Freerouting 2.5 only for non-critical nets → KiBot + KiKit + Fabrication Toolkit / kicad-jlcpcb-tools for JLCPCB outputs → GitHub Actions with KiRI-style visual diffs. Pay for Quilter only if layout time becomes your bottleneck on commercial boards.
- **Your "ugly layout" problem is a placement-constraints problem, not a tooling problem.** SKiDL emits connectivity only; neither SKiDL, KiCad's auto-place, nor Freerouting knows that the decoupling cap belongs 1 mm from VDD pin 7. Fix it with a version-controlled placement spec (groups, anchors, keep-outs), a scripted placement pass via the IPC API, JLC-tuned silkscreen defaults and custom DRC rules, and an agent loop that judges rendered images, not just DRC counts.
- **Hype vs reality:** on EEBench's September 29, 2026 snapshot (38 models, mirrored by BenchLM), Claude Opus 5.5 leads at 75.0% and GPT-6 Astra follows at 69.3%. EEBench V1 has 13 tasks graded by SPICE simulation, weighted 0.65 technical and 0.35 BOM cost, and eebench.org says it "is built and funded by the team behind atopile." Practitioners also report first-time-right simple boards. But autorouters still leave unrouted nets and DRC disagreements, RF/power/high-speed layout still needs a human, and no AI tool is a manufacturing sign-off authority. Treat every agent as a fast junior engineer whose work must pass CI gates.

---

## Key Findings

1. **KiCad 10 is the right center of gravity, but its API is mid-transition.** KiCad 10 shipped March 20, 2026 (10.0.7 on October 7, 2026).\[1\]\[2\] The IPC API in KiCad 9 and 10 "only supports communication with a running instance of the KiCad GUI." Headless mode via `kicad-cli api-server`, output jobs through the API, and schematic-editor plugins land in KiCad 11, which the official KiCad.info forum thread "Post-V10 New Features and Development News" says "is expected to be released around February, 2027." The SWIG `pcbnew` bindings were *not* removed in 10.\[3\] Practical consequence: in 2026, agents edit PCBs live over IPC, edit schematics by S-expression file manipulation, and export/check via `kicad-cli`.
2. **The KiCad MCP ecosystem is crowded and young.** Konnect (Rust, AGPL-3.0 + commercial, beta, ~960 stars, 217 tools) is the most ambitious;\[4\] kicad-mcp-pro (MIT, Python, ~115 stars) is the most conservative/"human-gated";\[5\]\[6\] mixelpixx's original KiCAD-MCP-Server (MIT) remains maintained;\[7\] KiPilot MCP and the in-editor "KiCad AI Assistant" plugin are alpha-grade.\[8\]\[9\]\[10\] None is production sign-off grade.
3. **Hardware-as-code has a clear leader for AI agents: atopile.** MIT-licensed, ~3.9k stars, 0.15.9 released September 12, 2026, with a constraint solver, part picking, layout reuse, and the EEBench benchmark built on top of it.\[11\]\[12\]\[13\] SKiDL (2.3.0, July 28, 2026, KiCad 10 support) remains the simplest "Python → netlist" path.\[14\] tscircuit (MIT, ~2.7k stars) is the TypeScript-native choice with its own fast-moving MIT autorouter.\[15\] JITX moved to Python but is proprietary and its free tier forces CERN-OHL-P open designs.\[16\]\[17\]
4. **AI routing has improved but not crossed the "trust it blindly" line.** Freerouting 2.5.0 came out October 5, 2026. Maintainer Andras Fuchs wrote in GitHub Discussion #508 (October 6, 2026): "v2.5.0: 865 / 1,157 (74.8%) - more than double the clean yield of v1.9.0" on his PCBench corpus. The v2.5.0 release notes give a slightly different 868/1,157 (75.0%), up from 30.9% in v2.4.1. In the same discussion (October 8–11, 2026), tester "danboyne" ran v2.5.0 on KiCad test cases and modified DAC-2020 benchmarks and still reported "many KiCad-reported DRCs despite Freerouting reporting no violations." Quilter (free non-commercial tier; paid by unrouted pin count) and DeepPCB (RL, credits) are the credible cloud AI routers;\[18\]\[19\]\[20\]\[21\] Flux is an all-in-one browser EDA at $20–$200/month.\[22\]
5. **Manufacturing automation is the most mature, least hyped part of the stack.** KiBot 1.9.1 (AGPL-3.0) has a `v2_k10` GitHub Action;\[23\]\[24\]\[25\]\[26\] KiKit 1.8.x supports KiCad 10 panelization;\[27\] Fabrication Toolkit 5.3 added KiCad 10 support.\[28\] JLCPCB has an official ordering API, but access is by application and approval.\[29\]

---

## Recommended Stack at a Glance

| Stage | Use | License | Why | Skip / Defer |
|---|---|---|---|---|
| Circuit as code | **SKiDL 2.3** (keep) → **atopile 0.15** (next project) | MIT / MIT | SKiDL is already working for you; atopile adds solver, parts, layout reuse | JITX (proprietary), PCBflow-era tools |
| EDA hub | **KiCad 10.0.7** | GPL-3.0 | IPC API, kicad-cli, variants, design blocks, huge library ecosystem | Horizon/LibrePCB for this use case |
| Agent bridge | **Konnect** (primary), **kicad-mcp-pro** (review/DFM) | AGPL-3.0 + commercial / MIT | Native IPC, undo/redo, bundled skills | Running 3 MCP servers at once |
| Routing | Hand/agent-route critical nets → **Freerouting 2.5** for the rest | GPL-3.0 | Free, local, scriptable via DSN/SES | Trusting any autorouter on RF/power |
| AI layout (paid) | **Quilter** if layout time hurts | Commercial (free non-commercial) | Physics-aware, KiCad round-trip | Flux unless you want to leave KiCad |
| Parts | **jlcparts** + **kicad-jlcpcb-tools** + **easyeda2kicad** | MIT / MIT / AGPL-3.0 | JLC basic/extended parts, LCSC numbers in BOM | Hand-drawn footprints |
| CI/outputs | **KiBot** (`v2_k10`) + **KiKit** + **KiRI** | AGPL-3.0 / MIT / – | Reproducible gerbers/BOM/CPL/renders/diffs | Manual plot dialogs |
| Mechanical | **build123d** or CadQuery + KiCad STEP export | Apache-2.0 | Code-as-CAD, git-diffable | GUI-only CAD for parametric enclosures |

---

## 1. Hardware-as-Code / Schematic Capture

### What exists

- **SKiDL** (MIT, Python). Version 2.3.0 (July 28, 2026) added "KiCad 10 support… A KICAD10 tool identifier and part libraries were added", plus Python 3.14. Schematic generation now works for KiCad 6–10 ("Can generate an editable, hierarchical KiCad schematic (KiCad 6–10)… with automatic part placement and wire routing").\[30\]\[31\] Recent releases include net-label deconfliction, an opt-in `grid_blocks` floorplan, and an expanded `CLAUDE.md` with circuit-design API guidance — the maintainers are explicitly courting LLM users.\[32\] It has no constraint solver, no part-selection engine, and no layout awareness: it emits connectivity.
- **atopile** (MIT, its own declarative `.ato` language + Python core). 0.15.9 released September 12, 2026; the 0.14 core rewrite shipped January 2026. ~3.9k GitHub stars.\[11\] YC-backed seed company (~7 employees per Tracxn).\[11\]\[12\]\[33\] It offers a compiler with a constraint solver (e.g. pick a resistor that satisfies a ratio and tolerance), automatic part picking from JLC stock, a package registry, and layout reuse of proven blocks in KiCad. Its team runs EEBench and is building a web IDE, agents and an on-prem enterprise platform;\[11\] atopile's own pitch claims that querying code instead of a schematic PDF gave "100% vs 55%" correct answers with "8× fewer" tokens on a 70-component board (vendor-run measurement — treat as directional).\[11\]
- **tscircuit** (MIT, TypeScript/React). ~2.7k stars on the main repo; compiles React components to "Circuit JSON", exports Gerbers/BOM/pick-and-place, has a package registry and a browser IDE with AI assistance.\[15\]\[34\]\[35\]\[36\] Its MIT autorouter ships near-daily (v0.0.968 on October 10, 2026).\[37\] Best fit for your TypeScript side, but the ecosystem is still pre-1.0 and you leave the KiCad layout world unless you export.
- **JITX** (proprietary). Now Python-based (`jitx` 4.4.0, August 27, 2026, PyPI classifier "Other/Proprietary License"), with a `jitxlib-jlcpcb` package and a public `jitx-skills` repo for agents.\[16\]\[38\]\[39\] Its "Free and Open" tier requires that "designs must be licensed under the CERN Open Hardware License V2 - Permissive and shared with JITX" and is "Incompatible with Proprietary or Copyleft/GPL Designs".\[17\]\[40\] Best-in-class engineering automation, wrong license for a bootstrapping entrepreneur.
- **Others:** circuitscript (HN "Show"-stage, schematic-only),\[41\] PCBflow and older DSLs — not worth adopting in 2026.

### Comparison

| Tool | Language | License | Solver / part pick | Layout reuse | KiCad 10 | LLM-friendliness | Verdict |
|---|---|---|---|---|---|---|---|
| atopile | `.ato` + Python | MIT | **Yes / Yes (JLC)** | **Yes** | Yes (targets KiCad) | ★★★★★ (benchmark built on it) | **Best for new projects** |
| SKiDL | Python | MIT | No / No | Weak (external tools) | Yes (2.3.0) | ★★★★ (plain Python, CLAUDE.md) | **Keep for existing repo** |
| tscircuit | TS/React | MIT | Partial / Yes | Yes (in its own world) | Export only | ★★★★ | Good for TS-native prototypes |
| JITX | Python | Proprietary | Yes / Yes | Yes | Yes (paid) | ★★★★ | Skip unless enterprise budget |

### Verdict
**Don't rewrite your current board.** SKiDL is fine as a netlist source, and the layout pain you're seeing is downstream of it. For the *next* board, prototype in atopile: its solver and JLC part picking remove a whole class of LLM hallucinations (invented MPNs, wrong values), and its block-level layout reuse is precisely what makes repeat IoT boards look professional. If you want a TypeScript-native experiment, tscircuit is the one to watch, not the one to ship on.

---

## 2. EDA Core

### KiCad 10 (GPL-3.0) — the hub
- **Release cadence:** 10.0.0 came out on March 20, 2026. KiCad's GitHub release mirror shows 10.0.3 on May 20, 10.0.4 on June 21 and 10.0.5 on July 22, 2026, and point releases continued through 10.0.7 (October 7, 2026). The official KiCad.info forum thread "Post-V10 New Features and Development News" says "KiCad 11 is expected to be released around February, 2027."
- **New in 10 that matters to you:** a GUI editor for custom DRC rules, schematic hop-overs, track-length tuning, board/footprint **variants**, and **design blocks** (reusable placed+routed sub-circuits — the native answer to layout reuse).\[42\] The 10 cycle had 7,609 commits and closed 494 of 500 milestone items.\[2\]\[43\]
- **IPC API (protobuf over NNG):** PCB editor only in 9/10; requires the GUI running; no plotting/exporting (use `kicad-cli`).\[44\]\[45\] Point releases keep extending it: 10.0.7 added board variant handlers, footprint variant data, teardrop settings, text boxes, tables, embedded files and zone overrides.\[1\] Rust bindings (`kicad-ipc-rs`, MIT) claim "100% API coverage (59/59 KiCad v10.0.1 commands)".\[46\]
- **SWIG `pcbnew`:** deprecated, still present in 10; plan to drop it by KiCad 11.\[3\]\[47\] Note that even some popular plugins (kicad-jlcpcb-tools) switched forced DRC *to* SWIG in April 2026, so "deprecated" ≠ "gone".\[48\]
- **kicad-cli:** the CI workhorse — ERC/DRC with JSON reports, Gerber/drill/pos/BOM, SVG/PDF plots, STEP export and 3D renders.
- **Coming in 11 (dev branch now):** headless `kicad-cli api-server`, API-driven output jobs, schematic-editor plugins, and pin-to-pad mapping decoupled from numbering.\[49\]

### Alternatives
- **Horizon EDA / LibrePCB** (GPL): technically clean, strong library models, but tiny agent/MCP ecosystems and fab-plugin ecosystems compared to KiCad. Skip for this workflow.
- **Altium** (commercial): best-in-class for large teams and high-speed work; an unofficial `altium-mcp` exists.\[50\] Overkill and Windows-bound for you.
- **Flux.ai** (commercial, browser): AI copilot plus auto-layout; plans from $20 to $200/month (August 2026), metered by "ACUs".\[22\]\[51\] Flux's own examples put a basic two-layer board at 60 ACUs/$119 and an intermediate MCU board at 117 ACUs/$235.\[52\] Good for non-engineers; the lock-in and per-ACU cost are bad trades for a code-first engineer.
- **EasyEDA** (freemium): the de facto JLC-native editor; useful mainly as a *parts data source* (via easyeda2kicad).
- **Autodesk EAGLE:** dead — Autodesk says it is unsupported after June 7, 2026.\[53\]

### Verdict
**KiCad 10, full stop.** Pin the KiCad version in CI (KiCad 10 board files fail to load under KiCad 9 images)\[25\] and design your automation so the IPC-only parts can move to headless mode when KiCad 11 lands.

---

## 3. AI/Agent Integration with EDA

### MCP servers

| Server | Lang | License | KiCad | Approach | Maturity | Rating |
|---|---|---|---|---|---|---|
| **Konnect** (mixelpixx) | Rust | **AGPL-3.0** + commercial | 10 | Native plugin; IPC for PCB (with undo/redo), atomic S-expr writes for schematics, kicad-cli for exports, Freerouting via DSN/SES; bundled Claude skills/agents, design-review audits, mfg pipeline\[4\]\[44\] | **Beta**; 960 stars, 1,168 commits, 157 open issues; macOS binaries unsigned\[4\] | ★★★★ |
| **KiCAD-MCP-Server** (mixelpixx) | TS + Python | MIT | 9+ | Hybrid IPC/SWIG | Maintained (v2.8.x) but superseded\[7\]\[54\] | ★★★ |
| **kicad-mcp-pro** (oaslananka) | Python | MIT | 9/10 | ERC/DRC/DFM, BOM, SI/PI/EMC helpers, human-gated release; ships a `kicad-design-review` skill and `.mcp.json` for Claude Code\[5\]\[55\] | Active (3.x→4.x), ~115 stars; "not an automated sign-off authority"\[5\]\[6\]\[56\] | ★★★★ |
| **KiPilot MCP** | Python | – | 10 | Official IPC via kicad-python; PCB editor first | First public alpha\[10\] | ★★ |
| **KiCad AI Assistant** | Python plugin | open source | 9/10 | In-editor chat, 60+ tools, bring-your-own OpenAI-compatible key | Early; users report flaky tool use\[8\] | ★★ |
| **Freerouting MCP** | Java | GPL-3.0 | any (DSN) | Routing engine exposed as MCP (bumped with 2.5.0)\[57\] | New | ★★★ |

I could not verify current repositories for "atoplace" or "mcp-server-kicad" at time of writing; treat them as unvetted.

**Licensing warning for you specifically:** Konnect is "free for individuals and open source; commercial licenses available for businesses."\[58\] If your boards are for a commercial venture, budget for that license or use kicad-mcp-pro (MIT) for the commercial path.

### How well do LLMs actually do?
- **Schematic/netlist reasoning:** good and improving fast, especially from *code*. BenchLM's mirror of EEBench's September 29, 2026 snapshot (38 models) puts Claude Opus 5.5 (run in Claude Code) first at 75.0% and GPT-6 Astra (Codex CLI) second at 69.3% (±10%). Caveats: EEBench V1 has 13 tasks expressed in atopile and graded by SPICE simulation, weighted 0.65 technical and 0.35 BOM cost, and eebench.org says it "is built and funded by the team behind atopile."
- **Placement:** mediocre without constraints; decent with them. Models with vision can check renders and nudge parts ("will visually check the outcome of any auto placement and routing and adjust as necessary"),\[59\] but they don't infer current loops, antenna keep-outs or thermal paths unless told.
- **Routing:** agents typically delegate to Freerouting or hand-place a few traces. A commenter on Hackaday's "Can AI Now Design PCBs That Just Work?" (September 5, 2026) wrote of three boards: "Each one has come back working first time. It was done via just pointing claude at empty kicad files with no skills/mcp etc." The same commenter added that "the routing can look a little wonky". That matches the general picture: functional ≠ pretty.

### Best practices that actually move the needle
1. **One MCP server for edits, one for review.** Konnect for edits; kicad-mcp-pro's review/DFM tools or a `kicad-cli` script for independent checks. Don't let the same tool both write and grade.
2. **Closed loop on artifacts, not vibes:** after every placement batch, the agent must (a) run `kicad-cli pcb drc --format json`, (b) render top/bottom PNGs (`kicad-cli pcb render` / SVG plot of F.Silkscreen+F.Fab), and (c) look at them before continuing.
3. **Write constraints as files** (`placement.yaml`, `rules.kicad_dru`, `stackup.md`) and make CLAUDE.md point to them. The agent follows files far better than prose in chat.
4. **Commit after each green step.** `.kicad_pcb` is diffable S-expressions; small commits make agent mistakes cheap to revert.
5. **Never let the agent touch the netlist and layout in the same step.** Netlist changes come from SKiDL/atopile code; layout steps only consume them.

### Verdict
Keep **Konnect** as the primary bridge (it's the only one built natively on KiCad 10's IPC API with undo integration and Claude skills), add **kicad-mcp-pro** as the independent reviewer, and skip the in-editor chat plugins.\[9\]

---

## 4. Placement and Routing Automation

| Tool | Type | License / Price | Strength | Weakness | Verdict |
|---|---|---|---|---|---|
| **Freerouting 2.5.0** (Oct 5, 2026) | Classic + heuristics, Java | GPL-3.0, free | Local, scriptable, headless mode, MCP | Needs Java 25; testers still see KiCad-DRC mismatches and unrouted nets\[60\] | **Use for non-critical nets** |
| **tscircuit autorouter** | Hypergraph/capacity-mesh, TS | MIT, free | Very active, benchmark dataset, fast\[61\]\[62\] | Lives in Circuit JSON world | Watch; use inside tscircuit |
| **Quilter** | Physics-driven RL, cloud | Free non-commercial (designs may train its model); paid per unrouted pin; self-host for enterprise\[21\]\[63\] | Full placement+routing, multiple candidates, KiCad round-trip; $25M Series B led by Index Ventures (announced Oct 8, 2025, Business Wire), $40M raised in total from Index, Benchmark, Coatue and Root Ventures | Cloud upload; price opaque | **Best paid option** |
| **DeepPCB** (InstaDeep/BioNTech) | RL router, cloud | Free tier + pay-as-you-go credits; enterprise API/MCP\[64\]\[65\] | Native KiCad, DRC-clean returns, "Cooper" setup checker | Geometric DRC only, no physics checks\[19\]\[65\] | Good for routing-only offload |
| **Flux Auto-Layout** | AI routing in browser | Subscription + ACUs | Integrated, "human-like" results | Requires Flux; best on "simple to medium-complexity" boards\[51\]\[66\] | Skip if KiCad-native |
| **KiCad auto-place** | Built-in | GPL | Free | No electrical awareness\[67\] | Only for initial spreading |
| Cadence Allegro X AI | Enterprise | Commercial (quote) | Enterprise SI/PI integration | Price, Windows/enterprise | Irrelevant at your scale |

**Quality vs traditional autorouters:** the honest picture is that routing *completion* is now largely solved for 2-layer and 4-layer MCU boards, while routing *quality* (return paths, short power loops, aesthetic consistency) still depends on good placement and pre-routed critical nets. Maintainer Andras Fuchs posted in GitHub Discussion #508 (October 6, 2026): "v2.5.0: 865 / 1,157 (74.8%) - more than double the clean yield of v1.9.0" on his PCBench corpus. The release notes give 868/1,157 (75.0%), up from 30.9% in v2.4.1. Tester "danboyne" ran v2.5.0 on KiCad test cases and modified DAC-2020 benchmarks in the same discussion (October 8–11, 2026) and still found "many KiCad-reported DRCs despite Freerouting reporting no violations". A separate pcbkit test left "44 connections unrouted with 21 violations" on one board. Always re-run KiCad's own DRC after import.

**Verdict:** For 2-layer/4-layer LoRa/MCU boards: place by constraints → hand/agent-route RF feed, crystal, USB pair, power entry and ground stitching → Freerouting the rest → KiCad DRC → agent cleanup pass. Try Quilter's free tier on a non-confidential board to calibrate; buy it only if it beats your loop.

---

## 5. Component Selection and Libraries

| Tool | Purpose | License | Status (2026) | Verdict |
|---|---|---|---|---|
| **yaqwsx/jlcparts** | Parametric search over JLC assembly stock | MIT, ~838 stars | Web app, DB updates (LCSC rate limits have broken updates before)\[68\]\[69\] | **Use** |
| **Bouni/kicad-jlcpcb-tools** | In-KiCad LCSC part assignment, JLC BOM/CPL | MIT, ~2.1k stars | Active commits Sept 2026\[48\]\[70\]\[71\] | **Use** |
| **easyeda2kicad** | Pull LCSC/EasyEDA symbol+footprint+3D into KiCad | AGPL-3.0, v1.0.1 (Apr 6, 2026) | "Supports KiCad v6 and newer"; a fork defaults to native KiCad 10 format\[72\]\[73\]\[74\]\[75\] | **Use, but review footprints** |
| **JLC/LCSC MCP servers** (`@jlcpcb/mcp`, jlcpcb-search-mcp, pcbparts-mcp, JLCPCB-MCP-Server) | Agent part search + library install | Mostly community, unofficial | Young; `@jlcpcb/mcp` reads `design-constraints.json`, searches local libs first, then LCSC\[76\] | Pick one; don't trust stock data blindly |
| **SnapEDA / Ultra Librarian / SamacSys** | Vendor-supplied CAD models | Free (account) | Mature | Use for non-JLC parts |
| **Octopart / Nexar API** | Multi-distributor pricing/stock | Commercial API (free tier) | Mature | Use if sourcing outside LCSC |
| **atopile part picker** | Solver-driven picking from JLC | MIT | Integrated in compiler | **Best "AI-safe" picker** |

**Key rule for agents:** every part in the BOM must carry an LCSC number that was *fetched*, not *generated*. Make the agent call a parts tool and record the C-number in code; CI should fail if any BOM line lacks one. Footprints imported via easyeda2kicad are usually right but occasionally have odd pad origins or silkscreen over pads — run DRC on the footprint library, not just the board.

**Verdict:** jlcparts + kicad-jlcpcb-tools + easyeda2kicad covers 95% of an IoT board; add one JLC MCP server so Claude can search stock itself; move to atopile's picker when you migrate.

---

## 6. Simulation and Verification

| Area | Tool | License | Agent-friendliness | Verdict |
|---|---|---|---|---|
| SPICE | ngspice (+ InSpice/PySpice wrappers), KiCad's built-in simulator | BSD-style / GPL | ★★★★ (scriptable) | Use for regulators, filters, RF matching sanity |
| GUI sim | Qucs-S | GPL | ★★ | Optional |
| EM / antenna | openEMS | GPL | ★★★ (Python/Octave) | Only for custom antennas; prefer a chip/module antenna |
| Rules | KiCad ERC/DRC via kicad-cli (JSON) + custom `.kicad_dru` | GPL | ★★★★★ | **Mandatory CI gate** |
| AI design review | kicad-mcp-pro review skill, Konnect audits, Flux review | MIT / AGPL / commercial | ★★★★ | Useful second opinion, never a gate on its own |
| CI | KiBot (+ KiAuto) GitHub Action `v2_k10` | AGPL-3.0 | ★★★★★ | **Use** |
| Visual diff | KiRI, KiDiff | – / – | ★★★★ | Use KiRI; check KiCad 10 status first |

**Notes:**
- KiBot 1.9.1 runs against kicad-cli 10;\[24\] its KiCad 10 native-variant support is still "experimental".\[26\]\[77\]
- KiRI says it "supports KiCad >= 5", but a "Request for KiCad v10 support" issue (opened March 2026) is still open, and a community fork carries KiCad 10 fixes.\[78\]\[79\]\[80\] Pin a known-good version in CI.
- SI/PI for a LoRa/MCU board is mostly about layout discipline: solid ground plane under RF, 50 Ω coplanar feed computed from JLC's stackup, short decoupling loops. Use the fab's impedance calculator; don't burn time on full-wave sims unless you design your own antenna.

**Verdict:** ERC+DRC+render+diff in CI on every PR. Treat AI design review like a linter: valuable, but advisory.

---

## 7. Manufacturing

| Need | Tool | License | 2026 status | Verdict |
|---|---|---|---|---|
| Fab outputs (Gerber, drill, BOM, CPL, PDFs, renders) | **KiBot** | AGPL-3.0 | 1.9.1, KiCad 10 Docker images,\[24\]\[81\] `INTI-CMNB/KiBot@v2_k10`\[25\]\[82\] | **Primary** |
| One-click JLC package | **Fabrication Toolkit** | – | 5.3.0 "Added KiCad 10 support"; open issue "export positions.csv file is wrong in kicad10"\[28\]\[83\] | Use, but verify CPL rotations |
| LCSC assignment + JLC BOM/CPL | **kicad-jlcpcb-tools** | MIT | Active | **Use** |
| Panelization | **KiKit** | MIT | 1.8.0 "brings KiCAD v10 support… drops support for KiCAD versions older than v9"; 1.8.1 Aug 5, 2026\[27\]\[84\] | **Use** |
| Ordering API | **JLC API Platform** | Commercial | Official PCB/Stencil/3D-print/Components APIs; "not all applications will be approved"\[29\]\[85\] | Apply if you'll order often |
| Unofficial ordering | jlcpcb-cli / reverse-engineered SDKs | – | Fragile, ToS risk\[86\]\[87\] | Skip |
| Inventory/BOM | InvenTree + Ki-nTree | MIT / GPL | Mature | Use once you hold stock |

**DFM for JLC:** encode JLC's capabilities as a `.kicad_dru` custom rules file in the repo (trace/space, annular ring, via size, silk-to-pad, silk text height), so DRC — and therefore the agent — enforces the fab's limits. Check JLC's capabilities page for current minimums before every new stackup.

**Assembly drawings and bring-up:** KiBot can emit fab-layer PDFs with refdes for assembly/debug, which lets you strip refdes from silkscreen on dense boards. Add test points (`TP` footprints on SWD, UART, power rails) from the netlist code, and if you build more than a handful, generate a pogo-pin jig: export test-point coordinates from the CPL file and model the fixture in build123d.

**Verdict:** KiBot for everything reproducible, KiKit for panels, kicad-jlcpcb-tools for LCSC mapping; manual upload to JLC until order volume justifies applying for the API.

---

## 8. Mechanical / Enclosure (brief)

- **build123d** (Apache-2.0) is the best code-CAD for a Python developer in 2026; **CadQuery** (Apache-2.0) is its older sibling; **OpenSCAD** (GPL) is fine for simple boxes but weak at fillets/STEP.
- **FreeCAD 1.1** (LGPL, March 2026)\[88\] with **KiCad StepUp** is the open ECAD↔MCAD round-trip; KiCad exports STEP via kicad-cli.
- **Workflow:** export board STEP in CI → import into a build123d script that derives enclosure cutouts from connector positions → print/CNC. LLMs write build123d well because it's just Python; text-to-CAD services are fine for concept blobs, not for tolerance-critical enclosures.

**Verdict:** build123d + kicad-cli STEP export, versioned in the same repo.

---

## 9. Firmware Adjacency (brief)

- Make the netlist code the **single source of truth for pin maps**: a small script reads the SKiDL/atopile netlist and emits `pins.h`, a Zephyr devicetree overlay, ESP-IDF `sdkconfig` pin constants, or Rust/Embassy `const` pin definitions. CI fails if firmware pin maps drift from hardware.
- **HIL:** expose SWD + UART test points; run firmware tests on a real board via a CI runner with a debug probe (probe-rs for Embassy, west/twister for Zephyr).
- This is where a software engineer has an unfair advantage: the same agent that edits `board.py` can update `pins.rs` in the same PR, and CI checks both.

---

## Reference Workflow: Compact, Professional Boards with Claude Code

### Repo layout

```
hw-project/
├── CLAUDE.md                  # rules of engagement for the agent (see below)
├── circuit/                   # SKiDL (or atopile) — the ONLY place nets change
│   ├── board.py
│   └── blocks/ (mcu.py, power.py, lora.py, usb.py)
├── constraints/
│   ├── placement.yaml         # groups, anchors, keep-outs, edge connectors
│   ├── jlc-4layer.kicad_dru   # fab DRC limits + silk rules
│   └── stackup.md
├── board/                     # KiCad 10 project (committed .kicad_pcb/.kicad_sch/.kicad_pro)
├── lib/                       # project symbols/footprints/3D (from easyeda2kicad etc.)
├── scripts/
│   ├── place.py               # deterministic placement via IPC (kipy / Konnect tools)
│   ├── silk.py                # refdes size/position normalisation
│   └── pins_codegen.py        # netlist → firmware pin maps
├── .kibot.yaml
├── mech/ (build123d)
├── fw/
└── .github/workflows/hw.yml
```

### CI pipeline (GitHub Actions)

1. **Lint netlist:** run SKiDL/atopile build; fail on ERC errors, unconnected pins, BOM lines missing an LCSC number.
2. **Sync check:** fail if the KiCad board's netlist differs from the code-generated netlist (stale layout).
3. **KiBot (`INTI-CMNB/KiBot@v2_k10`, pinned KiCad 10 image):** DRC with zone refill using `jlc-4layer.kicad_dru`; Gerbers, drill, JLC BOM/CPL, schematic PDF, fab/assembly PDF, top/bottom PNG renders, STEP.
4. **Visual diff:** KiRI (pinned) or SVG plots of each layer on PR, posted as artifacts/comments.
5. **Firmware pin-map check:** regenerate `pins.*` and fail on diff.
6. **Release on tag:** zip fab outputs + KiKit panel, attach to GitHub release.

### The agent feedback loop

1. **Code step (Claude Code, no MCP):** edit `circuit/*.py`, run the build, commit.
2. **Sync:** update the PCB from the new netlist in KiCad (placements preserved for unchanged refdes).
3. **Floorplan step:** the agent reads `placement.yaml` and runs `scripts/place.py`: board outline, mounting holes, connectors on edges, antenna/RF module at the edge with keep-out, MCU center, then each block clustered around its anchor.
4. **Detail placement:** decoupling caps within ~1–2 mm of their pins on the same side, crystal adjacent to MCU pins with no traces under it, LDO/buck loops minimised, ESD at the connector. Snap to a 0.5 mm (or 0.25 mm) grid; align rows of passives; rotate passives to 0/90° only.
5. **Verify:** `kicad-cli pcb drc --format json` + top/bottom renders; the agent must describe what it sees in the image and fix overlaps, misalignment and wasted area before proceeding. Shrink the outline to the placement bounding box plus margin.
6. **Route:** agent/human routes RF, crystal, USB, power entry; Freerouting for the rest; KiCad DRC again; ground stitching vias.
7. **Silkscreen pass (`scripts/silk.py`):** set all refdes to one size (e.g. 0.8–1.0 mm height, 0.15 mm stroke — verify against JLC's current minimums), place them consistently (e.g. above/left of part), hide values on silk (keep them on F.Fab), remove refdes that can't fit and rely on the assembly drawing, add board name/revision via `${REVISION}` text variable, pin-1 and polarity marks, connector labels.
8. **Gate:** CI green + you review the renders. Commit. Order.

### CLAUDE.md essentials (paste and adapt)

```
- Nets change ONLY in circuit/. Never add/remove nets in KiCad.
- Before any layout edit: read constraints/placement.yaml and constraints/*.kicad_dru.
- After every placement batch: run DRC (JSON) and render top+bottom PNG; inspect images; report issues before continuing.
- Decoupling caps: ≤2 mm from the pin they serve, same side. Crystal: ≤3 mm, no traces beneath.
- Antenna/RF: board edge, honour keep-out, solid ground under feed, no copper in keep-out.
- Grid 0.5 mm; passive rotations 0/90/180/270 only; align like parts in rows.
- Silkscreen: refdes 0.8–1.0 mm, 0.15 mm stroke, never over pads/vias; values on F.Fab only.
- Every BOM part must have an LCSC C-number from a parts tool. Never invent part numbers.
- Commit after each green DRC. Never run an autorouter on RF, crystal, USB or power-entry nets.
```

### Why your current SKiDL boards look ugly — and the fix
SKiDL hands KiCad a netlist with no positions, so KiCad's spreading (or a naive script) dumps parts in a heap, and the agent then "fixes" a heap rather than executing a floorplan. The fix is to treat placement as code: blocks in SKiDL map to groups in `placement.yaml`, each with an anchor component and relative offsets, applied deterministically by script and only *refined* by the agent. Once a block looks good, save it as a **KiCad 10 design block** (or an atopile layout module) and reuse it on the next board — that is where "professional" comes from.

---

## Hype vs Reality

| Claim | Reality (Oct 2026) |
|---|---|
| "AI designs complete PCBs from a prompt" | True for simple 2-layer boards; Hackaday notes most boards "are expected to handle all the edge cases, be fully validated by multiple independent engineers" before production.\[89\] |
| "LLMs now understand electronics" | On EEBench's September 29, 2026 snapshot (38 models, via BenchLM), Claude Opus 5.5 scores 75.0% and GPT-6 Astra 69.3%. That is impressive, but it still means roughly one task in four failed on 13 curated SPICE-graded tasks, and eebench.org says it "is built and funded by the team behind atopile," whose toolchain the tasks use. |
| "AI autorouters beat humans" | They beat humans on *time*, not on *judgement*. Freerouting's maintainer reports 74.8% clean yield (865/1,157) for v2.5.0 in Discussion #508, while the release notes say 75.0% (868/1,157). Tester "danboyne" still reported KiCad DRC disagreements in the same thread. |
| "Agents can do layout over MCP" | They can move, rotate, align and route — reliably only with written constraints and render feedback. |
| "AI design review replaces review" | kicad-mcp-pro calls itself "a professional first-pass design and review assistant, not an automated sign-off authority" — believe it.\[5\] |
| "Free AI layout tools" | Quilter's free tier is non-commercial and uploaded designs "may be used to improve Quilter's AI model".\[20\]\[21\] |

**What AI reliably does today:** netlist-from-code, part lookup with real stock data, footprint import, DRC triage, placement *refinement* against explicit rules, silkscreen cleanup, fab output generation, BOM hygiene, firmware pin-map sync.
**What it doesn't:** RF/antenna layout judgement, power-loop and return-path reasoning without being told, thermal design, guaranteeing DFM for assembly yield, and anything requiring sign-off.

---

## Recommendations (ranked)

1. **This week:** add `constraints/placement.yaml`, a JLC `.kicad_dru`, and the CLAUDE.md rules above; write `place.py` and `silk.py`; re-place your current board with Konnect inside the render→DRC loop.
2. **This month:** stand up the KiBot `v2_k10` GitHub Action with DRC, renders, JLC BOM/CPL and visual diffs; pin KiCad 10.0.7.
3. **Next board:** prototype it in atopile to compare against SKiDL; harvest good blocks as KiCad design blocks either way.
4. **Licensing hygiene:** confirm whether your use of Konnect needs a commercial license; keep kicad-mcp-pro (MIT) as fallback.
5. **Calibrate paid AI once:** run one non-confidential board through Quilter's free tier and compare to your loop; buy only if it saves real hours.
6. **Plan for KiCad 11 (≈Feb 2027):** headless API means the whole placement loop can run in CI — design scripts against IPC now so they port.
7. **Skip:** JITX (license), Flux (lock-in) for this workflow, in-editor chat plugins, unofficial JLC ordering scrapers, and trusting any autorouter on RF/power nets.

---

## Caveats

- Several tools here are beta or alpha (Konnect, KiPilot, KiCad AI Assistant, tscircuit), and star counts/version numbers move weekly.
- EEBench results come from atopile, which has a commercial interest; Quilter's comparison articles come from Quilter.\[19\]\[89\] Weight them accordingly.
- I could not verify the status of "atoplace", "mcp-server-kicad", or Cadence Allegro X AI pricing; Horizon EDA, LibrePCB, ngspice/InSpice, openEMS, InvenTree and build123d are described from general knowledge, not fresh 2026 release checks.
- JLC's DFM minimums and API eligibility change; verify against JLCPCB's current capabilities page before each order.
- Fabrication Toolkit and KiRI have open KiCad 10 issues (CPL position export, v10 support)\[79\]\[83\] — verify outputs before relying on them.

## Sources

1. [KiCad 10.0.7 Release](https://www.kicad.org/blog/2026/10/KiCad-10.0.7-Release/)
2. [KiCad 10 review: new features, high-speed tuning, variants, and more - Tech Explorations](https://techexplorations.com/kicad/kicad-10-review-new-features-high-speed-tuning-variants-and-more/)
3. [Few questions about API status in KiCad](https://groups.google.com/a/kicad.org/g/devlist/c/3e8OU0FiEHc)
4. [GitHub - mixelpixx/Konnect: AI-assisted PCB design for KiCAD 10. Native KiCAD plugin — a single Rust binary exposing 217 schematic, layout, routing, placement, design-review, and manufacturing tools to Claude, or the LLM of your choosing](https://github.com/mixelpixx/Konnect)
5. [GitHub - oaslananka/kicad-mcp-pro: MCP server for KiCad, connecting AI agents to schematic and PCB workflows, ERC/DRC validation, DFM checks, BOM analysis, and manufacturing preparation—with controlled edits and human-gated release workflows.](https://github.com/oaslananka/kicad-mcp-pro)
6. [kicad-mcp-pro - AI Agents on GitHub](https://skillsllm.com/skill/kicad-mcp-pro)
7. [KiCAD MCP: AI-Assisted PCB Design](https://mcp.so/servers/kicad-mcp-server)
8. [KiCad AI Assistant - a LLM-powered KiCad plugin - External Plugins - KiCad.info Forums](https://forum.kicad.info/t/kicad-ai-assistant-a-llm-powered-kicad-plugin/69770)
9. [KiCad AI in 2026: Copilots, Plugins, and Generators That Actually Work](https://www.protoflow.ai/blog/kicad-ai)
10. [KiPilot MCP server has been released for KiCad 10.x PCB workflows - Software - KiCad.info Forums](https://forum.kicad.info/t/kipilot-mcp-server-has-been-released-for-kicad-10-x-pcb-workflows/69049)
11. [atopile for enterprise: hardware at software pace](https://atopile.io/enterprise)
12. [atopile · PyPI](https://pypi.org/project/atopile/)
13. [atopile · GitHub](https://github.com/atopile)
14. [devbisme/skidl · Discussions](https://github.com/devbisme/skidl/discussions)
15. [tscircuit repositories · GitHub](https://github.com/orgs/tscircuit/repositories)
16. [jitx · PyPI](https://pypi.org/project/jitx/)
17. [Sign up for JITX](https://app.jitx.com/create-account/startup)
18. [InstaDeep introduces DeepPCB Pro: An AI-powered PCB design tool](https://deeppcb.ai/instadeep-introduces-deeppcb-pro-an-ai-powered-pcb-design-tool/)
19. [Autonomous PCB Design: Quilter vs. DeepPCB vs. Flux.ai](https://www.quilter.ai/blog/the-2026-guide-to-autonomous-pcb-design-quilter-vs-deeppcb-vs-flux-ai)
20. [Fully Autonomous PCB Layout Unlimited Iterations Always Free](https://www.quilter.ai/free-ai-pcb-design)
21. [Physics-Driven AI for PCB Layout Automation](https://www.quilter.ai/product)
22. [Flux.ai Review 2026: PCB AI, Pricing & Risks](https://www.anygen.io/showcase/fluxai-review/index.html)
23. [INTI - CMNB · GitHub](https://github.com/INTI-CMNB)
24. [GitHub - necmettinkenar/kicad-projects: KiCad projects with automated CI/CD — DRC, ERC, Gerber, BOM generation via GitHub Actions](https://github.com/necmettinkenar/kicad-projects)
25. [Release workflows: KiBot v2\_k10 (KiCad 10) by gcormier · Pull Request #1 · gcormier/kicad-jobs](https://github.com/gcormier/kicad-jobs/pull/1)
26. [\[KiCad 10\] Absent pdf export of schematic; Absent drill files; 3D model download fail · INTI-CMNB/KiBot · Discussion #928](https://github.com/INTI-CMNB/KiBot/discussions/928)
27. [Releases · yaqwsx/KiKit](https://github.com/yaqwsx/KiKit/releases)
28. [Releases · bennymeg/Fabrication-Toolkit](https://github.com/bennymeg/Fabrication-Toolkit/releases)
29. [JLCPCB Online API Access Application](https://jlcpcb.com/help/article/jlcpcb-online-api-available-now)
30. [SKiDL — Articles in Category posts](https://devbisme.github.io/skidl/category/posts.html)
31. [SKiDL — SKiDL](https://devbisme.github.io/skidl/)
32. [Releases · devbisme/skidl](https://github.com/devbisme/skidl/releases)
33. [Atopile - 2026 Company Profile, Team, Funding & Competitors - Tracxn](https://tracxn.com/d/companies/atopile/__V3d2i6LS7EtUe9K6mWF-Qgv6TmwxT-6SNQZZBnau4Ew)
34. [GitHub - tscircuit/tscircuit.com: The main website, playground and online development environment for tscircuit (React Electronics) · GitHub](https://github.com/tscircuit/tscircuit.com)
35. [tscircuit/README.md at main · tscircuit/tscircuit](https://github.com/tscircuit/tscircuit/blob/main/README.md)
36. [GitHub - tscircuit/core: Create electronics with Typescript and React. Compile Typescript to Circuit JSON · GitHub](https://github.com/tscircuit/core)
37. [chore: bump version to v0.0.968 by tscircuitbot · Pull Request #2945 · tscircuit/tscircuit-autorouter](https://github.com/tscircuit/tscircuit-autorouter/pull/2945)
38. [Profile of JITX Inc. · PyPI](https://pypi.org/org/jitx/)
39. [JITX · GitHub](https://github.com/JITx-Inc)
40. [Plans](https://www.jitx.com/plans)
41. [Like an open source JITX](https://news.ycombinator.com/item?id=47312486)
42. [KiCad 10 is released! - FreeCAD News](https://blog.freecad.org/2026/03/23/kicad-10-is-released/)
43. [Version 10.0.0 Released](https://www.kicad.org/blog/2026/03/Version-10.0.0-Released/)
44. [Konnect \*BETA Release - MCP Server](https://mcprepository.com/mixelpixx/konnect)
45. [For Add-on Developers](https://dev-docs.kicad.org/en/apis-and-binding/ipc-api/for-addon-developers/index.html)
46. [GitHub - Milind220/kicad-ipc-rs: MIT licensed, fully updated, actively maintained Rust bindings for the KiCAD IPC API · GitHub](https://github.com/Milind220/kicad-ipc-rs)
47. [IPC API "public beta" now available for adventurous Python developers](https://groups.google.com/a/kicad.org/g/devlist/c/2jOrNz9hd78)
48. [GitHub - Bouni/kicad-jlcpcb-tools: Plugin to generate BOM + CPL files for JLCPCB, assigning LCSC part numbers directly from the plugin, query the JLCPCB parts database, lookup datasheets and much more. · GitHub](https://github.com/bouni/kicad-jlcpcb-tools)
49. [Post-V10 New Features and Development News - KiCad Official SW Thread - KiCad.info Forums](https://forum.kicad.info/t/post-v10-new-features-and-development-news/66611)
50. [altium MCP Server](https://www.mcp.pizza/mcp-server/TGb7/altium-mcp)
51. [Introducing AI Auto-Layout, powered by Flux Copilot](https://www.flux.ai/p/blog/introducing-ai-auto-layout)
52. [Flux AI - Design PCBs with AI](https://www.flux.ai/)
53. [PCB Software Subscriptions in 2026: Comparing Per-Seat vs. AI-Powered Plans](https://www.quilter.ai/blog/pcb-software-subscriptions-in-2026-comparing-per-seat-vs-ai-powered-plans)
54. [KiCAD MCP Server](https://mcpservers.org/servers/mixelpixx/kicad-mcp-server)
55. [GitHub - TimLondong/kicad-mcp-pro: AI-ready MCP server for KiCad: automate schematic, PCB, ERC/DRC, DFM, BOM and manufacturing review from Claude, Cursor, Copilot and other AI agents. · GitHub](https://github.com/TimLondong/kicad-mcp-pro)
56. [GitHub - alfishe/kicad-mcp-pro: MCP server for KiCad, connecting AI agents to schematic and PCB workflows, ERC/DRC validation, DFM checks, BOM analysis, and manufacturing preparation—with controlled edits and human-gated release workflows.](https://github.com/alfishe/kicad-mcp-pro)
57. [Prepare release v2.5.0 by andrasfuchs · Pull Request #941 · freerouting/freerouting](https://github.com/freerouting/freerouting/pull/941)
58. [GitHub - mixelpixx/KiCAD-MCP-Server: KiCAD MCP is a Model Context Protocol (MCP) implementation that enables Large Language Models (LLMs) like Claude to directly interact with KiCAD for printed circuit board design. · GitHub](https://github.com/mixelpixx/KiCAD-MCP-Server)
59. [BlindVia on X: "KiCAD PCB has native auto-place feature. So, all these "AI PCB" renders of auto placing and routing are using the existing features probably. Pretty basic auto place NGL. Better than nothing I guess." / X](https://x.com/blind_via/status/2104750615083749743)
60. [route: support Freerouting 2.x (stall marker, Java 25, headless) · Issue #3 · bruk-io/pcbkit](https://github.com/bruk-io/pcbkit/issues/3)
61. [GitHub - tscircuit/autorouting: Algorithms and dataset of autorouting problems for developing and benchmarking autorouters · GitHub](https://github.com/tscircuit/autorouting)
62. [tscircuit/tscircuit-autorouter architecture diagram](https://gitdiagram.com/tscircuit/tscircuit-autorouter)
63. [Quilter: AI-Powered PCB Design Tool for Automated PCB Layout](https://www.electronicsforu.com/technology-trends/quilter-ai-powered-pcb-design-tool-for-automated-pcb-layout)
64. [AI PCB Autorouter Comparison: Quilter vs DeepPCB (2026)](https://www.protoflow.ai/compare/ai-pcb-autorouter-comparison)
65. [AI PCB Routing for Engineering Teams](https://deeppcb.ai/)
66. [AI-Powered Auto-Layout - Flux - Documentation](https://docs.flux.ai/tutorials/auto-layout)
67. [Automatic Optimized Parts placement on PCB - Layout - KiCad.info Forums](https://forum.kicad.info/t/automatic-optimized-parts-placement-on-pcb/31041)
68. [GitHub - yaqwsx/jlcparts: Better parametric search for components available for JLC PCB assembly · GitHub](https://github.com/yaqwsx/jlcparts)
69. [lcsc.com/rest API Rate Limit Exceeded in GitHub Action Since 27th of December · Issue #147 · yaqwsx/jlcparts](https://github.com/yaqwsx/jlcparts/issues/147)
70. [Bouni (bouni) · GitHub](https://github.com/bouni)
71. [Bouni/kicad-jlcpcb-tools](https://repos.ecosyste.ms/hosts/GitHub/repositories/bouni/kicad-jlcpcb-tools)
72. [Homebrew Formulae: easyeda2kicad](https://formulae.brew.sh/formula/easyeda2kicad)
73. [piwheels - easyeda2kicad](https://www.piwheels.org/project/easyeda2kicad/)
74. [GitHub - shlomozippel/easyeda2kicad.py: Convert any LCSC components (including EasyEDA) to KiCad library · GitHub](https://github.com/shlomozippel/easyeda2kicad.py)
75. [GitHub - uPesy/easyeda2kicad.py: Convert any LCSC components (including EasyEDA) to KiCad library · GitHub](https://github.com/uPesy/easyeda2kicad.py)
76. [@jlcpcb/mcp - npm](https://www.npmjs.com/package/@jlcpcb/mcp)
77. [Releases · INTI-CMNB/KiBot](https://github.com/INTI-CMNB/KiBot/releases)
78. [GitHub - leoheck/kiri: Kiri is a visual tool designed for reviewing schematics and layouts of KiCad projects that are version-controlled with Git. · GitHub](https://github.com/leoheck/kiri)
79. [Issues · leoheck/kiri](https://github.com/leoheck/kiri/issues)
80. [GitHub - Millspaw-Electronics/kiri: Kiri is a visual tool designed for reviewing schematics and layouts of KiCad projects that are version-controlled with Git. · GitHub](https://github.com/Millspaw-Electronics/kiri)
81. [GitHub - solar-cooker-UHasselt/kicad-ci: Shared KiBot CI for the KiCad board repos: ERC, DRC, job summary and reports · GitHub](https://github.com/solar-cooker-UHasselt/kicad-ci)
82. [Package kicad\_auto · GitHub](https://github.com/INTI-CMNB/kicad_auto/pkgs/container/kicad_auto)
83. [Issues · bennymeg/Fabrication-Toolkit](https://github.com/bennymeg/Fabrication-Toolkit/issues)
84. [kikit · PyPI](https://pypi.org/project/kikit/)
85. [JLCPCB API Platform](https://api.jlcpcb.com/)
86. [GitHub - hatlabs/jlcpcb-cli: Command-line interface to JLCPCB order data · GitHub](https://github.com/hatlabs/jlcpcb-cli)
87. [jlcpcb\_api/README.md at main · i2cjak/jlcpcb\_api](https://github.com/i2cjak/jlcpcb_api/blob/main/README.md)
88. [FreeCAD](https://en.wikipedia.org/wiki/FreeCAD)
89. [Can AI Now Design PCBs That Just Work?](https://hackaday.com/2026/09/05/can-ai-now-design-pcbs-that-just-work/)

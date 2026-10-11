# 0104 — Rev A's board and generated layout pipeline are retired; the hardware works on rev B

Date: 2026-10-11 · Status: Accepted (Giorgio: "we should get rid of rev A, now we're doing everything on rev B", 2026-10-11). Supersedes ADRs 0062 and 0064; amends 0060, 0063, 0066 and 0067. Amended by [0105](0105-firmware-names-rev-b.md): the firmware is renamed too.

## Context

ADR 0067 moved the order to rev B. It left open whether rev A's generated pipeline would be retired: `just hw-layout`, position parity and the layout-input digest. `just hw-check` still checked both boards, and the KiCad schematic, the netlist and the BOM were still named for rev A.

Rev B's board-owned workflow (ADR 0066) replaces it. Giorgio and Claude edit the board live in KiCad (through Konnect or by hand), route the critical nets by hand, and run the pinned, offline Freerouting for the rest. Rev A's pipeline cannot take part in that workflow: its checks fail as soon as a part moves by hand, and a rebuild re-routes everything.

## Decision

- **Deleted:**
  - rev A's board (`hw/tag/tag-rev-a.kicad_pcb`, `.kicad_pro`, `.kicad_prl`);
  - its placement and rules in code (`hw/beacon_hw/tag_layout.py`);
  - the build scripts run by KiCad's Python (`hw/kicad/`);
  - the layout input and its digest;
  - position parity;
  - `just hw-layout`.
- **`just hw-check` checks rev B only:** KiCad DRC with zero errors and zero warnings, netlist parity, and the JLC offsets. The planted-fault tests now plant their faults in copies of rev B's board: a pad on the wrong net, a track thinner than the signal class, a moved footprint for the CPL, an assembled part flipped to the bottom.
- **Kept, for rev B:**
  - the pinned Freerouting 2.4.1: version, SHA-256, the dead local proxy, router settings and passes;
  - the inner planes marked as power layers;
  - the stack-up values and the 50 Ω microstrip calculation behind the 0.36 mm RF feed.

  They now live in `hw/beacon_hw/layout.py`. `just hw-route DSN SES` routes a Specctra DSN exported from rev B's board in KiCad, and the session goes back in through KiCad.
- **Generated outputs are rev B's:** `hw/out/tag-rev-b.net` (for *Import Netlist*), `hw/out/tag-rev-b-bom.csv`, the review sheet's title, and the schematic (ADR 0103).
- **Firmware is unchanged.** `board-rev-a`, `fw_board::tag_rev_a`, `target-tag-rev-a` and the signed image's `tag-rev-a` target name the circuit, which rev B shares (ADR 0066). Renaming them is a frozen-format change for the image header, and it waits until the bootloader work in progress lands.
- **Procedures:** 07 brings up a rev B board. 08 (ordering rev A) was already superseded by 09.

## Consequences

- No board can be regenerated from code any more. A netlist change reaches rev B through *Import Netlist*, then placement and routing in KiCad (ADR 0066).
- The rules and net classes live only in rev B's `.kicad_pro`; spec 21.8 records their values. DRC runs on the `.kicad_pro`, as it always did (ADR 0064), so nothing is lost.
- `ruff.toml` no longer exempts the deleted build scripts (ADR 0060).
- ADRs 0062 and 0064 stay as the record of how rev A was built and checked.

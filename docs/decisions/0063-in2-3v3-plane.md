# 0063 — In2 is the 3V3 plane; locked fan-out, escapes and stubs before routing

Date: 2026-10-06 · Status: Accepted · Amended by [0104](0104-retire-rev-a-layout.md): rev A's build is retired; rev B keeps the planes, and `PLANES` lives in `layout.py`

## Context

ADR 0062 made both inner layers ground planes and left every supply to Freerouting. 3V3 reaches more pads than any net except GND: the module, the SX1262 side, every sensor, the flash and the pull-ups. Freerouting left 3V3 connections unrouted on rev A.

Two other connections failed in every run:
- the charger's paired VBAT pins, which sit between its TS and CE pins with no room for a via;
- the unfitted bias-T inductor's pad on the GNSS RF net, next to the locked feed.

## Decision

- **In2 is a solid 3V3 plane; In1 stays solid ground.** This is the usual 4-layer order: signal, ground, supply, signal. The RF feed's 50 Ω reference is In1, so its width is unchanged.
- **The fan-out is per plane** (`PLANES` in `tag_layout.py`): every GND pad gets a locked via to In1, every 3V3 pad one to In2. One list of placed vias spans both nets, so vias of different nets keep the rule clearance.
- **The charger's exposed pad gets a 2 × 2 array of thermal vias.** Its GND pins tie straight into the pad.
- **Locked escapes and stubs** handle the two connections the router cannot make:
  - `ESCAPES` lays a via and tracks for VBAT beside the charger;
  - `RF_STUBS` joins the bias-T pad to the feed.
- **Freerouting runs up to 80 passes** instead of 40.

## Consequences

- B.Cu routes reference the 3V3 plane rather than ground. At high frequency the decoupling capacitors tie the two together, which is enough for I²C, SPI, QSPI and full-speed USB. Rev B can revisit this if the float test calls for a quieter GNSS.
- GNSS_3V3, VSYS, VBAT and VBUS stay routed traces, because they are switched or local.
- Rev A: 0 DRC errors, 0 parity problems.

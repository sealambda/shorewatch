# 0082 — Internal antennas on U.FL: a flexible LoRa dipole, a BLE flex antenna, a passive GNSS patch

Date: 2026-10-08 · Status: Partly accepted 2026-10-12 by Giorgio: the internal U.FL design and the prototype parts. The final LoRa antenna, its mounting and polarisation stay open until the M8 float test (spec 19)

## Context

Antennas cannot stick out of a plastic, snag-free wearable (spec 23.1), so all three go inside it. Rev B has no LoRa or BLE RF trace, because the RAK4630's IPEX connectors carry those signals. GNSS leaves the board on a U.FL connector (J3). At 868 MHz a monopole needs a ground plane about 86 mm across, and rev B is about 40 mm across.

## Decision

- **LoRa:** a flexible dipole that works without a ground plane, 863–870 MHz, with an MHF1 plug, stuck inside the shell. It sits at least 10 mm from the cell, the board and the wearer's side (*initial guess*). The part is chosen after an M8 comparison of two or three candidates (spec 23.4).
- **BLE:** a small 2.4 GHz flexible antenna with an MHF1 plug, at right angles to the LoRa antenna.
- **GNSS:** a passive 25 × 25 mm L1 ceramic patch on a short cable to J3, facing the sky when worn, behind 1–2 mm of air. An active patch on the unfitted bias-T is the fallback.
- **Every antenna plugs into U.FL / IPEX MHF1**, so any compatible antenna fits, and cables are taped, not glued.

## Consequences

- The LoRa antenna's 60–80 mm length sets the enclosure's long side (spec 23.1, E3).
- **Polarisation conflicts with the patch.**
  - A flat tag on top of a helmet suits the GNSS patch but lays the LoRa antenna horizontal, cross-polarised to the station's vertical whip.
  - An upright tag reverses both.
  - M8 measures both. A horizontal second antenna on a second station modem is a station-side remedy.
- ERP stays within 27 dBm with any flexible antenna of about 2 dBi (hardware fact H8).
- A NanoVNA joins the bench kit to check the LoRa antenna's tuning inside the enclosure and worn (spec 18).

## Prototype picks (2026-10-08)

- **LoRa: Molex 206764-0100**, an 87.4 × 12.4 mm strip running the length of the roof. The Taoglas FXP280 (75.4 × 45.4 mm) would leave no room for the GNSS patch, and stays the M8 alternative.
  - Molex asks for 20 mm from a parallel ground plane; the model gives 18 mm to the board and 15 mm to the cell. M8 measures it.
- **BLE: Molex 206994-0100.**
- **GNSS: Quectel YFGA018E3BM**, an 18 mm patch of 7.7 g. The 25 mm Taoglas CGGBP254 on its 35 mm plate does not fit, and its 15 g on the sky side works against floating lid-up (spec 23.4, 23.12).


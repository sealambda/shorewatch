# 0053 — Field-update bootloader and a fixed storage region

Date: 2026-10-05 · Status: Proposed. Needed for the units Giorgio expects riders to buy or schools to rent (2026-10-05); Giorgio to confirm.

## Context

Firmware is flashed over SWD, which overwrites the factory UF2 bootloader (ADR 0030). That works for lab units. A tag owned by a rider or rented by a school (ADR 0051) is sealed and far from the lab. Every later feature would then mean opening the box and attaching a debug probe.

Today the tag image takes about 137 KiB of the 992 KiB application area (release build, 2026-10-05).

## Decision

These invariants keep any layout chosen later from stranding a unit in the field:

- **Bootloader on every unit that leaves the lab.** This covers tags and modems. The bootloader:
  - installs only images signed by the manufacturer;
  - keeps the previous image;
  - rolls back an image that does not confirm itself, detected by the watchdog.

  The candidate is `embassy-boot-nrf`. It fits the Embassy stack, takes its partitions from the linker script and uses the watchdog to detect a failed image.
- **Update path.** Updates arrive over USB first: the dock (ADR 0054) for tags, the station's USB link for its modem. BLE comes later (ADR 0052). Updates never go over LoRa, because one image would take minutes of airtime per tag on the safety channel.
- **Fixed storage region.** The region 0xF8000–0x100000 (ADR 0033) never moves. An update therefore never loses the ID, key, config or `seq_reserved`.
- **Slot sizing.** Application slots are sized for today's image plus a BLE stack and headroom. Session logs live on external flash (ADR 0054), not in internal flash.
- **Lab units.** Bench and pilot units owned by the lab may stay SWD-only.

The exact bootloader size and slot addresses are set by the ADR that implements this, once the BLE stack is chosen. A SoftDevice binary occupies fixed low addresses; a linked controller does not.

## Consequences

- `memory.x` stays as it is in v0. When the bootloader lands, the application origin moves, but the storage region does not.
- The manufacturer holds the image-signing key, alongside the global ID registry (ADR 0051).
- Spec 20.8 lists this as a step before any unit leaves the lab.

# 0121 — Rev B runs as a modem too: a fourth image target, a rev B bootloader that takes both roles, and the key wiped on conversion

Date: 2026-10-12 · Status: Proposed · Amends [0102](0102-bootloader-implementation.md) (one target per bootloader) and spec 10.7

## Context

Rev B shares the radio of the RAK4631 that serves as the station modem today: the RAK4630 module, with an nRF52840 and an SX1262. Spec 21.1 already says the board "can also run as a modem", powered from USB with no cell fitted. A finished tag is the same board in its sealed shell, and its sealed USB-C carries data (ADR 0080). So any tag could become a modem by a USB update. That gives two uses:

- **A field spare.** If the station's modem dies, one of the school's tags takes over.
- **The RIB receiver** (section 15): "the same modem hardware" on the console, which a tag already is.

Three things stand in the way today:

- **The image targets name the board and the role together.** Target 1 is the tag on the reference kit, 2 the tag on rev B, and 3 the modem on the reference kit. Each bootloader is built for one target and refuses every other one (spec 10.7, check 4). A tag's bootloader would refuse a modem image.
- **A tag keeps the community key** in its storage region, which survives updates (10.6). Spec 3 and 6.4 say modems never hold the key.
- **The bootloader and the image format freeze** once units leave the lab (10.7). Changing which targets a bootloader takes is cheap now and costly then.

## Decision

- **A new target, 4: the modem on rev B** (`modem-rev-b`). Codes 1–3 keep their meaning, so every committed vector in `fwimage-v1.json` stays valid. A vector for target 4 comes with the code.
- **The rev B bootloader accepts two targets, 2 and 4**, the tag and the modem on the same board. Check 4 becomes "the target is one this bootloader accepts". The reference-kit bootloaders keep one target each: the kit is a lab tool, and its tag build sets UICR bits that only the tag needs.
- **One version line for both roles.**
  - Both firmwares already take their version from `fw_board::FW_VERSION`. Check 5, "not lower than the installed image", therefore still holds across a role switch, and no role switch can be used to downgrade.
  - The price: tag and modem images are released together, with the same version, so a switch always finds an image of the other role at the installed version.
- **Conversion wipes the key.** `fw-modem` on rev B checks the storage region at its first boot:
  - It erases the config record (item 1: ID, key, profile and zones) and the retained state (item 3), and logs it.
  - It keeps `seq_reserved` (item 2). A board returned to the tag role is provisioned again with its ID and key from the registry, and its sequence continues, so no seq is reused under that key (6.5).
  - It is automatic, so a forgotten console step cannot leave a key in a modem.
- **Entering DFU mode on a rev B modem** uses what every rev B board has:
  - the application's DFU detach, which `fw-modem` already exposes;
  - an ACTIVE region without a valid image;
  - the SOS-hold gesture while plugging in, where the button is wired.

  The reference-kit modem's double tap on reset is not needed on rev B.
- **Hardware in the modem role:**
  - **No cell.** The BQ24073 power path runs the board from USB alone. A cell as a UPS keeps the modem alive while the host is down, which is useless. And it holds a pouch cell at 100% charge in a warm, sealed box, which ages it fast. Ride-through belongs on the host's supply.
  - **A rev B board built as a modem** takes a pigtail from the module's IPEX to a bulkhead and an outdoor antenna, with a lightning arrestor on a mast.
  - **A converted tag** keeps its internal antenna. It belongs upright and high, at the mast top on a USB extension, not on a desk. At 1 m instead of the scenario's 12 m it loses about 20 dB over water (two-ray), most of its range.

## Alternatives

- **The target names the board, and a role byte goes in the image info's reserved bytes.** It is cleaner in the abstract, but it changes what code 3 means and every modem vector, for no reader's benefit. Rejected.
- **One firmware with both roles, switching when docked to a host.** It would put modem code inside the tag's safety firmware, and make "is this a tag or a modem" a runtime state. Rejected: separate images, separate tests.
- **Both roles in the reference-kit bootloaders too.** No use for it: the kit is not a field spare. Rejected.
- **The rev B board as the only modem, retiring the reference kit.** That depends on rev B passing bring-up (procedure 07). This ADR enables it without deciding it.

## Consequences

- Spec 3 (modem hardware), 10.2, 10.6, 10.7, 15, 17 (M6) and 19.
- Code, when built: `Target::ModemRevB`, a list of accepted targets in `fw-boot` (`Expect` takes a set), a `board-rev-b` build of `fw-modem` that switches on the 3V3 rail and keeps the GNSS and sensors off, the first-boot wipe, `just fw-sign modem-rev-b`, and a vector.
- The rev B bootloader must be built this way before any rev B unit leaves the lab. Afterwards it can never be updated in the field (10.7).

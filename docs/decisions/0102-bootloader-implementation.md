# 0102 — Bootloader: embassy-boot, USB DFU, a signed image with its target and version, and SWD owned by the bootloader

Date: 2026-10-11 · Status: Accepted 2026-10-12 by Giorgio · Amended by [0105](0105-firmware-names-rev-b.md): target `tag-rev-b` (code 2, unchanged) · Amendment proposed by [0121](0121-rev-b-as-a-modem.md): target 4 (`modem-rev-b`), and the rev B bootloader accepts targets 2 and 4 · Fix 2026-10-18: the boot-time VBUS check waits up to `BootParams::vbus_settle` (spec 10.7 step 7); without it an erased board went to System OFF while plugged in

## Context

ADR 0053 set the invariants for a field-update bootloader but left the implementation, the layout and the image format to a later ADR. Its amendment lists the gaps a plain embassy-boot setup leaves. The firmwares also took `embassy_nrf::config::Config::default()`, which means `Debug::Allowed`: on build code F or later silicon, every boot wrote UICR.APPROTECT = HwDisabled and unlocked SWD.

Measured on 2026-10-11 (`opt-level = "z"`, fat LTO, defmt):
- a prototype with embassy-boot, the nRF USB driver, embassy-usb's DFU class, SHA-512 and ed25519-dalek 3 took 55 KiB, of which ed25519-dalek is 13 KiB;
- the finished bootloader takes 66 KiB (`.text` 60.5 KiB, `.rodata` 6 KiB).

## Decision

**Stack.**
- **Crates.** embassy-boot 0.7 for the swap state machine (power-fail safe, with trial and revert). embassy-usb 0.6's DFU class: DFU mode in the bootloader, the runtime interface in the firmwares. ed25519-dalek 3 and sha2 0.11 for the signature, the RustCrypto generation the core already uses.
- **Not used.** embassy-boot-nrf adds only `WatchdogFlash` and a three-line jump, and its `prepare` panics on a flash error. embassy-usb-dfu marks the swap without our checks. Neither is a dependency.
- **embassy-boot's own `ed25519-*` features stay off.** They check in the application, and they remove `mark_updated`.
- **Our own code: the image check.** It lives in `beacon_core::fwimage`, is fuzzable and has test vectors, and the bootloader and the signer share it.

**Who writes what.**
- Only the bootloader receives images (USB DFU), checks them and marks a swap.
- Before jumping to the application, the bootloader blocks writes to BOOT, STATE and ACTIVE with the nRF52840 ACL until the next reset.
- The application writes only CONFIRM (its confirmation), STORAGE and, later, DFU.
- So an application that is taken over cannot install an unsigned image. Without the ACL, embassy-boot's design would allow it, because its bootloader swaps whatever STATE marks.

**Layout** (spec 10.7). It assumes a BLE controller linked into the application (`nrf-sdc` with TrouBLE), not the S140 SoftDevice, which would need the MBR and the SoftDevice at fixed low addresses (ADR 0052).

| Region | Size | Why |
| --- | --- | --- |
| BOOT | 84 KiB | 66 KiB measured, plus 18 KiB of room |
| STATE | 4 KiB | embassy-boot needs about 4 progress words per ACTIVE page |
| ACTIVE | 448 KiB | Today's tag is 137 KiB. BLE adds roughly 150–200 KiB |
| DFU | ACTIVE + 1 page | embassy-boot's swap scratch page |
| CONFIRM | 4 KiB | |
| STORAGE | 32 KiB | Unchanged (ADR 0033) |

BOOT, STATE and ACTIVE are contiguous, so one ACL region protects them. Each `build.rs` generates `memory.x` from `beacon_core::fwimage::layout`, so the bootloader, both firmwares and the signer cannot disagree.

**Image** (spec 10.7).
- **Image info.** 16 bytes at image offset 0x100: magic, format, target, version. It is placed by the generated `memory.x`, right after the vector table, and `_stext` moves past it.
- **Trailer.** A 12-byte header followed by an Ed25519 signature over SHA-512(image ‖ header). This is embassy-boot's scheme (signature right after the signed bytes, over their SHA-512 digest), so embassy's bootloader-side `verify_update`, unreleased in October 2026, can be adopted for a BLE path without a new format.
- **Rules.** The bootloader refuses a wrong target and a version below the installed one. The signer reads the target and version from the image, not from flags.

**Confirmation without writing STATE.**
- A trial writes the token `RBOK` ‖ version to CONFIRM, and the bootloader marks STATE booted at the next boot.
- The token, unlike a GPREGRET flag, survives a power cut, so a modem unplugged after a good update does not roll back.
- The rule: healthy (the loop iterates and the radio initialised), plus a configured USB host if the trial booted on the dock. On a later reset an unconfirmed trial reverts, which copies every ACTIVE page: seconds without radio. The confirmation therefore needs no host when the trial booted undocked.

**Getting into DFU mode without the application.** Every trigger is a frozen ABI, so there are few of them:
- the tag: hold SOS while plugging in USB (a power-on or a VBUS wake), never on a button wake (ADR 0057);
- the modem: press RESET twice, marked in bootloader-only RAM;
- any board: no valid image in ACTIVE, with VBUS present.

The firmwares request DFU mode through GPREGRET (0xB7) from their DFU runtime interface. GPREGRET survives a soft reset (nRF52840 PS, retained registers). The bootloader→application hand-off codes (0xB5 trial, 0xB6 rolled back) cross a jump, not a reset.

**The bootloader touches as little hardware as possible.**
- **Normal path.** It does not call `embassy_nrf::init`, which always rewrites LFCLKSRC, restarts LFCLK and writes UICR. It touches the watchdog, NVMC, one GPIO, POWER, ACL and UICR.APPROTECT, then jumps with no clock started and no interrupt enabled. Each firmware's `init` therefore runs as it did without a bootloader.
- **DFU mode.** It starts HFXO for USB and always ends in a reset, never a jump.

**UICR belongs to the bootloader.** It writes REGOUT0, PSELRESET and (tag on the reference kit) NFCPINS with the values the firmwares' `init` uses, then resets once. On a blank chip, `init` would otherwise write them during the first trial and reset it before it confirms, and the reset would roll the image back. A factory install over USB would then fail on its first download. Each firmware's `init` now always finds them set (`Noop`).

**SWD belongs to the bootloader.**
- **Dev build.** SWD stays open: UICR.APPROTECT = HwDisabled, plus the software unlock on every boot, which build code F or later needs.
- **`debug-lock` build.** It writes UICR.APPROTECT = Enabled.
- **Firmwares.** They use `Debug::NotConfigured`, so one signed image runs under either bootloader.
- **Keys.** A `debug-lock` build refuses the committed dev key.
- **Older silicon.** Pre-F silicon has a published voltage-glitch bypass of APPROTECT, so procedure 11 reads the build code.

**One watchdog configuration.**
- Defined in `fw_board::rak4631::WDT_*`: 5 s, paused on debug halt, running in sleep, one reload register.
- `Watchdog::try_new` refuses a running watchdog with any other configuration. A mismatch would leave a firmware unable to feed it: reset, revert, forever.
- The tag now takes its handle right after `init` and feeds it through bring-up, because the bootloader's watchdog is already running.

## Consequences

- **SWD flow.** Procedure 01 changes: the bootloader is flashed first. `cargo run` then flashes a firmware at the ACTIVE origin as before. An image flashed over SWD is not checked.
- **Swap time.** A swap or revert copies all 112 ACTIVE pages, each with two erases and two writes. The page-erase maximum is 85 ms (nRF52840 PS, NVMC), so up to about 30 s. Procedure 11 measures it, and Giorgio decides whether 448 KiB is worth it (section 19).
- **Updates.** `just fw-update` signs an image (dev key by default) and sends it with dfu-util. dfu-util is now in `flake.nix`.
- **Open for Giorgio** (section 19):
  - custody of the production key and a rotation key;
  - owner-signed images (already deferred);
  - the layout trade-off;
  - the choice of BLE stack, which this layout presumes.
- **Unverified facts.** These are steps in procedure 11, not assumptions:
  - whether GPREGRET survives a watchdog or pin reset (the design relies only on soft reset and jump);
  - whether RAM survives a pin reset (the modem's double press);
  - what a blocked write does under the ACL;
  - the swap time.

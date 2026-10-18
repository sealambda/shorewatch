# 11 — Bootloader and field updates [HW]

This procedure checks `fw-boot` and the update path on real boards (spec 10.7, ADR 0102). It also measures the swap time and confirms the hardware facts the design depends on.

Nothing here counts as passed until Giorgio has run it and the pasted output has been reviewed.

## You need

- **Boards.** One RAK4631 reference kit set up as a tag (procedure 01), with a LiPo on the RAK19007. Ideally a second one as a modem.
- **A provisioned tag** (procedure 02), so you can see that an update keeps its ID, key and `seq_reserved`.
- **The SWD probe** from procedure 01.
- **The repo shell.** `nix develop`, or `direnv allow` once. It provides `probe-rs`, `dfu-util` and `dfu-suffix`.
- **Board names.** Below, `<tag>` and `<modem>` are the boards' USB serial ports: `/dev/tty.usbmodem*` on macOS, `/dev/ttyACM*` on Linux.
- **Two RTT views:**
  - bootloader logs: `cd rust/fw-boot && cargo run --release --no-default-features --features target-tag-wisblock` (or `target-modem`). This re-flashes only the bootloader, then shows its log;
  - application logs: `probe-rs attach --chip nRF52840_xxAA rust/fw-tag/target/thumbv7em-none-eabihf/release/fw-tag` (or the `fw-modem` ELF).

## Steps

### 1. Silicon revision

```sh
probe-rs read --chip nRF52840_xxAA b32 0x10000104 1
```

FICR.INFO.VARIANT is four ASCII characters stored least significant byte first. The second byte from the right is the build code: for example `0x41414630` is "AAF0", build code `F`.

On build code F or later, a locked bootloader really keeps a lost tag's key. Earlier silicon has a published voltage-glitch bypass (ADR 0102).

### 2. Bootloader, then the application over SWD

```sh
probe-rs erase --chip nRF52840_xxAA --allow-erase-all
just fw-flash-boot tag-wisblock
just fw-flash-tag
```

**Expected.**
- **One extra reset on the first boot.** The bootloader writes UICR (REGOUT0, PSELRESET, NFCPINS and, on build F, APPROTECT), logs `UICR written: reset` and resets once. The tag's own `init` then finds UICR already set and does not reset.
- **The bootloader log** (bootloader RTT view): `fw-boot tag-wisblock build F reason …`, and no `swap` or `trial` lines.
- **The application log:** `fw-tag 100 …` and `start reason … boot Handoff { trial: false, rolled_back: false }`.
- **probe-rs** can still attach after a reset (the dev bootloader keeps SWD open).

Provision the tag (procedure 02) if this erased it. Then record `show` from its console (`just provision show --port <tag>`): `id`, the key check value and `seq_reserved`.

### 3. A normal update of the tag over USB

Keep the tag on USB, with nothing holding its console port open, then run:

```sh
just fw-update tag
```

**Expected.**
- **dfu-util** finds the runtime interface, detaches, finds `beacon tag bootloader` and downloads. It ends with `Done` or `Transitioning to dfuMANIFEST state`. A message that it could not detach or reset after the download is harmless, because the device resets itself.
- **The application log** shows `boot Handoff { trial: true, … }`, `image on trial (docked true)` and, within a few seconds, `image confirmed`.
- **The console `show`** gives the same ID, key check value and `seq_reserved` as in step 2.

**Swap time.** Time it with a stopwatch, from dfu-util's last line to the tag's console coming back. Do this twice.

### 4. Into DFU mode and back without a download

```sh
dfu-util -l
dfu-util -d 1209:0001 -e
dfu-util -l
```

**Expected.**
- The first list shows the runtime interface of `beacon rider tag`.
- After the detach, `beacon tag bootloader` appears with serial `tag-wisblock`.

Request DFU mode with dfu-util as above, not over SWD. On the bench, writing 0xB7 to GPREGRET and then running `probe-rs reset` booted the application: the request was lost. The same write followed by `probe-rs run` did enter DFU mode.

Then leave it, and check that:
- **after 120 s idle** the tag returns to its application (`dfu-util -l` shows the runtime interface again);
- **after unplugging USB** during DFU mode, the tag on battery boots its application at once (application RTT view).

### 5. Images the bootloader must refuse

For each case below, check what dfu-util reports, then check that the tag still runs its previous image after the 120 s timeout (or after you unplug it).

**Untrusted key:**
```sh
cargo run -q --manifest-path rust/Cargo.toml -p beacon-tools --bin beacon-fwsign -- keygen --out /tmp/other
just fw-update tag "" /tmp/other.seed
```
Expected: dfu-util reports status `errFILE`, and the bootloader log shows `image refused: signature`.

**Wrong target** (a modem image sent to the tag):
```sh
just fw-sign modem
cp rust/target/fw/modem.signed.bin /tmp/modem.dfu && dfu-suffix -v 1209 -p 0001 -a /tmp/modem.dfu
dfu-util -d 1209:0001 -a 0 -D /tmp/modem.dfu
```
Expected: `errTARGET`, and `image refused: target`.

**Downgrade:** on the modem board (step 9 first, or a second kit):
```sh
just fw-update modem boot-test-old
```
Expected: `errFILE`, and `image refused: downgrade`.

### 6. A trial that never confirms is rolled back (modem)

Bootloader on the modem, then the normal modem image:

```sh
just fw-flash-boot modem && just fw-flash-modem
just fw-update modem boot-test-no-confirm
```

**Expected.**
- **The application log** shows `boot-test-no-confirm: this trial never confirms`, and `dfu-util -d 1209:0001 -e` is refused (`DFU detach refused: this image is on trial`).
- **After one RESET press:**
  - the bootloader log shows `trial did not confirm: rolled back`;
  - the application shows `rolled_back: true` and `the last update did not confirm and was rolled back`;
  - the station or `modem_bench.py` sees HELLO again.
- **Revert time.** Time it from the RESET press to the modem's port coming back.

Restore the normal image with `just fw-update modem`.

### 7. A trial that hangs is rolled back by the watchdog (modem)

```sh
just fw-update modem boot-test-hang
```

**Expected.** The log shows `boot-test-hang: hanging`. About 5 s later the watchdog resets the modem, the bootloader rolls back, and the previous image runs with `rolled_back: true`.

### 8. Power loss in the middle of a swap (tag)

1. Run `just fw-update tag`.
2. About 3 s after dfu-util finishes, disconnect power: unplug USB **and** the battery.
3. Reconnect power.

**Expected.**
- The bootloader resumes the swap. Its log may show `fw-boot …` twice.
- The tag ends up confirmed on the new image.
- `show` still gives the same ID, key check value and `seq_reserved`.

Repeat the power cut during the revert of step 6 (cut 3 s after the RESET press). The modem must come back on its previous image.

### 9. DFU mode without the application

- **Tag.** Put it in soft off (rev A: `off` on the console). On the reference kit, unplug USB and the battery instead. Hold SOS, plug USB in, and keep holding for 5 s. `dfu-util -l` must show `beacon tag bootloader`. Also check that a short press while plugging in boots the application normally.
- **Modem.** Press RESET twice within half a second. `dfu-util -l` must show `beacon modem bootloader`. This also checks that RAM keeps the bootloader's marker through a pin reset. A single press must boot the application, about 0.5 s later than before.
- **Factory flow.** Run `probe-rs erase --chip nRF52840_xxAA --allow-erase-all`, then `just fw-flash-boot modem` and nothing else. With USB plugged in, the modem must come up as `beacon modem bootloader` (no valid image). `just fw-update modem` must then install the application **on the first download**: its log shows `image on trial` then `image confirmed`, with no reset in between. The bootloader already wrote UICR before the download (`UICR written: reset`). dfu-util connects to the bootloader directly, with no detach.

### 10. Soft off with the bootloader's watchdog running (rev A)

The bootloader now starts the watchdog on every boot, so soft off (ADR 0057) enters System OFF with it running. The design relies on System OFF stopping the watchdog ([NRF-PS] WDT); this step checks it.

1. Disconnect the probe: with a debugger attached, System OFF is only emulated, and the watchdog resets the park loop every 5 s.
2. Send `off` on the console and unplug USB.
3. **Expected:** the tag stays off for at least 30 s, with no wake and no beep. If procedure 06 is set up, the current stays at its soft-off level.

### 11. The ACL blocks the application from its own flash (modem)

```sh
just fw-update modem boot-test-acl
```

**Paste the log line `boot-test-acl: erase returned …`.** Either outcome is a finding to record:
- an error, or a fault followed by a reset;
- `Ok(())`, which would mean the erase was **not** blocked.

Then press RESET. The same image must start again, which shows ACTIVE was not erased. Restore the normal image with `just fw-update modem`.

### 12. The station still opens the modem port

The modem is now a composite USB device: the CDC port plus the DFU runtime interface. Run procedure 03's bench link, or `uv run docs/procedures/tools/modem_bench.py --help`, against the updated modem. It must open the port and see HELLO.

### 13. Locked bootloader (optional; ends with a full erase)

```sh
cargo run -q --manifest-path rust/Cargo.toml -p beacon-tools --bin beacon-fwsign -- keygen --out /tmp/lab
cd rust/fw-boot && BEACON_FW_KEYS=/tmp/lab.pub cargo build --release --no-default-features --features target-tag-wisblock,debug-lock && cd ../..
probe-rs download --chip nRF52840_xxAA rust/fw-boot/target/thumbv7em-none-eabihf/release/fw-boot && probe-rs reset --chip nRF52840_xxAA
```

**Expected.**
1. After one more power cycle, `probe-rs info --chip nRF52840_xxAA` can no longer read the core.
2. `just fw-update tag "" /tmp/lab.seed` installs the image.
3. `just fw-update tag` (the dev key) is refused with `errFILE`.

To recover the board, run `probe-rs erase --chip nRF52840_xxAA --allow-erase-all`, then step 2.

## Paste back

- Step 1: the VARIANT word.
- Step 2: the first 20 RTT lines of the bootloader and of the application.
- Steps 3 and 6: the swap time and the revert time (two runs each), and `show` before and after the update.
- Each step's dfu-util output and the matching bootloader or application log lines. Note anything that differed from "Expected".
- Step 10: whether the tag stayed off.
- Step 11: the `boot-test-acl` line.
- Step 13, if run: the `probe-rs info` error.

# 17 — Adding a tag board

How to make `fw-tag` run on a new PCB: a board of ours, or a bought nRF52840 + SX1262 board. Spec 10.9 and ADR 0144 say why the firmware is built this way.

**Not a new board:** the same PCB with other parts fitted. One image serves every variant of a board, and the firmware finds what is fitted at boot. See the last section.

**Not supported:** another microcontroller. Every board carries an nRF52840 (ADR 0144).

## Ask Giorgio first

- The board's name: it becomes a cargo feature, a module, an image target and a `just` recipe.
- Whether units of it leave the lab, and under whose conformity assessment (spec 22). Our firmware on a bought board is outside that board's own CE assessment.
- For a bought board: whether its SWD pads can be reached. `fw-boot` is flashed once over SWD and replaces the factory bootloader ([11](11-bootloader-and-field-updates.md)); without SWD there are no signed updates.

## Steps

1. **Collect the facts, with their sources** (spec 1): pins, polarities, I2C addresses, rail and reset timings, the battery input and its scale, the buzzer frequency.
   - A board of ours: it is designed in `hw/beacon_hw`, and `just hw-pins` generates its pin map and its pin macro into `rust/fw-board/src/`, as `tag_rev_b.rs` for rev B. The generator writes one board today (`export.PINMAP_RS`); a second board extends it first.
   - A bought board: a hand-written `rust/fw-board/src/<board>.rs` like `rak4631.rs`, each constant citing the vendor's documentation or an open-source board definition. Meshtastic's variants are GPL: take pin facts from them, never code (spec 25.4).
   - Anything that needs the bench to confirm goes into [00](00-hardware-facts.md).
2. **Spec first.** Describe the board in spec 21 (10.4 for a kit) and add its image target to the list in spec 10.7. Write an ADR only if a choice had a real alternative.
3. **Image target.** Add the value to `Target` in `rust/core/src/fwimage.rs` (`from_u8` and `name` too), with the next number of spec 10.7's list. The number is signed into every image, so it never changes afterwards.
4. **Bootloader.** In `rust/fw-boot`: a `target-<board>` feature, its `TARGET` in `main.rs`, and the pin of the gesture that enters DFU mode without the application (`recovery::requested`). Add the target to the loop in `just fw-boot-build`.
5. **Board module.** Copy `rust/fw-tag/src/board/rev_b.rs` (a board with its own rails and soft off) or `wisblock.rs` (a kit), then:
   - add the `board-<name>` feature to `rust/fw-tag/Cargo.toml`, with any `embassy-nrf` feature its pins need (P0.09 and P0.10 are NFC pins: `nfc-pins-as-gpio`);
   - add the module's two lines and the feature's name in the two `compile_error!` conditions of `board.rs`. No other file names a board feature, and `just fw-build` fails if one does;
   - fill in `init` until it compiles: `Board` lists every peripheral the tasks need, and the module's constants every fact.
6. **Check what the compiler cannot.** Read the new module against this list:
   - **Power order.** Nothing drives a pin of a part that is not powered yet (spec 21.7). The GNSS supply starts off.
   - **Watchdog.** `init` takes it first and feeds it after any wait: the bootloader started it with a 5 s timeout.
   - **Levels.** `LED_ACTIVE_LOW` and the LED's first level agree (off). The button is active low. The impact interrupt is active high.
   - **Interrupts.** `Irqs` binds one for every peripheral the board's tasks build.
   - **Soft off,** if the board has it: every pin is disconnected, every EasyDMA peripheral in use is stopped, and the wake pin has its pull and SENSE (`board/rev_b/power.rs`).
   - **Its own parts.** A task that only this board has is spawned in `init`.
   - **Not on a RAK4630?** Three things in the firmware are RAK4630 facts and move into the board module: the clock sources and REG0 voltage in `main.rs`'s `Config`, the SX1262 wiring in `rak4630_radio!`, and the TCXO voltage and DC-DC setting in `fw_board::radio::sx1262_config`.
7. **Recipes.** In `justfile`: the feature in the two loops of `fw-build`, a case in `fw-sign`, and a `fw-flash-tag-<board>` recipe.
8. **Build:** `just fw-build`.
9. **Bench [HW].** Write a bring-up procedure modelled on [07](07-rev-b-bring-up.md): rails measured before any firmware runs, the bootloader ([11](11-bootloader-and-field-updates.md)), the expected boot log with its `gnss receiver` line, then [02](02-provisioning.md) to [06](06-current-measurement.md) on the new board. Add it to the [index](README.md) and to spec 17. Only a person at the bench marks it passed.

## Another part on the same board

Nothing is built or flashed differently: the image finds the part (spec 10.9, ADR 0119).

- **A GNSS receiver** must power up at 9600 baud on the same pins (`fw_board::gnss::BAUD`). Add a `Receiver` implementation with host tests, a decoder in `gnss::Fitted`, and its place in the order `sensors::configure` asks the receivers. A receiver that acknowledges nothing can only be asked last, and only one such receiver can be told apart (ADR 0038).
- **Any other part** is identified by the boot self-test, by its ID register (ADR 0119, proposed). A part that cannot be identified cannot be a variant: it needs its own board.

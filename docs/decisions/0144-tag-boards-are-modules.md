# 0144 — A tag board is one module of `fw-tag`; no HAL of our own

Date: 2026-12-16 · Status: Accepted (Giorgio, 2026-12-16: "go ahead with step 1, 2 and 3") · Spec 10.9, 21.7

## Context

`fw-tag` runs on the reference kit and on rev B, and a third board close to rev B may follow, perhaps with LTE. Giorgio asked whether the firmware needs a HAL to be rebuilt easily for another board or BOM.

- The board was chosen by cargo features tested all over the crate: about 45 `cfg` sites, 21 of them in `main.rs`.
- Rev B's pins existed twice: generated from the netlist into `fw_board::tag_rev_b`, and typed again by hand in `main.rs` (`p.P0_20`). Nothing compared the two.
- Every board so far carries the same microcontroller, the nRF52840 in a RAK4630 module.

## Decision

Two tags can differ in three ways. Each gets its own mechanism (spec 10.9).

- **The PCB is a module.** `fw-tag/src/board/<name>.rs`, selected by a `board-*` feature that only `board.rs` names.
  - Its `init` takes every peripheral, powers the board up and returns a `Board` of built `embassy-nrf` drivers. `main.rs` and the tasks have no board `cfg`.
  - `embassy-nrf` already erases pin types (`Output<'static>`), so `Board` needs no trait and no generic.
  - A part a board lacks is an `Option` in `Board` or a `false` among the module's facts. A new board that forgets a field does not compile.
- **A board we design names its pins by net.** `just hw-pins` generates a `tag_rev_b_pin!` macro beside the pin map, and `board/rev_b.rs` holds no pin number.
- **A BOM variant is found at boot,** as ADR 0119 decided, and never gets its own image: the bootloader's target (spec 10.7) names the board, not what is fitted on it. The GNSS receiver is the first such part (ADR 0038).
- **No HAL of our own.** `embassy-nrf` with `embedded-hal` is the HAL, and `beacon-core` already builds for any target (spec 9). Trait-generic drivers come with a second microcontroller, not before.
- **LTE, if it comes, is a modem on a UART of the same RAK4630:** one more `Option` in `Board` and one task. What it would carry is a spec question first (spec 20.1).

## Alternatives

- **Our own HAL traits, with generic tasks.** Embassy tasks cannot be generic, so each board would still need concrete aliases, and the parts that do not port (USB, the bootloader, soft off, RESETREAS, UICR) are not behind any trait. It pays only with a second microcontroller.
- **Ariel OS,** which is built on Embassy and generates a board crate from a YAML board description. It brings its own build system and runtime: a rewrite around the bootloader and the frozen flash layout, not a port. The idea is kept: `just hw-pins` generates the pins.
- **`assign-resources`,** a macro that splits `Peripherals` per board. It saves about 30 lines and adds a dependency.
- **A board as a table of pins,** with all construction left in `main.rs`. The boards differ in sequences (rev B's rail and GNSS gate, the battery input), not only in pins, so the table would grow a flag per quirk.
- **One bootloader target per BOM variant.** More images, and an image for the wrong variant is one more thing to flash by mistake.

## Consequences

- A new board is one file to copy, a `Target` value, a `fw-boot` target and the `just` recipes: procedure 17 is the checklist.
- `just fw-build` fails if a board feature is named outside `board.rs`.
- The kit's pins are still typed by hand in `board/wisblock.rs`, with their sources in `fw_board::rak4631`.
- `fw-modem` and `fw-boot` keep their own board code.
- Flash, release builds before and after: the kit image grows by 360 B and rev B's by 1,240 B (0.2 % and 0.8 %). `Board` is moved out of `init`, and the pins of rev B's flash and of the GNSS UART are no longer compile-time constants.

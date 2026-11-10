//! RAK4631 board facts and hardware-independent firmware logic.
//!
//! Everything here is pure and builds for both the host and
//! `thumbv7em-none-eabihf`, so it is unit-tested with a plain `cargo test`
//! (spec 10, "testable without hardware"). The `fw-tag` and `fw-modem`
//! binaries own the peripherals and call into this crate.
#![cfg_attr(not(test), no_std)]
#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_possible_wrap
    )
)]

pub mod battery;
#[cfg(feature = "boot")]
pub mod boot;
pub mod button;
pub mod buzzer;
pub mod config;
pub mod console;
pub mod gnss;
pub mod led;
pub mod lis3dh;
pub mod lsm6dsv;
pub mod modem;
#[cfg(feature = "lora")]
pub mod radio;
pub mod rak4631;
pub mod rev_b;
pub mod rng;
pub mod snoop_spi;
pub mod tag_rev_b;
pub mod text;

/// Firmware version reported in HELLO and STATUS: 0x00MMmmpp.
pub const FW_VERSION: u32 = 0x0000_0100;

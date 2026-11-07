//! Shared logic for the wind-sports rescue beacon (spec section 9).
//!
//! `no_std`, allocation-free and deterministic: clock, randomness and I/O
//! arrive through arguments and traits, never globals. The same crate runs in
//! the tag firmware, the modem firmware, the simulator, the station NIF and
//! (later) the RIB phone app.
//!
//! The package is called `beacon-core` because a crate named `core` would
//! shadow Rust's own `core` (ADR 0001).
#![no_std]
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

#[cfg(feature = "std")]
extern crate std;

pub mod airtime;
pub mod areas;
pub mod buf;
pub mod crypto;
pub mod duty;
pub mod error;
pub mod frame;
pub mod fwimage;
pub mod geo;
pub mod modem_proto;
pub mod nmea;
pub mod params;
pub mod relay;
pub mod replay;
pub mod sched;
pub mod state;
pub mod tag;
pub mod time;
pub mod ubx;

pub use error::CoreError;
pub use time::{Duration, Instant};

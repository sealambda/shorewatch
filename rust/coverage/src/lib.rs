//! Terrain-aware median path loss for the coverage pipeline, the station and
//! the planner (spec 12.2, ADR 0134). Arrays in, arrays out: no file or network I/O.
//! The reference is `analysis/radio_coverage/p526.py` and `model.py`.

pub mod grid;
pub mod p526;
#[cfg(feature = "python")]
mod python;

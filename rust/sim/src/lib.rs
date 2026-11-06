//! Simulator and digital twin for the rescue beacon (spec section 11).
//!
//! Every virtual tag runs the real `beacon_core::tag::TagApp` against a
//! modelled radio channel. Batch mode measures delivery, detection and SEEN
//! round trips over many seeded runs; the twin exposes virtual modems on
//! pseudo-terminals so the real station software connects as to hardware.

pub mod air;
pub mod batch;
pub mod channel;
pub mod geo;
pub mod metrics;
pub mod modem;
pub mod pty;
pub mod raster;
pub mod regress;
pub mod replay;
pub mod rib;
pub mod rider;
pub mod rng;
pub mod scenario;
pub mod station;
pub mod sweep;
pub mod terrain;
pub mod twin;
pub mod world;

//! The MAX-M10S UART: a UBX byte stream, and NAV-PVT payloads directly.
#![no_main]

use beacon_core::ubx::{self, NavPvt, UbxParser};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = NavPvt::parse_payload(data).map(|p| p.to_fix());
    let mut parser = UbxParser::default();
    for &b in data {
        if let Some(msg) = parser.push(b) {
            let _ = NavPvt::parse(&msg).map(|p| p.to_fix());
            let _ = ubx::ack_for(&msg, ubx::CLASS_CFG, ubx::ID_CFG_VALSET);
        }
    }
});

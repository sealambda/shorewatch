//! The modem serial link, both directions: raw messages, and a byte stream
//! through the deframer and the CRC check.
#![no_main]

use beacon_core::modem_proto::{Deframer, HostMsg, MAX_ENCODED, MAX_RAW, ModemMsg, unframe};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = HostMsg::parse_raw(data);
    let _ = ModemMsg::parse_raw(data);
    let mut deframer = Deframer::<MAX_ENCODED>::default();
    let mut scratch = [0u8; MAX_RAW + 4];
    for &b in data {
        if let Some(block) = deframer.push(b)
            && let Ok(raw) = unframe(block, &mut scratch)
        {
            let _ = HostMsg::parse_raw(raw);
            let _ = ModemMsg::parse_raw(raw);
        }
    }
});

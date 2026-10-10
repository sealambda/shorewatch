//! Received LoRa frames. The vectors' key, so seeds from
//! `spec/test-vectors/v0.json` pass the MIC and reach the body decoder.
#![no_main]

use beacon_core::crypto::{HEADER_LEN, Keys, MIC_LEN};
use beacon_core::frame;
use libfuzzer_sys::fuzz_target;

const VECTOR_KEY: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

fuzz_target!(|data: &[u8]| {
    let keys = Keys::derive(&VECTOR_KEY);
    let _ = frame::decode(&keys, data);
    // Again with the MIC recomputed, so mutated headers and bodies get past it.
    if data.len() >= HEADER_LEN + MIC_LEN {
        let (signed, _) = data.split_at(data.len() - MIC_LEN);
        let (head, ct) = signed.split_at(HEADER_LEN);
        let mut sealed = signed.to_vec();
        sealed.extend_from_slice(&keys.mic(head, ct));
        let _ = frame::decode(&keys, &sealed);
    }
});

//! A signed firmware image as the bootloader receives it over USB DFU (spec
//! 10.7): every check, the signature last, against the vectors' key.
#![no_main]

use beacon_core::fwimage::{Expect, Target, verify};
use libfuzzer_sys::fuzz_target;

/// `public_key_hex` of `spec/test-vectors/fwimage-v1.json`, so the seeds
/// reach the signature check.
const KEY: [u8; 32] = [
    0x21, 0x52, 0xf8, 0xd1, 0x9b, 0x79, 0x1d, 0x24, 0x45, 0x32, 0x42, 0xe1, 0x5f, 0x2e, 0xab, 0x6c,
    0xb7, 0xcf, 0xfa, 0x7b, 0x6a, 0x5e, 0xd3, 0x00, 0x97, 0x96, 0x0e, 0x06, 0x98, 0x81, 0xdb, 0x12,
];

fuzz_target!(|data: &[u8]| {
    let Ok(len) = u32::try_from(data.len()) else {
        return;
    };
    for target in [Target::TagWisblock, Target::TagRevB, Target::Modem] {
        let mut src = data;
        let _ = verify(
            &mut src,
            len,
            Expect {
                target,
                min_version: 0x100,
            },
            &[KEY],
        );
    }
});

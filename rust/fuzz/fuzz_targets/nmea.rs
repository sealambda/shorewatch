//! The L76K UART: an NMEA byte stream, as the firmware decodes it.
#![no_main]

use beacon_core::nmea::{self, Gga, NmeaParser, Sentence};
use beacon_core::params::NmeaAccuracy;
use libfuzzer_sys::fuzz_target;

#[derive(Default)]
struct Receiver {
    parser: NmeaParser,
    gga: Option<Gga>,
}

impl Receiver {
    fn feed(&mut self, bytes: &[u8]) {
        for &b in bytes {
            match self.parser.push(b) {
                Some(Sentence::Gga(g)) => self.gga = Some(g),
                Some(Sentence::Rmc(r)) => {
                    let _ = r.to_fix(self.gga.as_ref(), &NmeaAccuracy::default());
                }
                _ => {}
            }
        }
    }
}

fuzz_target!(|data: &[u8]| {
    let mut rx = Receiver::default();
    // The raw stream, checksums and all.
    rx.feed(data);
    // Each line again as a sentence body with a valid checksum, so mutations
    // reach the field parsers instead of failing the checksum.
    let mut line = [0u8; 128];
    for body in data.split(|&b| b == b'\n') {
        if let Ok(n) = nmea::write_sentence(body, &mut line) {
            rx.feed(&line[..n]);
        }
    }
});

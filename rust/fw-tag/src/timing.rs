//! On-target timing (spec 10.1, ADR 0060), built only with the `timing` feature.
//!
//! - At boot the DWT cycle counter times `frame::encode` (header, CTR, MIC) on a
//!   fixed BEACON. Host benchmarks do not transfer to the Cortex-M4.
//! - In the app loop, [`Marks`] logs how old the latest fix is when a frame goes
//!   to the radio, and how long the radio takes from there to `TX_DONE`.
//!
//! The numbers arrive over RTT through probe-rs (procedure 12).

use beacon_core::crypto::Keys;
use beacon_core::frame::{self, Flags, Frame, Position};
use cortex_m::peripheral::DWT;

/// Encodes per run; 200 take well under a second, inside the 10 s watchdog.
const RUNS: u32 = 200;
/// HFCLK from the external crystal (`main`).
const CPU_MHZ: u64 = 64;

/// Times frame encode plus MIC with the DWT cycle counter and logs min, max and mean.
pub fn bench_encode() {
    let Some(mut cp) = cortex_m::Peripherals::take() else {
        defmt::error!("timing: core peripherals already taken");
        return;
    };
    cp.DCB.enable_trace();
    cp.DWT.enable_cycle_counter();
    let keys = Keys::derive(&[0x5a; 16]);
    let pos = Position {
        lat: 0x0041_5555,
        lon: 0x0006_aaaa,
        speed: 120,
        course: 64,
        state: 2,
        reason: 0,
        flags: Flags(Flags::FIX_VALID),
        battery: 80,
        fix_age: 1,
        h_acc: 3,
        state_age: 6,
    };
    let (mut min, mut max, mut sum) = (u32::MAX, 0u32, 0u64);
    for seq in 0..RUNS {
        let f = core::hint::black_box(Frame::beacon(0x42, seq, pos));
        let t0 = DWT::cycle_count();
        let r = core::hint::black_box(frame::encode(&keys, &f));
        let c = DWT::cycle_count().wrapping_sub(t0);
        if r.is_err() {
            defmt::error!("timing: encode failed");
            return;
        }
        min = min.min(c);
        max = max.max(c);
        sum = sum.saturating_add(u64::from(c));
    }
    let mean = sum / u64::from(RUNS);
    defmt::info!(
        "timing encode+mic: {} runs, min {} max {} mean {} cycles, mean {} us at {} MHz",
        RUNS,
        min,
        max,
        mean,
        mean / CPU_MHZ,
        CPU_MHZ
    );
}

/// Fix → radio handoff → `TX_DONE`, in milliseconds of `shared::now_ms`.
#[derive(Default)]
pub struct Marks {
    fix_ms: Option<u64>,
    handoff_ms: Option<u64>,
}

impl Marks {
    /// A fix reached the app.
    pub fn fix(&mut self, now_ms: u64) {
        self.fix_ms = Some(now_ms);
    }

    /// The app handed a frame to the radio task.
    pub fn handoff(&mut self, now_ms: u64) {
        self.handoff_ms = Some(now_ms);
        if let Some(f) = self.fix_ms {
            defmt::info!("timing fix->handoff {} ms", now_ms.saturating_sub(f));
        } else {
            defmt::info!("timing fix->handoff: no fix yet");
        }
    }

    /// The radio reported `TX_DONE` at `end_ms`.
    pub fn done(&mut self, end_ms: u64) {
        if let Some(h) = self.handoff_ms.take() {
            defmt::info!("timing handoff->tx_done {} ms", end_ms.saturating_sub(h));
        }
    }
}

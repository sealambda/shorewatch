//! Battery voltage and LiPo state of charge (spec 10.1 `battery` task).

use beacon_core::frame::BATTERY_UNKNOWN;

use crate::rak4631::{VBAT_ADC_BITS, VBAT_DIVIDER_COMP_MILLI, VBAT_FULL_SCALE_MV};

/// Battery millivolts from a raw 12-bit SAADC sample (negative samples clamp to 0).
#[must_use]
pub fn mv_from_raw(raw: i16) -> u32 {
    let raw = u64::try_from(raw.max(0)).unwrap_or(0);
    // mv = raw × 3000 / 4096 × 1.73
    let mv = raw * u64::from(VBAT_FULL_SCALE_MV) * u64::from(VBAT_DIVIDER_COMP_MILLI)
        / ((1u64 << VBAT_ADC_BITS) * 1000);
    u32::try_from(mv).unwrap_or(u32::MAX)
}

/// Below this the board cannot run, so a lower reading is a fault in the
/// measurement (a dead ADC reads 0), reported as unknown (spec 7.8, ADR 0039).
/// Initial guess.
pub const BATTERY_FLOOR_MV: u32 = 2500;

/// LiPo percentage from millivolts, following the RAK reference curve
/// (`mvToPercent` in the RAK4630 battery example, see `rak4631` sources):
/// below 3.3 V → 0 %, 3.3–3.6 V → 0–10 %, then 0.15 %/mV up to 100 % at 4.2 V.
/// An initial guess, replaced after the M6 current/discharge measurements.
/// Below [`BATTERY_FLOOR_MV`] → `BATTERY_UNKNOWN`.
#[must_use]
pub fn percent_from_mv(mv: u32) -> u8 {
    if mv < BATTERY_FLOOR_MV {
        return BATTERY_UNKNOWN;
    }
    let pct = if mv < 3300 {
        0
    } else if mv < 3600 {
        (mv - 3300) / 30
    } else {
        10 + (mv - 3600) * 15 / 100
    };
    u8::try_from(pct.min(100)).unwrap_or(100)
}

/// Running average over the last `N` readings, to hide TX-induced sag.
#[derive(Clone, Debug)]
pub struct Smoother<const N: usize> {
    buf: [u32; N],
    len: usize,
    next: usize,
}

impl<const N: usize> Default for Smoother<N> {
    fn default() -> Self {
        Self {
            buf: [0; N],
            len: 0,
            next: 0,
        }
    }
}

impl<const N: usize> Smoother<N> {
    pub fn push(&mut self, mv: u32) -> u32 {
        if let Some(slot) = self.buf.get_mut(self.next) {
            *slot = mv;
        }
        self.next = (self.next + 1) % N.max(1);
        self.len = (self.len + 1).min(N);
        let sum: u32 = self.buf.iter().take(self.len).sum();
        sum / u32::try_from(self.len.max(1)).unwrap_or(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_to_mv() {
        assert_eq!(mv_from_raw(0), 0);
        assert_eq!(mv_from_raw(-5), 0);
        // 4.2 V battery → 4200 / 1.73 = 2428 mV at the pin → 3314 counts.
        let mv = mv_from_raw(3314);
        assert!((4190..=4210).contains(&mv), "{mv}");
    }

    #[test]
    fn curve_matches_rak_reference() {
        assert_eq!(percent_from_mv(3000), 0);
        assert_eq!(percent_from_mv(BATTERY_FLOOR_MV), 0);
        assert_eq!(percent_from_mv(BATTERY_FLOOR_MV - 1), BATTERY_UNKNOWN);
        assert_eq!(percent_from_mv(0), BATTERY_UNKNOWN);
        assert_eq!(percent_from_mv(3300), 0);
        assert_eq!(percent_from_mv(3450), 5);
        assert_eq!(percent_from_mv(3600), 10);
        assert_eq!(percent_from_mv(3900), 55);
        assert_eq!(percent_from_mv(4200), 100);
        assert_eq!(percent_from_mv(4400), 100);
    }

    #[test]
    fn smoother_averages() {
        let mut s: Smoother<4> = Smoother::default();
        assert_eq!(s.push(4000), 4000);
        assert_eq!(s.push(3800), 3900);
        s.push(3800);
        s.push(3800);
        assert_eq!(s.push(3800), 3800);
    }
}

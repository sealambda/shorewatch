//! LoRa time-on-air (spec section 5), Semtech formula.
//!
//! ```text
//! T = (n_pre + 4.25) T_sym
//!   + (8 + max(ceil((8PL - 4SF + 28 + 16CRC - 20IH) / (4(SF - 2DE))) (CR + 4), 0)) T_sym
//! T_sym = 2^SF / BW
//! ```
//!
//! Computed in integer arithmetic (quarter symbols) so the result is exact.

/// Modulation parameters relevant to airtime.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LoraModulation {
    /// Spreading factor, 5–12.
    pub sf: u8,
    /// Bandwidth in Hz.
    pub bw_hz: u32,
    /// Coding rate denominator offset: 1 = 4/5 … 4 = 4/8.
    pub cr: u8,
    /// Preamble length in symbols.
    pub preamble: u16,
    /// Explicit header (IH = 0) when true.
    pub explicit_header: bool,
    /// Payload CRC on.
    pub crc: bool,
    /// Low-data-rate optimisation; `None` = automatic (on when `T_sym` > 16 ms).
    pub ldro: Option<bool>,
}

impl LoraModulation {
    /// Spec section 5 defaults: SF7, BW125, CR 4/5, 8-symbol preamble,
    /// explicit header, CRC on.
    #[must_use]
    pub const fn v0_default() -> Self {
        Self {
            sf: 7,
            bw_hz: 125_000,
            cr: 1,
            preamble: 8,
            explicit_header: true,
            crc: true,
            ldro: None,
        }
    }

    #[must_use]
    pub const fn with_sf(self, sf: u8) -> Self {
        Self { sf, ..self }
    }

    /// Symbol time in microseconds (rounded down).
    #[must_use]
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "2^12 * 10^6 fits a u64, and bw_hz is not 0"
    )]
    pub fn symbol_time_us(&self) -> u64 {
        if self.bw_hz == 0 {
            return 0;
        }
        (1u64 << u32::from(self.sf.min(12))) * 1_000_000 / u64::from(self.bw_hz)
    }

    #[expect(
        clippy::arithmetic_side_effects,
        reason = "2^12 * 1000 and 16 * u32::MAX fit a u64"
    )]
    fn ldro_on(&self) -> bool {
        match self.ldro {
            Some(v) => v,
            // T_sym > 16 ms  <=>  2^SF * 1000 > 16 * BW
            None => (1u64 << u32::from(self.sf.min(12))) * 1000 > 16 * u64::from(self.bw_hz),
        }
    }
}

impl Default for LoraModulation {
    fn default() -> Self {
        Self::v0_default()
    }
}

/// Longest payload [`payload_symbols`] counts; longer ones count as this.
/// Far above LoRa's 255 bytes, it keeps the arithmetic in range.
const MAX_PAYLOAD_LEN: u16 = u16::MAX;

/// Number of payload symbols (the `8 + max(...)` term).
#[must_use]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "pl <= 65535 and the other terms are u8 or bool: |num| < 2^20, blocks * (cr + 4) < 2^26"
)]
pub fn payload_symbols(m: &LoraModulation, payload_len: usize) -> u64 {
    let sf = i64::from(m.sf);
    let pl = i64::from(u16::try_from(payload_len).unwrap_or(MAX_PAYLOAD_LEN));
    let crc = i64::from(m.crc);
    let ih = i64::from(!m.explicit_header);
    let de = i64::from(m.ldro_on());
    let num = 8 * pl - 4 * sf + 28 + 16 * crc - 20 * ih;
    let den = 4 * (sf - 2 * de);
    let extra = if num <= 0 || den <= 0 {
        0
    } else {
        let blocks = (num + den - 1) / den;
        blocks * (i64::from(m.cr) + 4)
    };
    8 + u64::try_from(extra).unwrap_or(0)
}

/// Time on air in microseconds, rounded to the nearest microsecond.
#[must_use]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "quarter_syms < 2^28 (see payload_symbols), times 2^12 * 10^6 < 2^62; den is not 0"
)]
pub fn airtime_us(m: &LoraModulation, payload_len: usize) -> u32 {
    if m.bw_hz == 0 {
        return u32::MAX;
    }
    // Quarter symbols: (n_pre + 4.25) * 4 = 4 n_pre + 17.
    let quarter_syms = 4 * u64::from(m.preamble) + 17 + 4 * payload_symbols(m, payload_len);
    let num = quarter_syms * (1u64 << u32::from(m.sf.min(12))) * 1_000_000;
    let den = 4 * u64::from(m.bw_hz);
    let us = (num + den / 2) / den;
    u32::try_from(us).unwrap_or(u32::MAX)
}

/// Time on air in whole milliseconds, rounded up (the simulator's resolution).
#[must_use]
pub fn airtime_ms_ceil(m: &LoraModulation, payload_len: usize) -> u64 {
    u64::from(airtime_us(m, payload_len)).div_ceil(1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beacon_frame_sf7_is_61_696_us() {
        // Spec section 5: 25-byte frame ≈ 61.7 ms.
        assert_eq!(airtime_us(&LoraModulation::v0_default(), 25), 61_696);
    }

    #[test]
    fn seen_frame_sf7_is_51_456_us() {
        // Spec section 5: 19-byte SEEN ≈ 51.5 ms.
        assert_eq!(airtime_us(&LoraModulation::v0_default(), 19), 51_456);
    }

    #[test]
    fn matches_semtech_calculator_for_other_sfs() {
        // Values from the Semtech formula (and the LoRa calculator):
        // 25 bytes, BW125, CR4/5, preamble 8, explicit header, CRC on.
        let m = LoraModulation::v0_default();
        assert_eq!(airtime_us(&m.with_sf(8), 25), 113_152);
        assert_eq!(airtime_us(&m.with_sf(9), 25), 205_824);
        assert_eq!(airtime_us(&m.with_sf(10), 25), 411_648);
        // SF11 and SF12 at BW125 switch on low-data-rate optimisation.
        assert_eq!(airtime_us(&m.with_sf(11), 25), 823_296);
        assert_eq!(airtime_us(&m.with_sf(12), 25), 1_482_752);
    }

    #[test]
    fn ldro_auto_threshold() {
        let m = LoraModulation::v0_default();
        assert!(!m.with_sf(10).ldro_on());
        assert!(m.with_sf(11).ldro_on());
    }

    #[test]
    fn symbol_time_is_two_to_the_sf_over_bw() {
        // Spec 5: T_sym = 2^SF / BW.
        let m = LoraModulation::v0_default();
        assert_eq!(m.symbol_time_us(), 1024);
        assert_eq!(m.with_sf(12).symbol_time_us(), 32_768);
        let m250 = LoraModulation {
            bw_hz: 250_000,
            ..m
        };
        assert_eq!(m250.symbol_time_us(), 512);
        assert_eq!(m250.with_sf(10).symbol_time_us(), 4096);
        // Rounded down.
        let odd = LoraModulation { bw_hz: 41_667, ..m };
        assert_eq!(odd.symbol_time_us(), 3071);
        // Degenerate bandwidth never divides by zero.
        let zero = LoraModulation { bw_hz: 0, ..m };
        assert_eq!(zero.symbol_time_us(), 0);
        assert_eq!(airtime_us(&zero, 25), u32::MAX);
    }

    #[test]
    fn ldro_turns_on_only_above_16_ms() {
        // Spec 5: DE = 1 when the symbol time is above 16 ms; exactly 16 ms is off.
        let m = LoraModulation {
            bw_hz: 128_000,
            ..LoraModulation::v0_default()
        };
        assert_eq!(m.with_sf(11).symbol_time_us(), 16_000);
        assert!(!m.with_sf(11).ldro_on());
        assert_eq!(airtime_us(&m.with_sf(11), 25), 724_000);
        let m250 = LoraModulation {
            bw_hz: 250_000,
            ..LoraModulation::v0_default()
        };
        assert!(!m250.with_sf(11).ldro_on());
        assert!(m250.with_sf(12).ldro_on());
        assert_eq!(airtime_us(&m250.with_sf(12), 25), 741_376);
        // An explicit setting overrides the automatic rule.
        let forced = LoraModulation {
            ldro: Some(true),
            ..LoraModulation::v0_default()
        };
        assert!(forced.ldro_on());
        let off = LoraModulation {
            ldro: Some(false),
            ..LoraModulation::v0_default()
        };
        assert!(!off.with_sf(12).ldro_on());
    }

    #[test]
    fn implicit_header_and_crc_terms() {
        // Spec 5 formula, hand-computed: SF7, BW125, CR 4/5, preamble 8.
        let m = LoraModulation::v0_default();
        let implicit = LoraModulation {
            explicit_header: false,
            ..m
        };
        // ceil((200 - 28 + 28 + 16 - 20) / 28) * 5 + 8 = 43 symbols.
        assert_eq!(payload_symbols(&implicit, 25), 43);
        assert_eq!(airtime_us(&implicit, 25), 56_576);
        let no_crc = LoraModulation { crc: false, ..m };
        // 20 bytes: ceil(160 / 28) * 5 + 8 = 38 without CRC, 43 with.
        assert_eq!(payload_symbols(&no_crc, 20), 38);
        assert_eq!(payload_symbols(&m, 20), 43);
        assert_eq!(airtime_us(&no_crc, 20), 51_456);
        assert_eq!(airtime_us(&m, 20), 56_576);
        // Coding rate 4/8 and a longer preamble.
        let cr48 = LoraModulation { cr: 4, ..m };
        assert_eq!(airtime_us(&cr48, 25), 86_272);
        let pre12 = LoraModulation { preamble: 12, ..m };
        assert_eq!(airtime_us(&pre12, 25), 65_792);
    }

    #[test]
    fn rounds_to_the_nearest_microsecond() {
        // BW 41.67 kHz makes T_sym non-integral: 185 086.52 µs → 185 087,
        // 154 366.77 µs → 154 367.
        let m = LoraModulation {
            bw_hz: 41_667,
            ..LoraModulation::v0_default()
        };
        assert_eq!(airtime_us(&m, 25), 185_087);
        assert_eq!(airtime_us(&m, 19), 154_367);
        assert_eq!(airtime_ms_ceil(&m, 25), 186);
    }

    #[test]
    fn payload_symbols_never_panic_on_degenerate_input() {
        // No panics on firmware paths (spec 9): a zero or negative denominator
        // (SF 0, or SF 2 with low-data-rate optimisation) leaves only the 8 fixed
        // symbols, and so does an empty payload whose numerator is negative.
        let m = LoraModulation::v0_default();
        assert_eq!(payload_symbols(&m.with_sf(0), 25), 8);
        let sf2 = LoraModulation {
            ldro: Some(true),
            ..m.with_sf(2)
        };
        assert_eq!(payload_symbols(&sf2, 25), 8);
        let sf1 = LoraModulation {
            ldro: Some(true),
            ..m.with_sf(1)
        };
        assert_eq!(payload_symbols(&sf1, 25), 8);
        let tiny = LoraModulation {
            crc: false,
            explicit_header: false,
            ..m.with_sf(12)
        };
        // 0 - 48 + 28 - 20 < 0.
        assert_eq!(payload_symbols(&tiny, 0), 8);
        // A payload length too large for the formula saturates instead of
        // shrinking: symbols never decrease as the payload grows.
        assert!(payload_symbols(&m, usize::MAX) >= payload_symbols(&m, 1 << 30));
        assert!(payload_symbols(&m, 1 << 30) > payload_symbols(&m, 255));
        // ADR 0039 #9: these overflowed (8 * pl, and quarter symbols * 2^12 * 10^6).
        assert!(payload_symbols(&m, 1 << 62) >= payload_symbols(&m, 255));
        let slowest = m.with_sf(12);
        assert!(airtime_us(&slowest, 1 << 30) >= airtime_us(&slowest, 255));
    }

    #[test]
    fn ms_ceil() {
        assert_eq!(airtime_ms_ceil(&LoraModulation::v0_default(), 25), 62);
        assert_eq!(airtime_ms_ceil(&LoraModulation::v0_default(), 19), 52);
    }
}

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
    /// Low-data-rate optimisation; `None` = automatic (on when T_sym > 16 ms).
    pub ldro: Option<bool>,
}

impl LoraModulation {
    /// Spec section 5 defaults: SF7, BW125, CR 4/5, 8-symbol preamble,
    /// explicit header, CRC on.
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

    pub const fn with_sf(self, sf: u8) -> Self {
        Self { sf, ..self }
    }

    /// Symbol time in microseconds (rounded down).
    pub fn symbol_time_us(&self) -> u64 {
        if self.bw_hz == 0 {
            return 0;
        }
        (1u64 << u32::from(self.sf.min(12))) * 1_000_000 / u64::from(self.bw_hz)
    }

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

/// Number of payload symbols (the `8 + max(...)` term).
pub fn payload_symbols(m: &LoraModulation, payload_len: usize) -> u64 {
    let sf = i64::from(m.sf);
    let pl = i64::try_from(payload_len).unwrap_or(i64::MAX / 16);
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
    fn ms_ceil() {
        assert_eq!(airtime_ms_ceil(&LoraModulation::v0_default(), 25), 62);
        assert_eq!(airtime_ms_ceil(&LoraModulation::v0_default(), 19), 52);
    }
}

//! Radio channel model (spec 11.1): link budget, path-loss models, noise
//! floor and SNR decode thresholds.

/// Speed of light, m/s.
const C: f64 = 299_792_458.0;

/// Thermal noise floor: −174 dBm/Hz + 10·log10(BW) + NF.
pub fn noise_floor_dbm(bw_hz: f64, nf_db: f64) -> f64 {
    -174.0 + 10.0 * bw_hz.log10() + nf_db
}

/// Minimum SNR to decode per spreading factor (spec 11.1).
pub fn snr_threshold_db(sf: u8) -> f64 {
    match sf {
        ..=7 => -7.5,
        8 => -10.0,
        9 => -12.5,
        10 => -15.0,
        11 => -17.5,
        _ => -20.0,
    }
}

/// Free-space path loss in dB.
pub fn fspl_db(d_m: f64, f_hz: f64) -> f64 {
    let d = d_m.max(1.0);
    20.0 * (4.0 * std::f64::consts::PI * d * f_hz / C).log10()
}

/// Log-distance model without shadowing: PL = PL(1 m) + 10·n·log10(d / 1 m).
pub fn log_distance_db(d_m: f64, n: f64, ref_loss_db: f64) -> f64 {
    ref_loss_db + 10.0 * n * d_m.max(1.0).log10()
}

/// Flat-water two-ray model: free space up to the crossover distance
/// 4π·ht·hr/λ, then 40·log10(d) − 20·log10(ht·hr) beyond it. Uses the larger
/// of the two so the curve is continuous and never optimistic.
pub fn two_ray_db(d_m: f64, ht_m: f64, hr_m: f64, f_hz: f64) -> f64 {
    let d = d_m.max(1.0);
    let ht = ht_m.max(0.05);
    let hr = hr_m.max(0.05);
    let plane_earth = 40.0 * d.log10() - 20.0 * (ht * hr).log10();
    fspl_db(d, f_hz).max(plane_earth)
}

/// RSSI from a link budget (spec 11.1):
/// P_tx + G_tx + G_rx − PL − cable loss − mount loss + Xσ.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Budget {
    pub tx_power_dbm: f64,
    pub gains_dbi: f64,
    pub losses_db: f64,
}

impl Budget {
    pub fn rssi(&self, path_loss_db: f64, shadow_db: f64) -> f64 {
        self.tx_power_dbm + self.gains_dbi - path_loss_db - self.losses_db + shadow_db
    }
}

/// Converts dBm to milliwatts.
pub fn dbm_to_mw(dbm: f64) -> f64 {
    10f64.powf(dbm / 10.0)
}

pub fn mw_to_dbm(mw: f64) -> f64 {
    10.0 * mw.log10()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_floor_bw125() {
        assert!((noise_floor_dbm(125_000.0, 6.0) - (-117.03)).abs() < 0.01);
    }

    #[test]
    fn fspl_at_1m_matches_spec_reference() {
        // Spec 11.1: 31.2 dB is free-space loss at 1 m, 868 MHz.
        assert!(
            (fspl_db(1.0, 868e6) - 31.2).abs() < 0.05,
            "{}",
            fspl_db(1.0, 868e6)
        );
    }

    #[test]
    fn log_distance_example() {
        // 1 km with n = 2.8: 31.2 + 84 = 115.2 dB.
        assert!((log_distance_db(1000.0, 2.8, 31.2) - 115.2).abs() < 1e-9);
    }

    #[test]
    fn two_ray_is_free_space_close_and_steeper_far() {
        let f = 869.525e6;
        assert!((two_ray_db(50.0, 12.0, 1.0, f) - fspl_db(50.0, f)).abs() < 1e-9);
        let a = two_ray_db(2000.0, 12.0, 1.0, f);
        let b = two_ray_db(4000.0, 12.0, 1.0, f);
        assert!(
            (b - a - 12.04).abs() < 0.01,
            "40 dB/decade beyond crossover"
        );
    }

    #[test]
    fn thresholds() {
        assert_eq!(snr_threshold_db(7), -7.5);
        assert_eq!(snr_threshold_db(9), -12.5);
        assert_eq!(snr_threshold_db(12), -20.0);
    }
}

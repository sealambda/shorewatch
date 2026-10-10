//! Radio channel model (spec 11.1): link budget, path-loss models, noise
//! floor, SNR decode thresholds and the slow shadowing field.

use std::f64::consts::PI;

use crate::rng;

/// Speed of light, m/s.
const C: f64 = 299_792_458.0;

/// Cosines in the spectral sum of one link's slow shadowing field.
pub const SLOW_TERMS: u64 = 64;
/// Domain word that keeps the slow field's hashes apart from the per-frame ones.
const SLOW_DOMAIN: u64 = 0x5_1047_5AD0;

/// Thermal noise floor: −174 dBm/Hz + 10·log10(BW) + NF.
#[must_use]
pub fn noise_floor_dbm(bw_hz: f64, nf_db: f64) -> f64 {
    -174.0 + 10.0 * bw_hz.log10() + nf_db
}

/// Minimum SNR to decode per spreading factor (spec 11.1).
#[must_use]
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
#[must_use]
pub fn fspl_db(d_m: f64, f_hz: f64) -> f64 {
    let d = d_m.max(1.0);
    20.0 * (4.0 * std::f64::consts::PI * d * f_hz / C).log10()
}

/// Log-distance model without shadowing: PL = PL(1 m) + 10·n·log10(d / 1 m).
#[must_use]
pub fn log_distance_db(d_m: f64, n: f64, ref_loss_db: f64) -> f64 {
    ref_loss_db + 10.0 * n * d_m.max(1.0).log10()
}

/// Flat-water two-ray model: free space up to the crossover distance
/// 4π·ht·hr/λ, then 40·log10(d) − 20·log10(ht·hr) beyond it. Uses the larger
/// of the two so the curve is continuous and never optimistic.
#[must_use]
#[expect(
    clippy::similar_names,
    reason = "ht and hr are the transmitter and receiver heights of the two-ray model"
)]
pub fn two_ray_db(d_m: f64, ht_m: f64, hr_m: f64, f_hz: f64) -> f64 {
    let d = d_m.max(1.0);
    let ht = ht_m.max(0.05);
    let hr = hr_m.max(0.05);
    let plane_earth = 40.0 * d.log10() - 20.0 * (ht * hr).log10();
    fspl_db(d, f_hz).max(plane_earth)
}

/// RSSI from a link budget (spec 11.1):
/// `P_tx` + `G_tx` + `G_rx` − PL − cable loss − mount loss + Xσ.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Budget {
    pub tx_power_dbm: f64,
    pub gains_dbi: f64,
    pub losses_db: f64,
}

impl Budget {
    #[must_use]
    pub fn rssi(&self, path_loss_db: f64, shadow_db: f64) -> f64 {
        self.tx_power_dbm + self.gains_dbi - path_loss_db - self.losses_db + shadow_db
    }
}

/// Slow shadowing on one link, in dB (spec 11.7, ADR 0016): a zero-mean
/// field of SD `sigma_db` over the position `p` (m) of the link's moving end
/// and time `t_s`, with Gudmundson's exponential correlation
/// exp(−Δd / `decorr_m`), times exp(−Δt / `decorr_s`) when that is set.
///
/// A sum of [`SLOW_TERMS`] random cosines, √(2/M)·Σ cos(k·p + ω·t + φ), with
/// wave vectors k drawn from the 2-D spectrum of exp(−r/d), frequencies ω
/// from the Cauchy spectrum of exp(−|t|/τ), and uniform phases φ, all from a
/// hash of (seed, link): a pure function, independent of evaluation order,
/// frame IDs and other links. Its covariance is exactly the target; its
/// marginal is close to Gaussian.
#[must_use]
pub fn slow_shadow_db(
    seed: u64,
    link: u64,
    p: (f64, f64),
    t_s: f64,
    sigma_db: f64,
    decorr_m: f64,
    decorr_s: Option<f64>,
) -> f64 {
    let mut sum = 0.0;
    for m in 0..SLOW_TERMS {
        let u = |k: u64| rng::hashed_unit(&[seed, SLOW_DOMAIN, link, m, k]);
        // Radial wavenumber: CDF 1 − (1 + (κd)²)^(−1/2), inverted.
        let kappa = ((1.0 - u(0)).powi(-2) - 1.0).sqrt() / decorr_m;
        let theta = 2.0 * PI * u(1);
        let omega = decorr_s.map_or(0.0, |tau| (PI * (u(2) - 0.5)).tan() / tau);
        let phase = 2.0 * PI * u(3);
        sum += (kappa * (theta.cos() * p.0 + theta.sin() * p.1) + omega * t_s + phase).cos();
    }
    sigma_db * (2.0 / SLOW_TERMS as f64).sqrt() * sum
}

/// Converts dBm to milliwatts.
#[must_use]
pub fn dbm_to_mw(dbm: f64) -> f64 {
    10f64.powf(dbm / 10.0)
}

#[must_use]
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

    /// Mean, SD and correlation of the slow field over many links (ADR 0016).
    #[expect(
        clippy::many_single_char_names,
        reason = "sums of a, b and their products, as in the correlation formula"
    )]
    fn slow_stats(lag: (f64, f64), dt: f64, decorr_s: Option<f64>) -> (f64, f64, f64) {
        let n = 4000u64;
        let (mut sa, mut sb, mut saa, mut sbb, mut sab) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for link in 0..n {
            let p = (link as f64 * 37.0, -(link as f64) * 11.0);
            let a = slow_shadow_db(7, link, p, 100.0, 4.0, 50.0, decorr_s);
            let q = (p.0 + lag.0, p.1 + lag.1);
            let b = slow_shadow_db(7, link, q, 100.0 + dt, 4.0, 50.0, decorr_s);
            (sa, sb, saa, sbb, sab) = (sa + a, sb + b, saa + a * a, sbb + b * b, sab + a * b);
        }
        let n = n as f64;
        let (ma, mb) = (sa / n, sb / n);
        let (va, vb) = (saa / n - ma * ma, sbb / n - mb * mb);
        (ma, va.sqrt(), (sab / n - ma * mb) / (va * vb).sqrt())
    }

    #[test]
    fn slow_field_has_the_gudmundson_correlation() {
        let (mean, sd, rho) = slow_stats((0.0, 0.0), 0.0, None);
        assert!(mean.abs() < 0.2 && (sd - 4.0).abs() < 0.2, "{mean} {sd}");
        assert!((rho - 1.0).abs() < 1e-12, "static: same place, same value");
        // exp(−Δd / 50 m) in any direction.
        for (lag, want) in [
            ((50.0, 0.0), (-1.0f64).exp()),
            ((0.0, 100.0), (-2.0f64).exp()),
        ] {
            let (_, _, rho) = slow_stats(lag, 0.0, None);
            assert!((rho - want).abs() < 0.05, "{lag:?}: {rho} vs {want}");
        }
        // Time decorrelation multiplies in: exp(−1) · exp(−1).
        let (_, _, rho) = slow_stats((50.0, 0.0), 30.0, Some(30.0));
        assert!((rho - (-2.0f64).exp()).abs() < 0.05, "{rho}");
        let (_, _, rho) = slow_stats((0.0, 0.0), 30.0, None);
        assert!((rho - 1.0).abs() < 1e-12, "no decorrelation time: static");
    }

    #[test]
    fn slow_field_is_a_pure_function_of_link_and_place() {
        let f = |link, p| slow_shadow_db(1, link, p, 5.0, 3.0, 50.0, None);
        assert_eq!(f(9, (10.0, 20.0)), f(9, (10.0, 20.0)));
        assert_ne!(
            f(9, (10.0, 20.0)),
            f(10, (10.0, 20.0)),
            "links are independent"
        );
        assert_eq!(slow_shadow_db(1, 9, (0.0, 0.0), 5.0, 0.0, 50.0, None), 0.0);
    }

    #[test]
    fn thresholds() {
        assert_eq!(snr_threshold_db(7), -7.5);
        assert_eq!(snr_threshold_db(9), -12.5);
        assert_eq!(snr_threshold_db(12), -20.0);
    }
}

//! Seeded randomness helpers. Every random draw in the simulator flows from
//! the scenario seed through these, so runs are reproducible.

use rand_chacha::ChaCha8Rng;
use rand_core::{Rng, SeedableRng};

pub type SimRng = ChaCha8Rng;

/// SplitMix64 finaliser: a good 64-bit mixer for deriving stream seeds.
pub fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Hash of several words, order-sensitive.
pub fn hash(words: &[u64]) -> u64 {
    words.iter().fold(0x5EED_u64, |acc, w| mix(acc ^ mix(*w)))
}

/// An independent stream derived from `seed` and a stream label.
pub fn stream(seed: u64, label: u64) -> SimRng {
    SimRng::seed_from_u64(hash(&[seed, label]))
}

/// Uniform in [0, 1).
pub fn unit(rng: &mut impl Rng) -> f64 {
    (rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64
}

/// Uniform in [lo, hi).
pub fn range(rng: &mut impl Rng, r: [f64; 2]) -> f64 {
    r[0] + (r[1] - r[0]) * unit(rng)
}

pub fn chance(rng: &mut impl Rng, p: f64) -> bool {
    unit(rng) < p
}

/// Standard normal via Box–Muller.
pub fn std_normal(rng: &mut impl Rng) -> f64 {
    let u1 = unit(rng).max(f64::MIN_POSITIVE);
    let u2 = unit(rng);
    (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
}

pub fn normal(rng: &mut impl Rng, mean: f64, sd: f64) -> f64 {
    mean + sd * std_normal(rng)
}

/// Exponential with the given rate (events per unit).
pub fn exponential(rng: &mut impl Rng, rate: f64) -> f64 {
    if rate <= 0.0 {
        return f64::INFINITY;
    }
    -(1.0 - unit(rng)).ln() / rate
}

/// Deterministic standard normal from a hash, independent of draw order
/// (used for per-frame, per-link shadow fading).
pub fn hashed_normal(words: &[u64]) -> f64 {
    let h = hash(words);
    let u1 = ((mix(h) >> 11) as f64 / (1u64 << 53) as f64).max(f64::MIN_POSITIVE);
    let u2 = (mix(h ^ 0xA5A5_A5A5_A5A5_A5A5) >> 11) as f64 / (1u64 << 53) as f64;
    (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
}

/// Deterministic uniform in [0, 1) from a hash.
pub fn hashed_unit(words: &[u64]) -> f64 {
    (mix(hash(words)) >> 11) as f64 / (1u64 << 53) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_moments() {
        let mut r = stream(1, 2);
        let n = 100_000;
        let xs: Vec<f64> = (0..n).map(|_| normal(&mut r, 3.0, 2.0)).collect();
        let mean = xs.iter().sum::<f64>() / n as f64;
        let var = xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n as f64;
        assert!((mean - 3.0).abs() < 0.03, "{mean}");
        assert!((var.sqrt() - 2.0).abs() < 0.03, "{var}");
    }

    #[test]
    fn exponential_mean() {
        let mut r = stream(5, 6);
        let n = 100_000;
        let m = (0..n).map(|_| exponential(&mut r, 4.0)).sum::<f64>() / n as f64;
        assert!((m - 0.25).abs() < 0.005, "{m}");
    }

    #[test]
    fn hashed_normal_moments() {
        let n = 50_000u64;
        let xs: Vec<f64> = (0..n).map(|i| hashed_normal(&[9, i])).collect();
        let mean = xs.iter().sum::<f64>() / n as f64;
        let sd = (xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n as f64).sqrt();
        assert!(mean.abs() < 0.02 && (sd - 1.0).abs() < 0.02, "{mean} {sd}");
    }

    #[test]
    fn hashed_normal_is_deterministic() {
        assert_eq!(hashed_normal(&[1, 2, 3]), hashed_normal(&[1, 2, 3]));
        assert_ne!(hashed_normal(&[1, 2, 3]), hashed_normal(&[1, 2, 4]));
    }
}

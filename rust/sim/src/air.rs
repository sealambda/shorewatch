//! The shared channel: frames in flight, collisions with capture, and
//! half-duplex (spec 11.1). Overlapping frames interfere when they share
//! frequency, bandwidth and spreading factor (`world::interferes`).

use crate::channel::{dbm_to_mw, mw_to_dbm};

/// Why a frame was not received.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Decoded,
    /// Below the SNR threshold (or no link, e.g. submerged).
    Weak,
    /// Lost to overlapping frames without capture.
    Collision,
    /// The receiver was transmitting.
    HalfDuplex,
    /// A tag outside its RX window.
    NotListening,
}

/// Decides reception of a frame with `rssi_dbm` given the RSSIs of every
/// overlapping frame at the same receiver. The frame survives only if its SNR
/// clears the threshold and it is at least `capture_db` above the summed
/// power of all overlapping frames (spec 11.1).
#[must_use]
pub fn resolve(
    rssi_dbm: f64,
    snr_db: f64,
    snr_threshold_db: f64,
    interferers_dbm: &[f64],
    capture_db: f64,
) -> Outcome {
    if !rssi_dbm.is_finite() || snr_db < snr_threshold_db {
        return Outcome::Weak;
    }
    let sum: f64 = interferers_dbm
        .iter()
        .filter(|r| r.is_finite())
        .map(|r| dbm_to_mw(*r))
        .sum();
    if sum > 0.0 && rssi_dbm < mw_to_dbm(sum) + capture_db {
        return Outcome::Collision;
    }
    Outcome::Decoded
}

/// True when [a0, a1) and [b0, b1) overlap.
#[must_use]
pub fn overlaps(a0: u64, a1: u64, b0: u64, b1: u64) -> bool {
    a0 < b1 && b0 < a1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng;

    #[test]
    fn capture_rule() {
        // Alone: decoded if SNR is fine.
        assert_eq!(resolve(-100.0, 10.0, -7.5, &[], 6.0), Outcome::Decoded);
        assert_eq!(resolve(-125.0, -8.0, -7.5, &[], 6.0), Outcome::Weak);
        // 7 dB above one interferer survives; 5 dB does not.
        assert_eq!(resolve(-93.0, 20.0, -7.5, &[-100.0], 6.0), Outcome::Decoded);
        assert_eq!(
            resolve(-95.0, 20.0, -7.5, &[-100.0], 6.0),
            Outcome::Collision
        );
        // Against the *sum*: two interferers at −100 sum to −97 dBm.
        assert_eq!(
            resolve(-92.0, 20.0, -7.5, &[-100.0, -100.0], 6.0),
            Outcome::Collision
        );
        assert_eq!(
            resolve(-90.0, 20.0, -7.5, &[-100.0, -100.0], 6.0),
            Outcome::Decoded
        );
        // The weaker of two equal frames is lost too ("otherwise all are lost").
        assert_eq!(
            resolve(-100.0, 20.0, -7.5, &[-100.0], 6.0),
            Outcome::Collision
        );
        // A no-link interferer does not count.
        assert_eq!(
            resolve(-100.0, 20.0, -7.5, &[f64::NEG_INFINITY], 6.0),
            Outcome::Decoded
        );
    }

    #[test]
    fn overlap_edges() {
        assert!(overlaps(0, 10, 9, 20));
        assert!(!overlaps(0, 10, 10, 20));
        assert!(overlaps(5, 6, 0, 100));
    }

    /// Spec 11.6: a pure-ALOHA sanity scenario (N senders, no fading, equal
    /// power so capture never helps) gives throughput within ±5% of
    /// G·e^(−2G). Runs the real `resolve` over Poisson arrivals at 1 ms.
    #[test]
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "offered loads and Poisson arrival times are small positive values"
    )]
    fn pure_aloha_matches_theory() {
        let t_frame: u64 = 62; // ms, a 25-byte SF7 frame
        let n_senders = 50u64;
        for g in [0.05, 0.1, 0.25, 0.5, 1.0] {
            let mut rng = rng::stream(11, (g * 1000.0) as u64);
            // Each sender transmits as a Poisson process; total rate G per frame time.
            let per_sender_rate = g / t_frame as f64 / n_senders as f64; // frames per ms
            let horizon: u64 = (400_000.0 / g) as u64 * t_frame / 10;
            let mut frames: Vec<(u64, u64)> = Vec::new();
            for _ in 0..n_senders {
                let mut t = 0.0;
                loop {
                    t += rng::exponential(&mut rng, per_sender_rate);
                    if t >= horizon as f64 {
                        break;
                    }
                    let s = t.round() as u64;
                    frames.push((s, s + t_frame));
                }
            }
            frames.sort_unstable();
            let mut ok = 0u64;
            for (i, &(s, e)) in frames.iter().enumerate() {
                let mut inter = Vec::new();
                for j in (0..i).rev() {
                    if frames[j].1 <= s {
                        if s - frames[j].0 > 10 * t_frame {
                            break;
                        }
                        continue;
                    }
                    inter.push(-100.0);
                }
                for f in &frames[i + 1..] {
                    if f.0 >= e {
                        break;
                    }
                    inter.push(-100.0);
                }
                if resolve(-100.0, 17.0, -7.5, &inter, 6.0) == Outcome::Decoded {
                    ok += 1;
                }
            }
            let n = frames.len() as f64;
            let g_meas = n * t_frame as f64 / horizon as f64;
            let s_meas = ok as f64 * t_frame as f64 / horizon as f64;
            let s_theory = g_meas * (-2.0 * g_meas).exp();
            let rel = (s_meas - s_theory).abs() / s_theory;
            assert!(
                rel < 0.05,
                "G={g_meas:.3}: S={s_meas:.4} theory={s_theory:.4} rel={rel:.3}"
            );
        }
    }
}

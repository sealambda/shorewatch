//! Transmit scheduling (7.1, 7.6): interval per state, jitter from an
//! injected RNG, RX window timing and responder slots.

use core::num::NonZeroU64;

use rand_core::Rng;

use crate::frame::ResponderKind;
use crate::params::SchedParams;
use crate::state::State;
use crate::time::{Duration, Instant};

/// Battery reading as carried on air: percent, 255 = unknown.
pub type BatteryPct = u8;

/// Nominal beacon interval for `state`, after the test-mode and battery rules.
#[must_use]
pub fn base_interval(
    state: State,
    battery: BatteryPct,
    critical_pct: u8,
    test_mode: bool,
    p: &SchedParams,
) -> Duration {
    let mut iv = if test_mode {
        p.test_mode_interval
    } else {
        p.interval
            .get(state as usize)
            .copied()
            .unwrap_or(p.critical_min_interval)
    };
    let critical = battery != crate::frame::BATTERY_UNKNOWN && battery < critical_pct;
    if critical {
        let floor = if state == State::Sos {
            p.critical_min_interval_sos
        } else {
            p.critical_min_interval
        };
        iv = iv.max(floor);
    }
    iv
}

/// Uniform jitter of ± `permille`/1000 around `interval`.
pub fn jittered(interval: Duration, permille: u16, rng: &mut impl Rng) -> Duration {
    let ms = interval.as_millis();
    let spread = ms.saturating_mul(u64::from(permille)) / 1000;
    if spread == 0 {
        return interval;
    }
    let span = NonZeroU64::MIN.saturating_add(spread.saturating_mul(2));
    let offset = rng.next_u64() % span;
    Duration::from_millis(ms.saturating_sub(spread).saturating_add(offset))
}

/// Uniform random duration in `[0, max]`.
pub fn uniform(max: Duration, rng: &mut impl Rng) -> Duration {
    let span = NonZeroU64::MIN.saturating_add(max.as_millis());
    Duration::from_millis(rng.next_u64() % span)
}

/// RX window after a transmission in ALERT or SOS: `(from, until)`.
#[must_use]
pub fn rx_window(tx_end: Instant, p: &SchedParams) -> (Instant, Instant) {
    (tx_end + p.rx_open_after, tx_end + p.rx_close_after)
}

/// Responder slot delay after the received frame's `rx_done`, without jitter.
#[must_use]
pub fn slot_delay(kind: ResponderKind, p: &SchedParams) -> Duration {
    match kind {
        ResponderKind::Shore => p.shore_slot,
        ResponderKind::Mobile | ResponderKind::RiderTag => p.mobile_slot,
    }
}

/// When a responder should transmit SEEN: `rx_done` + slot ± jitter.
pub fn responder_tx_at(
    rx_done: Instant,
    kind: ResponderKind,
    p: &SchedParams,
    rng: &mut impl Rng,
) -> Instant {
    slot_tx_at(rx_done, slot_delay(kind, p), p, rng)
}

/// `rx_done` + `base` ± the slot jitter: one draw from `rng`.
pub fn slot_tx_at(
    rx_done: Instant,
    base: Duration,
    p: &SchedParams,
    rng: &mut impl Rng,
) -> Instant {
    let j = p.slot_jitter.as_millis();
    let span = NonZeroU64::MIN.saturating_add(j.saturating_mul(2));
    let offset = rng.next_u64() % span;
    rx_done + Duration::from_millis(base.as_millis().saturating_sub(j).saturating_add(offset))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand_chacha::ChaCha8Rng;
    use rand_core::SeedableRng;

    #[test]
    fn intervals_per_state() {
        let p = SchedParams::v0();
        let i = |s| base_interval(s, 80, 5, false, &p).as_secs();
        assert_eq!(
            [
                i(State::Idle),
                i(State::Riding),
                i(State::Stopped),
                i(State::PreAlert),
                i(State::Alert),
                i(State::Sos)
            ],
            [30, 15, 15, 15, 5, 5]
        );
    }

    #[test]
    fn critical_battery_stretches_intervals() {
        let p = SchedParams::v0();
        assert_eq!(base_interval(State::Riding, 4, 5, false, &p).as_secs(), 60);
        assert_eq!(base_interval(State::Alert, 4, 5, false, &p).as_secs(), 60);
        assert_eq!(base_interval(State::Sos, 4, 5, false, &p).as_secs(), 10);
        // 5% is not below 5%; unknown battery never stretches.
        assert_eq!(base_interval(State::Riding, 5, 5, false, &p).as_secs(), 15);
        assert_eq!(
            base_interval(State::Riding, 255, 5, false, &p).as_secs(),
            15
        );
    }

    #[test]
    fn test_mode_is_two_seconds() {
        let p = SchedParams::v0();
        assert_eq!(base_interval(State::Idle, 80, 5, true, &p).as_secs(), 2);
    }

    #[test]
    fn jitter_stays_within_ten_percent() {
        let mut rng = ChaCha8Rng::seed_from_u64(1);
        let (mut lo, mut hi) = (u64::MAX, 0);
        for _ in 0..10_000 {
            let d = jittered(Duration::from_secs(10), 100, &mut rng).as_millis();
            lo = lo.min(d);
            hi = hi.max(d);
        }
        assert!(lo >= 9000 && hi <= 11000);
        assert!(lo < 9050 && hi > 10950, "jitter should use the full range");
    }

    #[test]
    fn uniform_covers_zero_to_max_inclusive() {
        let mut rng = ChaCha8Rng::seed_from_u64(3);
        let mut seen = [false; 11];
        for _ in 0..2000 {
            let d = uniform(Duration::from_millis(10), &mut rng).as_millis();
            seen[d as usize] = true;
        }
        assert!(seen.iter().all(|&s| s), "{seen:?}");
        assert_eq!(uniform(Duration::ZERO, &mut rng), Duration::ZERO);
    }

    #[test]
    fn responder_jitter_spans_plus_minus_50_ms() {
        // Spec 7.6: shore at +400 ms, mobile at +900 ms, each ±50 ms.
        let p = SchedParams::v0();
        let mut rng = ChaCha8Rng::seed_from_u64(4);
        let rx_done = Instant::from_millis(1_000);
        for (kind, base) in [
            (ResponderKind::Shore, 400),
            (ResponderKind::Mobile, 900),
            (ResponderKind::RiderTag, 900),
        ] {
            assert_eq!(slot_delay(kind, &p).as_millis(), base);
            let (mut lo, mut hi) = (u64::MAX, 0);
            for _ in 0..5000 {
                let d = (responder_tx_at(rx_done, kind, &p, &mut rng) - rx_done).as_millis();
                lo = lo.min(d);
                hi = hi.max(d);
            }
            assert_eq!((lo, hi), (base - 50, base + 50), "{kind:?}");
        }
        let still = SchedParams {
            slot_jitter: Duration::ZERO,
            ..p
        };
        for _ in 0..10 {
            assert_eq!(
                responder_tx_at(rx_done, ResponderKind::Shore, &still, &mut rng),
                rx_done + Duration::from_millis(400)
            );
        }
    }

    #[test]
    fn an_absurd_slot_jitter_saturates_instead_of_overflowing() {
        // ADR 0039 #9: `slot_jitter` comes from config; `2 * j + 1` overflowed.
        let p = SchedParams {
            slot_jitter: Duration::from_millis(u64::MAX / 2 + 1),
            ..SchedParams::v0()
        };
        let mut rng = ChaCha8Rng::seed_from_u64(5);
        let rx_done = Instant::from_millis(1_000);
        for _ in 0..10 {
            assert!(responder_tx_at(rx_done, ResponderKind::Shore, &p, &mut rng) >= rx_done);
        }
    }

    #[test]
    fn rx_window_is_200_to_1500_ms_after_tx_end() {
        let p = SchedParams::v0();
        let end = Instant::from_millis(5_000);
        assert_eq!(
            rx_window(end, &p),
            (Instant::from_millis(5_200), Instant::from_millis(6_500))
        );
    }

    #[test]
    fn jitter_endpoints_and_zero_spread() {
        let mut rng = ChaCha8Rng::seed_from_u64(5);
        let (mut lo, mut hi) = (u64::MAX, 0);
        for _ in 0..5000 {
            let d = jittered(Duration::from_millis(1000), 100, &mut rng).as_millis();
            lo = lo.min(d);
            hi = hi.max(d);
        }
        assert_eq!((lo, hi), (900, 1100));
        assert_eq!(
            jittered(Duration::from_millis(5), 100, &mut rng),
            Duration::from_millis(5),
            "spread rounds to zero"
        );
        assert_eq!(
            jittered(Duration::from_secs(10), 0, &mut rng),
            Duration::from_secs(10)
        );
    }

    #[test]
    fn critical_floor_applies_in_test_mode_and_keeps_longer_intervals() {
        // Spec 7.8: test mode is 2 s, but the critical-battery floor still applies.
        let p = SchedParams::v0();
        assert_eq!(base_interval(State::Idle, 4, 5, true, &p).as_secs(), 60);
        assert_eq!(base_interval(State::Sos, 4, 5, true, &p).as_secs(), 10);
        // A floor never shortens an interval that is already longer.
        let slow = SchedParams {
            interval: [Duration::from_secs(120); 6],
            ..p
        };
        assert_eq!(
            base_interval(State::Riding, 4, 5, false, &slow).as_secs(),
            120
        );
        assert_eq!(base_interval(State::Sos, 0, 5, false, &slow).as_secs(), 120);
    }

    #[test]
    fn responder_slots_fit_one_rx_window() {
        let p = SchedParams::v0();
        let mut rng = ChaCha8Rng::seed_from_u64(2);
        let rx_done = Instant::from_millis(10_000);
        let seen_airtime = Duration::from_millis(52);
        let (open, close) = rx_window(rx_done, &p);
        for _ in 0..1000 {
            let shore = responder_tx_at(rx_done, ResponderKind::Shore, &p, &mut rng);
            let mobile = responder_tx_at(rx_done, ResponderKind::Mobile, &p, &mut rng);
            assert!(shore >= open && shore + seen_airtime <= close);
            assert!(mobile >= open && mobile + seen_airtime <= close);
            // Never overlapping: shore ends before mobile starts.
            assert!(shore + seen_airtime < mobile);
        }
    }
}

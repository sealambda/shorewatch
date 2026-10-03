//! Transmit scheduling (7.1, 7.6): interval per state, jitter from an
//! injected RNG, RX window timing and responder slots.

use rand_core::Rng;

use crate::frame::ResponderKind;
use crate::params::SchedParams;
use crate::state::State;
use crate::time::{Duration, Instant};

/// Battery reading as carried on air: percent, 255 = unknown.
pub type BatteryPct = u8;

/// Nominal beacon interval for `state`, after the test-mode and battery rules.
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
    let span = spread.saturating_mul(2).saturating_add(1);
    let offset = rng.next_u64() % span;
    Duration::from_millis(ms.saturating_sub(spread).saturating_add(offset))
}

/// Uniform random duration in `[0, max]`.
pub fn uniform(max: Duration, rng: &mut impl Rng) -> Duration {
    let span = max.as_millis().saturating_add(1);
    Duration::from_millis(rng.next_u64() % span)
}

/// RX window after a transmission in ALERT or SOS: `(from, until)`.
pub fn rx_window(tx_end: Instant, p: &SchedParams) -> (Instant, Instant) {
    (tx_end + p.rx_open_after, tx_end + p.rx_close_after)
}

/// Responder slot delay after the received frame's `rx_done`, without jitter.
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
    let base = slot_delay(kind, p);
    let j = p.slot_jitter.as_millis();
    let offset = rng.next_u64() % (2 * j + 1);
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
            [30, 10, 10, 10, 5, 5]
        );
    }

    #[test]
    fn critical_battery_stretches_intervals() {
        let p = SchedParams::v0();
        assert_eq!(base_interval(State::Riding, 4, 5, false, &p).as_secs(), 60);
        assert_eq!(base_interval(State::Alert, 4, 5, false, &p).as_secs(), 60);
        assert_eq!(base_interval(State::Sos, 4, 5, false, &p).as_secs(), 10);
        // 5% is not below 5%; unknown battery never stretches.
        assert_eq!(base_interval(State::Riding, 5, 5, false, &p).as_secs(), 10);
        assert_eq!(
            base_interval(State::Riding, 255, 5, false, &p).as_secs(),
            10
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

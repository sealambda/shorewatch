//! Rolling-window airtime ledger (spec 5, 7.6, 8), shared by the tag
//! scheduler and the modem firmware.
//!
//! Airtime is summed into `N` buckets of `window / (N - 1)` each. The
//! reported usage is the sum of the last `N` buckets, which always covers the
//! whole rolling window, so the ledger can over-count by at most one bucket
//! but never under-counts (ADR 0004). Times are microseconds.
//!
//! The guarantee needs time that never goes backwards across calls: a record
//! reuses the slot of the bucket one window older, so a later query at an
//! earlier time could miss that bucket's airtime. The tag and the modem both
//! call with a monotonic clock.

/// Default bucket count: 61 buckets of 60 s for a one-hour window.
pub const DEFAULT_BUCKETS: usize = 61;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Bucket {
    index: u64,
    used_us: u64,
}

/// Airtime ledger over a rolling window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DutyLedger<const N: usize = DEFAULT_BUCKETS> {
    bucket_us: u64,
    budget_us: u64,
    buckets: [Bucket; N],
}

impl<const N: usize> DutyLedger<N> {
    /// `window_us` rolling window, `budget_us` airtime allowed within it.
    #[must_use]
    pub fn new(window_us: u64, budget_us: u64) -> Self {
        let spans = (N as u64).saturating_sub(1).max(1);
        Self {
            bucket_us: window_us.div_ceil(spans).max(1),
            budget_us,
            buckets: [Bucket::default(); N],
        }
    }

    /// One hour, `permille` duty cycle (100 = 10%).
    #[must_use]
    pub fn hourly(permille: u64) -> Self {
        let window = 3_600_000_000;
        Self::new(window, window.saturating_mul(permille) / 1000)
    }

    #[must_use]
    pub fn budget_us(&self) -> u64 {
        self.budget_us
    }

    /// Lowers (never raises) the budget, as the modem host may (8).
    pub fn lower_budget(&mut self, budget_us: u64) {
        self.budget_us = self.budget_us.min(budget_us);
    }

    #[expect(
        clippy::arithmetic_side_effects,
        reason = "`new` makes bucket_us at least 1"
    )]
    fn index_of(&self, t_us: u64) -> u64 {
        t_us / self.bucket_us
    }

    #[allow(
        clippy::cast_possible_truncation,
        reason = "the remainder is below N, which is a usize"
    )]
    #[expect(clippy::arithmetic_side_effects, reason = "the divisor is at least 1")]
    fn slot(index: u64) -> usize {
        (index % (N as u64).max(1)) as usize
    }

    /// Airtime used in the buckets that cover the window ending at `now_us`.
    #[must_use]
    pub fn used_us(&self, now_us: u64) -> u64 {
        self.used_at_index(self.index_of(now_us))
    }

    fn used_at_index(&self, cur: u64) -> u64 {
        let oldest = cur.saturating_sub((N as u64).saturating_sub(1));
        self.buckets
            .iter()
            .filter(|b| b.index >= oldest && b.index <= cur && b.used_us > 0)
            .map(|b| b.used_us)
            .sum()
    }

    #[must_use]
    pub fn can_transmit(&self, now_us: u64, airtime_us: u64) -> bool {
        self.used_us(now_us).saturating_add(airtime_us) <= self.budget_us
    }

    /// Charges `airtime_us` at `now_us`. Callers check `can_transmit` first;
    /// the modem records actual airtime after `TX_DONE`. `now_us` must not be
    /// earlier than any earlier call's time (see the module docs).
    pub fn record(&mut self, now_us: u64, airtime_us: u64) {
        let idx = self.index_of(now_us);
        let slot = Self::slot(idx);
        if let Some(b) = self.buckets.get_mut(slot) {
            if b.index != idx {
                *b = Bucket {
                    index: idx,
                    used_us: 0,
                };
            }
            b.used_us = b.used_us.saturating_add(airtime_us);
        }
    }

    /// Earliest time ≥ `now_us` at which `airtime_us` fits, or `None` if it
    /// never can (larger than the whole budget).
    #[must_use]
    pub fn next_allowed(&self, now_us: u64, airtime_us: u64) -> Option<u64> {
        if airtime_us > self.budget_us {
            return None;
        }
        if self.can_transmit(now_us, airtime_us) {
            return Some(now_us);
        }
        let cur = self.index_of(now_us);
        (1..=N as u64).find_map(|k| {
            let idx = cur.saturating_add(k);
            (self.used_at_index(idx).saturating_add(airtime_us) <= self.budget_us)
                .then(|| idx.saturating_mul(self.bucket_us))
        })
    }

    /// Share of the budget used, per mille (for STATUS and metrics).
    #[must_use]
    pub fn used_permille_of_window(&self, now_us: u64) -> u64 {
        let window = self.bucket_us.saturating_mul((N as u64).saturating_sub(1));
        self.used_us(now_us)
            .saturating_mul(1000)
            .checked_div(window)
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000;

    #[test]
    fn enforces_ten_percent_per_hour() {
        let mut l: DutyLedger = DutyLedger::hourly(100);
        assert_eq!(l.budget_us(), 360 * S);
        // 1 s frames back-to-back fill 360 s, then block.
        let mut t = 0;
        let mut sent = 0;
        while l.can_transmit(t, S) && sent <= 3600 {
            l.record(t, S);
            sent += 1;
            t += S;
        }
        assert_eq!(sent, 360);
        // Budget frees up only after the first bucket ages out (≈ 1 h later).
        let next = l.next_allowed(t, S).unwrap();
        assert!((3600 * S..=3660 * S).contains(&next), "{next}");
        assert!(l.can_transmit(next, S));
    }

    #[test]
    fn lower_budget_never_raises() {
        let mut l: DutyLedger = DutyLedger::hourly(100);
        l.lower_budget(100 * S);
        l.lower_budget(1000 * S);
        assert_eq!(l.budget_us(), 100 * S);
    }

    #[test]
    fn a_frame_of_exactly_the_whole_budget_fits() {
        // The limit is "≤ 10%": airtime equal to the budget is allowed.
        let l: DutyLedger<4> = DutyLedger::new(30 * S, 3 * S);
        assert!(l.can_transmit(5, 3 * S));
        assert_eq!(l.next_allowed(5, 3 * S), Some(5));
        assert_eq!(l.next_allowed(5, 3 * S + 1), None);
    }

    #[test]
    fn used_permille_reports_share_of_the_window() {
        let mut l: DutyLedger = DutyLedger::hourly(100);
        assert_eq!(l.used_permille_of_window(0), 0);
        l.record(0, 360 * S);
        assert_eq!(l.used_permille_of_window(S), 100);
        l.record(S, 36 * S);
        assert_eq!(l.used_permille_of_window(2 * S), 110);
        // Ages out with the window.
        assert_eq!(l.used_permille_of_window(3700 * S), 0);
        let mut small: DutyLedger<4> = DutyLedger::new(30 * S, 3 * S);
        small.record(0, 3 * S);
        assert_eq!(small.used_permille_of_window(0), 100);
        // A single bucket spans no window: report 0 rather than divide by zero.
        let mut one: DutyLedger<1> = DutyLedger::new(30 * S, 3 * S);
        one.record(0, S);
        assert_eq!(one.used_permille_of_window(0), 0);
    }

    #[test]
    fn usage_counts_the_window_and_forgets_older_buckets() {
        let mut l: DutyLedger<4> = DutyLedger::new(30 * S, 3 * S);
        // Buckets of 10 s; usage covers the current and previous three.
        l.record(0, S);
        l.record(10 * S, S);
        assert_eq!(l.used_us(15 * S), 2 * S);
        assert_eq!(l.used_us(39 * S), 2 * S);
        assert_eq!(l.used_us(40 * S), S);
        assert_eq!(l.used_us(50 * S), 0);
        // Time running backwards never counts future buckets.
        assert_eq!(l.used_us(5 * S), S);
        // The slot is reused for a new bucket index, not summed into.
        l.record(40 * S, S);
        assert_eq!(l.used_us(40 * S), 2 * S);
        assert!(!l.can_transmit(40 * S, 2 * S));
        assert_eq!(l.next_allowed(40 * S, 2 * S), Some(50 * S));
    }

    #[test]
    fn oversized_frame_never_fits() {
        let l: DutyLedger<4> = DutyLedger::new(30 * S, 3 * S);
        assert_eq!(l.next_allowed(0, 4 * S), None);
        assert_eq!(l.next_allowed(7, S), Some(7));
    }
}

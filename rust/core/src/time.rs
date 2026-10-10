//! Millisecond time base used by the tag application and the simulator.
//!
//! `Instant` counts milliseconds from an arbitrary epoch (boot on firmware,
//! scenario start in the simulator). All arithmetic saturates, so time maths
//! can never panic on firmware paths.

use core::ops::{Add, Sub};

/// A point in time, in milliseconds since an arbitrary epoch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Instant(pub u64);

/// A span of time in milliseconds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Duration(pub u64);

impl Instant {
    pub const ZERO: Instant = Instant(0);

    #[must_use]
    pub const fn from_millis(ms: u64) -> Self {
        Instant(ms)
    }

    #[must_use]
    pub const fn from_secs(s: u64) -> Self {
        Instant(s.saturating_mul(1000))
    }

    #[must_use]
    pub const fn as_millis(self) -> u64 {
        self.0
    }

    /// Microseconds, as used by the modem clock.
    #[must_use]
    pub const fn as_micros(self) -> u64 {
        self.0.saturating_mul(1000)
    }

    /// Time elapsed from `earlier` to `self`, zero if `earlier` is later.
    #[must_use]
    pub const fn saturating_since(self, earlier: Instant) -> Duration {
        Duration(self.0.saturating_sub(earlier.0))
    }

    #[must_use]
    pub const fn saturating_add(self, d: Duration) -> Instant {
        Instant(self.0.saturating_add(d.0))
    }

    #[must_use]
    pub const fn saturating_sub(self, d: Duration) -> Instant {
        Instant(self.0.saturating_sub(d.0))
    }
}

impl Duration {
    pub const ZERO: Duration = Duration(0);

    #[must_use]
    pub const fn from_millis(ms: u64) -> Self {
        Duration(ms)
    }

    #[must_use]
    pub const fn from_secs(s: u64) -> Self {
        Duration(s.saturating_mul(1000))
    }

    #[must_use]
    pub const fn as_millis(self) -> u64 {
        self.0
    }

    #[must_use]
    pub const fn as_secs(self) -> u64 {
        self.0 / 1000
    }
}

impl Add<Duration> for Instant {
    type Output = Instant;
    fn add(self, rhs: Duration) -> Instant {
        self.saturating_add(rhs)
    }
}

impl Sub<Duration> for Instant {
    type Output = Instant;
    fn sub(self, rhs: Duration) -> Instant {
        self.saturating_sub(rhs)
    }
}

impl Sub<Instant> for Instant {
    type Output = Duration;
    fn sub(self, rhs: Instant) -> Duration {
        self.saturating_since(rhs)
    }
}

impl Add<Duration> for Duration {
    type Output = Duration;
    fn add(self, rhs: Duration) -> Duration {
        Duration(self.0.saturating_add(rhs.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_and_conversions() {
        assert_eq!(Instant::from_secs(3).as_millis(), 3000);
        assert_eq!(Instant::from_millis(1500).as_millis(), 1500);
        assert_eq!(Instant::from_millis(1500).as_micros(), 1_500_000);
        assert_eq!(Duration::from_secs(2).as_millis(), 2000);
        assert_eq!(Duration::from_millis(2999).as_secs(), 2);
        assert_eq!(Duration::from_millis(3000).as_secs(), 3);
        assert_eq!(Instant::ZERO.as_millis(), 0);
        assert_eq!(Duration::ZERO.as_millis(), 0);
    }

    #[test]
    fn arithmetic_saturates() {
        let t = Instant::from_secs(10);
        assert_eq!(t + Duration::from_secs(5), Instant::from_secs(15));
        assert_eq!(t - Duration::from_secs(4), Instant::from_secs(6));
        assert_eq!(t - Duration::from_secs(40), Instant::ZERO);
        assert_eq!(t - Instant::from_secs(3), Duration::from_secs(7));
        assert_eq!(Instant::from_secs(3) - t, Duration::ZERO);
        assert_eq!(
            t.saturating_since(Instant::from_secs(4)),
            Duration::from_secs(6)
        );
        assert_eq!(
            t.saturating_add(Duration::from_millis(1)).as_millis(),
            10_001
        );
        assert_eq!(
            t.saturating_sub(Duration::from_millis(1)).as_millis(),
            9_999
        );
        assert_eq!(
            Duration::from_secs(1) + Duration::from_millis(250),
            Duration::from_millis(1250)
        );
        let max = Instant(u64::MAX);
        assert_eq!(max + Duration::from_secs(1), max);
        assert_eq!(max.as_micros(), u64::MAX);
        assert_eq!(Instant::from_secs(u64::MAX), max);
        assert_eq!(Duration::from_secs(u64::MAX), Duration(u64::MAX));
        assert_eq!(Duration(u64::MAX) + Duration(1), Duration(u64::MAX));
    }
}

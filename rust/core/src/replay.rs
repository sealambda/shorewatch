//! Per-sender sequence window for receivers (spec 6.5).
//!
//! Keeps the highest seq seen plus a 64-entry bitmap of the 64 seqs below it
//! (bit `i` set ⇔ seq `highest - (i + 1)` was seen). Accepts a higher seq
//! (forward jumps up to 2^20) or an unseen seq up to 64 behind; drops
//! duplicates.

use core::cmp::Ordering;

/// Largest forward jump accepted (6.5).
pub const MAX_FORWARD_JUMP: u32 = 1 << 20;
/// How far behind the highest seq a late frame may arrive.
pub const WINDOW: u32 = 64;

/// Outcome of checking a sequence number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Verdict {
    /// New frame. `gap` is the number of seqs skipped when it advanced the
    /// window (0 for in-order or late frames), for delivery-ratio statistics.
    Accept { advanced: bool, gap: u32 },
    /// Already seen: drop, but the caller may still record its RSSI.
    Duplicate,
    /// More than 64 behind the highest seq.
    TooOld,
    /// More than 2^20 ahead of the highest seq.
    TooFarAhead,
}

impl Verdict {
    #[must_use]
    pub const fn is_accept(self) -> bool {
        matches!(self, Verdict::Accept { .. })
    }
}

/// Replay window for one sender. Persisted by the station as
/// (`highest`, `bitmap`) in `devices.last_seq` / `devices.seq_bitmap`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ReplayWindow {
    highest: Option<u32>,
    bitmap: u64,
}

impl ReplayWindow {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            highest: None,
            bitmap: 0,
        }
    }

    /// Restores a persisted window.
    #[must_use]
    pub const fn from_parts(highest: u32, bitmap: u64) -> Self {
        Self {
            highest: Some(highest),
            bitmap,
        }
    }

    #[must_use]
    pub const fn highest(&self) -> Option<u32> {
        self.highest
    }

    #[must_use]
    pub const fn bitmap(&self) -> u64 {
        self.bitmap
    }

    /// Classifies `seq` without updating the window.
    #[must_use]
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "each subtraction follows the comparison that orders it, and 1 <= behind <= 64 bounds the shift"
    )]
    pub fn check(&self, seq: u32) -> Verdict {
        let Some(h) = self.highest else {
            return Verdict::Accept {
                advanced: true,
                gap: 0,
            };
        };
        match seq.cmp(&h) {
            Ordering::Greater => {
                let d = seq - h;
                if d > MAX_FORWARD_JUMP {
                    Verdict::TooFarAhead
                } else {
                    Verdict::Accept {
                        advanced: true,
                        gap: d - 1,
                    }
                }
            }
            Ordering::Equal => Verdict::Duplicate,
            Ordering::Less => {
                let behind = h - seq;
                if behind > WINDOW {
                    Verdict::TooOld
                } else if self.bitmap & (1u64 << (behind - 1)) != 0 {
                    Verdict::Duplicate
                } else {
                    Verdict::Accept {
                        advanced: false,
                        gap: 0,
                    }
                }
            }
        }
    }

    /// Classifies `seq` and records it if accepted.
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "seq > h, or seq < h for an accepted seq at most 64 behind"
    )]
    pub fn accept(&mut self, seq: u32) -> Verdict {
        let v = self.check(seq);
        if v.is_accept() {
            match self.highest {
                None => {
                    self.highest = Some(seq);
                    self.bitmap = 0;
                }
                Some(h) if seq > h => {
                    let d = seq - h;
                    // Old highest becomes `d` behind: bit d-1.
                    self.bitmap = self.bitmap.checked_shl(d).unwrap_or(0)
                        | 1u64.checked_shl(d - 1).unwrap_or(0);
                    self.highest = Some(seq);
                }
                Some(h) => {
                    self.bitmap |= 1u64 << (h - seq - 1);
                }
            }
        }
        v
    }
}

/// A small fixed table of replay windows keyed by sender ID, evicting the
/// least recently updated entry. Used by tags to vet SEEN senders.
#[derive(Clone, Debug)]
pub struct ReplayTable<const N: usize> {
    entries: [(u32, ReplayWindow, u32); N],
    clock: u32,
}

impl<const N: usize> Default for ReplayTable<N> {
    fn default() -> Self {
        Self {
            entries: [(0, ReplayWindow::new(), 0); N],
            clock: 0,
        }
    }
}

impl<const N: usize> ReplayTable<N> {
    pub fn accept(&mut self, src_id: u32, seq: u32) -> Verdict {
        self.clock = self.clock.wrapping_add(1);
        let clock = self.clock;
        if let Some(e) = self
            .entries
            .iter_mut()
            .find(|e| e.0 == src_id && src_id != 0)
        {
            let v = e.1.accept(seq);
            e.2 = clock;
            return v;
        }
        let Some(victim) = self
            .entries
            .iter_mut()
            .min_by_key(|e| if e.0 == 0 { 0 } else { e.2.max(1) })
        else {
            return Verdict::TooOld;
        };
        *victim = (src_id, ReplayWindow::new(), clock);
        victim.1.accept(seq)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_frame_accepted() {
        let mut w = ReplayWindow::new();
        assert!(w.accept(1000).is_accept());
        assert_eq!(w.accept(1000), Verdict::Duplicate);
    }

    #[test]
    fn in_order_late_and_duplicates() {
        let mut w = ReplayWindow::new();
        w.accept(10);
        assert_eq!(
            w.accept(13),
            Verdict::Accept {
                advanced: true,
                gap: 2
            }
        );
        assert_eq!(w.accept(10), Verdict::Duplicate);
        assert_eq!(
            w.accept(11),
            Verdict::Accept {
                advanced: false,
                gap: 0
            }
        );
        assert_eq!(w.accept(11), Verdict::Duplicate);
        assert!(w.accept(12).is_accept());
        assert_eq!(w.accept(12), Verdict::Duplicate);
    }

    #[test]
    fn window_edges() {
        let mut w = ReplayWindow::from_parts(1000, 0);
        assert!(w.accept(1000 - 64).is_accept());
        assert_eq!(w.accept(1000 - 65), Verdict::TooOld);
        assert_eq!(w.accept(1000 + MAX_FORWARD_JUMP + 1), Verdict::TooFarAhead);
        assert!(w.accept(1000 + MAX_FORWARD_JUMP).is_accept());
        // Old window is gone after a big jump.
        assert_eq!(w.accept(1000), Verdict::TooOld);
    }

    #[test]
    fn jump_of_exactly_64_keeps_old_highest() {
        let mut w = ReplayWindow::from_parts(100, 0);
        w.accept(164);
        assert_eq!(w.accept(100), Verdict::Duplicate);
        w.accept(229); // 65 ahead: old highest (164) falls at bit 64 → gone
        assert_eq!(w.accept(164), Verdict::TooOld);
    }

    #[test]
    fn persisted_parts_layout() {
        // The station persists (highest, bitmap); bit i ⇔ seq highest - (i + 1).
        let w = ReplayWindow::new();
        assert_eq!(w.highest(), None);
        assert_eq!(w.bitmap(), 0);
        let w = ReplayWindow::from_parts(1000, 0xA5);
        assert_eq!(w.highest(), Some(1000));
        assert_eq!(w.bitmap(), 0xA5);
        let mut w = ReplayWindow::new();
        w.accept(100);
        assert_eq!((w.highest(), w.bitmap()), (Some(100), 0));
        w.accept(103);
        // 100 is now 3 behind: bit 2.
        assert_eq!((w.highest(), w.bitmap()), (Some(103), 0b100));
        w.accept(102);
        assert_eq!((w.highest(), w.bitmap()), (Some(103), 0b101));
        w.accept(104);
        assert_eq!((w.highest(), w.bitmap()), (Some(104), 0b1011));
        w.accept(104 - 64);
        assert_eq!(w.bitmap(), 0b1011 | (1 << 63));
        // Rejected seqs leave the window untouched.
        let before = w;
        assert_eq!(w.accept(104), Verdict::Duplicate);
        assert_eq!(w.accept(104 - 65), Verdict::TooOld);
        assert_eq!(w.accept(104 + MAX_FORWARD_JUMP + 1), Verdict::TooFarAhead);
        assert_eq!(w, before);
    }

    #[test]
    fn restored_window_rejects_what_it_had_seen() {
        let w = ReplayWindow::from_parts(500, 0b11);
        assert_eq!(w.check(500), Verdict::Duplicate);
        assert_eq!(w.check(499), Verdict::Duplicate);
        assert_eq!(w.check(498), Verdict::Duplicate);
        assert_eq!(
            w.check(497),
            Verdict::Accept {
                advanced: false,
                gap: 0
            }
        );
        assert_eq!(
            w.check(501),
            Verdict::Accept {
                advanced: true,
                gap: 0
            }
        );
    }

    #[test]
    fn table_evicts_lru() {
        let mut t: ReplayTable<2> = ReplayTable::default();
        assert!(t.accept(0xF0_0001, 5).is_accept());
        assert!(t.accept(0xF1_0001, 9).is_accept());
        assert_eq!(t.accept(0xF0_0001, 5), Verdict::Duplicate);
        // Evicts 0xF10001 (least recently used).
        assert!(t.accept(0xF1_0002, 1).is_accept());
        assert_eq!(t.accept(0xF0_0001, 5), Verdict::Duplicate);
        assert!(t.accept(0xF1_0001, 9).is_accept());
    }
}

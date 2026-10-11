//! SOS button debouncing and press classification (spec 7.5, 7.8).
//!
//! Short press < 1 s = cancel; a release from 1 s to under 3 s = `Hold1s`,
//! the rider's OK in ALERT. While one hold continues, `Hold3s` is emitted once
//! at 3 s and `Hold10s` once at 10 s, and its release emits nothing. One press
//! therefore emits one of `Short`, `Hold1s` or `Hold3s` (ADR 0039).

use beacon_core::state::Press;

/// Timing thresholds (milliseconds).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ButtonTiming {
    pub debounce_ms: u64,
    pub short_max_ms: u64,
    pub sos_hold_ms: u64,
    pub cancel_hold_ms: u64,
}

impl Default for ButtonTiming {
    fn default() -> Self {
        Self {
            debounce_ms: 30,
            short_max_ms: 1000,
            sos_hold_ms: 3000,
            cancel_hold_ms: 10_000,
        }
    }
}

/// Debounced classifier. Feed it the raw level on every edge and on every
/// [`ButtonClassifier::next_poll`] deadline.
#[derive(Clone, Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "raw and debounced levels plus two once-per-press latches: independent facts, not one state"
)]
pub struct ButtonClassifier {
    t: ButtonTiming,
    raw: bool,
    raw_since: u64,
    stable: bool,
    pressed_at: u64,
    emitted_sos: bool,
    emitted_cancel: bool,
}

impl ButtonClassifier {
    #[must_use]
    pub fn new(t: ButtonTiming) -> Self {
        Self {
            t,
            raw: false,
            raw_since: 0,
            stable: false,
            pressed_at: 0,
            emitted_sos: false,
            emitted_cancel: false,
        }
    }

    /// The raw level last fed to `sample`: the button task waits for the
    /// opposite level, so an edge that settles between sampling and arming
    /// the wait is not missed.
    #[must_use]
    pub fn raw_pressed(&self) -> bool {
        self.raw
    }

    /// `pressed` is the raw (active) level at `now_ms`.
    pub fn sample(&mut self, now_ms: u64, pressed: bool) -> Option<Press> {
        if pressed != self.raw {
            self.raw = pressed;
            self.raw_since = now_ms;
            return None;
        }
        let settled = now_ms.saturating_sub(self.raw_since) >= self.t.debounce_ms;
        if settled && self.raw != self.stable {
            self.stable = self.raw;
            if self.stable {
                self.pressed_at = self.raw_since;
                self.emitted_sos = false;
                self.emitted_cancel = false;
            } else {
                let held = self.raw_since.saturating_sub(self.pressed_at);
                if self.emitted_sos {
                    return None;
                }
                return Some(if held < self.t.short_max_ms {
                    Press::Short
                } else {
                    Press::Hold1s
                });
            }
        }
        if self.stable {
            let held = now_ms.saturating_sub(self.pressed_at);
            if !self.emitted_sos && held >= self.t.sos_hold_ms {
                self.emitted_sos = true;
                return Some(Press::Hold3s);
            }
            if !self.emitted_cancel && held >= self.t.cancel_hold_ms {
                self.emitted_cancel = true;
                return Some(Press::Hold10s);
            }
        }
        None
    }

    /// When the caller must sample again even without an edge, if ever.
    #[must_use]
    pub fn next_poll(&self) -> Option<u64> {
        if self.raw != self.stable {
            return Some(self.raw_since + self.t.debounce_ms);
        }
        if !self.stable {
            return None;
        }
        if !self.emitted_sos {
            Some(self.pressed_at + self.t.sos_hold_ms)
        } else if !self.emitted_cancel {
            Some(self.pressed_at + self.t.cancel_hold_ms)
        } else {
            None
        }
    }
}

/// Keeps the press that woke the tag from soft off (ADR 0057) away from the
/// classifier. Waking takes a 3 s hold, so without this gate the still-held
/// button would reach the classifier as `Hold3s` and raise SOS at every
/// wake-up. The gate opens at the first released sample.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WakeGate {
    open: bool,
}

impl WakeGate {
    #[must_use]
    pub fn new(woke_by_button: bool) -> Self {
        Self {
            open: !woke_by_button,
        }
    }

    /// Whether a sample may reach the classifier.
    pub fn pass(&mut self, pressed: bool) -> bool {
        if !pressed {
            self.open = true;
        }
        self.open
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Drives the classifier like the firmware task: edges plus deadlines.
    fn run(edges: &[(u64, bool)], until: u64) -> Vec<(u64, Press)> {
        let mut c = ButtonClassifier::new(ButtonTiming::default());
        let mut out = Vec::new();
        let mut level = false;
        let mut i = 0;
        let mut now = 0;
        while now <= until {
            let next_edge = edges.get(i).map(|e| e.0);
            let next_poll = c.next_poll();
            let next = [next_edge, next_poll].into_iter().flatten().min();
            let Some(t) = next else { break };
            if t > until {
                break;
            }
            now = t;
            if next_edge == Some(t) {
                level = edges[i].1;
                i += 1;
            }
            if let Some(p) = c.sample(now, level) {
                out.push((now, p));
            }
        }
        out
    }

    #[test]
    fn short_press() {
        assert_eq!(
            run(&[(100, true), (400, false)], 5000),
            vec![(430, Press::Short)]
        );
    }

    #[test]
    fn bounce_is_ignored() {
        let edges = [
            (100, true),
            (105, false),
            (110, true),
            (600, false),
            (602, true),
            (604, false),
        ];
        assert_eq!(run(&edges, 5000), vec![(634, Press::Short)]);
    }

    #[test]
    fn a_one_to_three_second_press_is_hold1s_on_release() {
        assert_eq!(
            run(&[(0, true), (2000, false)], 5000),
            vec![(2030, Press::Hold1s)]
        );
        // The bounds: just under 1 s is Short, exactly 1 s is Hold1s, and
        // a release that settles before 3 s is still Hold1s.
        assert_eq!(
            run(&[(0, true), (999, false)], 5000),
            vec![(1029, Press::Short)]
        );
        assert_eq!(
            run(&[(0, true), (1000, false)], 5000),
            vec![(1030, Press::Hold1s)]
        );
        assert_eq!(
            run(&[(0, true), (2950, false)], 5000),
            vec![(2980, Press::Hold1s)]
        );
    }

    #[test]
    fn three_second_hold() {
        assert_eq!(
            run(&[(0, true), (3500, false)], 20_000),
            vec![(3000, Press::Hold3s)]
        );
    }

    #[test]
    fn continuous_ten_second_hold_emits_both() {
        // The state machine (spec 7.8) decides that this single hold must not
        // cancel the SOS it raised.
        assert_eq!(
            run(&[(0, true), (12_000, false)], 20_000),
            vec![(3000, Press::Hold3s), (10_000, Press::Hold10s)]
        );
    }

    #[test]
    fn the_wake_press_never_reaches_the_classifier() {
        let mut gate = WakeGate::new(true);
        let mut c = ButtonClassifier::new(ButtonTiming::default());
        let mut events = 0;
        // Held for 3.5 s after the wake (it took 3 s of holding to get here).
        for t in (0..3500).step_by(10) {
            if gate.pass(true) && c.sample(t, true).is_some() {
                events += 1;
            }
        }
        assert_eq!(events, 0);
        // Released: the gate opens and a later 3 s hold is SOS again.
        assert!(gate.pass(false));
        let _ = c.sample(3500, false);
        let mut got = None;
        for t in (4000..7200).step_by(10) {
            if gate.pass(true)
                && let Some(p) = c.sample(t, true)
            {
                got = Some(p);
            }
        }
        assert_eq!(got, Some(Press::Hold3s));
    }

    #[test]
    fn without_a_button_wake_the_gate_is_open() {
        let mut gate = WakeGate::new(false);
        assert!(gate.pass(true));
    }
}

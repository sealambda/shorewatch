//! Buzzer patterns (spec 7.5). Initial guesses, to be validated for
//! audibility in wind during M6/M8.

use beacon_core::state::Pattern;

/// One beep followed by silence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub on_ms: u16,
    pub off_ms: u16,
}

const fn s(on_ms: u16, off_ms: u16) -> Step {
    Step { on_ms, off_ms }
}

const SHORT: u16 = 120;
const GAP: u16 = 120;

const BEEP: Step = s(SHORT, GAP);
const LAST: Step = s(SHORT, 0);
const PRE_ALERT: [Step; 3] = [BEEP, BEEP, LAST];
const SOS_SENT: [Step; 1] = [s(1500, 0)];
const SEEN_RECEIVED: [Step; 2] = [BEEP, LAST];
const RESPONDER_COMING: [Step; 4] = [BEEP, BEEP, BEEP, LAST];
const CHIRP: [Step; 1] = [s(60, 0)];
const LOW_BATTERY: [Step; 1] = [LAST];
const NOT_READY: [Step; 3] = [s(600, 300), s(600, 300), s(600, 0)];
const NEARBY_DISTRESS: [Step; 2] = [s(800, 300), s(800, 0)];

/// The beep sequence for a pattern. Repetition (pre-alert every 5 s,
/// low battery every 60 s) is driven by `TagApp`, not here.
#[must_use]
pub fn steps(p: Pattern) -> &'static [Step] {
    match p {
        Pattern::PreAlert => &PRE_ALERT,               // 3 short beeps
        Pattern::SosSent => &SOS_SENT,                 // 1 long beep
        Pattern::SeenReceived => &SEEN_RECEIVED,       // 2 short beeps
        Pattern::ResponderComing => &RESPONDER_COMING, // 4 short beeps
        Pattern::Chirp => &CHIRP,                      // 1 short chirp
        Pattern::LowBattery => &LOW_BATTERY,           // 1 short beep
        Pattern::NotReady => &NOT_READY,               // 3 long beeps
        Pattern::NearbyDistress => &NEARBY_DISTRESS,   // 2 long beeps
    }
}

/// Total duration of a pattern in milliseconds.
#[must_use]
pub fn duration_ms(p: Pattern) -> u32 {
    steps(p)
        .iter()
        .map(|st| u32::from(st.on_ms) + u32::from(st.off_ms))
        .sum()
}

/// Priority when patterns overlap: higher interrupts lower.
#[must_use]
pub fn priority(p: Pattern) -> u8 {
    match p {
        Pattern::SosSent => 5,
        Pattern::ResponderComing => 4,
        Pattern::SeenReceived => 3,
        Pattern::PreAlert => 2,
        // Another rider's distress never drowns the rider's own warnings.
        Pattern::Chirp | Pattern::NearbyDistress => 1,
        // NotReady plays only while the app cannot run, so nothing competes.
        Pattern::LowBattery | Pattern::NotReady => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beep_counts_match_spec() {
        let n = |p| steps(p).len();
        assert_eq!(n(Pattern::PreAlert), 3);
        assert_eq!(n(Pattern::SosSent), 1);
        assert_eq!(n(Pattern::SeenReceived), 2);
        assert_eq!(n(Pattern::ResponderComing), 4);
        assert_eq!(n(Pattern::Chirp), 1);
        assert_eq!(n(Pattern::LowBattery), 1);
        assert_eq!(n(Pattern::NearbyDistress), 2);
        assert!(
            steps(Pattern::NearbyDistress)
                .iter()
                .all(|st| st.on_ms > 4 * SHORT),
            "nearby distress beeps are long (7.5)"
        );
        assert!(priority(Pattern::NearbyDistress) < priority(Pattern::PreAlert));
    }

    #[test]
    fn prealert_fits_its_5s_repeat() {
        assert!(duration_ms(Pattern::PreAlert) < 5000);
        assert!(
            steps(Pattern::SosSent)[0].on_ms > 4 * SHORT,
            "long beep is clearly long"
        );
    }
}

//! Tag status LED (spec 10.8, ADR 0127): what to show, by priority. `fw-tag`
//! owns the pins and the timers; the timings are `FirmwareParams` fields.

/// Something the status LED may show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    /// A frame left the radio (`TX_DONE`); `fix` is the tag's `fix_valid`.
    Frame { fix: bool },
    /// A CRC-valid packet was heard. Shown only where `Hold::show_heard`.
    Heard,
}

/// What holds the status LED, and what it shows besides frames.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hold {
    /// The tag cannot do its job: the fault pattern, nothing else.
    pub fault: bool,
    /// Rev B on the dock, charging: steady on, nothing else.
    pub charging: bool,
    /// Rev B in test mode: packets heard flash too (the kit shows them on
    /// its blue LED instead).
    pub show_heard: bool,
}

impl Hold {
    /// The steady level between flashes: on only while charging (and no fault).
    #[must_use]
    pub const fn steady_on(self) -> bool {
        self.charging && !self.fault
    }
}

/// How many flashes `req` gets under `hold`; 0 when a fault or charging
/// holds the LED, or a heard packet is not shown.
#[must_use]
pub const fn flashes(req: Request, hold: Hold) -> u8 {
    if hold.fault || hold.charging {
        return 0;
    }
    match req {
        Request::Frame { fix: true } => 1,
        Request::Frame { fix: false } => 2,
        Request::Heard => {
            if hold.show_heard {
                1
            } else {
                0
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUNNING: Hold = Hold {
        fault: false,
        charging: false,
        show_heard: false,
    };

    #[test]
    fn frames_flash_once_with_a_fix_twice_without() {
        assert_eq!(flashes(Request::Frame { fix: true }, RUNNING), 1);
        assert_eq!(flashes(Request::Frame { fix: false }, RUNNING), 2);
    }

    #[test]
    fn a_fault_or_charging_hides_frames() {
        for hold in [
            Hold {
                fault: true,
                ..RUNNING
            },
            Hold {
                charging: true,
                ..RUNNING
            },
        ] {
            assert_eq!(flashes(Request::Frame { fix: true }, hold), 0);
            assert_eq!(flashes(Request::Frame { fix: false }, hold), 0);
        }
    }

    #[test]
    fn heard_packets_flash_only_when_shown() {
        assert_eq!(flashes(Request::Heard, RUNNING), 0);
        let test_mode = Hold {
            show_heard: true,
            ..RUNNING
        };
        assert_eq!(flashes(Request::Heard, test_mode), 1);
        assert_eq!(
            flashes(
                Request::Heard,
                Hold {
                    charging: true,
                    ..test_mode
                }
            ),
            0
        );
    }

    #[test]
    fn steady_only_while_charging_without_a_fault() {
        assert!(!RUNNING.steady_on());
        let charging = Hold {
            charging: true,
            ..RUNNING
        };
        assert!(charging.steady_on());
        assert!(
            !Hold {
                fault: true,
                ..charging
            }
            .steady_on()
        );
    }
}

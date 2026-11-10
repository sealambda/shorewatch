//! Board and GNSS receiver selection (spec 21.7, ADR 0038): `board-wisblock`,
//! the RAK4631 reference kit and the default, or `board-rev-b`, the custom tag
//! board; and `gnss-l76k` (the kit's RAK12501, default) or `gnss-m10` (rev B's
//! MAX-M10S). Exactly one of each.

#[cfg(all(feature = "board-wisblock", feature = "board-rev-b"))]
compile_error!("select one board feature: board-wisblock or board-rev-b");
#[cfg(not(any(feature = "board-wisblock", feature = "board-rev-b")))]
compile_error!("select a board feature: board-wisblock or board-rev-b");
#[cfg(all(feature = "gnss-l76k", feature = "gnss-m10"))]
compile_error!("select one GNSS feature: gnss-l76k or gnss-m10");
#[cfg(not(any(feature = "gnss-l76k", feature = "gnss-m10")))]
compile_error!("select a GNSS feature: gnss-l76k or gnss-m10");

use beacon_core::state::Start;
use embassy_nrf::pac;
use embassy_nrf::uarte::Baudrate;
use fw_board::gnss::Receiver;

#[cfg(feature = "board-wisblock")]
pub use fw_board::rak4631::{BUZZER_FREQ_HZ, IMU_I2C_ADDR};
#[cfg(feature = "board-rev-b")]
pub use fw_board::tag_rev_b::{BUZZER_FREQ_HZ, IMU_I2C_ADDR};

/// The impact sensor's register plan. Kit: the RAK1904's LIS3DH. Rev B: the
/// LSM6DSVETR's wake-up function (ADR 0139).
#[cfg(feature = "board-wisblock")]
pub use fw_board::lis3dh as accel;
#[cfg(feature = "board-rev-b")]
pub use fw_board::lsm6dsv as accel;

/// Status LED polarity (spec 10.8). Kit: the RAK19007 LEDs are active high
/// ([RAK-BSP] `LED_STATE_ON 1`, `fw_board::rak4631::LED_GREEN`). Rev B: from the netlist.
#[cfg(feature = "board-wisblock")]
pub const LED_ACTIVE_LOW: bool = false;
#[cfg(feature = "board-rev-b")]
pub use fw_board::tag_rev_b::LED_ACTIVE_LOW;

#[cfg(feature = "board-wisblock")]
pub const NAME: &str = "wisblock";
#[cfg(feature = "board-rev-b")]
pub const NAME: &str = "rev-b";

/// The GNSS receiver this build links; nothing else of the other one.
#[cfg(feature = "gnss-l76k")]
pub type Gnss = fw_board::gnss::L76k;
#[cfg(feature = "gnss-m10")]
pub type Gnss = fw_board::gnss::M10;

/// `Gnss::BAUD` as a UARTE setting; an unsupported rate fails the build.
#[allow(
    clippy::panic,
    reason = "const evaluation: a compile error, never a runtime panic"
)]
pub const GNSS_BAUD: Baudrate = match Gnss::BAUD {
    9600 => Baudrate::Baud9600,
    38_400 => Baudrate::Baud38400,
    _ => panic!("add the GNSS baud rate to board::GNSS_BAUD"),
};

/// Why the nRF52840 started (POWER.RESETREAS, nRF52840 PS v1.8 5.3.7.11).
#[derive(Clone, Copy, Debug, defmt::Format)]
pub struct StartReason {
    /// Woken from System OFF by the GPIO DETECT signal: the SOS button.
    pub button: bool,
    /// Woken from System OFF by VBUS rising: docked.
    pub vbus: bool,
    /// Watchdog, lockup or soft reset (`SCB::sys_reset`, the panic handler).
    pub fault: bool,
    pub raw: u32,
}

impl StartReason {
    /// What the retained state may resume after this start (spec 10.6). No
    /// bit set is a power-on or a brownout, which cannot be told apart; a
    /// RESET pin press counts as a power-on.
    pub fn start(self) -> Start {
        if self.vbus {
            Start::Docked
        } else if self.fault {
            Start::Fault
        } else {
            Start::PowerOn
        }
    }
}

/// Reads RESETREAS and clears it (a bit clears when 1 is written to it), so
/// the next start reports its own reason. Call once, early in `main`.
pub fn start_reason() -> StartReason {
    let r = pac::POWER.resetreas().read();
    pac::POWER.resetreas().write_value(r);
    StartReason {
        button: r.off(),
        vbus: r.vbus(),
        fault: r.dog() || r.lockup() || r.sreq(),
        raw: r.0,
    }
}

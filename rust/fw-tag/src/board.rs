//! Board and GNSS receiver selection (spec 21.7, ADR 0038): `board-wisblock`,
//! the RAK4631 reference kit and the default, or `board-rev-a`, the custom tag
//! board; and `gnss-l76k` (the kit's RAK12501, default) or `gnss-m10` (rev A/B's
//! MAX-M10S). Exactly one of each.

#[cfg(all(feature = "board-wisblock", feature = "board-rev-a"))]
compile_error!("select one board feature: board-wisblock or board-rev-a");
#[cfg(not(any(feature = "board-wisblock", feature = "board-rev-a")))]
compile_error!("select a board feature: board-wisblock or board-rev-a");
#[cfg(all(feature = "gnss-l76k", feature = "gnss-m10"))]
compile_error!("select one GNSS feature: gnss-l76k or gnss-m10");
#[cfg(not(any(feature = "gnss-l76k", feature = "gnss-m10")))]
compile_error!("select a GNSS feature: gnss-l76k or gnss-m10");

use embassy_nrf::uarte::Baudrate;
use fw_board::gnss::Receiver;

#[cfg(feature = "board-wisblock")]
pub use fw_board::rak4631::{BUZZER_FREQ_HZ, IMU_I2C_ADDR};
#[cfg(feature = "board-rev-a")]
pub use fw_board::tag_rev_a::{ACCEL_I2C_ADDR as IMU_I2C_ADDR, BUZZER_FREQ_HZ};

#[cfg(feature = "board-wisblock")]
pub const NAME: &str = "wisblock";
#[cfg(feature = "board-rev-a")]
pub const NAME: &str = "rev-a";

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

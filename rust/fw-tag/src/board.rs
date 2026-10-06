//! Board selection (spec 21.7): `board-wisblock`, the RAK4631 reference kit
//! and the default, or `board-rev-a`, the custom tag board. Exactly one.

#[cfg(all(feature = "board-wisblock", feature = "board-rev-a"))]
compile_error!("select one board feature: board-wisblock or board-rev-a");
#[cfg(not(any(feature = "board-wisblock", feature = "board-rev-a")))]
compile_error!("select a board feature: board-wisblock or board-rev-a");

#[cfg(feature = "board-wisblock")]
pub use fw_board::rak4631::{BUZZER_FREQ_HZ, IMU_I2C_ADDR};
#[cfg(feature = "board-rev-a")]
pub use fw_board::tag_rev_a::{ACCEL_I2C_ADDR as IMU_I2C_ADDR, BUZZER_FREQ_HZ};

#[cfg(feature = "board-wisblock")]
pub const NAME: &str = "wisblock";
#[cfg(feature = "board-rev-a")]
pub const NAME: &str = "rev-a";

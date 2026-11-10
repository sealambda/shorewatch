//! LSM6DSVETR (rev B) impact interrupt: the wake-up function on INT1 (ADR 0139).
//!
//! Register map from ST's LSM6DSV datasheet, DS13476 Rev 5
//! (<https://www.st.com/resource/en/datasheet/lsm6dsv.pdf>), section 9. It lists
//! only the order code LSM6DSVTR; that the E variant shares it is an open finding
//! (ADR 0139). The same interface as `lis3dh`, so `imu_task` takes either.
//!
//! - `CTRL1` (10h): `OP_MODE_XL` in bits 6..4 (111 normal), `ODR_XL` in 3..0 (0110 = 120 Hz), Table 50–51.
//! - `CTRL3` (12h): BDU bit 6, `IF_INC` bit 2 (auto-increment), Table 56.
//! - `CTRL8` (17h): `FS_XL` bits 1..0, 11 = ±16 g, Table 67; 0.488 mg/LSB at ±16 g (Table 3, `LA_So`).
//! - `INACTIVITY_DUR` (54h): `WU_INACT_THS_W` bits 6..4, 101 = 250 mg/LSB; `XL_INACT_ODR` 01 is the default, Table 145.
//! - `TAP_CFG0` (56h): LIR bit 0, latched interrupt, Table 149.
//! - `WAKE_UP_THS` (5Bh): `USR_OFF_ON_WU` bit 6 feeds the low-pass data (gravity included) to wake-up
//!   instead of high-pass data; `WK_THS` bits 5..0, Table 161.
//! - `FUNCTIONS_ENABLE` (50h): `INTERRUPTS_ENABLE` bit 7, Table 140.
//! - `MD1_CFG` (5Eh): `INT1_WU` bit 5, Table 168.
//! - `ALL_INT_SRC` (1Dh): `WU_IA` bit 1; reading it resets the latched interrupt (Table 80, `FUNCTIONS_ENABLE`
//!   `DIS_RST_LIR_ALL_INT` = 0).

pub const WHO_AM_I: u8 = 0x0F;
/// `WHO_AM_I` "fixed at 70h" (9.13).
pub const WHO_AM_I_VALUE: u8 = 0x70;
pub const CTRL1: u8 = 0x10;
pub const CTRL2: u8 = 0x11;
pub const CTRL3: u8 = 0x12;
pub const CTRL8: u8 = 0x17;
pub const ALL_INT_SRC: u8 = 0x1D;
/// `ALL_INT_SRC` bit 1, `WU_IA`: a wake-up event was detected.
pub const ALL_INT_SRC_WU_IA: u8 = 0x02;
pub const FUNCTIONS_ENABLE: u8 = 0x50;
pub const INACTIVITY_DUR: u8 = 0x54;
pub const TAP_CFG0: u8 = 0x56;
pub const WAKE_UP_THS: u8 = 0x5B;
pub const WAKE_UP_DUR: u8 = 0x5C;
pub const MD1_CFG: u8 = 0x5E;
/// `OUTX_L_A`; `IF_INC` walks the six bytes of X, Y, Z.
pub const OUTX_L_A: u8 = 0x28;

/// The register read after INT1: the interrupt source, which also releases the latch.
pub const INT_SRC: u8 = ALL_INT_SRC;
/// The start of a 6-byte X, Y, Z burst read.
pub const OUT_XYZ: u8 = OUTX_L_A;

/// Wake-up threshold LSB with `WU_INACT_THS_W` = 101, in mg.
pub const THS_MG_PER_LSB: u32 = 250;
/// `WK_THS` is 6 bits wide: at most 63 × 250 mg = 15.75 g.
pub const THS_MAX: u8 = 0x3F;
/// Output sensitivity at ±16 g, in µg per digit (0.488 mg/LSB).
pub const OUT_UG_PER_DIGIT_16G: i32 = 488;

/// `WK_THS` value so the interrupt fires at ≥ `g` (rounded up).
#[must_use]
pub fn ths_for_g(g: u8) -> u8 {
    let v = (u32::from(g) * 1000).div_ceil(THS_MG_PER_LSB);
    u8::try_from(v.min(u32::from(THS_MAX))).unwrap_or(THS_MAX)
}

/// Register writes, in order, for a latched wake-up interrupt on INT1 at ≥ `g_impact` on any axis,
/// gravity included, as the LIS3DH plan does.
///
/// - `CTRL3` = 0x44: BDU and `IF_INC` (both their defaults).
/// - `CTRL8` = 0x03: ±16 g, filters at their defaults.
/// - `CTRL1` = 0x76: accelerometer in normal mode at 120 Hz (initial guess: the LIS3DH ran 100 Hz normal mode;
///   procedure 06 measures the current).
/// - `CTRL2` = 0x00: gyroscope powered down.
/// - `INACTIVITY_DUR` = 0x54: 250 mg/LSB thresholds; the other fields at their defaults.
/// - `WAKE_UP_THS`: `USR_OFF_ON_WU` and the threshold from `ths_for_g`. `WAKE_UP_DUR` = 0: the first sample over it.
/// - `TAP_CFG0` = 0x01: LIR, latched until `ALL_INT_SRC` is read.
/// - `FUNCTIONS_ENABLE` = 0x80: `INTERRUPTS_ENABLE`.
/// - `MD1_CFG` = 0x20: `INT1_WU`, routed last.
#[must_use]
pub fn impact_config(g_impact: u8) -> [(u8, u8); 10] {
    [
        (CTRL3, 0x44),
        (CTRL8, 0x03),
        (CTRL1, 0x76),
        (CTRL2, 0x00),
        (INACTIVITY_DUR, 0x54),
        (WAKE_UP_THS, 0x40 | ths_for_g(g_impact)),
        (WAKE_UP_DUR, 0x00),
        (TAP_CFG0, 0x01),
        (FUNCTIONS_ENABLE, 0x80),
        (MD1_CFG, 0x20),
    ]
}

/// Peak axis magnitude in g (rounded up) from a 6-byte `OUTX_L_A..OUTZ_H_A` burst.
#[must_use]
pub fn peak_g(raw: &[u8; 6]) -> u8 {
    let axis = |lo: u8, hi: u8| -> u32 {
        (i32::from(i16::from_le_bytes([lo, hi])) * OUT_UG_PER_DIGIT_16G).unsigned_abs()
    };
    let m = axis(raw[0], raw[1])
        .max(axis(raw[2], raw[3]))
        .max(axis(raw[4], raw[5]));
    u8::try_from(m.div_ceil(1_000_000)).unwrap_or(u8::MAX)
}

/// Whether an `ALL_INT_SRC` value reports a wake-up event. INT1 high without it is not an
/// impact (ADR 0039 #6).
#[must_use]
pub fn impact_fired(all_int_src: u8) -> bool {
    all_int_src & ALL_INT_SRC_WU_IA != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_wu_ia_reports_an_impact() {
        assert!(impact_fired(0x02));
        assert!(impact_fired(0x02 | 0x01)); // with free-fall
        assert!(!impact_fired(0x00));
        assert!(!impact_fired(0xFD)); // every other source
    }

    #[test]
    fn thresholds() {
        assert_eq!(ths_for_g(6), 24); // 6.0 g
        assert_eq!(ths_for_g(8), 32); // 8.0 g
        assert_eq!(ths_for_g(16), THS_MAX); // clamps at 15.75 g
        assert!(u32::from(ths_for_g(6)) * THS_MG_PER_LSB >= 6000);
    }

    #[test]
    fn config_feeds_gravity_and_routes_int1_last() {
        let c = impact_config(6);
        assert_eq!(c.last(), Some(&(MD1_CFG, 0x20)));
        assert!(c.contains(&(WAKE_UP_THS, 0x40 | 0x18))); // 24 × 250 mg = 6 g
        assert!(c.contains(&(TAP_CFG0, 0x01)));
        assert!(c.contains(&(CTRL8, 0x03)));
    }

    #[test]
    fn peak_from_samples() {
        // 1 g on Z: 1000 / 0.488 = 2049 digits.
        let z = 2049i16.to_le_bytes();
        assert_eq!(peak_g(&[0, 0, 0, 0, z[0], z[1]]), 1);
        // -7.5 g on X: 15369 digits.
        let x = (-15369i16).to_le_bytes();
        assert_eq!(peak_g(&[x[0], x[1], 0, 0, z[0], z[1]]), 8);
        // Full scale saturates at 16 g.
        let m = i16::MIN.to_le_bytes();
        assert_eq!(peak_g(&[m[0], m[1], 0, 0, 0, 0]), 16);
    }
}

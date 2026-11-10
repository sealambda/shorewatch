//! LIS3DH (RAK1904) high-g impact interrupt configuration.
//!
//! Register map and scales from the ST LIS3DH datasheet (`DocID17530`),
//! <https://www.st.com/resource/en/datasheet/lis3dh.pdf>, section 8:
//! `CTRL_REG1..5` (0x20–0x24), `INT1_CFG/SRC/THS/DURATION` (0x30–0x33),
//! "`INT1_THS`: 1 `LSb` = 16 mg @ FS=2 g, 32 mg @ 4 g, 62 mg @ 8 g, 186 mg @ 16 g",
//! HR mode at ±16 g = 12 mg/digit.

pub const WHO_AM_I: u8 = 0x0F;
pub const WHO_AM_I_VALUE: u8 = 0x33;
pub const CTRL_REG1: u8 = 0x20;
pub const CTRL_REG2: u8 = 0x21;
pub const CTRL_REG3: u8 = 0x22;
pub const CTRL_REG4: u8 = 0x23;
pub const CTRL_REG5: u8 = 0x24;
pub const INT1_CFG: u8 = 0x30;
pub const INT1_SRC: u8 = 0x31;
/// `INT1_SRC` bit 6, IA: one or more interrupts have been generated (datasheet 8.20).
pub const INT1_SRC_IA: u8 = 0x40;
pub const INT1_THS: u8 = 0x32;
pub const INT1_DURATION: u8 = 0x33;
/// `OUT_X_L` with the auto-increment bit set, for a 6-byte burst read.
pub const OUT_XYZ_AUTOINC: u8 = 0x28 | 0x80;

/// The register read after INT1: the interrupt source, which also releases the latch
/// (the interface `lsm6dsv` shares).
pub const INT_SRC: u8 = INT1_SRC;
/// The start of a 6-byte X, Y, Z burst read.
pub const OUT_XYZ: u8 = OUT_XYZ_AUTOINC;

/// Threshold LSB at ±16 g full scale, in mg.
pub const THS_MG_PER_LSB_16G: u32 = 186;
/// Output sensitivity in high-resolution mode at ±16 g, in mg per digit.
pub const OUT_MG_PER_DIGIT_16G_HR: i32 = 12;

/// `INT1_THS` value so the interrupt fires at ≥ `g` (rounded up), ±16 g scale.
#[must_use]
pub fn ths_for_g(g: u8) -> u8 {
    let v = (u32::from(g) * 1000).div_ceil(THS_MG_PER_LSB_16G);
    u8::try_from(v.min(127)).unwrap_or(127)
}

/// Register writes, in order, for a latched high-g OR interrupt on INT1.
///
/// - `CTRL_REG1` = 0x57: 100 Hz ODR, normal mode, X/Y/Z enabled.
/// - `CTRL_REG2` = 0x00: no high-pass filter (gravity included; initial guess).
/// - `CTRL_REG3` = 0x40: `I1_IA1`, route interrupt-1 activity to the INT1 pin.
/// - `CTRL_REG4` = 0xB8: BDU, ±16 g, high resolution.
/// - `CTRL_REG5` = 0x08: `LIR_INT1`, latch until `INT1_SRC` is read.
/// - `INT1_THS` from `ths_for_g`, `INT1_DURATION` = 0.
/// - `INT1_CFG` = 0x2A: OR of XHIE, YHIE and ZHIE (any axis above threshold).
#[must_use]
pub fn impact_config(g_impact: u8) -> [(u8, u8); 8] {
    [
        (CTRL_REG1, 0x57),
        (CTRL_REG2, 0x00),
        (CTRL_REG4, 0xB8),
        (CTRL_REG5, 0x08),
        (INT1_THS, ths_for_g(g_impact)),
        (INT1_DURATION, 0x00),
        (INT1_CFG, 0x2A),
        (CTRL_REG3, 0x40),
    ]
}

/// Peak axis magnitude in g (rounded up) from a 6-byte `OUT_X_L..OUT_Z_H` burst.
#[must_use]
pub fn peak_g(raw: &[u8; 6]) -> u8 {
    let axis = |lo: u8, hi: u8| -> u32 {
        let v = i32::from(i16::from_le_bytes([lo, hi]) >> 4) * OUT_MG_PER_DIGIT_16G_HR;
        v.unsigned_abs()
    };
    let m = axis(raw[0], raw[1])
        .max(axis(raw[2], raw[3]))
        .max(axis(raw[4], raw[5]));
    u8::try_from(m.div_ceil(1000)).unwrap_or(u8::MAX)
}

/// Whether an `INT1_SRC` value reports an interrupt. INT1 high without IA is not an
/// impact (ADR 0039 #6).
#[must_use]
pub fn impact_fired(int1_src: u8) -> bool {
    int1_src & INT1_SRC_IA != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_ia_reports_an_impact() {
        assert!(impact_fired(0x40));
        assert!(impact_fired(0x40 | 0x20 | 0x02)); // IA with ZH and XH
        assert!(!impact_fired(0x00));
        assert!(!impact_fired(0x3F)); // axis bits without IA
    }

    #[test]
    fn thresholds() {
        assert_eq!(ths_for_g(6), 33); // 6.14 g
        assert_eq!(ths_for_g(8), 44); // 8.18 g
        assert_eq!(ths_for_g(30), 127); // clamps
        assert!(u32::from(ths_for_g(6)) * THS_MG_PER_LSB_16G >= 6000);
    }

    #[test]
    fn config_routes_int1_last() {
        let c = impact_config(6);
        assert_eq!(c.last(), Some(&(CTRL_REG3, 0x40)));
        assert!(c.contains(&(INT1_THS, 33)));
    }

    #[test]
    fn peak_from_samples() {
        // 1 g on Z: 1000 / 12 = 83 digits, left-justified by 4 bits.
        let z = (83i16 << 4).to_le_bytes();
        assert_eq!(peak_g(&[0, 0, 0, 0, z[0], z[1]]), 1);
        // -7.5 g on X.
        let x = ((-625i16) << 4).to_le_bytes();
        assert_eq!(peak_g(&[x[0], x[1], 0, 0, z[0], z[1]]), 8);
    }
}

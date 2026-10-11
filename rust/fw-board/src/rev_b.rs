//! Tag board rev B: facts beyond the generated pin map (`tag_rev_b.rs`),
//! each with its source (spec 21.4, 21.7).
//!
//! Sources:
//! - [M10-ID] u-blox M10 SPG 5.10 Interface Description, UBX-21035062 R03
//! - [M10-DS] MAX-M10S data sheet, UBX-20035208 R08
//! - [LSM-DS] LSM6DSV32X data sheet, DS13511 Rev 2
//! - [SPA-DS] Goertek SPA06-003 data sheet, Ver2.0
//! - [NRF-PS] nRF52840 Product Specification, SAADC (internal VDDHDIV5 input)
//! - [RT-DS] Richtek RT9080 data sheet, DS9080-05

/// GNSS UART baud rate: the MAX-M10S UART1 default ([M10-ID] CFG-UART1-BAUDRATE
/// default 38400). The tag never changes it, so a cold receiver always answers.
pub const GNSS_UART_BAUD: u32 = beacon_core::ubx::m10::UART1_DEFAULT_BAUD;

/// Wait after enabling the 3V3 LDO before touching the SX1262 or the sensors.
/// The RT9080 starts in well under a millisecond into 10 µF ([RT-DS]); 5 ms is margin.
pub const RAIL_3V3_SETTLE_MS: u64 = 5;

/// Drive `GNSS_EN_N` high this long before enabling the 3V3 LDO (spec 21.7).
/// While the rail ramps, the soft-start switch's 10 nF gate-drain capacitor pulls
/// its gate towards the discharged `GNSS_SW` node. The board's 100 nF gate-source
/// capacitor holds the switch off anyway (ADR 0059); driving the pin first is a
/// second guard. Without that capacitor, a floating pin lets `GNSS_3V3` reach
/// 1.8–2.8 V. `hw/beacon_hw/sim.py`'s power-up check covers both cases, this
/// 5 ms included (`GNSS_3V3` under 10 mV).
pub const GNSS_GATE_SETTLE_MS: u64 = 5;

/// Wait after switching `GNSS_3V3` on before the first UART command. The soft
/// start reaches 90 % 3–9 ms after the command (spec 21.3); the receiver then
/// boots its ROM.
/// An initial guess, checked in procedure 07.
pub const GNSS_BOOT_MS: u64 = 1000;

/// Hold needed to wake from soft off (ADR 0057): the same 3 s as the SOS hold.
pub const WAKE_HOLD_MS: u64 = 3000;

/// LSM6DSV32X `WHO_AM_I` register and value ([LSM-DS] 9.13: "fixed at 70h").
pub const IMU_WHO_AM_I_REG: u8 = 0x0F;
pub const IMU_WHO_AM_I: u8 = 0x70;

/// LIS2DH12 `WHO_AM_I` (register 0x0F) reads 0x33, as the LIS3DH does
/// (hw/research/2026-10-06-parts.md, section 1.0); `lis3dh::WHO_AM_I_VALUE` applies.
pub const ACCEL_WHO_AM_I: u8 = crate::lis3dh::WHO_AM_I_VALUE;

/// SPA06-003 ID register 0x0D: `REV_ID` in bits 7..4, `PROD_ID` in bits 3..0, reset
/// value 0x11 ([SPA-DS] register map). Only the product nibble is checked.
pub const BARO_ID_REG: u8 = 0x0D;
pub const BARO_PROD_ID: u8 = 0x1;

/// SPI NOR "read identification" opcode (JEDEC RDID, P25Q32SH command table).
/// The expected PUYA ID bytes are not in the short-form data sheet, so the
/// self-test only checks that the bus answers.
pub const FLASH_RDID: u8 = 0x9F;

/// Deep power-down (P25Q32SH command table "DP B9h"; 0.3 µA typical). The
/// session log is idle in v0, so the self-test parks the flash there.
pub const FLASH_DEEP_POWER_DOWN: u8 = 0xB9;

/// Battery voltage from the SAADC's internal VDDH/5 input ([NRF-PS]): gain 1/2
/// and the 0.6 V internal reference give a 1.2 V full scale, 12-bit. VDDH is
/// VSYS, which follows the battery when undocked (spec 21.4): at most 4.4 V,
/// so 0.88 V at the ADC.
#[must_use]
pub fn vddh_mv_from_raw(raw: i16) -> u32 {
    let raw = u32::try_from(raw.max(0)).unwrap_or(0);
    // mv = raw / 4096 × 1200 mV × 5
    raw * 6000 / 4096
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vddh_scaling_matches_the_adc_range() {
        assert_eq!(vddh_mv_from_raw(0), 0);
        assert_eq!(vddh_mv_from_raw(-5), 0);
        // 3.7 V battery → 0.74 V at the ADC → raw 0.74 / 1.2 × 4096 = 2526.
        assert_eq!(vddh_mv_from_raw(2526), 3700);
        // Full scale stays well above the highest VSYS.
        assert!(vddh_mv_from_raw(4095) > 4400);
    }
}

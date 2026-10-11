//! RAK4631 (nRF52840 + SX1262) on a RAK19007 base board: pin map and
//! electrical facts, each with its source.
//!
//! Sources (fetched 2026-10-03):
//! - [RAK-BSP] RAKwireless nRF52 Arduino BSP, `variants/WisCore_RAK4631_Board/variant.h`
//!   <https://github.com/RAKWireless/RAK-nRF52-Arduino/blob/master/variants/WisCore_RAK4631_Board/variant.h>
//! - [MESH] Meshtastic firmware, `variants/nrf52840/rak4631/variant.h`
//!   <https://github.com/meshtastic/firmware/blob/master/variants/nrf52840/rak4631/variant.h>
//! - [RAK4631-DS] RAK4631 datasheet, "RAK4630 ↔ SX1262" pin table
//!   <https://docs.rakwireless.com/product-categories/wisblock/rak4631/datasheet/>
//! - [RAK19007-DS] RAK19007 base board datasheet
//!   <https://docs.rakwireless.com/product-categories/wisblock/rak19007/datasheet/>
//! - [RAK12501-DS] RAK12501 datasheet: "SLOT A or SLOT D", UART only, pins 1 RXD,
//!   24 TXD, 10/15 RESET, 12/13 1PPS, powered from `3V3_S`
//!   <https://docs.rakwireless.com/product-categories/wisblock/rak12501/datasheet/>
//! - [RAK12501-EX] RAK12501 example
//!   <https://github.com/RAKWireless/WisBlock/blob/master/examples/common/sensors/RAK12501_GPS_L76K/RAK12501_GPS_L76K.ino>
//! - [RAK1904-DS] <https://docs.rakwireless.com/product-categories/wisblock/rak1904/datasheet/>
//! - [RAK1904-EX] <https://github.com/RAKWireless/WisBlock/blob/master/examples/common/sensors/RAK1904_Accelerate_LIS3DH/RAK1904_Accelerate_LIS3DH.ino>
//! - [RAK18001-DS] <https://docs.rakwireless.com/product-categories/wisblock/rak18001/datasheet/>
//! - [RAK4630-DS] RAK4630 module datasheet: schematic notes, quick start "High Voltage Mode"
//!   <https://docs.rakwireless.com/product-categories/wisduo/rak4630-module/datasheet/>
//! - [NRF-PS] nRF52840 Product Specification, UICR.REGOUT0
//!   <https://docs.nordicsemi.com/bundle/ps_nrf52840/page/uicr.html>
//! - [RAK-BAT] RAK4630 battery example
//!   <https://github.com/RAKWireless/WisBlock/blob/master/examples/RAK4630/power/RAK4630_Battery_Level_Detect/Read_Battery_Level/Read_Battery_Level.ino>
//!
//! Arduino pin numbers on this board map to nRF52840 GPIOs as
//! `port * 32 + pin` ([RAK-BSP]: e.g. `SS = 42` is P1.10 in [RAK4631-DS]).
//!
//! Facts marked **VERIFY ON HARDWARE** are listed in
//! `docs/procedures/00-hardware-facts.md` for Giorgio to confirm.

/// An nRF52840 GPIO as (port, pin), for documentation and logging.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gpio {
    pub port: u8,
    pub pin: u8,
}

impl Gpio {
    #[must_use]
    pub const fn new(port: u8, pin: u8) -> Self {
        Self { port, pin }
    }

    /// Arduino pin number used by the RAK BSP and Meshtastic (`port * 32 + pin`).
    #[must_use]
    pub const fn arduino(self) -> u8 {
        self.port * 32 + self.pin
    }
}

// --- SX1262 ([RAK4631-DS] pin table; [MESH] SX126X_* defines) -------------

/// SPI NSS: P1.10 ([RAK4631-DS]; [MESH] `SX126X_CS 42`).
pub const SX1262_NSS: Gpio = Gpio::new(1, 10);
/// SPI SCK: P1.11 ([RAK4631-DS]).
pub const SX1262_SCK: Gpio = Gpio::new(1, 11);
/// SPI MOSI: P1.12 ([RAK4631-DS]).
pub const SX1262_MOSI: Gpio = Gpio::new(1, 12);
/// SPI MISO: P1.13 ([RAK4631-DS]).
pub const SX1262_MISO: Gpio = Gpio::new(1, 13);
/// BUSY: P1.14 ([RAK4631-DS]; [MESH] `SX126X_BUSY 46`).
pub const SX1262_BUSY: Gpio = Gpio::new(1, 14);
/// DIO1 IRQ: P1.15 ([RAK4631-DS]; [MESH] `SX126X_DIO1 47`).
pub const SX1262_DIO1: Gpio = Gpio::new(1, 15);
/// NRESET: P1.06 ([RAK4631-DS]; [MESH] `SX126X_RESET 38`).
pub const SX1262_NRESET: Gpio = Gpio::new(1, 6);
/// Antenna-switch power enable: P1.05, "SX1262 RF switch power"
/// ([RAK4631-DS] `ANT_SW`; [MESH] `SX126X_POWER_EN 37`). Driven high.
pub const SX1262_ANT_SW_POWER: Gpio = Gpio::new(1, 5);
/// P1.07 is wired to the antenna switch on the schematic but must NOT be
/// initialised: DIO2 drives the switch ([MESH] comment "SO GPIO 39/TXEN MAY
/// NOT BE DEFINED FOR SUCCESSFUL OPERATION OF THE SX1262").
pub const SX1262_DO_NOT_TOUCH: Gpio = Gpio::new(1, 7);
/// DIO2 controls the RF switch ([RAK4631-DS] "Setup DIO2 to control the
/// antenna switch"; [MESH] `SX126X_DIO2_AS_RF_SWITCH`).
pub const SX1262_DIO2_AS_RF_SWITCH: bool = true;
/// TCXO supply on DIO3 at 1.8 V ([RAK4631-DS] "Setup DIO3 to control the TCXO
/// power supply"; [MESH] `SX126X_DIO3_TCXO_VOLTAGE 1.8`).
pub const SX1262_TCXO_MV: u16 = 1800;
/// Use the SX1262 DC-DC regulator, not the LDO ([RAK4631-DS]).
pub const SX1262_USE_DCDC: bool = true;
/// SX1262 maximum conducted output power (SX1261/2 datasheet: +22 dBm).
pub const SX1262_MAX_DBM: i8 = 22;

// --- nRF52840 supply ------------------------------------------------------

/// The RAK4631 runs the nRF52840 in high-voltage mode: the battery feeds VDDH
/// (pad `VBAT_NRF`), `VDD_NRF` is left open and the REG0 regulator makes VDD
/// ([RAK4630-DS] quick start "High Voltage Mode ... the default setting on the
/// RAK4631"). REG0's output is UICR.REGOUT0, which reads 1.8 V when erased
/// ([NRF-PS] `DEFAULT`). The SX1262 I/O supply and the WisBlock sensors sit on
/// the 3.3 V rail, so VDD must be 3.3 V too. The factory bootloader sets it;
/// procedure 01 erases UICR, so the firmware sets it on first boot (ADR 0035).
pub const REG0_VDD_MV: u32 = 3300;

// --- LEDs on RAK19007 ([RAK-BSP] PIN_LED1 35, PIN_LED2 36) -----------------

/// Green LED: P1.03 ([RAK-BSP] `PIN_LED1 (35)`, `LED_GREEN`). Active high.
pub const LED_GREEN: Gpio = Gpio::new(1, 3);
/// Blue LED: P1.04 ([RAK-BSP] `PIN_LED2 (36)`, `LED_BLUE`). Active high
/// ([RAK-BSP] `LED_STATE_ON 1`).
pub const LED_BLUE: Gpio = Gpio::new(1, 4);

// --- WisBlock IOs ([RAK-BSP] WB_* constants) ------------------------------

/// `WB_IO1` = P0.17, slots A/B ([RAK-BSP] `WB_IO1 = 17`).
pub const WB_IO1: Gpio = Gpio::new(0, 17);
/// `WB_IO2` = P1.02, slots A/B; switches the `3V3_S` rail ([RAK-BSP] `WB_IO2 = 34`;
/// [RAK19007-DS] "IO2 controls the power switch of `3V3_S`"; [MESH] `PIN_3V3_EN (34)`).
pub const WB_IO2: Gpio = Gpio::new(1, 2);
/// `WB_IO3` = P0.21, slot C ([RAK-BSP] `WB_IO3 = 21`).
pub const WB_IO3: Gpio = Gpio::new(0, 21);
/// `WB_IO4` = P0.04, slot C ([RAK-BSP] `WB_IO4 = 4`).
pub const WB_IO4: Gpio = Gpio::new(0, 4);
/// `WB_IO5` = P0.09, slot D ([RAK-BSP] `WB_IO5 = 9`). This is NFC1: it only works
/// as a GPIO with UICR.NFCPINS cleared (embassy-nrf `nfc-pins-as-gpio`).
pub const WB_IO5: Gpio = Gpio::new(0, 9);
/// `WB_IO6` = P0.10, slot D ([RAK-BSP] `WB_IO6 = 10`), NFC2.
pub const WB_IO6: Gpio = Gpio::new(0, 10);
/// `WB_A0` = P0.05 / AIN3, the battery divider on the RAK19007 base board, not
/// on the core: 1 MΩ over 1.5 MΩ, read from the [RAK19007-DS] power schematic
/// ([RAK-BSP] `WB_A0 = 5`; [RAK-BAT] `PIN_VBAT WB_A0`).
pub const WB_A0: Gpio = Gpio::new(0, 5);
/// `WB_A1` = P0.31 / AIN7, exposed as `AIN1` on RAK19007 header J11
/// ([RAK-BSP] `WB_A1 = 31`; [RAK19007-DS] "J11: AIN1, IO1, IO2, VBAT").
pub const WB_A1: Gpio = Gpio::new(0, 31);
/// I2C1 SDA = P0.13, SCL = P0.14, shared by all sensor slots
/// ([RAK-BSP] `WB_I2C1_SDA = 13`, `WB_I2C1_SCL = 14`).
pub const I2C1_SDA: Gpio = Gpio::new(0, 13);
pub const I2C1_SCL: Gpio = Gpio::new(0, 14);

// --- Tag slot plan (ADR 0032) --------------------------------------------

/// RAK1904 accelerometer in slot C: INT1 → `WB_IO3` ([RAK1904-DS]: INT1 on IO1/2/3/5
/// for slots A/B/C/D; ADR 0038 moved it from slot A).
pub const IMU_INT1: Gpio = WB_IO3;
/// RAK12501 GNSS in slot A (ADR 0038). UART reaches slots A and D only
/// ([RAK19007-DS] sensor connector: TXD1 pin 1, RXD1 pin 24), and in slot D its
/// PPS would land on the buzzer's IO5. In slot A its RESET (connector pin 10)
/// is IO2, the `3V3_S` switch, so powering the module also releases reset, and
/// its PPS (pin 12) is IO1 ([RAK19007-DS] slot A: pin 10 IO2, pin 12 IO1).
pub const GNSS_POWER_EN: Gpio = WB_IO2;
/// nRF UARTE RX from the module's TXD: `Serial1` RX = P0.15 ([MESH] `PIN_SERIAL1_RX (15)`).
pub const GNSS_UART_RX: Gpio = Gpio::new(0, 15);
/// nRF UARTE TX to the module's RXD: `Serial1` TX = P0.16 ([MESH] `PIN_SERIAL1_TX (16)`).
pub const GNSS_UART_TX: Gpio = Gpio::new(0, 16);
/// The module's 1PPS on IO1 ([MESH] `PIN_GPS_PPS (17)` for slot A). Unused and
/// left unconfigured.
pub const GNSS_PPS: Gpio = WB_IO1;
/// RAK18001 buzzer in slot D: driven by `WB_IO5` ([RAK18001-DS] "SLOT A / B / C / D:
/// IO1 / IO2 / IO3 / IO5").
pub const BUZZER: Gpio = WB_IO5;
/// External IP67 SOS button between J11 `AIN1` (P0.31) and GND, internal
/// pull-up, active low. A board-level choice, not a RAK default: **VERIFY ON
/// HARDWARE** that J11 AIN1 is free on the assembled tag.
pub const SOS_BUTTON: Gpio = WB_A1;

// --- Peripheral facts ------------------------------------------------------

/// The RAK example power-cycles the GNSS by holding `3V3_S` (`WB_IO2`) low for 1 s,
/// then high, then waits 1 s before opening `Serial1` ([RAK12501-EX] `setup()`).
/// RESET shares `WB_IO2`, so there is no separate reset.
pub const GNSS_POWER_CYCLE_MS: u64 = 1000;
/// LIS3DH I2C address on RAK1904: 0x18 ([RAK1904-EX] `LIS3DH SensorTwo(I2C_MODE, 0x18)`).
pub const IMU_I2C_ADDR: u8 = 0x18;
/// RAK18001 resonant frequency 4 kHz ([RAK18001-DS] "Resonant Frequency: 4000 Hz").
/// Drive the PWM pin low after each sound ([RAK18001-DS] safety note).
pub const BUZZER_FREQ_HZ: u32 = 4000;

/// Battery measurement ([RAK-BAT]): SAADC on AIN3 (P0.05) with a 3.0 V range
/// (`AR_INTERNAL_3_0`: 0.6 V internal reference, gain 1/5), 12-bit, and a
/// divider compensation factor of 1.73 ("Compensation factor for the VBAT
/// divider, depend on the board"; [MESH] `ADC_MULTIPLIER 1.73`). The factor
/// is empirical; the nominal divider gives 2.5 / 1.5 = 1.667, so 1.73 also
/// absorbs ADC input loading. **VERIFY ON HARDWARE** against a multimeter.
pub const VBAT_FULL_SCALE_MV: u32 = 3000;
pub const VBAT_ADC_BITS: u32 = 12;
pub const VBAT_DIVIDER_COMP_MILLI: u32 = 1730;

/// Watchdog configuration shared by `fw-boot`, `fw-tag` and `fw-modem` (spec
/// 10.6, 10.7, ADR 0102). The bootloader starts the watchdog; a firmware's
/// `Watchdog::try_new` then succeeds only with exactly this configuration
/// (timeout, debug-halt and sleep behaviour, reload-register count), because
/// a running nRF52840 watchdog cannot be reconfigured ([NRF-PS] WDT).
///
/// Timeout in 32 768 Hz ticks: 5 s.
pub const WDT_TIMEOUT_TICKS: u32 = 5 * 32_768;
/// Pause while a debugger halts the core, so a breakpoint or a probe-rs
/// re-flash does not reset the board mid-session.
pub const WDT_PAUSE_ON_DEBUG_HALT: bool = true;
/// Keep counting while the CPU sleeps (embassy-nrf's default).
pub const WDT_RUN_IN_SLEEP: bool = true;
/// Reload registers in use: one.
pub const WDT_HANDLES: usize = 1;

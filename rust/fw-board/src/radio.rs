//! SX1262 construction and modulation helpers shared by `fw-tag` and
//! `fw-modem` (feature `lora`).

use beacon_core::params::RadioConfig;
use lora_phy::mod_params::{
    Bandwidth, CodingRate, ModulationParams, PacketParams, RadioError, SpreadingFactor,
};
use lora_phy::mod_traits::RadioKind;
use lora_phy::sx126x::{Config, Sx1262, TcxoCtrlVoltage};
use lora_phy::{DelayNs, LoRa};

use crate::rak4631::{SX1262_TCXO_MV, SX1262_USE_DCDC};

/// SX1262 configuration for the RAK4631: TCXO on DIO3 at 1.8 V, DC-DC on
/// (see `rak4631` for sources). DIO2 drives the RF switch, which lora-phy
/// enables for every SX1262.
#[must_use]
pub fn sx1262_config(rx_boost: bool) -> Config<Sx1262> {
    const _: () = assert!(SX1262_TCXO_MV == 1800, "update tcxo_ctrl below");
    Config {
        chip: Sx1262,
        tcxo_ctrl: Some(TcxoCtrlVoltage::Ctrl1V8),
        use_dcdc: SX1262_USE_DCDC,
        rx_boost,
    }
}

/// lora-phy `enable_public_network`: false selects the private sync word
/// 0x12 (register 0x1424) required by spec 5.
pub const PUBLIC_NETWORK: bool = false;

#[must_use]
pub fn spreading_factor(sf: u8) -> Option<SpreadingFactor> {
    Some(match sf {
        5 => SpreadingFactor::_5,
        6 => SpreadingFactor::_6,
        7 => SpreadingFactor::_7,
        8 => SpreadingFactor::_8,
        9 => SpreadingFactor::_9,
        10 => SpreadingFactor::_10,
        11 => SpreadingFactor::_11,
        12 => SpreadingFactor::_12,
        _ => return None,
    })
}

#[must_use]
pub fn bandwidth(bw_khz: u16) -> Option<Bandwidth> {
    Some(match bw_khz {
        125 => Bandwidth::_125KHz,
        250 => Bandwidth::_250KHz,
        500 => Bandwidth::_500KHz,
        _ => return None,
    })
}

/// `cr` uses the modem-protocol encoding 5–8 for 4/5–4/8.
#[must_use]
pub fn coding_rate(cr: u8) -> Option<CodingRate> {
    Some(match cr {
        5 => CodingRate::_4_5,
        6 => CodingRate::_4_6,
        7 => CodingRate::_4_7,
        8 => CodingRate::_4_8,
        _ => return None,
    })
}

/// Modulation parameters for `cfg`.
///
/// # Errors
///
/// [`RadioError::UnavailableSpreadingFactor`], [`RadioError::UnavailableBandwidth`]
/// or [`RadioError::InvalidConfiguration`] for a value the SX1262 does not
/// support, and any error of lora-phy's `create_modulation_params`.
pub fn modulation<RK: RadioKind, D: DelayNs>(
    lora: &mut LoRa<RK, D>,
    cfg: &RadioConfig,
) -> Result<ModulationParams, RadioError> {
    let sf = spreading_factor(cfg.sf).ok_or(RadioError::UnavailableSpreadingFactor)?;
    let bw = bandwidth(cfg.bw_khz).ok_or(RadioError::UnavailableBandwidth)?;
    let cr = coding_rate(cfg.cr).ok_or(RadioError::InvalidConfiguration)?;
    lora.create_modulation_params(sf, bw, cr, cfg.freq_hz)
}

/// Explicit header, CRC on, normal IQ (spec 5).
///
/// # Errors
///
/// Any error of lora-phy's `create_rx_packet_params`.
pub fn rx_packet<RK: RadioKind, D: DelayNs>(
    lora: &mut LoRa<RK, D>,
    cfg: &RadioConfig,
    m: &ModulationParams,
) -> Result<PacketParams, RadioError> {
    lora.create_rx_packet_params(cfg.preamble, false, 255, true, false, m)
}

/// Explicit header, CRC on, normal IQ (spec 5).
///
/// # Errors
///
/// Any error of lora-phy's `create_tx_packet_params`.
pub fn tx_packet<RK: RadioKind, D: DelayNs>(
    lora: &mut LoRa<RK, D>,
    cfg: &RadioConfig,
    m: &ModulationParams,
) -> Result<PacketParams, RadioError> {
    lora.create_tx_packet_params(cfg.preamble, false, true, false, m)
}

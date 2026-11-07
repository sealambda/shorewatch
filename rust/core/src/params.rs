//! Sport profiles and runtime configuration (sections 5, 7.3, 7.6).
//!
//! Every value marked *initial guess* in the spec lives here as data, so the
//! simulator, replay tool and provisioning can override it. Nothing in the
//! state machine or scheduler hard-codes these numbers.

use crate::airtime::LoraModulation;
use crate::geo::Circle;
use crate::time::Duration;

/// Sport profile (7.3). Wing is the default first profile (ADR 0002).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
pub enum SportProfile {
    #[default]
    Wing,
    Kite,
}

/// State-machine thresholds (7.3, 7.4, 7.5). Speeds in mm/s, accelerations in g.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct Params {
    /// Speed at or above which the rider counts as riding.
    pub v_ride_mmps: u32,
    /// Speed below which the rider counts as stopped.
    pub v_stop_mmps: u32,
    pub t_ride_confirm: Duration,
    pub t_stop_confirm: Duration,
    /// STOPPED → `PRE_ALERT` after this long.
    pub t_prealert: Duration,
    /// `PRE_ALERT` → ALERT after this long without cancel.
    pub t_cancel: Duration,
    /// Cancel window when `PRE_ALERT` was entered via impact.
    pub t_cancel_impact: Duration,
    /// Impact threshold (LIS3DH high-g interrupt).
    pub g_impact: u8,
    /// Stillness after an impact must follow within this window.
    pub t_impact_window: Duration,
    /// A speed sample older than this is stale: it never confirms riding, and
    /// inside the impact window its absence counts as stillness because the
    /// rider has probably gone under (ADR 0008).
    pub speed_stale_after: Duration,
    /// No valid fix for longer than this counts as stopped (7.4).
    pub fix_timeout: Duration,
    /// A fix older than this is sent with `fix_valid` = 0.
    pub fix_valid_max_age: Duration,
    /// Speed samples with worse accuracy are ignored (7.4).
    pub speed_acc_max_mmps: u32,
    /// Pre-alert buzz period (7.2, 7.5).
    pub prealert_buzz_period: Duration,
    /// `low_battery` flag at or below this percentage (ADR 0003).
    pub low_battery_pct: u8,
    /// Below this percentage intervals stretch (7.1).
    pub critical_battery_pct: u8,
    /// Low-battery beep period (7.5).
    pub low_battery_beep_period: Duration,
    /// Hold duration that cancels SOS (7.5), used to check the hold began in SOS.
    pub sos_cancel_hold: Duration,
}

impl Params {
    #[must_use]
    pub const fn wing() -> Self {
        Self {
            v_ride_mmps: 3000,
            v_stop_mmps: 1000,
            t_ride_confirm: Duration::from_secs(10),
            t_stop_confirm: Duration::from_secs(20),
            t_prealert: Duration::from_secs(300),
            t_cancel: Duration::from_secs(60),
            t_cancel_impact: Duration::from_secs(30),
            g_impact: 6,
            t_impact_window: Duration::from_secs(10),
            speed_stale_after: Duration::from_secs(3),
            fix_timeout: Duration::from_secs(30),
            fix_valid_max_age: Duration::from_secs(3),
            speed_acc_max_mmps: 1000,
            prealert_buzz_period: Duration::from_secs(5),
            low_battery_pct: 15,
            critical_battery_pct: 5,
            low_battery_beep_period: Duration::from_secs(60),
            sos_cancel_hold: Duration::from_secs(10),
        }
    }

    #[must_use]
    pub const fn kite() -> Self {
        Self {
            t_prealert: Duration::from_secs(480),
            g_impact: 8,
            ..Self::wing()
        }
    }

    #[must_use]
    pub const fn for_profile(p: SportProfile) -> Self {
        match p {
            SportProfile::Wing => Self::wing(),
            SportProfile::Kite => Self::kite(),
        }
    }
}

impl Default for Params {
    fn default() -> Self {
        Self::wing()
    }
}

/// Accuracy model for NMEA receivers (ADR 0038). NMEA reports HDOP but no
/// accuracy, so the tag estimates `h_acc` = HDOP × `uere_mm` and `speed_acc` =
/// HDOP × `speed_uere_mmps`. Initial guesses, from the L76K's 2.5 m CEP at an
/// open-sky HDOP of 0.7–1.0 scaled to about 1σ; with them,
/// [`Params::speed_acc_max_mmps`] drops speed samples above HDOP 5.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NmeaAccuracy {
    pub uere_mm: u32,
    pub speed_uere_mmps: u32,
}

impl Default for NmeaAccuracy {
    fn default() -> Self {
        Self {
            uere_mm: 3000,
            speed_uere_mmps: 200,
        }
    }
}

/// Firmware recovery limits (spec 10.6, ADR 0039 #2, #5, #8) and status LED
/// timings (spec 10.8). Initial guesses, checked on hardware in procedure 05.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FirmwareParams {
    /// A TX may take this long beyond twice its airtime before it counts as
    /// an error.
    pub tx_timeout_margin: Duration,
    /// Limit on preparing a TX or an RX.
    pub radio_prepare_timeout: Duration,
    /// Consecutive radio errors that trigger a reset and re-initialisation.
    pub radio_reinit_after_errors: u8,
    /// The watchdog stops being fed once one radio operation, or one
    /// application loop iteration, has taken this long.
    pub stall_limit: Duration,
    /// Consecutive silent GNSS periods before the configuration is re-sent.
    pub gnss_reconfigure_after_silences: u8,
    /// After an impact, the accelerometer's interrupt is ignored this long,
    /// so a knock that rings gives one `Impact`, not one per spike.
    pub impact_refractory: Duration,
    /// "Not ready" beep period while the tag cannot beacon.
    pub not_ready_beep_period: Duration,
    /// SX1262 boosted RX gain: about 3 dB of downlink for its current,
    /// measured in procedure 06 (ADR 0122).
    pub rx_boost: bool,
    /// Status LED (spec 10.8, ADR 0127): one flash is this long on ...
    pub led_flash: Duration,
    /// ... and this long off before the next flash of the same pattern.
    pub led_gap: Duration,
    /// The fault pattern repeats this often while a fault lasts ...
    pub led_fault_period: Duration,
    /// ... with this many flashes.
    pub led_fault_flashes: u8,
}

impl FirmwareParams {
    #[must_use]
    pub const fn v0() -> Self {
        Self {
            tx_timeout_margin: Duration::from_millis(500),
            radio_prepare_timeout: Duration::from_millis(500),
            radio_reinit_after_errors: 3,
            stall_limit: Duration::from_secs(5),
            gnss_reconfigure_after_silences: 4,
            impact_refractory: Duration::from_millis(1000),
            not_ready_beep_period: Duration::from_secs(10),
            rx_boost: true,
            led_flash: Duration::from_millis(30),
            led_gap: Duration::from_millis(200),
            led_fault_period: Duration::from_secs(2),
            led_fault_flashes: 3,
        }
    }

    /// The time limit for a TX of `airtime_us`: twice the airtime plus the
    /// margin.
    #[must_use]
    pub fn tx_timeout(&self, airtime_us: u32) -> Duration {
        Duration::from_millis(u64::from(airtime_us).div_ceil(500)) + self.tx_timeout_margin
    }
}

/// Bootloader timings (spec 10.7, ADR 0102). Initial guesses, checked on
/// hardware in procedure 11.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BootParams {
    /// The tag enters DFU mode when SOS is held this long while USB is
    /// plugged in.
    pub recovery_hold: Duration,
    /// The modem enters DFU mode on a second RESET press within this window.
    pub double_tap_window: Duration,
    /// DFU mode resets after this long without a DFU request.
    pub dfu_idle_timeout: Duration,
    /// After a reset, VBUS counts as absent only once it has stayed
    /// undetected this long (spec 10.7 step 7).
    pub vbus_settle: Duration,
}

impl BootParams {
    #[must_use]
    pub const fn v0() -> Self {
        Self {
            recovery_hold: Duration::from_secs(5),
            double_tap_window: Duration::from_millis(500),
            dfu_idle_timeout: Duration::from_secs(120),
            vbus_settle: Duration::from_millis(100),
        }
    }
}

/// Transmit scheduling and RX-window timing (7.1, 7.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct SchedParams {
    /// Beacon interval per state value 0–5 (IDLE … SOS).
    pub interval: [Duration; 6],
    /// Uniform jitter, ± per mille of the interval.
    pub jitter_permille: u16,
    /// Interval floor below `critical_battery_pct`, all states but SOS.
    pub critical_min_interval: Duration,
    /// Interval floor below `critical_battery_pct` in SOS.
    pub critical_min_interval_sos: Duration,
    /// Test-mode beacon interval (10.1).
    pub test_mode_interval: Duration,
    /// Airtime budget per rolling window (360 s per hour = 10%).
    pub duty_budget: Duration,
    pub duty_window: Duration,
    /// RX window after TX end, ALERT and SOS only.
    pub rx_open_after: Duration,
    pub rx_close_after: Duration,
    /// Responder slots after the received frame's `rx_done`.
    pub shore_slot: Duration,
    pub mobile_slot: Duration,
    /// A station answering inside another station's area (14.10, ADR 0137).
    pub deferred_slot: Duration,
    /// A station holds back in another station's area until the frame's
    /// `state_age` reaches this without `seen_received` (14.10). Initial guess.
    pub seen_defer: Duration,
    /// ± jitter on responder slots.
    pub slot_jitter: Duration,
    /// A SEEN may acknowledge any of the last this-many frames.
    pub seen_seq_window: u32,
    /// The repeat of the first emergency frame waits for that frame's RX
    /// window to close, then a uniform delay below this (ADR 0122).
    pub emergency_repeat_spread: Duration,
}

impl SchedParams {
    #[must_use]
    pub const fn v0() -> Self {
        Self {
            // RIDING/STOPPED/PRE_ALERT at 15 s from the M2 capacity sweep (ADR 0010).
            interval: [
                Duration::from_secs(30),
                Duration::from_secs(15),
                Duration::from_secs(15),
                Duration::from_secs(15),
                Duration::from_secs(5),
                Duration::from_secs(5),
            ],
            jitter_permille: 100,
            critical_min_interval: Duration::from_secs(60),
            critical_min_interval_sos: Duration::from_secs(10),
            test_mode_interval: Duration::from_secs(2),
            duty_budget: Duration::from_secs(360),
            duty_window: Duration::from_secs(3600),
            rx_open_after: Duration::from_millis(200),
            rx_close_after: Duration::from_millis(1500),
            shore_slot: Duration::from_millis(400),
            mobile_slot: Duration::from_millis(900),
            deferred_slot: Duration::from_millis(650),
            seen_defer: Duration::from_secs(10),
            slot_jitter: Duration::from_millis(50),
            seen_seq_window: 64,
            emergency_repeat_spread: Duration::from_secs(1),
        }
    }
}

impl Default for SchedParams {
    fn default() -> Self {
        Self::v0()
    }
}

/// Relay timing (7.9, 7.5, ADR 0112). Initial guesses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct RelayParams {
    /// A SEEN heard for X stops relays of X this long (`relay_ack_hold`).
    pub ack_hold: Duration,
    /// Backoff after X's RX window, uniform below this (`relay_backoff_max`).
    pub backoff_max: Duration,
    /// At most one relay of X per this long (`relay_min_interval`).
    pub min_interval: Duration,
    /// The relay slot after X's frame, for a SEEN passed back: after the
    /// shore (+400 ms) and mobile (+900 ms) slots, inside X's RX window.
    pub slot: Duration,
    /// ± jitter on the relay slot.
    pub slot_jitter: Duration,
    /// "Rider nearby in distress" repeats at most this often per source (7.5).
    pub buzz_period: Duration,
}

impl RelayParams {
    #[must_use]
    pub const fn v0() -> Self {
        Self {
            ack_hold: Duration::from_secs(30),
            backoff_max: Duration::from_secs(2),
            min_interval: Duration::from_secs(15),
            slot: Duration::from_millis(1300),
            slot_jitter: Duration::from_millis(50),
            buzz_period: Duration::from_secs(60),
        }
    }
}

impl Default for RelayParams {
    fn default() -> Self {
        Self::v0()
    }
}

/// Radio configuration, mirrored by the modem CONFIG message (5, 8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct RadioConfig {
    pub freq_hz: u32,
    pub sf: u8,
    pub bw_khz: u16,
    /// Coding rate denominator, 5–8 for 4/5–4/8 (modem protocol encoding).
    pub cr: u8,
    pub preamble: u16,
    /// Private sync word 0x12 (SX126x register value 0x1424).
    pub sync_word: u8,
    pub tx_power_dbm: i8,
}

impl RadioConfig {
    /// Lower and upper edge of the EU 869.40–869.65 MHz sub-band.
    pub const SUBBAND_MIN_HZ: u32 = 869_400_000;
    pub const SUBBAND_MAX_HZ: u32 = 869_650_000;

    #[must_use]
    pub const fn tag_v0() -> Self {
        Self {
            freq_hz: 869_525_000,
            sf: 7,
            bw_khz: 125,
            cr: 5,
            preamble: 8,
            sync_word: 0x12,
            tx_power_dbm: 22,
        }
    }

    #[must_use]
    pub const fn station_v0() -> Self {
        Self {
            tx_power_dbm: 14,
            ..Self::tag_v0()
        }
    }

    #[must_use]
    pub const fn modulation(&self) -> LoraModulation {
        LoraModulation {
            sf: self.sf,
            bw_hz: self.bw_khz as u32 * 1000,
            cr: self.cr.saturating_sub(4),
            preamble: self.preamble,
            explicit_header: true,
            crc: true,
            ldro: None,
        }
    }

    /// True when the whole channel sits inside the sub-band and fields are sane.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        let half = u32::from(self.bw_khz) * 500;
        let lo = self.freq_hz.saturating_sub(half);
        let hi = self.freq_hz.saturating_add(half);
        (5..=12).contains(&self.sf)
            && (5..=8).contains(&self.cr)
            && matches!(self.bw_khz, 125 | 250 | 500)
            && lo >= Self::SUBBAND_MIN_HZ
            && hi <= Self::SUBBAND_MAX_HZ
            && self.tx_power_dbm <= 22
    }
}

impl Default for RadioConfig {
    fn default() -> Self {
        Self::tag_v0()
    }
}

/// Maximum number of launch zones held by a tag.
pub const MAX_ZONES: usize = 8;

/// Everything a tag needs besides its key and sequence counter.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TagConfig {
    pub id: u32,
    pub profile: SportProfile,
    pub params: Params,
    pub sched: SchedParams,
    #[cfg_attr(feature = "serde", serde(default))]
    pub relay: RelayParams,
    pub radio: RadioConfig,
    pub zones: [Option<Circle>; MAX_ZONES],
    pub test_mode: bool,
}

impl TagConfig {
    #[must_use]
    pub fn new(id: u32, profile: SportProfile) -> Self {
        Self {
            id,
            profile,
            params: Params::for_profile(profile),
            sched: SchedParams::v0(),
            relay: RelayParams::v0(),
            radio: RadioConfig::tag_v0(),
            zones: [None; MAX_ZONES],
            test_mode: false,
        }
    }

    /// Adds a launch zone; returns false when all slots are used.
    pub fn add_zone(&mut self, zone: Circle) -> bool {
        match self.zones.iter_mut().find(|z| z.is_none()) {
            Some(slot) => {
                *slot = Some(zone);
                true
            }
            None => false,
        }
    }

    pub fn zones(&self) -> impl Iterator<Item = &Circle> {
        self.zones.iter().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tx_timeout_is_twice_the_airtime_plus_the_margin() {
        let fw = FirmwareParams::v0();
        // 61.7 ms at SF7 (spec 5): 2 × 61.7 rounds up to 124 ms.
        assert_eq!(fw.tx_timeout(61_700), Duration::from_millis(624));
        assert_eq!(fw.tx_timeout(0), Duration::from_millis(500));
        assert_eq!(
            fw.tx_timeout(u32::MAX),
            Duration::from_millis(8_589_935 + 500)
        );
    }

    #[test]
    fn profiles_differ_only_where_spec_says() {
        let w = Params::wing();
        let k = Params::kite();
        assert_eq!(w.t_prealert, Duration::from_secs(300));
        assert_eq!(k.t_prealert, Duration::from_secs(480));
        assert_eq!((w.g_impact, k.g_impact), (6, 8));
        assert_eq!(
            Params {
                t_prealert: w.t_prealert,
                g_impact: w.g_impact,
                ..k
            },
            w
        );
    }

    #[test]
    fn default_radio_is_inside_subband() {
        assert!(RadioConfig::tag_v0().is_valid());
        assert!(RadioConfig::station_v0().is_valid());
        let mut r = RadioConfig::tag_v0();
        r.freq_hz = 869_600_000; // 869.5375–869.6625 MHz pokes out of the band
        assert!(!r.is_valid());
        r = RadioConfig::tag_v0();
        r.bw_khz = 250; // 869.400–869.650 exactly fits
        assert!(r.is_valid());
    }

    #[test]
    fn radio_defaults_match_spec_5() {
        let t = RadioConfig::tag_v0();
        assert_eq!(t.freq_hz, 869_525_000);
        assert_eq!((t.sf, t.bw_khz, t.cr, t.preamble), (7, 125, 5, 8));
        assert_eq!(t.sync_word, 0x12);
        assert_eq!(t.tx_power_dbm, 22, "tag TX power");
        let s = RadioConfig::station_v0();
        assert_eq!(s.tx_power_dbm, 14, "station TX power, SEEN only");
        assert_eq!(
            RadioConfig {
                tx_power_dbm: 22,
                ..s
            },
            t
        );
        assert_eq!(RadioConfig::default(), t);
        assert_eq!(t.modulation(), LoraModulation::v0_default());
        // CR 4/8 on the modem protocol is 4 in the airtime formula.
        assert_eq!(RadioConfig { cr: 8, ..t }.modulation().cr, 4);
        assert_eq!(RadioConfig { bw_khz: 500, ..t }.modulation().bw_hz, 500_000);
    }

    #[test]
    fn radio_validity_limits() {
        let ok = RadioConfig::tag_v0();
        let bad = [
            RadioConfig { sf: 4, ..ok },
            RadioConfig { sf: 13, ..ok },
            RadioConfig { cr: 4, ..ok },
            RadioConfig { cr: 9, ..ok },
            RadioConfig { bw_khz: 62, ..ok },
            RadioConfig {
                tx_power_dbm: 23,
                ..ok
            },
            RadioConfig {
                freq_hz: 869_462_499,
                ..ok
            },
            RadioConfig {
                freq_hz: 869_587_501,
                ..ok
            },
        ];
        for r in bad {
            assert!(!r.is_valid(), "{r:?}");
        }
        let good = [
            RadioConfig { sf: 5, ..ok },
            RadioConfig { sf: 12, ..ok },
            RadioConfig { cr: 8, ..ok },
            RadioConfig {
                tx_power_dbm: -9,
                ..ok
            },
            // Channel edges exactly on the sub-band edges.
            RadioConfig {
                freq_hz: 869_462_500,
                ..ok
            },
            RadioConfig {
                freq_hz: 869_587_500,
                ..ok
            },
        ];
        for r in good {
            assert!(r.is_valid(), "{r:?}");
        }
    }

    #[test]
    fn profiles_and_sched_defaults() {
        assert_eq!(Params::for_profile(SportProfile::Wing), Params::wing());
        assert_eq!(Params::for_profile(SportProfile::Kite), Params::kite());
        assert_eq!(Params::default(), Params::wing());
        assert_eq!(SportProfile::default(), SportProfile::Wing);
        assert_eq!(SchedParams::default(), SchedParams::v0());
        let c = TagConfig::new(7, SportProfile::Kite);
        assert_eq!(c.params, Params::kite());
        assert_eq!(c.sched, SchedParams::v0());
        assert_eq!(c.relay, RelayParams::v0());
        assert_eq!(c.radio, RadioConfig::tag_v0());
        assert!(!c.test_mode);
        assert_eq!(c.zones().count(), 0);
    }

    #[test]
    fn zones_fill_up() {
        let mut c = TagConfig::new(1, SportProfile::Wing);
        for _ in 0..MAX_ZONES {
            assert!(c.add_zone(Circle::new(46.0, 9.0, 100.0)));
        }
        assert!(!c.add_zone(Circle::new(46.0, 9.0, 100.0)));
        assert_eq!(c.zones().count(), MAX_ZONES);
    }

    #[test]
    fn deferred_slot_fits_between_shore_and_mobile_slots() {
        // 7.6, 14.10: a SEEN in the shore slot ends before the deferred slot
        // can start, and one in the deferred slot before the mobile slot can.
        let s = SchedParams::v0();
        let seen = Duration::from_millis(
            u64::from(crate::airtime::airtime_us(
                &RadioConfig::tag_v0().modulation(),
                crate::frame::SEEN_FRAME_LEN,
            )) / 1000
                + 1,
        );
        let j = s.slot_jitter.as_millis();
        assert!(
            (s.shore_slot + s.slot_jitter + seen).as_millis() < s.deferred_slot.as_millis() - j
        );
        assert!(
            (s.deferred_slot + s.slot_jitter + seen).as_millis() < s.mobile_slot.as_millis() - j
        );
        assert!(s.deferred_slot + s.slot_jitter + seen < s.rx_close_after);
    }

    #[test]
    fn relay_slot_fits_between_mobile_slot_and_window_close() {
        // 7.9: the relay slot follows the shore (+400) and mobile (+900 ms)
        // slots, and a 33-byte RELAY of a SEEN (71.9 ms at SF7) ends before
        // X's RX window closes at +1500 ms.
        let r = RelayParams::v0();
        let s = SchedParams::v0();
        let seen_airtime = Duration::from_millis(72);
        let mobile_seen = Duration::from_millis(
            u64::from(crate::airtime::airtime_us(
                &RadioConfig::tag_v0().modulation(),
                crate::frame::SEEN_FRAME_LEN,
            )) / 1000
                + 1,
        );
        assert!(
            (s.mobile_slot + s.slot_jitter + mobile_seen).as_millis()
                < r.slot.as_millis() - r.slot_jitter.as_millis()
        );
        assert!(r.slot + r.slot_jitter + seen_airtime < s.rx_close_after);
        assert_eq!(
            (r.ack_hold, r.backoff_max, r.min_interval),
            (
                Duration::from_secs(30),
                Duration::from_secs(2),
                Duration::from_secs(15)
            )
        );
        assert_eq!(RelayParams::default(), r);
    }
}

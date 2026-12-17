//! GNSS receivers behind one thin interface (spec 10.1 `gnss`, ADR 0038).
//!
//! The board owns power sequencing and pins; a [`Receiver`] owns the baud
//! rate, the configuration it needs after every power-up and the decoding of
//! its output. `fw-tag` runs one UART task for whichever receiver is fitted:
//! it decodes through [`Fitted`], which needs no answer to that question, and
//! finds the receiver by sending the M10's first configuration message.
//!
//! Sources:
//! - [L76K-PS] Quectel *L76K&L26K GNSS 协议规范* v1.2: 2.3 (PCAS commands, no
//!   acknowledgement), appendix C (defaults: 9600 baud, 1 Hz, GPS + BeiDou,
//!   RMC, GGA, GSV, GSA, VTG, GLL, TXT and ZDA)
//! - [RAK12501-EX] RAK's `RAK12501_GPS_L76K.ino`: `Serial1.begin(9600)`
//!   <https://github.com/RAKWireless/WisBlock/blob/master/examples/common/sensors/RAK12501_GPS_L76K/RAK12501_GPS_L76K.ino>
//! - [MESH-GPS] Meshtastic `src/gps/GPS.cpp`: the L76K set-up, 250 ms apart
//!   <https://github.com/meshtastic/firmware/blob/master/src/gps/GPS.cpp>
//! - [M10-ID] u-blox M10 SPG 5.10 Interface Description, UBX-21035062 R03

use beacon_core::nmea::{self, Gga, NmeaParser, Sentence};
use beacon_core::params::NmeaAccuracy;
use beacon_core::tag::Fix;
use beacon_core::ubx::{self, NavPvt, UbxParser};

/// Buffer for the largest configuration message of any receiver.
pub const CONFIG_MAX: usize = 128;

/// Output the configuration should have switched off, arriving this long after
/// the last configuration message, means the receiver did not take it.
pub const CONFIG_SETTLE_MS: u64 = 3000;

/// What the task does after writing a configuration message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    /// Wait for [`Output::Ack`], retrying on silence.
    Ack,
    /// The receiver sends no acknowledgement: pause, then go on.
    PauseMs(u64),
}

/// One configuration message, written into the caller's buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConfigMsg {
    /// For the log.
    pub name: &'static str,
    pub len: usize,
    pub after: After,
}

/// What a received byte completed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    /// One navigation solution: a fix, or `None` without one.
    Solution(Option<Fix>),
    /// ACK (`true`) or NAK (`false`) of a configuration message.
    Ack(bool),
    /// Output the configuration switches off, by its sentence formatter.
    Unexpected([u8; 3]),
}

/// A GNSS receiver on a UART, as `fw-tag`'s GNSS task drives it.
pub trait Receiver: Default {
    /// For the log.
    const NAME: &'static str;
    /// The receiver's power-up baud rate; the tag never changes it, so a
    /// receiver that lost its configuration still answers.
    const BAUD: u32;
    /// Number of configuration messages, sent in order after every power-up.
    const CONFIG_STEPS: usize;

    /// Writes configuration message `step` into `out`. `None` past the last
    /// step or if `out` is too small.
    fn config(step: usize, out: &mut [u8]) -> Option<ConfigMsg>;

    /// Feeds one received byte.
    fn push(&mut self, b: u8) -> Option<Output>;
}

/// Every receiver's power-up baud rate. The UART opens before the receiver is
/// known, so there is one rate for all.
pub const BAUD: u32 = 9600;
const _: () = assert!(L76k::BAUD == BAUD && M10::BAUD == BAUD);

/// Whichever receiver is fitted (spec 10.1, ADR 0038): each byte goes to both
/// decoders. An L76K speaks only NMEA and a configured M10 only UBX, so one
/// of them reports; an M10 that lost its configuration speaks NMEA, which
/// gives fixes too.
#[derive(Clone, Debug, Default)]
pub struct Fitted {
    m10: M10,
    l76k: L76k,
}

impl Fitted {
    /// Feeds one received byte to both decoders.
    pub fn push(&mut self, b: u8) -> Option<Output> {
        let ubx = self.m10.push(b);
        let nmea = self.l76k.push(b);
        ubx.or(nmea)
    }
}

// --- Quectel L76K (RAK12501) ------------------------------------------------

/// PCAS04 constellation mode ([L76K-PS] 2.3.4): 3 = GPS + BeiDou, the module
/// default; QZSS is always on. Giorgio's choice for the RAK12501's own antenna
/// (ADR 0038). 1 = GPS only suits a narrow 1575 MHz patch; 7 adds GLONASS.
pub const L76K_CONSTELLATIONS: u8 = 3;
const _: () = assert!(L76K_CONSTELLATIONS >= 1 && L76K_CONSTELLATIONS <= 7);

/// The reference kit's RAK12501: NMEA out, PCAS in, no acknowledgements.
#[derive(Clone, Debug, Default)]
pub struct L76k {
    parser: NmeaParser,
    /// The latest GGA, for the HDOP of the next RMC.
    gga: Option<Gga>,
    acc: NmeaAccuracy,
}

impl Receiver for L76k {
    const NAME: &'static str = "L76K";
    /// [L76K-PS] appendix C; [RAK12501-EX].
    const BAUD: u32 = 9600;
    const CONFIG_STEPS: usize = 2;

    /// The L76K keeps no configuration across a `3V3_S` power cycle, so both
    /// messages go out at every boot, 250 ms apart as [MESH-GPS] does.
    fn config(step: usize, out: &mut [u8]) -> Option<ConfigMsg> {
        let mut pcas04 = *b"PCAS04,0";
        let (name, body): (&str, &[u8]) = match step {
            0 => {
                if let Some(mode) = pcas04.last_mut() {
                    *mode = b'0' + L76K_CONSTELLATIONS;
                }
                ("constellations", &pcas04)
            }
            // RMC and GGA every fix; GLL, GSA, GSV, VTG, ZDA and the antenna
            // TXT off ([L76K-PS] 2.3.3).
            1 => ("RMC and GGA only", b"PCAS03,1,0,0,0,1,0,0,0,0,0,,,0,0"),
            _ => return None,
        };
        let len = nmea::write_sentence(body, out).ok()?;
        Some(ConfigMsg {
            name,
            len,
            after: After::PauseMs(250),
        })
    }

    fn push(&mut self, b: u8) -> Option<Output> {
        match self.parser.push(b)? {
            Sentence::Gga(g) => {
                self.gga = Some(g);
                None
            }
            Sentence::Rmc(r) => Some(Output::Solution(r.to_fix(self.gga.as_ref(), &self.acc))),
            Sentence::Txt => None,
            Sentence::Other(f) => Some(Output::Unexpected(f)),
        }
    }
}

// --- u-blox MAX-M10S (rev B) ----------------------------------------------

/// The tag board's MAX-M10S: UBX only, configured with CFG-VALSET (spec 21.5).
#[derive(Clone, Debug, Default)]
pub struct M10 {
    parser: UbxParser,
}

impl Receiver for M10 {
    const NAME: &'static str = "MAX-M10S";
    /// The module's power-up rate, 9600: not the M10 firmware default (`ubx::m10::UART1_DEFAULT_BAUD`).
    const BAUD: u32 = ubx::m10::UART1_DEFAULT_BAUD;
    const CONFIG_STEPS: usize = 2;

    /// Port and rate, then signals, into RAM and BBR. The first ACK also
    /// proves the UART link and the M10 configuration interface.
    fn config(step: usize, out: &mut [u8]) -> Option<ConfigMsg> {
        let layers = ubx::LAYER_RAM | ubx::LAYER_BBR;
        let (name, len) = match step {
            0 => (
                "port and rate",
                ubx::cfg_valset(layers, &ubx::m10_port_items(), out),
            ),
            1 => (
                "signals",
                ubx::cfg_valset(layers, &ubx::m10_signal_items(), out),
            ),
            _ => return None,
        };
        Some(ConfigMsg {
            name,
            len: len.ok()?,
            after: After::Ack,
        })
    }

    fn push(&mut self, b: u8) -> Option<Output> {
        let msg = self.parser.push(b)?;
        if let Ok(pvt) = NavPvt::parse(&msg) {
            return Some(Output::Solution(pvt.to_fix()));
        }
        ubx::ack_for(&msg, ubx::CLASS_CFG, ubx::ID_CFG_VALSET).map(Output::Ack)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn configs<R: Receiver>() -> Vec<(ConfigMsg, Vec<u8>)> {
        (0..R::CONFIG_STEPS)
            .map(|i| {
                let mut out = [0u8; CONFIG_MAX];
                let m = R::config(i, &mut out).unwrap();
                (m, out[..m.len].to_vec())
            })
            .collect()
    }

    fn outputs<R: Receiver>(r: &mut R, bytes: &[u8]) -> Vec<Output> {
        bytes.iter().filter_map(|&b| r.push(b)).collect()
    }

    fn outputs_of(r: &mut Fitted, bytes: &[u8]) -> Vec<Output> {
        bytes.iter().filter_map(|&b| r.push(b)).collect()
    }

    fn nmea_line(body: &str) -> Vec<u8> {
        let mut out = [0u8; 96];
        let n = nmea::write_sentence(body.as_bytes(), &mut out).unwrap();
        out[..n].to_vec()
    }

    #[test]
    fn config_steps_end_where_they_say() {
        let mut out = [0u8; CONFIG_MAX];
        assert!(L76k::config(L76k::CONFIG_STEPS, &mut out).is_none());
        assert!(M10::config(M10::CONFIG_STEPS, &mut out).is_none());
        assert_eq!(configs::<L76k>().len(), 2);
        assert_eq!(configs::<M10>().len(), 2);
    }

    #[test]
    fn l76k_config_is_the_documented_pcas_sentences() {
        let c = configs::<L76k>();
        // Checksums as published: [L76K-PS] 2.3.4 example, [MESH-GPS].
        assert_eq!(c[0].1, b"$PCAS04,3*1A\r\n");
        assert_eq!(c[1].1, b"$PCAS03,1,0,0,0,1,0,0,0,0,0,,,0,0*02\r\n");
        for (m, _) in &c {
            assert_eq!(m.after, After::PauseMs(250));
        }
        assert_eq!(
            (c[0].0.name, c[1].0.name),
            ("constellations", "RMC and GGA only")
        );
    }

    #[test]
    fn config_into_a_small_buffer_is_refused() {
        let mut small = [0u8; 8];
        assert!(L76k::config(0, &mut small).is_none());
        assert!(M10::config(0, &mut small).is_none());
    }

    #[test]
    fn m10_config_is_acked_valset() {
        for (m, bytes) in configs::<M10>() {
            assert_eq!(m.after, After::Ack);
            let mut p = UbxParser::default();
            let msg = bytes.iter().filter_map(|&b| p.push(b)).last().unwrap();
            assert_eq!((msg.class, msg.id), (ubx::CLASS_CFG, ubx::ID_CFG_VALSET));
            // Version 0, then the layers: RAM and BBR ([M10-ID] 3.10.5).
            assert_eq!(msg.payload()[..2], [0, ubx::LAYER_RAM | ubx::LAYER_BBR]);
        }
    }

    #[test]
    fn bauds_are_the_power_up_defaults() {
        assert_eq!(L76k::BAUD, 9600);
        assert_eq!(M10::BAUD, 9600);
    }

    #[test]
    fn the_m10_probe_cannot_open_a_sentence_in_an_l76k() {
        // An L76K receives the M10's first message too (spec 10.1): with no
        // `$` in it, the L76K's NMEA input sees only noise between sentences.
        let (_, probe) = configs::<M10>().remove(0);
        assert!(!probe.contains(&b'$'), "{probe:02x?}");
    }

    #[test]
    fn fitted_decodes_whichever_receiver_speaks() {
        let mut payload = [0u8; ubx::NAV_PVT_LEN];
        payload[20] = 3; // 3D
        payload[21] = 1; // gnssFixOK
        payload[24..28].copy_from_slice(&93_500_000i32.to_le_bytes());
        payload[28..32].copy_from_slice(&461_500_000i32.to_le_bytes());
        let mut buf = [0u8; 128];
        let n = ubx::write_frame(ubx::CLASS_NAV, ubx::ID_NAV_PVT, &payload, &mut buf).unwrap();
        let pvt = buf[..n].to_vec();
        let ack = [ubx::CLASS_CFG, ubx::ID_CFG_VALSET];
        let n = ubx::write_frame(ubx::CLASS_ACK, ubx::ID_ACK_ACK, &ack, &mut buf).unwrap();
        let ack = buf[..n].to_vec();
        let rmc = nmea_line("GNRMC,120001.000,A,4609.0,N,00921.0,E,1.0,0.0,091026,,,A,V");

        // An M10 taking its configuration: NMEA, the ACK, then UBX.
        let mut r = Fitted::default();
        let out = outputs_of(&mut r, &[rmc, ack, pvt].concat());
        let [
            Output::Solution(Some(a)),
            Output::Ack(true),
            Output::Solution(Some(b)),
        ] = out[..]
        else {
            panic!("{out:?}")
        };
        assert_eq!((a.lat_e7, a.lon_e7), (461_500_000, 93_500_000));
        assert_eq!((b.lat_e7, b.lon_e7), (461_500_000, 93_500_000));
    }

    #[test]
    fn l76k_turns_an_epoch_into_one_solution() {
        let mut r = L76k::default();
        let mut s =
            nmea_line("GNGGA,120001.000,4609.00000,N,00921.00000,E,1,08,0.8,300.0,M,48.0,M,,");
        s.extend(nmea_line(
            "GNRMC,120001.000,A,4609.00000,N,00921.00000,E,16.00,90.00,091026,,,A,V",
        ));
        s.extend(nmea_line("GPTXT,01,01,02,MA=CASIC"));
        let out = outputs(&mut r, &s);
        let [Output::Solution(Some(f))] = out[..] else {
            panic!("{out:?}")
        };
        assert_eq!((f.lat_e7, f.lon_e7), (461_500_000, 93_500_000));
        assert_eq!(
            (f.h_acc_mm, f.speed_mmps, f.speed_acc_mmps),
            (2400, 8231, 160)
        );
        assert_eq!(r.parser.errors, 0);
    }

    #[test]
    fn l76k_reports_no_fix_and_flags_sentences_it_should_not_send() {
        let mut r = L76k::default();
        let mut s = nmea_line("GNRMC,,V,,,,,,,,,,N,V");
        s.extend(nmea_line("GPGSV,1,1,00,0"));
        s.extend(nmea_line("GNVTG,,T,,M,,N,,K,N"));
        assert_eq!(
            outputs(&mut r, &s),
            vec![
                Output::Solution(None),
                Output::Unexpected(*b"GSV"),
                Output::Unexpected(*b"VTG"),
            ]
        );
    }

    #[test]
    fn l76k_resets_cleanly() {
        // The task replaces the receiver after GNSS_SILENCE: no stale GGA.
        let mut r = L76k::default();
        outputs(&mut r, &nmea_line("GNGGA,120001.000,,,,,1,08,0.8,,,,,,"));
        r = L76k::default();
        let out = outputs(
            &mut r,
            &nmea_line("GNRMC,120001.000,A,4609.0,N,00921.0,E,1.0,0.0,091026,,,A,V"),
        );
        let [Output::Solution(Some(f))] = out[..] else {
            panic!("{out:?}")
        };
        assert_eq!(f.h_acc_mm, u32::MAX);
    }

    #[test]
    fn l76k_counts_bad_lines() {
        let mut r = L76k::default();
        let out = outputs(&mut r, b"$GNRMC,120001.000,A*00\r\n");
        assert!(out.is_empty(), "{out:?}");
        assert_eq!(r.parser.errors, 1);
    }

    #[test]
    fn m10_decodes_nav_pvt_and_acks() {
        let mut r = M10::default();
        let mut payload = [0u8; ubx::NAV_PVT_LEN];
        payload[20] = 3; // 3D
        payload[21] = 1; // gnssFixOK
        payload[24..28].copy_from_slice(&93_500_000i32.to_le_bytes());
        payload[28..32].copy_from_slice(&461_500_000i32.to_le_bytes());
        let mut buf = [0u8; 128];
        let n = ubx::write_frame(ubx::CLASS_NAV, ubx::ID_NAV_PVT, &payload, &mut buf).unwrap();
        let mut s = buf[..n].to_vec();
        payload[21] = 0; // no gnssFixOK
        let n = ubx::write_frame(ubx::CLASS_NAV, ubx::ID_NAV_PVT, &payload, &mut buf).unwrap();
        s.extend_from_slice(&buf[..n]);
        for id in [ubx::ID_ACK_ACK, ubx::ID_ACK_NAK] {
            let ack = [ubx::CLASS_CFG, ubx::ID_CFG_VALSET];
            let n = ubx::write_frame(ubx::CLASS_ACK, id, &ack, &mut buf).unwrap();
            s.extend_from_slice(&buf[..n]);
        }
        // An ACK for another message and an unrelated UBX message are ignored.
        let n = ubx::write_frame(
            ubx::CLASS_ACK,
            ubx::ID_ACK_ACK,
            &[ubx::CLASS_CFG, 0x01],
            &mut buf,
        )
        .unwrap();
        s.extend_from_slice(&buf[..n]);
        let n = ubx::write_frame(ubx::CLASS_MON, ubx::ID_MON_VER, &[], &mut buf).unwrap();
        s.extend_from_slice(&buf[..n]);
        // NMEA from an unconfigured M10 is not UBX: ignored.
        s.extend(nmea_line("GNGSV,1,1,00,0"));
        let out = outputs(&mut r, &s);
        let [
            Output::Solution(Some(f)),
            Output::Solution(None),
            Output::Ack(true),
            Output::Ack(false),
        ] = out[..]
        else {
            panic!("{out:?}")
        };
        assert_eq!((f.lat_e7, f.lon_e7), (461_500_000, 93_500_000));
        assert_eq!(r.parser.errors, 0);
    }
}

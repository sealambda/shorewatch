//! Provisioned tag configuration and its flash record (spec 10.1 `storage`).
//!
//! Record layout v1 (little-endian), followed by CRC-16/CCITT-FALSE over all
//! preceding bytes:
//!
//! | off | size | field |
//! | --- | --- | --- |
//! | 0 | 1 | record version = 1 |
//! | 1 | 3 | tag ID (u24, 0 = unset) |
//! | 4 | 1 | key present (0/1) |
//! | 5 | 16 | community key |
//! | 21 | 1 | profile (0 wing, 1 kite) |
//! | 22 | 1 | test mode (0/1) |
//! | 23 | 1 | zone count (≤ 8) |
//! | 24 | 10 × 8 | zones: lat_e7 i32, lon_e7 i32, radius_m u16 |
//! | 104 | 2 | CRC |

use beacon_core::frame::IdKind;
use beacon_core::geo::Circle;
use beacon_core::modem_proto::crc16_ccitt_false;
use beacon_core::params::{MAX_ZONES, SportProfile, TagConfig};
use beacon_core::state::{Reason, Retained, State};

pub const RECORD_VERSION: u8 = 1;
const ZONE_LEN: usize = 10;
const BODY_LEN: usize = 24 + ZONE_LEN * MAX_ZONES;
/// Encoded record length including the CRC.
pub const RECORD_LEN: usize = BODY_LEN + 2;

/// A launch zone in integer units, as stored and typed on the console.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Zone {
    pub lat_e7: i32,
    pub lon_e7: i32,
    pub radius_m: u16,
}

impl Zone {
    #[must_use]
    pub fn circle(&self) -> Circle {
        Circle::new(
            f64::from(self.lat_e7) / 1e7,
            f64::from(self.lon_e7) / 1e7,
            f64::from(self.radius_m),
        )
    }
}

/// Everything set through the provisioning console.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Provisioned {
    /// Tag ID, 0 when unset.
    pub id: u32,
    pub key: Option<[u8; 16]>,
    pub profile: SportProfile,
    pub test_mode: bool,
    pub zones: [Option<Zone>; MAX_ZONES],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum RecordError {
    TooShort,
    Version,
    Crc,
    Field,
}

impl Provisioned {
    /// True once ID and key are set, i.e. the tag may transmit.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        IdKind::of(self.id) == IdKind::Tag && self.key.is_some()
    }

    #[must_use]
    pub fn zone_count(&self) -> usize {
        self.zones.iter().flatten().count()
    }

    pub fn add_zone(&mut self, z: Zone) -> bool {
        match self.zones.iter_mut().find(|z| z.is_none()) {
            Some(slot) => {
                *slot = Some(z);
                true
            }
            None => false,
        }
    }

    /// The `TagConfig` for `TagApp`, or `None` until provisioning is complete.
    #[must_use]
    pub fn tag_config(&self) -> Option<TagConfig> {
        if !self.is_complete() {
            return None;
        }
        let mut cfg = TagConfig::new(self.id, self.profile);
        cfg.test_mode = self.test_mode;
        for z in self.zones.iter().flatten() {
            cfg.add_zone(z.circle());
        }
        Some(cfg)
    }

    #[must_use]
    pub fn encode(&self) -> [u8; RECORD_LEN] {
        let mut b = [0u8; RECORD_LEN];
        b[0] = RECORD_VERSION;
        let id = self.id.to_le_bytes();
        b[1..4].copy_from_slice(&[id[0], id[1], id[2]]);
        if let Some(k) = self.key {
            b[4] = 1;
            b[5..21].copy_from_slice(&k);
        }
        b[21] = match self.profile {
            SportProfile::Wing => 0,
            SportProfile::Kite => 1,
        };
        b[22] = u8::from(self.test_mode);
        let zones = self.zones.iter().flatten();
        let mut n = 0u8;
        for (chunk, z) in b[24..BODY_LEN]
            .as_chunks_mut::<ZONE_LEN>()
            .0
            .iter_mut()
            .zip(zones)
        {
            chunk[0..4].copy_from_slice(&z.lat_e7.to_le_bytes());
            chunk[4..8].copy_from_slice(&z.lon_e7.to_le_bytes());
            chunk[8..10].copy_from_slice(&z.radius_m.to_le_bytes());
            n += 1;
        }
        b[23] = n;
        let crc = crc16_ccitt_false(&b[..BODY_LEN]).to_le_bytes();
        b[BODY_LEN..].copy_from_slice(&crc);
        b
    }

    /// Decodes a stored record.
    ///
    /// # Errors
    ///
    /// [`RecordError::TooShort`] for fewer than a record's bytes,
    /// [`RecordError::Version`] for another record version, [`RecordError::Crc`]
    /// when the CRC does not match, and [`RecordError::Field`] for an unknown
    /// sport profile or too many zones.
    pub fn decode(bytes: &[u8]) -> Result<Self, RecordError> {
        let b: &[u8; RECORD_LEN] = bytes
            .get(..RECORD_LEN)
            .and_then(|s| s.try_into().ok())
            .ok_or(RecordError::TooShort)?;
        if b[0] != RECORD_VERSION {
            return Err(RecordError::Version);
        }
        let crc = u16::from_le_bytes([b[BODY_LEN], b[BODY_LEN + 1]]);
        if crc16_ccitt_false(&b[..BODY_LEN]) != crc {
            return Err(RecordError::Crc);
        }
        let mut p = Provisioned {
            id: u32::from_le_bytes([b[1], b[2], b[3], 0]),
            ..Provisioned::default()
        };
        if b[4] == 1 {
            let mut k = [0u8; 16];
            k.copy_from_slice(&b[5..21]);
            p.key = Some(k);
        }
        p.profile = match b[21] {
            0 => SportProfile::Wing,
            1 => SportProfile::Kite,
            _ => return Err(RecordError::Field),
        };
        p.test_mode = b[22] == 1;
        let n = usize::from(b[23]);
        if n > MAX_ZONES {
            return Err(RecordError::Field);
        }
        for (chunk, slot) in b[24..BODY_LEN]
            .as_chunks::<ZONE_LEN>()
            .0
            .iter()
            .zip(p.zones.iter_mut())
            .take(n)
        {
            *slot = Some(Zone {
                lat_e7: i32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]),
                lon_e7: i32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]),
                radius_m: u16::from_le_bytes([chunk[8], chunk[9]]),
            });
        }
        Ok(p)
    }
}

/// Encodes/decodes the persisted `seq_reserved` (spec 6.5) with a CRC.
#[must_use]
pub fn encode_seq_reserved(v: u32) -> [u8; 6] {
    let mut b = [0u8; 6];
    b[..4].copy_from_slice(&v.to_le_bytes());
    let crc = crc16_ccitt_false(&b[..4]).to_le_bytes();
    b[4..].copy_from_slice(&crc);
    b
}

#[must_use]
pub fn decode_seq_reserved(b: &[u8]) -> Option<u32> {
    let b: &[u8; 6] = b.get(..6)?.try_into().ok()?;
    let crc = u16::from_le_bytes([b[4], b[5]]);
    (crc16_ccitt_false(&b[..4]) == crc).then(|| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// Encodes/decodes the retained state (spec 7.8, 10.6): the on-air state
/// byte with its alert reason (ADR 0114), SEEN level, impact flag, CRC-16.
#[must_use]
pub fn encode_retained(r: Retained) -> [u8; 5] {
    let state = ((r.reason as u8) << 4) | r.state as u8;
    let mut b = [state, r.seen_level, u8::from(r.impact), 0, 0];
    let crc = crc16_ccitt_false(&b[..3]).to_le_bytes();
    b[3..].copy_from_slice(&crc);
    b
}

/// `None` for a record that fails its CRC or holds an unknown state; the
/// caller then starts in IDLE. A record from before the reason reads as
/// reason 0, and a reserved reason as `None`: neither blocks a resume.
#[must_use]
pub fn decode_retained(b: &[u8]) -> Option<Retained> {
    let b: &[u8; 5] = b.get(..5)?.try_into().ok()?;
    if crc16_ccitt_false(&b[..3]) != u16::from_le_bytes([b[3], b[4]]) {
        return None;
    }
    Some(Retained {
        state: State::from_u8(b[0] & 0x0F)?,
        seen_level: b[1],
        impact: b[2] != 0,
        reason: Reason::from_u8(b[0] >> 4).unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Provisioned {
        let mut p = Provisioned {
            id: 0x00_0042,
            key: Some([7; 16]),
            profile: SportProfile::Kite,
            test_mode: true,
            ..Default::default()
        };
        p.add_zone(Zone {
            lat_e7: 461_520_000,
            lon_e7: 93_300_000,
            radius_m: 120,
        });
        p.add_zone(Zone {
            lat_e7: -339_000_000,
            lon_e7: 184_000_000,
            radius_m: 80,
        });
        p
    }

    #[test]
    fn record_round_trip() {
        let p = sample();
        let b = p.encode();
        assert_eq!(b.len(), RECORD_LEN);
        assert_eq!(Provisioned::decode(&b).unwrap(), p);
    }

    #[test]
    fn record_rejects_corruption() {
        let mut b = sample().encode();
        b[10] ^= 1;
        assert_eq!(Provisioned::decode(&b), Err(RecordError::Crc));
        assert_eq!(Provisioned::decode(&b[..5]), Err(RecordError::TooShort));
    }

    #[test]
    fn tag_config_requires_id_and_key() {
        let mut p = sample();
        let c = p.tag_config().unwrap();
        assert_eq!(c.id, 0x42);
        assert!(c.test_mode);
        assert_eq!(c.zones().count(), 2);
        assert_eq!(c.params, beacon_core::params::Params::kite());
        p.key = None;
        assert!(p.tag_config().is_none());
        p.key = Some([1; 16]);
        p.id = 0xF0_0001; // station range: not a tag
        assert!(p.tag_config().is_none());
    }

    #[test]
    fn retained_round_trip() {
        let r = Retained {
            state: State::Sos,
            seen_level: 2,
            impact: true,
            reason: Reason::Manual,
        };
        let b = encode_retained(r);
        assert_eq!(b[0], 0x55, "the on-air state byte (ADR 0114)");
        assert_eq!(decode_retained(&b), Some(r));
        // A record from before the reason resumes with reason 0.
        let mut old = [State::Alert as u8, 1, 1, 0, 0];
        let crc = crc16_ccitt_false(&old[..3]).to_le_bytes();
        old[3..].copy_from_slice(&crc);
        assert_eq!(
            decode_retained(&old),
            Some(Retained {
                state: State::Alert,
                seen_level: 1,
                impact: true,
                reason: Reason::None,
            })
        );
        let alert = Retained {
            state: State::Alert,
            reason: Reason::Impact,
            ..r
        };
        assert_eq!(encode_retained(alert)[0], 0x24);
        assert_eq!(decode_retained(&encode_retained(alert)), Some(alert));
        for i in 0..5 {
            let mut bad = b;
            bad[i] ^= 1;
            assert_eq!(decode_retained(&bad), None, "byte {i}");
        }
        let mut unknown = encode_retained(r);
        unknown[0] = 9;
        let crc = crc16_ccitt_false(&unknown[..3]).to_le_bytes();
        unknown[3..].copy_from_slice(&crc);
        assert_eq!(decode_retained(&unknown), None);
        assert_eq!(decode_retained(&b[..4]), None);
    }

    #[test]
    fn seq_reserved_round_trip() {
        let b = encode_seq_reserved(123_456);
        assert_eq!(decode_seq_reserved(&b), Some(123_456));
        let mut bad = b;
        bad[0] ^= 1;
        assert_eq!(decode_seq_reserved(&bad), None);
    }
}

//! RIB autopilot (`behaviour = "dispatch_on_alert"`, ADR 0006): decodes only
//! the frames its own radio receives, heads for the latest SOS or ALERT
//! position and answers with SEEN level 2 in the mobile slot (spec 7.6, 15).
//! The same logic backs `rib-cli --auto`.

use std::collections::BTreeMap;

use beacon_core::Instant;
use beacon_core::crypto::Keys;
use beacon_core::frame::{self, Frame, IdKind, MsgType, ResponderKind, Seen};
use beacon_core::geo::{self, LatLon};
use beacon_core::params::SchedParams;
use beacon_core::replay::ReplayWindow;
use beacon_core::sched;
use beacon_core::state::State;
use rand_core::Rng;

/// What the responder knows about one tag in trouble.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    pub id: u32,
    pub pos: LatLon,
    pub state: u8,
    pub sos: bool,
    pub last_seen_ms: u64,
    pub last_seq: u32,
}

/// Frame handling shared by the in-process autopilot and `rib-cli`.
pub struct Responder {
    pub id: u32,
    keys: Keys,
    seq: u32,
    windows: BTreeMap<u32, ReplayWindow>,
    pub targets: BTreeMap<u32, Target>,
    sched: SchedParams,
    /// Answer SOS/ALERT frames with SEEN level 2.
    pub auto_seen: bool,
    /// Stop answering once the tag reports `responder_coming` (ADR 0009).
    pub until_acknowledged: bool,
}

impl Responder {
    #[must_use]
    pub fn new(id: u32, keys: Keys, seq: u32) -> Self {
        Self {
            id,
            keys,
            seq,
            windows: BTreeMap::new(),
            targets: BTreeMap::new(),
            sched: SchedParams::v0(),
            auto_seen: true,
            until_acknowledged: true,
        }
    }

    #[must_use]
    pub fn seq(&self) -> u32 {
        self.seq
    }

    /// Decodes a received frame. Returns `Some((tx_at_ms, bytes))` when a
    /// SEEN level 2 should be sent in the mobile slot.
    pub fn on_frame(
        &mut self,
        rx_done_ms: u64,
        bytes: &[u8],
        rng: &mut impl Rng,
    ) -> Option<(u64, Vec<u8>)> {
        let f = frame::decode(&self.keys, bytes).ok()?;
        let pos = f.position_body().copied()?;
        let id = f.header.src_id;
        if IdKind::of(id) != IdKind::Tag {
            return None;
        }
        if !self
            .windows
            .entry(id)
            .or_default()
            .accept(f.header.seq)
            .is_accept()
        {
            return None;
        }
        let sos = f.header.msg_type == MsgType::Sos;
        let emergency = sos || pos.state == State::Alert as u8;
        if !emergency {
            self.targets.remove(&id);
            return None;
        }
        let prev = self.targets.get(&id).map(|t| t.pos);
        // Keep the last known position when the fix is stale or absent; a tag
        // that has never had a fix gives nothing to steer to (ADR 0026).
        let p = match prev {
            Some(prev) if !pos.flags.fix_valid() || !pos.has_position() => prev,
            None if !pos.has_position() => return None,
            _ => pos.latlon(),
        };
        self.targets.insert(
            id,
            Target {
                id,
                pos: p,
                state: pos.state,
                sos,
                last_seen_ms: rx_done_ms,
                last_seq: f.header.seq,
            },
        );
        if self.until_acknowledged && pos.flags.responder_coming() {
            return None;
        }
        self.auto_seen
            .then(|| self.seen(id, f.header.seq, 2, rx_done_ms, rng))
            .flatten()
    }

    /// Builds a SEEN for `target` acknowledging `target_seq`, scheduled in the
    /// mobile slot after `rx_done_ms`.
    pub fn seen(
        &mut self,
        target: u32,
        target_seq: u32,
        level: u8,
        rx_done_ms: u64,
        rng: &mut impl Rng,
    ) -> Option<(u64, Vec<u8>)> {
        let f = Frame::seen(
            self.id,
            self.seq,
            Seen {
                target_id: target,
                target_seq,
                level,
                responder_kind: ResponderKind::Mobile as u8,
            },
        );
        let fb = frame::encode(&self.keys, &f).ok()?;
        self.seq += 1;
        let at = sched::responder_tx_at(
            Instant::from_millis(rx_done_ms),
            ResponderKind::Mobile,
            &self.sched,
            rng,
        );
        Some((at.as_millis(), fb.as_slice().to_vec()))
    }

    /// The nearest active target to `here`.
    #[must_use]
    pub fn nearest(&self, here: LatLon) -> Option<&Target> {
        self.targets
            .values()
            .min_by(|a, b| geo::distance_m(here, a.pos).total_cmp(&geo::distance_m(here, b.pos)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use beacon_core::frame::{Flags, Position};

    fn sos(seq: u32, lat: f64, lon: f64, fix_valid: bool) -> Vec<u8> {
        let p = Position {
            lat: geo::lat_to_i24(lat),
            lon: geo::lon_to_i24(lon),
            state: State::Sos as u8,
            flags: Flags(if fix_valid { Flags::FIX_VALID } else { 0 }),
            fix_age: if fix_valid { 0 } else { 255 },
            ..Position::default()
        };
        frame::encode(&Keys::derive(&[7; 16]), &Frame::sos(0x07, seq, p))
            .map(|f| f.as_slice().to_vec())
            .unwrap_or_default()
    }

    #[test]
    fn never_fixed_sos_is_not_a_target_until_it_has_a_position() {
        // ADR 0026: lat = lon = 0 without fix_valid is no position, not 0°N 0°E.
        let mut r = Responder::new(0xF1_0001, Keys::derive(&[7; 16]), 0);
        let mut rng = crate::rng::stream(1, 1);
        assert!(
            r.on_frame(1_000, &sos(1, 0.0, 0.0, false), &mut rng)
                .is_none()
        );
        assert!(r.nearest(LatLon::new(46.15, 9.35)).is_none());

        assert!(
            r.on_frame(6_000, &sos(2, 46.16, 9.34, true), &mut rng)
                .is_some()
        );
        // The fix is lost again: keep steering to the last known position.
        r.on_frame(11_000, &sos(3, 0.0, 0.0, false), &mut rng);
        let t = r.nearest(LatLon::new(46.15, 9.35)).map(|t| t.pos);
        assert!(t.is_some_and(|p| (p.lat - 46.16).abs() < 1e-4), "{t:?}");
    }
}

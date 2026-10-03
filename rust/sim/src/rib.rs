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
    /// Experimental: stop answering once the tag reports `responder_coming`.
    pub until_acknowledged: bool,
}

impl Responder {
    pub fn new(id: u32, keys: Keys, seq: u32) -> Self {
        Self {
            id,
            keys,
            seq,
            windows: BTreeMap::new(),
            targets: BTreeMap::new(),
            sched: SchedParams::v0(),
            auto_seen: true,
            until_acknowledged: false,
        }
    }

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
        let p = if pos.flags.fix_valid() || prev.is_none() {
            pos.latlon()
        } else {
            prev.unwrap_or_default()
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
    pub fn nearest(&self, here: LatLon) -> Option<&Target> {
        self.targets
            .values()
            .min_by(|a, b| geo::distance_m(here, a.pos).total_cmp(&geo::distance_m(here, b.pos)))
    }
}

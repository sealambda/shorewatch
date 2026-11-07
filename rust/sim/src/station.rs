//! Batch-mode station model: the subset of spec 14 the metrics need.
//!
//! It decodes with `beacon-core`, keeps a replay window per tag, raises
//! SOS / ALERT / WATCH alerts and lost-contact alerts (14.2), and answers
//! SOS and ALERT frames with SEEN level 1 in the shore slot until the tag
//! acknowledges it (14.3, ADR 0009). A RELAY's inner frame counts as its
//! sender's, without a link sample (14.9); the world sends the SHORE it
//! builds (ADR 0113). The
//! real station (Elixir) implements the full rule set; this model exists so
//! batch runs can measure detection and SEEN round trips without it.

use std::collections::{BTreeMap, VecDeque};

use beacon_core::Instant;
use beacon_core::areas::{self, Area, Slot};
use beacon_core::crypto::Keys;
use beacon_core::frame::{self, Frame, IdKind, MsgType, ResponderKind, Seen, Shore};
use beacon_core::geo::{Circle, LatLon};
use beacon_core::params::{Params, SchedParams};
use beacon_core::replay::{ReplayWindow, Verdict};
use beacon_core::sched;
use beacon_core::state::State;

use crate::rng::SimRng;
use crate::scenario::StationRules;

/// Alert levels (14.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Info,
    Watch,
    Alert,
    Sos,
}

impl Level {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Level::Info => "INFO",
            Level::Watch => "WATCH",
            Level::Alert => "ALERT",
            Level::Sos => "SOS",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum StationOut {
    /// A new alert.
    Alert {
        tag: u32,
        rule: &'static str,
        level: Level,
    },
    /// Transmit `bytes` at `at_ms` (simulation time).
    Send { at_ms: u64, bytes: Vec<u8> },
    /// A tag frame was accepted (for detection metrics); `via` is the
    /// relayer of a frame that came inside a RELAY (14.9).
    Accepted {
        tag: u32,
        msg_type: MsgType,
        state: u8,
        via: Option<u32>,
    },
}

#[derive(Clone, Debug, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the station's per-tag flags (SOS, alert, pre-alert, lost contact), which are independent"
)]
struct Tracked {
    window: ReplayWindow,
    last_seen_ms: u64,
    /// The beacon interval the newest frame announced (ADR 0090).
    interval_ms: u64,
    state: u8,
    pos: LatLon,
    sos: bool,
    alert: bool,
    prealert: bool,
    lost_watch: bool,
    lost_alert: bool,
    /// The last 5 minutes of `(rx_done_ms, margin_db, missed)` for the
    /// weak-link rule (ADR 0092): `missed` is the seq gap before the frame.
    link: VecDeque<(u64, f64, u32)>,
    weak: bool,
    responding_at_ms: Option<u64>,
}

pub struct StationModel {
    pub id: u32,
    seq: u32,
    keys: Keys,
    tracked: BTreeMap<u32, Tracked>,
    zones: Vec<Circle>,
    rules: StationRules,
    sched: SchedParams,
    /// Decode threshold of the spreading factor: margin = SNR − this.
    snr_threshold_db: f64,
    rng: SimRng,
    /// Every station's area of this operator (14.10), and the slot for a
    /// frame in none.
    areas: Vec<(u32, Vec<LatLon>)>,
    no_position_slot: Slot,
    pub rejected: u64,
    /// Tag frames the replay window refused (6.5).
    pub replayed: u64,
}

impl StationModel {
    #[must_use]
    pub fn new(id: u32, keys: Keys, zones: Vec<Circle>, rules: StationRules, rng: SimRng) -> Self {
        Self {
            id,
            seq: 0,
            keys,
            tracked: BTreeMap::new(),
            zones,
            rules,
            sched: SchedParams::v0(),
            snr_threshold_db: crate::channel::snr_threshold_db(7),
            rng,
            areas: Vec::new(),
            no_position_slot: Slot::Own,
            rejected: 0,
            replayed: 0,
        }
    }

    /// Areas of responsibility (14.10, ADR 0137).
    #[must_use]
    pub fn with_areas(mut self, areas: Vec<(u32, Vec<LatLon>)>, no_position_slot: Slot) -> Self {
        self.areas = areas;
        self.no_position_slot = no_position_slot;
        self
    }

    /// Link margins are measured against this decode threshold (the
    /// scenario's spreading factor).
    #[must_use]
    pub const fn with_snr_threshold(mut self, db: f64) -> Self {
        self.snr_threshold_db = db;
        self
    }

    /// Handles a received frame (any type) ending at `rx_done_ms`.
    pub fn on_frame(&mut self, rx_done_ms: u64, bytes: &[u8], snr_db: f64) -> Vec<StationOut> {
        let Ok(d) = frame::decode_relayed(&self.keys, bytes) else {
            self.rejected += 1;
            return Vec::new();
        };
        let f = d.frame;
        match d.inner {
            // 14.9: the RELAY is the relayer's frame: its replay window and
            // last seen, nothing else. The inner frame is its sender's.
            Some(inner) => {
                let relayer = f.header.src_id;
                if IdKind::of(relayer) == IdKind::Tag {
                    let t = self.tracked.entry(relayer).or_default();
                    if t.window.accept(f.header.seq).is_accept() {
                        t.last_seen_ms = rx_done_ms;
                    }
                }
                self.on_tag_frame(rx_done_ms, &inner, snr_db, Some(relayer))
            }
            None => self.on_tag_frame(rx_done_ms, &f, snr_db, None),
        }
    }

    /// The SHORE this station sends next (6.8), on its own seq; `None` with
    /// a period of 0 or a seq that does not fit.
    pub fn shore_frame(&mut self, tx_power_dbm: i8, period_s: u8) -> Option<Vec<u8>> {
        let f = Frame::shore(
            self.id,
            self.seq,
            Shore {
                tx_power_dbm,
                period_s,
            },
        );
        let fb = frame::encode(&self.keys, &f).ok()?;
        self.seq += 1;
        Some(fb.as_slice().to_vec())
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::too_many_lines,
        reason = "one classify path per tag frame, as the station does; the response delay is a non-negative number of seconds"
    )]
    fn on_tag_frame(
        &mut self,
        rx_done_ms: u64,
        f: &Frame,
        snr_db: f64,
        via: Option<u32>,
    ) -> Vec<StationOut> {
        let mut out = Vec::new();
        let Some(pos) = f.position_body().copied() else {
            return out; // SEEN from another responder, or a SHORE
        };
        let id = f.header.src_id;
        if IdKind::of(id) != IdKind::Tag {
            return out;
        }
        let t = self.tracked.entry(id).or_default();
        let Verdict::Accept { gap, .. } = t.window.accept(f.header.seq) else {
            self.replayed += 1;
            return out;
        };
        // A reboot jumps to the next reserved seq block (6.5): no more frames
        // can have been missed than fit between this one and the last.
        let elapsed = rx_done_ms.saturating_sub(t.last_seen_ms);
        let iv = t.interval_ms.max(1);
        let cap = ((elapsed + iv / 2) / iv).saturating_sub(1);
        let missed = if t.link.is_empty() && t.last_seen_ms == 0 {
            0
        } else {
            gap.min(u32::try_from(cap).unwrap_or(u32::MAX))
        };
        t.last_seen_ms = rx_done_ms;
        // A relayed frame says nothing about the tag's own link (14.9).
        if via.is_none() {
            t.link
                .push_back((rx_done_ms, snr_db - self.snr_threshold_db, missed));
        }
        while t
            .link
            .front()
            .is_some_and(|&(at, _, _)| at + LINK_WINDOW_MS < rx_done_ms)
        {
            t.link.pop_front();
        }
        t.state = pos.state;
        t.interval_ms = State::from_u8(pos.state)
            .map_or(self.sched.critical_min_interval, |s| {
                sched::base_interval(
                    s,
                    pos.battery,
                    Params::wing().critical_battery_pct,
                    pos.flags.test_mode(),
                    &self.sched,
                )
            })
            .as_millis();
        if pos.has_position() && (pos.flags.fix_valid() || t.pos == LatLon::default()) {
            t.pos = pos.latlon();
        }
        t.lost_watch = false;
        t.lost_alert = false;
        let is_sos = f.header.msg_type == MsgType::Sos;
        let is_alert = pos.state == State::Alert as u8;
        let is_pre = pos.state == State::PreAlert as u8;
        if is_sos && !t.sos {
            out.push(StationOut::Alert {
                tag: id,
                rule: "sos",
                level: Level::Sos,
            });
        }
        if is_alert && !t.alert {
            out.push(StationOut::Alert {
                tag: id,
                rule: "tag_alert",
                level: Level::Alert,
            });
        }
        if is_pre && !t.prealert {
            out.push(StationOut::Alert {
                tag: id,
                rule: "tag_prealert",
                level: Level::Watch,
            });
        }
        if (is_sos || is_alert)
            && t.responding_at_ms.is_none()
            && let Some(after) = self.rules.operator_responding_after_s
        {
            t.responding_at_ms = Some(rx_done_ms + (after * 1000.0) as u64);
        }
        if !(is_sos || is_alert) {
            t.responding_at_ms = None;
        }
        t.sos = is_sos;
        t.alert = is_alert;
        t.prealert = is_pre;
        out.push(StationOut::Accepted {
            tag: id,
            msg_type: f.header.msg_type,
            state: pos.state,
            via,
        });
        if (is_sos || is_alert) && self.rules.auto_seen {
            let level = if t.responding_at_ms.is_some_and(|r| rx_done_ms >= r) {
                2
            } else {
                1
            };
            let acked = if level == 2 {
                pos.flags.responder_coming()
            } else {
                pos.flags.seen_received()
            };
            if self.rules.seen_until_acknowledged && acked {
                return out;
            }
            let list: Vec<Area> = self
                .areas
                .iter()
                .map(|(id, ring)| Area {
                    station_id: *id,
                    ring,
                })
                .collect();
            let Some(slot) = areas::answer(
                self.id,
                &list,
                &pos,
                level,
                self.no_position_slot,
                &self.sched,
            ) else {
                return out;
            };
            let seen = Frame::seen(
                self.id,
                self.seq,
                Seen {
                    target_id: id,
                    target_seq: f.header.seq,
                    level,
                    responder_kind: ResponderKind::Shore as u8,
                },
            );
            if let Ok(fb) = frame::encode(&self.keys, &seen) {
                self.seq += 1;
                let at = sched::slot_tx_at(
                    Instant::from_millis(rx_done_ms),
                    slot.delay(&self.sched),
                    &self.sched,
                    &mut self.rng,
                );
                out.push(StationOut::Send {
                    at_ms: at.as_millis(),
                    bytes: fb.as_slice().to_vec(),
                });
            }
        }
        out
    }

    /// The 1 s rules tick: lost contact (14.2), WATCH after the longer of
    /// `lost_contact_watch_s` and `lost_contact_min_missed` expected beacons
    /// (ADR 0090).
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "lost-contact thresholds are non-negative seconds from the rules"
    )]
    pub fn tick(&mut self, now_ms: u64) -> Vec<StationOut> {
        let mut out = Vec::new();
        let watch = (self.rules.lost_contact_watch_s * 1000.0) as u64;
        let alert = (self.rules.lost_contact_alert_s * 1000.0) as u64;
        let zones = &self.zones;
        for (id, t) in &mut self.tracked {
            if t.state == State::Idle as u8 || zones.iter().any(|z| z.contains(t.pos)) {
                t.weak = false;
                continue;
            }
            let silent = now_ms.saturating_sub(t.last_seen_ms);
            let watch = watch.max(
                t.interval_ms
                    .saturating_mul(u64::from(self.rules.lost_contact_min_missed)),
            );
            if silent >= watch && !t.lost_watch {
                t.lost_watch = true;
                out.push(StationOut::Alert {
                    tag: *id,
                    rule: "lost_contact",
                    level: Level::Watch,
                });
            }
            if silent >= alert && !t.lost_alert {
                t.lost_alert = true;
                out.push(StationOut::Alert {
                    tag: *id,
                    rule: "lost_contact",
                    level: Level::Alert,
                });
            }
            let weak = weak_link(t, now_ms, &self.rules);
            if weak && !t.weak {
                out.push(StationOut::Alert {
                    tag: *id,
                    rule: "weak_link",
                    level: Level::Info,
                });
            }
            t.weak = weak;
        }
        out
    }
}

/// Link history kept per tag (ADR 0092).
const LINK_WINDOW_MS: u64 = 300_000;

/// Weak link (spec 14.7, ADR 0092): the median margin of the last
/// `weak_link_window_s` (at least `weak_link_min_frames` frames) is below
/// `weak_link_margin_db`, or the frames of the last `weak_link_loss_window_s`
/// are fewer than `weak_link_min_delivery` of those sent, counted from seq
/// gaps. Seq gaps hold across a change of beacon interval, where a count
/// against the newest interval would not.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "window lengths are non-negative seconds"
)]
fn weak_link(t: &Tracked, now_ms: u64, r: &StationRules) -> bool {
    let window = (r.weak_link_window_s * 1000.0) as u64;
    let mut recent: Vec<f64> = t
        .link
        .iter()
        .filter(|&&(at, _, _)| at + window >= now_ms)
        .map(|&(_, m, _)| m)
        .collect();
    recent.sort_by(f64::total_cmp);
    let low_margin = recent.len() >= r.weak_link_min_frames
        && recent
            .get(recent.len() / 2)
            .is_some_and(|&m| m < r.weak_link_margin_db);

    let loss_window = (r.weak_link_loss_window_s * 1000.0) as u64;
    let mut kept: Vec<f64> = Vec::new();
    let mut missed = 0u32;
    for &(_, m, g) in t
        .link
        .iter()
        .filter(|&&(at, _, _)| at + loss_window >= now_ms)
    {
        kept.push(m);
        missed = missed.saturating_add(g);
    }
    kept.sort_by(f64::total_cmp);
    let arrived = u32::try_from(kept.len()).unwrap_or(u32::MAX);
    // Frames lost near the station are a fall or a dunking, not range: the
    // loss half counts only while the frames that arrive are weak too.
    let lossy = arrived > 0
        && f64::from(arrived) < r.weak_link_min_delivery * (f64::from(arrived) + f64::from(missed))
        && kept
            .get(kept.len() / 2)
            .is_some_and(|&m| m < r.weak_link_loss_margin_db);

    low_margin || lossy
}

#[cfg(test)]
mod tests {
    use beacon_core::frame::{Flags, Position};

    use super::*;

    fn lost_watch_after_s(battery: u8) -> u64 {
        let keys = Keys::derive(&[7; 16]);
        let mut st = StationModel::new(
            0xF0_0001,
            keys.clone(),
            Vec::new(),
            StationRules::default(),
            crate::rng::stream(1, 0),
        );
        let pos = Position {
            state: State::Riding as u8,
            flags: Flags(Flags::FIX_VALID),
            battery,
            ..Position::default()
        };
        let bytes = frame::encode(&keys, &Frame::beacon(0x00_0042, 1, pos)).unwrap();
        st.on_frame(0, bytes.as_slice(), 10.0);
        (1..=600)
            .find(|s| {
                st.tick(s * 1000).iter().any(|o| {
                    matches!(
                        o,
                        StationOut::Alert {
                            rule: "lost_contact",
                            ..
                        }
                    )
                })
            })
            .unwrap()
    }

    /// Lost contact waits 3 expected beacons: a critical-battery tag beacons
    /// every 60 s, so 120 s would be only 2 (ADR 0090).
    #[test]
    fn lost_contact_counts_expected_beacons() {
        assert_eq!(lost_watch_after_s(80), 120);
        assert_eq!(lost_watch_after_s(4), 180);
    }
}

//! Relay decisions (spec 7.9, ADR 0112): which distress frames a tag passes
//! on, when, and the SEEN it passes back.
//!
//! Pure and bounded: at most [`MAX_SOURCES`] distressed tags are tracked, and
//! time and randomness arrive as arguments. `TagApp` feeds it what the radio
//! heard, asks it what is due, and encodes, ledgers and transmits the RELAY.

use rand_core::Rng;

use crate::buf::ArrayVec;
use crate::frame::FrameBuf;
use crate::params::RelayParams;
use crate::sched;
use crate::time::{Duration, Instant};

/// `relay_max_sources` (7.9): distressed tags tracked at once. A new source
/// beyond it is ignored, the safe side: other relayers in range still answer.
pub const MAX_SOURCES: usize = 4;

/// `relay_hop_limit` (7.9): tags relay only frames they heard directly, at
/// `hops` 1. A second hop waits for its acknowledgement path.
pub const RELAY_HOP_LIMIT: u8 = 1;

/// What a pending RELAY carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelayKind {
    /// Tag X's SOS or ALERT BEACON.
    Distress,
    /// A shore or mobile SEEN for X, passed back in the relay slot.
    Seen,
}

/// A RELAY to transmit at `due`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RelayTx {
    pub due: Instant,
    pub kind: RelayKind,
    /// The distressed tag X.
    pub source: u32,
    /// The inner frame's own `src_id` and `seq`: a RELAY of the same pair
    /// heard first cancels this one.
    pub inner_src: u32,
    pub inner_seq: u32,
    pub inner: FrameBuf,
    pub rssi_dbm: i8,
    pub snr_db_x4: i8,
}

/// A frame heard over the air, as the relay logic needs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Heard<'a> {
    pub src_id: u32,
    pub seq: u32,
    pub bytes: &'a [u8],
    pub rssi_dbm: i8,
    pub snr_db_x4: i8,
}

/// What the relaying tag itself is doing, from `TagApp`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Me {
    /// Not in ALERT or SOS, and the battery at or above `critical_battery_pct`.
    pub eligible: bool,
    /// Heard a SHORE recently (7.10): draws from the first half of the backoff.
    pub covered: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Source {
    id: u32,
    /// The last frame of X, or SEEN for X, heard.
    last_heard: Instant,
    /// A SEEN for X was heard: no relay of X until then (`relay_ack_hold`).
    acked_until: Option<Instant>,
    /// The seq of X's frame this tag last relayed: a SEEN answering it is
    /// this tag's to pass back (7.9).
    relayed_seq: Option<u32>,
    last_relay: Option<Instant>,
    last_buzz: Option<Instant>,
    /// A shore or mobile SEEN for X, heard after relaying X, waiting for X's
    /// next frame.
    seen: Option<(FrameBuf, u32, u32, Instant)>,
    pending: Option<RelayTx>,
    seen_tx: Option<RelayTx>,
}

impl Source {
    fn new(id: u32, now: Instant) -> Self {
        Self {
            id,
            last_heard: now,
            acked_until: None,
            relayed_seq: None,
            last_relay: None,
            last_buzz: None,
            seen: None,
            pending: None,
            seen_tx: None,
        }
    }

    fn idle(&self) -> bool {
        self.pending.is_none() && self.seen_tx.is_none()
    }
}

/// Relay counters for diagnostics and simulator metrics (11.9).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RelayStats {
    /// RELAYs of distress sent.
    pub distress_sent: u32,
    /// RELAYs of a SEEN sent back.
    pub seen_sent: u32,
    /// Pending relays cancelled by a RELAY, a SEEN or an acknowledged frame.
    pub suppressed: u32,
    /// Relays the duty ledger refused: dropped, never deferred.
    pub dropped_duty: u32,
    /// New sources ignored because the table was full.
    pub sources_ignored: u32,
}

/// The relay table of one tag.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Relays {
    sources: ArrayVec<Source, MAX_SOURCES>,
    stats: RelayStats,
}

impl Relays {
    #[must_use]
    pub fn stats(&self) -> &RelayStats {
        &self.stats
    }

    /// The tags this one has a relay pending for, or has relayed and still
    /// hears in distress (the twin's `GET /state`, 11.9).
    pub fn relaying(&self) -> impl Iterator<Item = u32> + '_ {
        self.sources
            .iter()
            .filter(|s| s.relayed_seq.is_some() || !s.idle())
            .map(|s| s.id)
    }

    /// When the next relay is due.
    #[must_use]
    pub fn next_due(&self) -> Option<Instant> {
        self.sources
            .iter()
            .flat_map(|s| [s.pending, s.seen_tx])
            .flatten()
            .map(|t| t.due)
            .min()
    }

    fn find(&mut self, id: u32) -> Option<&mut Source> {
        self.sources.iter_mut().find(|s| s.id == id)
    }

    /// Finds X, or starts tracking it when there is room.
    fn find_or_insert(&mut self, id: u32, now: Instant) -> Option<&mut Source> {
        if let Some(i) = self.sources.iter().position(|s| s.id == id) {
            return self.sources.get_mut(i);
        }
        if self.sources.push(Source::new(id, now)).is_err() {
            self.stats.sources_ignored = self.stats.sources_ignored.saturating_add(1);
            return None;
        }
        self.sources.last_mut()
    }

    /// Forgets sources silent for `ack_hold` with nothing pending.
    fn expire(&mut self, now: Instant, p: &RelayParams) {
        self.sources
            .retain(|s| !(s.idle() && now.saturating_since(s.last_heard) > p.ack_hold));
        for s in &mut self.sources {
            if s.seen
                .is_some_and(|(.., at)| now.saturating_since(at) > p.ack_hold)
            {
                s.seen = None;
            }
        }
    }

    /// A BEACON or SOS of tag X, heard directly at `now` (its `rx_done`).
    /// `distress` is SOS or ALERT; `acked` its `seen_received` flag.
    #[expect(
        clippy::too_many_arguments,
        reason = "one heard frame, its two flags, the tag's own situation, params and RNG"
    )]
    pub fn on_position(
        &mut self,
        now: Instant,
        x: Heard<'_>,
        distress: bool,
        acked: bool,
        me: Me,
        p: &RelayParams,
        rx_close_after: Duration,
        rng: &mut impl Rng,
    ) {
        self.expire(now, p);
        if !distress {
            // X left its emergency: nothing of it is relayed any more.
            if let Some(i) = self.sources.iter().position(|s| s.id == x.src_id) {
                self.sources.swap_remove(i);
            }
            return;
        }
        let mut suppressed = false;
        let Some(s) = self.find_or_insert(x.src_id, now) else {
            return;
        };
        s.last_heard = now;
        // Pass back the SEEN X missed, in the relay slot after this frame,
        // unless the frame shows X has it (7.9).
        if let Some((bytes, src, seq, _)) = s.seen.take()
            && !acked
            && me.eligible
        {
            s.seen_tx = Some(RelayTx {
                due: slot(now, p, rng),
                kind: RelayKind::Seen,
                source: x.src_id,
                inner_src: src,
                inner_seq: seq,
                inner: bytes,
                rssi_dbm: x.rssi_dbm,
                snr_db_x4: x.snr_db_x4,
            });
        }
        if acked {
            suppressed = s.pending.take().is_some();
        } else if me.eligible
            && s.pending.is_none()
            && s.acked_until.is_none_or(|t| now >= t)
            && s.last_relay
                .is_none_or(|t| now.saturating_since(t) >= p.min_interval)
            && let Some(inner) = FrameBuf::from_slice(x.bytes)
        {
            // After X's RX window, plus a backoff: covered tags draw from the
            // first half of the range, so a tag the station hears usually
            // goes first (7.9, ADR 0113).
            let half = Duration::from_millis(p.backoff_max.as_millis() / 2);
            let draw = sched::uniform(
                Duration::from_millis(half.as_millis().saturating_sub(1)),
                rng,
            );
            let backoff = if me.covered { draw } else { half + draw };
            s.pending = Some(RelayTx {
                due: now + rx_close_after + backoff,
                kind: RelayKind::Distress,
                source: x.src_id,
                inner_src: x.src_id,
                inner_seq: x.seq,
                inner,
                rssi_dbm: x.rssi_dbm,
                snr_db_x4: x.snr_db_x4,
            });
        }
        if suppressed {
            self.stats.suppressed = self.stats.suppressed.saturating_add(1);
        }
    }

    /// A SEEN for tag X answering X's frame `target_seq`, from a shore
    /// station or mobile responder, heard at `now`. `direct` holds its bytes
    /// and header when it was heard directly rather than inside a RELAY. Only
    /// a direct SEEN answering the frame this tag relayed is passed back:
    /// the responder answered this tag's RELAY (7.9).
    pub fn on_seen(
        &mut self,
        now: Instant,
        x: u32,
        target_seq: u32,
        direct: Option<(&[u8], u32, u32)>,
        p: &RelayParams,
    ) {
        self.expire(now, p);
        let Some(s) = self.find_or_insert(x, now) else {
            return;
        };
        s.last_heard = now;
        s.acked_until = Some(now + p.ack_hold);
        let suppressed = s.pending.take().is_some();
        if s.relayed_seq == Some(target_seq)
            && let Some((bytes, src, seq)) = direct
            && let Some(fb) = FrameBuf::from_slice(bytes)
        {
            s.seen = Some((fb, src, seq, now));
        }
        if suppressed {
            self.stats.suppressed = self.stats.suppressed.saturating_add(1);
        }
    }

    /// A RELAY heard whose inner frame is (`inner_src`, `inner_seq`): ours of
    /// the same frame is no longer needed (7.9).
    pub fn on_relay(&mut self, inner_src: u32, inner_seq: u32) {
        let mut n: u32 = 0;
        for s in &mut self.sources {
            for slot in [&mut s.pending, &mut s.seen_tx] {
                if slot.is_some_and(|t| t.inner_src == inner_src && t.inner_seq == inner_seq) {
                    *slot = None;
                    n = n.saturating_add(1);
                }
            }
        }
        self.stats.suppressed = self.stats.suppressed.saturating_add(n);
    }

    /// The earliest relay due at `now`, removed from the table. A tag that is
    /// no longer eligible drops every pending relay instead.
    pub fn take_due(&mut self, now: Instant, eligible: bool) -> Option<RelayTx> {
        if !eligible {
            for s in &mut self.sources {
                s.pending = None;
                s.seen_tx = None;
            }
            return None;
        }
        let due = self.next_due().filter(|t| *t <= now)?;
        self.sources.iter_mut().find_map(|s| {
            [&mut s.pending, &mut s.seen_tx]
                .into_iter()
                .find(|t| t.is_some_and(|t| t.due == due))
                .and_then(Option::take)
        })
    }

    /// `tx` went on air at `now`. True when the rider should hear "rider
    /// nearby in distress": the first relay of X, then at most every
    /// `buzz_period` (7.5).
    pub fn sent(&mut self, now: Instant, tx: &RelayTx, p: &RelayParams) -> bool {
        match tx.kind {
            RelayKind::Seen => {
                self.stats.seen_sent = self.stats.seen_sent.saturating_add(1);
                false
            }
            RelayKind::Distress => {
                self.stats.distress_sent = self.stats.distress_sent.saturating_add(1);
                let Some(s) = self.find(tx.source) else {
                    return false;
                };
                s.relayed_seq = Some(tx.inner_seq);
                s.last_relay = Some(now);
                let buzz = s
                    .last_buzz
                    .is_none_or(|t| now.saturating_since(t) >= p.buzz_period);
                if buzz {
                    s.last_buzz = Some(now);
                }
                buzz
            }
        }
    }

    /// The duty ledger refused `tx`: it is dropped, not deferred (7.9).
    pub fn refused(&mut self) {
        self.stats.dropped_duty = self.stats.dropped_duty.saturating_add(1);
    }
}

/// The relay slot after a frame received at `rx_done`: + `slot` ± `jitter`.
fn slot(rx_done: Instant, p: &RelayParams, rng: &mut impl Rng) -> Instant {
    let j = p.slot_jitter;
    rx_done
        + Duration::from_millis(p.slot.as_millis().saturating_sub(j.as_millis()))
        + sched::uniform(j + j, rng)
}

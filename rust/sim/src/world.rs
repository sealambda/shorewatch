//! The simulation engine shared by batch runs and the real-time twin.
//!
//! Discrete events at 1 ms resolution. Riders move and GNSS fixes arrive once
//! per simulated second; every virtual tag runs the real
//! `beacon_core::tag::TagApp`; every frame is an interval on one shared
//! channel resolved with capture, half-duplex and SNR thresholds (spec 11.1).

use std::cmp::{Ordering, Reverse};
use std::collections::{BTreeSet, BinaryHeap, HashMap};
use std::sync::Arc;

use beacon_core::CoreError;
use beacon_core::airtime::{self, LoraModulation};
use beacon_core::crypto::Keys;
use beacon_core::frame::{self, IdKind, MsgType, POSITION_FRAME_LEN, Position, SEEN_FRAME_LEN};
use beacon_core::geo::{Circle, LatLon};
use beacon_core::modem_proto::{HostMsg, RejectReason};
use beacon_core::params::{RadioConfig, SportProfile, TagConfig};
use beacon_core::state::{Cause, Pattern, Press, Retained, Start, State};
use beacon_core::tag::{Action, ActionBuf, Event, RxFrame, TagApp};
use beacon_core::{Duration, Instant};
use serde_json::{Value, json};

use crate::air::{Outcome, overlaps, resolve};
use crate::channel::{self, Budget};
use crate::geo::{Polygon, Proj, advance, bearing, dist};
use crate::metrics::{
    AlertRecord, Bins, DutyStats, Episode, Incident, ReceiverMetrics, RibRecord, RunMetrics,
    VisitorMetrics,
};
use crate::modem::{Fault, ModemEvent, VirtualModem};
use crate::raster::Raster;
use crate::rib::Responder;
use crate::rider::{Activity, Condition, Env, GnssSim, Rider};
use crate::rng::{self, SimRng};
use crate::scenario::{
    Capture, EventKind, EventSpec, PathLossModel, RibBehaviour, Scenario, Submerged, VisitorZones,
};
use crate::station::{StationModel, StationOut};

/// Distance bins for PDR (spec 11.3).
pub const BIN_M: f64 = 250.0;
pub const N_BINS: usize = 40;
/// Frames ending earlier than this before now can no longer interfere.
const AIR_RETENTION_MS: u64 = 5_000;
/// RNG stream labels of the twin modems (garble draws), clear of every
/// rider label (`rng::rider_label`); RIB modems also set `RIB_MODEM`.
const MODEM_RNG: u64 = 1 << 41;
const RIB_MODEM: u64 = 1 << 20;
/// Without a water polygon, HIL positions farther than this from the spot
/// origin are off the spot (ADR 0016).
const HIL_SPOT_RADIUS_M: f64 = 10_000.0;

/// Who is transmitting or receiving.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Node {
    Tag(usize),
    Station(usize),
    Rib(usize),
    Foreign,
    /// A real tag heard by the real modem (HIL, spec 11.5), by tag ID.
    Hil(u32),
}

/// Batch runs use internal station models; the twin exposes virtual modems.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Batch,
    Twin,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Ep {
    pos: (f64, f64),
    ll: LatLon,
    h: f64,
    gain: f64,
    loss: f64,
    submerged: bool,
    station: Option<usize>,
    /// The rider whose tag this is, for blocked station links (11.9).
    rider: Option<u32>,
}

#[derive(Clone, Debug)]
struct Tx {
    id: u64,
    src: Node,
    start: u64,
    end: u64,
    bytes: Vec<u8>,
    power_dbm: f64,
    ep: Option<Ep>,
    /// State byte of a tag frame (for riding-only PDR).
    tag_state: Option<u8>,
    airtime_us: u32,
    /// Frequency, SF, bandwidth and sync word it went out on: a receiver
    /// configured differently does not hear it (twin CONFIG fidelity).
    channel: RadioConfig,
    /// HIL: RSSI and SNR (×10) the real modem measured. Twin hosts see these;
    /// without a usable position the RSSI is also the frame's power at
    /// every twin receiver (ADR 0016).
    real: Option<(i16, i16)>,
    /// Its modem rebooted while it was on air: it still interferes, but
    /// nobody decodes it and no `TX_DONE` follows.
    cut: bool,
}

/// Preamble plus sync word and SFD (4.25 symbols), µs: until then a receiver
/// can still switch to a stronger frame (`preamble_lock`, ADR 0016).
fn preamble_us(c: &RadioConfig) -> u64 {
    let m = c.modulation();
    (4 * u64::from(m.preamble) + 17) * m.symbol_time_us() / 4
}

/// Same LoRa channel: a receiver hears a frame only if these all match.
fn same_channel(a: &RadioConfig, b: &RadioConfig) -> bool {
    a.freq_hz == b.freq_hz && a.sf == b.sf && a.bw_khz == b.bw_khz && a.sync_word == b.sync_word
}

/// Whether a frame on `a` interferes with reception on `b` (spec 11.7): the
/// same frequency, bandwidth and spreading factor. A different sync word still
/// jams the chirps, so it does not separate frames; other spreading factors are
/// treated as orthogonal.
fn interferes(a: &RadioConfig, b: &RadioConfig) -> bool {
    a.freq_hz == b.freq_hz && a.sf == b.sf && a.bw_khz == b.bw_khz
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Ev {
    Second,
    TagWake(usize),
    TxEnd(u64),
    NodeTx {
        node: Node,
        bytes: Vec<u8>,
        external: bool,
        /// Boot of the node's twin modem when it accepted the TX: a reboot
        /// since then drops it.
        boot_ms: Option<u64>,
    },
    Scenario(usize),
    Background,
    Press(usize, Press),
    Babble(usize),
}

#[derive(Debug, PartialEq, Eq)]
struct QItem {
    t: u64,
    seq: u64,
    ev: Ev,
}

impl Ord for QItem {
    fn cmp(&self, o: &Self) -> Ordering {
        (self.t, self.seq).cmp(&(o.t, o.seq))
    }
}

impl PartialOrd for QItem {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "alive, visitor, cancel_pending and manual_sos are independent facts about one simulated tag"
)]
pub struct TagSim {
    /// Tag ID on air (ADR 0015); `rider.number` is the rider number.
    pub id: u32,
    /// A visiting tag from another deployment (ADR 0015).
    pub visitor: bool,
    /// The key this tag was provisioned with.
    keys: Keys,
    pub rider: Rider,
    pub app: TagApp,
    rng: SimRng,
    gnss: GnssSim,
    pub alive: bool,
    rx_windows: Vec<(u64, u64)>,
    wake_at: Option<u64>,
    /// Simulated battery, percent; the tag dies at 0 (ADR 0092).
    pub battery: f64,
    cancel_pending: bool,
    /// Start of the rider's open incident; `None` while out of trouble
    /// (ADR 0016).
    pub incident_since: Option<f64>,
    incident_idx: Option<usize>,
    /// The open incident is a manual SOS: it lasts while the tag is in SOS.
    manual_sos: bool,
    pub last_frame: Option<(MsgType, Position)>,
    /// When any station last decoded a frame from this tag (ms).
    pub station_heard_ms: Option<u64>,
    pub seen_level: u8,
    open_sos: Option<usize>,
    open_alert: Option<usize>,
    /// The frame being delivered came inside a RELAY (11.9 metrics).
    rx_via_relay: bool,
    /// The tag's last transmission and its airtime, which a babbling tag
    /// re-sends (spec 11.2).
    last_tx: Option<(Vec<u8>, u32)>,
    babble: bool,
    /// What the tag's flash holds: the seq reservation and the retained
    /// state a reset boots from (spec 7.8, 10.6).
    flash_seq: u32,
    flash_retained: Retained,
    /// Every flash write fails until the next reset (ADR 0039 #4).
    flash_fail: bool,
    /// The GNSS gives no solution, resets included (spec 11.2).
    gnss_dead: bool,
}

pub struct StationSim {
    pub id: u32,
    pub pos: (f64, f64),
    pub ll: LatLon,
    cfg: crate::scenario::Station,
    pub model: Option<StationModel>,
    pub modem: Option<VirtualModem>,
    ledger: beacon_core::duty::DutyLedger,
    rasters: Vec<(f64, Raster)>,
    /// Sequence of the last station move applied (ADR 0135).
    placed_seq: u64,
    /// Transmissions the internal responder accepted, `(start_ms, end_ms)`.
    accepted: Vec<(u64, u64)>,
    /// Next SHORE (batch stations, ADR 0113), and its jitter stream, apart
    /// from the SEEN slots' so SEEN timing keeps its draws.
    next_shore_ms: Option<u64>,
    shore_rng: SimRng,
}

pub struct RibSim {
    pub id: u32,
    pub pos: (f64, f64),
    pub heading: f64,
    pub speed: f64,
    cfg: crate::scenario::Rib,
    /// Helm: target position and speed.
    pub steer: Option<((f64, f64), f64)>,
    pub auto: Option<Responder>,
    pub modem: Option<VirtualModem>,
    ledger: beacon_core::duty::DutyLedger,
    rng: SimRng,
    /// Transmissions the autopilot accepted, `(start_ms, end_ms)`.
    accepted: Vec<(u64, u64)>,
    record: RibRecord,
}

pub struct World {
    pub sc: Scenario,
    pub mode: Mode,
    pub proj: Proj,
    water: Option<Polygon>,
    centroid: (f64, f64),
    keys: Keys,
    seed: u64,
    pub now: u64,
    end: u64,
    queue: BinaryHeap<Reverse<QItem>>,
    qseq: u64,
    pub tags: Vec<TagSim>,
    /// Tag ID → index into `tags`.
    tag_index: HashMap<u32, usize>,
    pub stations: Vec<StationSim>,
    pub ribs: Vec<RibSim>,
    air: Vec<Tx>,
    next_tx_id: u64,
    noise_dbm: f64,
    snr_thr: f64,
    modulation: LoraModulation,
    /// The scenario's air configuration (tags and batch-mode receivers).
    radio: RadioConfig,
    bg_rng: SimRng,
    pub metrics: RunMetrics,
    rider_seconds: f64,
    visitor_seconds: f64,
    pub paused: bool,
    /// Late-TX tolerance for virtual modems (ms of simulation time).
    pub tx_late_tolerance_ms: u64,
    /// Twin log events (drained by the twin and printed as JSON lines).
    pub log: Vec<Value>,
    /// HIL: IDs of real tags heard through a real modem (spec 11.5).
    pub hil_tags: BTreeSet<u32>,
    /// HIL: SEENs for real tags transmitted by twin hosts, `(start_ms, frame)`.
    pub hil_out: Vec<(u64, Vec<u8>)>,
    /// HIL: last on-spot position of each real tag (ADR 0016).
    hil_pos: HashMap<u32, LatLon>,
    /// Twin terrain (ADR 0135): station rasters are computed from it.
    terrain: Option<Arc<crate::terrain::Terrain>>,
    /// Station moves issued so far; a move older than the one applied is dropped.
    move_seq: u64,
}

/// A station move with its rasters still to compute (spec 11.4, ADR 0135).
pub struct StationMove {
    j: usize,
    seq: u64,
    ll: LatLon,
    height_m: f64,
    above_water: bool,
    terrain: Option<Arc<crate::terrain::Terrain>>,
    h_rx: Vec<f64>,
}

/// A station move ready to apply.
pub struct PlacedStation {
    j: usize,
    seq: u64,
    ll: LatLon,
    height_m: f64,
    rasters: Option<Vec<(f64, Raster)>>,
}

impl StationMove {
    /// Computes the rasters, when the twin has terrain; seconds for a large spot.
    ///
    /// # Errors
    /// A site outside the DEM.
    pub fn compute(self) -> Result<PlacedStation, String> {
        let rasters = match &self.terrain {
            Some(t) => Some(t.rasters(
                self.ll.lat,
                self.ll.lon,
                self.height_m,
                self.above_water,
                &self.h_rx,
            )?),
            None => None,
        };
        Ok(PlacedStation {
            j: self.j,
            seq: self.seq,
            ll: self.ll,
            height_m: self.height_m,
            rasters,
        })
    }
}

impl World {
    /// Builds the world from a scenario.
    ///
    /// # Errors
    ///
    /// Fails when the scenario is invalid or a coverage raster or spot file cannot be loaded.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::too_many_lines,
        reason = "builds the whole world from the scenario in one place; scenario seconds are non-negative and the visitor count is small"
    )]
    pub fn new(sc: Scenario, seed: u64, mode: Mode) -> Result<Self, String> {
        sc.validate()?;
        let keys = Keys::derive(&sc.community_key()?);
        let origin = LatLon::new(sc.spot.origin.lat, sc.spot.origin.lon);
        let proj = Proj::new(origin);
        let water = match &sc.spot.water_polygon {
            Some(p) => {
                let path = sc.resolve(p);
                let text = std::fs::read_to_string(&path)
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                Some(Polygon::from_geojson(&text, &proj)?)
            }
            None => None,
        };
        let centroid = water.as_ref().map_or((0.0, 0.0), Polygon::centroid);
        let areas = sc.areas()?;
        let zones: Vec<Circle> = sc
            .spot
            .launch_zones
            .iter()
            .map(|z| Circle::new(z.lat, z.lon, z.radius_m))
            .collect();
        let radio = RadioConfig {
            freq_hz: sc.radio.freq_hz,
            sf: sc.radio.sf,
            bw_khz: sc.radio.bw_khz,
            cr: sc.radio.cr,
            preamble: sc.radio.preamble,
            sync_word: 0x12,
            tx_power_dbm: sc.radio.tag_tx_power_dbm,
        };
        let modulation = radio.modulation();
        let noise_dbm = channel::noise_floor_dbm(
            f64::from(sc.radio.bw_khz) * 1000.0,
            sc.channel.noise_figure_db,
        );
        let snr_thr = channel::snr_threshold_db(sc.radio.sf);
        let end = sc.duration_s * 1000;

        let mut tags = Vec::new();
        let mut tag_index = HashMap::new();
        let wing_share = sc.riders.profile_mix.wing
            / (sc.riders.profile_mix.wing + sc.riders.profile_mix.kite).max(1e-9);
        for spec in sc.roster()? {
            let n = spec.rider;
            let mut r = rng::stream(seed, rng::rider_label(2000, n));
            let profile = if rng::chance(&mut r, wing_share) {
                SportProfile::Wing
            } else {
                SportProfile::Kite
            };
            let (home, radius) = match sc
                .spot
                .launch_zones
                .get((n as usize - 1) % sc.spot.launch_zones.len().max(1))
            {
                Some(z) => (proj.to_xy(LatLon::new(z.lat, z.lon)), z.radius_m),
                None => (centroid, 50.0),
            };
            let start_at = rng::range(&mut r, [0.0, sc.riders.start_spread_s]);
            let session_end = sc
                .riders
                .session_s
                .map(|s| start_at + rng::range(&mut r, s));
            let mut rider = Rider::new(
                n,
                profile,
                home,
                radius,
                start_at,
                session_end,
                rng::stream(seed, rng::rider_label(3000, n)),
                &sc.behaviour,
            );
            if sc.riders.start_on_water {
                let st = sc
                    .stations
                    .first()
                    .map(|s| proj.to_xy(LatLon::new(s.pos.lat, s.pos.lon)));
                let p = random_water_point(
                    &mut r,
                    water.as_ref(),
                    centroid,
                    st,
                    sc.riders.max_distance_m,
                    sc.behaviour.edge_margin_m,
                );
                rider.start_riding_at(p);
            }
            if let Some(p) = sc.riders.start_positions.get(n as usize - 1) {
                rider.start_riding_at(proj.to_xy(LatLon::new(p.lat, p.lon)));
            }
            // A visitor holds its home deployment's key and, unless it
            // checked in, no zone covering this spot (ADR 0051).
            let (tag_keys, tag_zones): (Keys, &[Circle]) = match spec.visitor {
                None => (keys.clone(), zones.as_slice()),
                Some(g) => (
                    Keys::derive(&sc.visitor_key(g)?),
                    match sc.visitors[g].zones {
                        VisitorZones::None => &[],
                        VisitorZones::Spot => zones.as_slice(),
                    },
                ),
            };
            let mut cfg = TagConfig::new(spec.id, profile);
            cfg.radio = radio;
            for z in tag_zones {
                cfg.add_zone(*z);
            }
            if let Some(iv) = sc.tag.interval_s {
                for (slot, v) in cfg.sched.interval.iter_mut().zip(iv) {
                    *slot = Duration::from_millis((v * 1000.0) as u64);
                }
            }
            cfg.test_mode = sc.tag.test_mode;
            if let Some(s) = sc.tag.speed_stale_after_s {
                cfg.params.speed_stale_after = Duration::from_millis((s * 1000.0) as u64);
            }
            let app = TagApp::new(cfg, tag_keys.clone(), 0).map_err(|e| e.to_string())?;
            let battery = rng::range(&mut r, sc.riders.battery_pct);
            tag_index.insert(spec.id, tags.len());
            tags.push(TagSim {
                id: spec.id,
                visitor: spec.visitor.is_some(),
                keys: tag_keys,
                rider,
                app,
                rng: rng::stream(seed, rng::rider_label(1000, n)),
                gnss: GnssSim {
                    rng: rng::stream(seed, rng::rider_label(4000, n)),
                    vel_rng: rng::stream(seed, rng::rider_label(8000, n)),
                },
                alive: true,
                rx_windows: Vec::new(),
                wake_at: None,
                battery,
                cancel_pending: false,
                station_heard_ms: None,
                incident_since: None,
                incident_idx: None,
                manual_sos: false,
                last_tx: None,
                babble: false,
                flash_seq: 0,
                flash_retained: Retained::default(),
                flash_fail: false,
                gnss_dead: false,
                last_frame: None,
                seen_level: 0,
                open_sos: None,
                open_alert: None,
                rx_via_relay: false,
            });
        }

        let mut stations = Vec::new();
        for (j, s) in sc.stations.iter().enumerate() {
            let ll = LatLon::new(s.pos.lat, s.pos.lon);
            let mut rasters = Vec::new();
            if let Some(p) = &s.coverage_raster {
                rasters.push((sc.radio.tag_antenna_height_m, Raster::load(&sc.resolve(p))?));
            }
            for rr in &s.coverage_rasters {
                rasters.push((rr.h_rx_m, Raster::load(&sc.resolve(&rr.path))?));
            }
            let station_radio = RadioConfig {
                tx_power_dbm: s.tx_power_dbm.unwrap_or(sc.radio.station_tx_power_dbm),
                ..radio
            };
            // The first SHORE at a random phase of its period, as a station
            // started at any time would send it.
            let mut shore_rng = rng::stream(seed, 5500 + j as u64);
            let period_ms = f64::from(s.shore_period_s) * 1000.0;
            let next_shore_ms = (mode == Mode::Batch && s.shore_period_s > 0)
                .then(|| rng::range(&mut shore_rng, [0.0, period_ms]) as u64);
            stations.push(StationSim {
                id: s.id,
                pos: proj.to_xy(ll),
                ll,
                cfg: s.clone(),
                model: (mode == Mode::Batch).then(|| {
                    StationModel::new(
                        s.id,
                        keys.clone(),
                        zones.clone(),
                        sc.station_rules.clone(),
                        rng::stream(seed, 5000 + j as u64),
                    )
                    .with_snr_threshold(channel::snr_threshold_db(sc.radio.sf))
                    .with_areas(areas.clone(), s.no_position_slot)
                }),
                modem: (mode == Mode::Twin).then(|| {
                    VirtualModem::new(station_radio, rng::stream(seed, MODEM_RNG | j as u64))
                }),
                ledger: beacon_core::duty::DutyLedger::hourly(100),
                rasters,
                placed_seq: 0,
                accepted: Vec::new(),
                next_shore_ms,
                shore_rng,
            });
        }
        let mut ribs = Vec::new();
        for (k, r) in sc.ribs.iter().enumerate() {
            let ll = LatLon::new(r.start.lat, r.start.lon);
            ribs.push(RibSim {
                id: r.id,
                pos: proj.to_xy(ll),
                heading: 0.0,
                speed: 0.0,
                cfg: r.clone(),
                steer: None,
                auto: (r.behaviour == RibBehaviour::DispatchOnAlert).then(|| {
                    let mut resp = Responder::new(r.id, keys.clone(), 0);
                    resp.until_acknowledged = sc.station_rules.seen_until_acknowledged;
                    resp
                }),
                modem: (mode == Mode::Twin).then(|| {
                    VirtualModem::new(
                        RadioConfig {
                            tx_power_dbm: r.tx_power_dbm,
                            ..radio
                        },
                        rng::stream(seed, MODEM_RNG | RIB_MODEM | k as u64),
                    )
                }),
                ledger: beacon_core::duty::DutyLedger::hourly(100),
                rng: rng::stream(seed, 6000 + k as u64),
                accepted: Vec::new(),
                record: RibRecord {
                    id: r.id,
                    target_rider: None,
                    target_id: None,
                    dispatched_s: None,
                    reached_s: None,
                    min_distance_m: None,
                    seen_sent: 0,
                },
            });
        }

        let visitors = tags.iter().filter(|t| t.visitor).count() as u32;
        let mut metrics = RunMetrics {
            scenario: sc.name.clone(),
            seed,
            duration_s: sc.duration_s as f64,
            riders: sc.riders.count,
            visitors: (!sc.visitors.is_empty()).then(|| VisitorMetrics {
                riders: visitors,
                ..Default::default()
            }),
            ..Default::default()
        };
        for s in &stations {
            metrics.receivers.push(ReceiverMetrics {
                id: s.id,
                kind: "station".into(),
                all: Bins::new(BIN_M, N_BINS),
                riding: Bins::new(BIN_M, N_BINS),
            });
        }
        for r in &ribs {
            metrics.receivers.push(ReceiverMetrics {
                id: r.id,
                kind: "rib".into(),
                all: Bins::new(BIN_M, N_BINS),
                riding: Bins::new(BIN_M, N_BINS),
            });
        }

        let mut w = World {
            terrain: None,
            move_seq: 0,
            mode,
            proj,
            water,
            centroid,
            keys,
            seed,
            now: 0,
            end,
            queue: BinaryHeap::new(),
            qseq: 0,
            tags,
            tag_index,
            stations,
            ribs,
            air: Vec::new(),
            next_tx_id: 1,
            noise_dbm,
            snr_thr,
            modulation,
            radio,
            bg_rng: rng::stream(seed, 7000),
            metrics,
            rider_seconds: 0.0,
            visitor_seconds: 0.0,
            paused: false,
            tx_late_tolerance_ms: 0,
            log: Vec::new(),
            hil_tags: BTreeSet::new(),
            hil_out: Vec::new(),
            hil_pos: HashMap::new(),
            sc,
        };
        w.push(0, Ev::Second);
        for (i, e) in w.sc.events.clone().iter().enumerate() {
            w.push((e.at_s * 1000.0) as u64, Ev::Scenario(i));
        }
        if w.sc.channel.background_rate_hz > 0.0 {
            let dt = rng::exponential(&mut w.bg_rng, w.sc.channel.background_rate_hz);
            w.push((dt * 1000.0) as u64, Ev::Background);
        }
        Ok(w)
    }

    fn log_event(&mut self, v: Value) {
        if self.mode == Mode::Twin {
            self.log.push(v);
        }
    }

    /// Schedules a responder transmission; SEENs for HIL tags are also
    /// handed to the real modem ahead of time (spec 11.5). A host-driven
    /// (`external`) one was already accepted by its virtual modem; an
    /// internal responder's is accepted or refused here, as a modem would
    /// on request, so only accepted SEENs reach the real modem (ADR 0016).
    fn schedule_node_tx(&mut self, t: u64, node: Node, bytes: Vec<u8>, external: bool) {
        if !external && !self.accept_internal_tx(t, node, bytes.len()) {
            self.metrics.seen_dropped_duty += 1;
            return;
        }
        if !self.hil_tags.is_empty()
            && let Ok(f) = frame::decode(&self.keys, &bytes)
            && let Some(seen) = f.seen_body()
            && self.hil_tags.contains(&seen.target_id)
        {
            self.hil_out.push((t, bytes.clone()));
        }
        let boot_ms = self.modem(node).map(|m| m.boot_ms);
        self.push(
            t,
            Ev::NodeTx {
                node,
                bytes,
                external,
                boot_ms,
            },
        );
    }

    fn push(&mut self, t: u64, ev: Ev) {
        self.qseq += 1;
        self.queue.push(Reverse(QItem {
            t,
            seq: self.qseq,
            ev,
        }));
    }

    #[must_use]
    pub fn now_s(&self) -> f64 {
        self.now as f64 / 1000.0
    }

    #[must_use]
    pub fn end_ms(&self) -> u64 {
        self.end
    }

    /// Runs every event up to and including `t_ms`, then sets `now = t_ms`.
    pub fn advance_to(&mut self, t_ms: u64) {
        while let Some(Reverse(top)) = self.queue.peek() {
            if top.t > t_ms {
                break;
            }
            let Some(Reverse(item)) = self.queue.pop() else {
                break;
            };
            self.now = item.t.max(self.now);
            self.dispatch(item.ev);
        }
        self.now = self.now.max(t_ms);
    }

    /// Runs a batch scenario to the end and returns its metrics.
    #[must_use]
    pub fn run(mut self) -> RunMetrics {
        let end = self.end;
        self.advance_to(end);
        self.finish()
    }

    pub fn finish(mut self) -> RunMetrics {
        let dur_us = (self.end.max(1) * 1000) as f64;
        let duty: Vec<f64> = self
            .tags
            .iter()
            .filter(|t| !t.visitor)
            .map(|t| t.app.stats().tx_airtime_us as f64 / dur_us)
            .collect();
        self.metrics.duty_cycle = DutyStats {
            mean: duty.iter().sum::<f64>() / duty.len().max(1) as f64,
            max: duty.iter().copied().fold(0.0, f64::max),
        };
        self.metrics.rider_hours = self.rider_seconds / 3600.0;
        if let Some(v) = self.metrics.visitors.as_mut() {
            v.rider_hours = self.visitor_seconds / 3600.0;
        }
        let (mut c, mut d) = (0u64, 0u64);
        for r in self
            .metrics
            .receivers
            .iter()
            .filter(|r| r.kind == "station")
        {
            c += r.all.collision.iter().sum::<u64>();
            d += r.all.decoded.iter().sum::<u64>();
        }
        self.metrics.collision_rate = if c + d > 0 {
            c as f64 / (c + d) as f64
        } else {
            0.0
        };
        self.metrics.ribs = self.ribs.iter().map(|r| r.record.clone()).collect();
        for t in self.tags.iter().filter(|t| !t.visitor) {
            let r = t.app.relay_stats();
            self.metrics.relays.distress_sent += u64::from(r.distress_sent);
            self.metrics.relays.seen_sent += u64::from(r.seen_sent);
            self.metrics.relays.suppressed += u64::from(r.suppressed);
            self.metrics.relays.dropped_duty += u64::from(r.dropped_duty);
        }
        self.metrics.finalize_rates();
        self.metrics
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "background airtime in µs fits u32 for frames under 71 minutes; delays are positive seconds"
    )]
    fn dispatch(&mut self, ev: Ev) {
        match ev {
            Ev::Second => self.second(),
            Ev::TagWake(i) => {
                if self.tags[i].wake_at == Some(self.now) {
                    self.tags[i].wake_at = None;
                    self.tag_handle(i, Event::Tick);
                }
            }
            Ev::TxEnd(id) => self.tx_end(id),
            Ev::NodeTx {
                node,
                bytes,
                external,
                boot_ms,
            } => {
                // A rebooted modem lost its queue; a faulty one cannot send.
                let lost = self
                    .modem(node)
                    .is_some_and(|m| !m.radio_up() || Some(m.boot_ms) != boot_ms);
                if !lost {
                    self.node_tx(node, bytes, external);
                }
            }
            Ev::Scenario(i) => {
                let e = self.sc.events[i].clone();
                self.apply_event(&e);
            }
            Ev::Background => {
                let air = self.sc.channel.background_airtime_ms;
                let channel = self.radio;
                self.start_tx(
                    Node::Foreign,
                    Vec::new(),
                    0.0,
                    None,
                    None,
                    (air * 1000) as u32,
                    channel,
                );
                let dt = rng::exponential(&mut self.bg_rng, self.sc.channel.background_rate_hz);
                let t = self.now + (dt * 1000.0).max(1.0) as u64;
                self.push(t, Ev::Background);
            }
            Ev::Press(i, p) => {
                if self.tags[i].alive {
                    self.tags[i].cancel_pending = false;
                    self.tag_handle(i, Event::Button(p));
                }
            }
            Ev::Babble(i) => self.babble(i),
        }
    }

    // ------------------------------------------------------------ per second

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "battery percent is clamped at zero and starts from the scenario's range"
    )]
    fn second(&mut self) {
        self.modem_watchdog();
        let t = self.now_s();
        if !self.paused {
            let env = Env {
                water: self.water.as_ref(),
                centroid: self.centroid,
                wind_from: self.sc.spot.wind_from_deg,
                b: &self.sc.behaviour,
            };
            let mut fixes = Vec::with_capacity(self.tags.len());
            for tag in &mut self.tags {
                if self.now > 0 {
                    tag.rider.step(t, 1.0, &env);
                }
                if tag.rider.on_water() {
                    if tag.visitor {
                        self.visitor_seconds += 1.0;
                    } else {
                        self.rider_seconds += 1.0;
                    }
                }
                let fix = tag
                    .gnss
                    .fix(&tag.rider, t, &self.sc.gnss, &self.proj)
                    .filter(|_| !tag.gnss_dead);
                if !tag.rider.submerged(t) {
                    if let Some(e) = tag.open_sos.and_then(|k| self.metrics.sos.get_mut(k)) {
                        e.continuously_submerged = false;
                    }
                    if let Some(e) = tag.open_alert.and_then(|k| self.metrics.alert.get_mut(k)) {
                        e.continuously_submerged = false;
                    }
                }
                fixes.push(fix);
            }
            for i in 0..self.tags.len() {
                self.update_incident(i);
            }
            let drain = self.sc.riders.battery_drain_pct_per_hour / 3600.0;
            for (i, fix) in fixes.into_iter().enumerate() {
                let tag = &mut self.tags[i];
                if !tag.alive {
                    continue;
                }
                tag.battery = (tag.battery - drain).max(0.0);
                // An empty battery silences the tag, as `kill` does (ADR 0092).
                if tag.battery <= 0.0 {
                    tag.alive = false;
                    self.begin_incident(i, "battery_death");
                    continue;
                }
                if self.now.is_multiple_of(60_000) {
                    let pct = tag.battery.round() as u8;
                    self.tag_handle(i, Event::Battery { percent: pct });
                }
                match fix {
                    Some(f) => self.tag_handle(i, Event::Fix(f)),
                    None => self.tag_handle(i, Event::NoFix),
                }
            }
            self.move_ribs(1.0);
            self.station_ticks();
            self.sample_position_age();
        }
        self.air.retain(|tx| tx.end + AIR_RETENTION_MS > self.now);
        for t in &mut self.tags {
            let now = self.now;
            t.rx_windows.retain(|w| w.1 >= now);
        }
        if self.now + 1000 <= self.end || self.mode == Mode::Twin {
            let next = self.now + 1000;
            self.push(next, Ev::Second);
        }
    }

    /// Operator's view: how old is the newest station position of each
    /// riding tag within 3 km of a station, once it has transmitted.
    fn sample_position_age(&mut self) {
        if self.stations.is_empty() {
            return;
        }
        for i in 0..self.tags.len() {
            let t = &self.tags[i];
            // A rider every station is blocked from is out of range by
            // construction (11.9): the station has no view to age.
            let unreachable = self
                .stations
                .iter()
                .all(|s| s.cfg.blocked_riders.contains(&t.rider.number));
            if t.visitor
                || t.babble
                || !t.alive
                || unreachable
                || t.app.state() != State::Riding
                || t.app.stats().tx_frames == 0
            {
                continue;
            }
            let near = self
                .stations
                .iter()
                .any(|s| dist(s.pos, t.rider.pos) <= 3000.0);
            if !near {
                continue;
            }
            let age = t
                .station_heard_ms
                .map(|h| self.now.saturating_sub(h) as f64 / 1000.0);
            self.metrics.record_position_age(age);
        }
    }

    fn station_ticks(&mut self) {
        self.station_shores();
        for j in 0..self.stations.len() {
            let outs = match self.stations[j].model.as_mut() {
                Some(m) => m.tick(self.now),
                None => continue,
            };
            self.station_outputs(j, outs);
        }
    }

    /// Batch stations send their SHORE (6.8, ADR 0113) through their own
    /// radio, so it collides and costs duty like any frame. A busy or
    /// duty-capped radio retries a second later.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the jittered period is a positive number of ms"
    )]
    fn station_shores(&mut self) {
        for j in 0..self.stations.len() {
            let default_power = self.sc.radio.station_tx_power_dbm;
            let st = &mut self.stations[j];
            if st.next_shore_ms.is_none_or(|t| t > self.now) {
                continue;
            }
            let (power, period) = (
                st.cfg.tx_power_dbm.unwrap_or(default_power),
                st.cfg.shore_period_s,
            );
            if !self.accept_internal_tx(self.now, Node::Station(j), frame::SHORE_FRAME_LEN) {
                continue;
            }
            let st = &mut self.stations[j];
            let Some(bytes) = st.model.as_mut().and_then(|m| m.shore_frame(power, period)) else {
                continue;
            };
            let period_ms = f64::from(st.cfg.shore_period_s) * 1000.0;
            let jittered = rng::range(&mut st.shore_rng, [0.9 * period_ms, 1.1 * period_ms]);
            st.next_shore_ms = Some(self.now + jittered as u64);
            let boot_ms = self.modem(Node::Station(j)).map(|m| m.boot_ms);
            self.push(
                self.now,
                Ev::NodeTx {
                    node: Node::Station(j),
                    bytes,
                    external: false,
                    boot_ms,
                },
            );
        }
    }

    fn move_ribs(&mut self, dt: f64) {
        let t = self.now_s();
        for k in 0..self.ribs.len() {
            let here = self.proj.to_latlon(self.ribs[k].pos);
            if let Some(auto) = self.ribs[k].auto.as_ref() {
                let target = auto
                    .nearest(here)
                    .map(|tg| (tg.id, self.proj.to_xy(tg.pos)));
                let speed = self.ribs[k].cfg.speed_mps;
                if let Some((id, xy)) = target {
                    let rider = self.tag_index.get(&id).map(|&i| self.tags[i].rider.number);
                    let rec = &mut self.ribs[k].record;
                    if rec.dispatched_s.is_none() {
                        rec.dispatched_s = Some(t);
                        rec.target_rider = rider;
                        rec.target_id = Some(id);
                    }
                    self.ribs[k].steer = Some((xy, speed));
                }
            }
            let rib = &mut self.ribs[k];
            match rib.steer {
                Some((xy, speed)) => {
                    let d = dist(rib.pos, xy);
                    rib.heading = bearing(rib.pos, xy);
                    if d <= rib.cfg.arrive_m {
                        rib.speed = 0.0;
                    } else {
                        let step = (speed * dt).min(d - rib.cfg.arrive_m * 0.5);
                        rib.pos = advance(rib.pos, rib.heading, step.max(0.0));
                        rib.speed = speed;
                    }
                }
                None => rib.speed = 0.0,
            }
            // Ground-truth distance to the rider it is heading for.
            if let Some(rider) = rib.record.target_rider
                && let Some(tag) = rider.checked_sub(1).and_then(|i| self.tags.get(i as usize))
            {
                let d = dist(rib.pos, tag.rider.pos);
                let rec = &mut rib.record;
                rec.min_distance_m = Some(rec.min_distance_m.map_or(d, |m| m.min(d)));
                if d <= 20.0 && rec.reached_s.is_none() {
                    rec.reached_s = Some(t);
                }
            }
        }
    }

    // ------------------------------------------------------------ tags

    fn tag_handle(&mut self, i: usize, ev: Event<'_>) {
        if !self.tags[i].alive {
            return;
        }
        let now = Instant::from_millis(self.now);
        let mut out = ActionBuf::new();
        let tag = &mut self.tags[i];
        check_handled(tag.app.handle(now, ev, &mut tag.rng, &mut out));
        let actions: Vec<Action> = out.drain(..).collect();
        for a in actions {
            self.tag_action(i, a);
        }
        let tag = &mut self.tags[i];
        if let Some(t) = tag.app.next_tx_at() {
            let t = t.as_millis().max(self.now + 1);
            if tag.wake_at != Some(t) {
                tag.wake_at = Some(t);
                self.push(t, Ev::TagWake(i));
            }
        }
    }

    fn tag_ep(&self, i: usize) -> Ep {
        let t = &self.tags[i];
        let r = &self.sc.radio;
        Ep {
            pos: t.rider.pos,
            ll: self.proj.to_latlon(t.rider.pos),
            h: if t.rider.in_water() {
                r.tag_in_water_height_m
            } else {
                r.tag_antenna_height_m
            },
            gain: r.tag_antenna_gain_dbi,
            loss: self.sc.channel.mount_loss_db,
            submerged: t.rider.submerged(self.now_s()),
            station: None,
            rider: Some(t.rider.number),
        }
    }

    fn station_ep(&self, j: usize) -> Ep {
        let s = &self.stations[j];
        Ep {
            pos: s.pos,
            ll: s.ll,
            h: s.cfg.antenna_height_m,
            gain: s.cfg.antenna_gain_dbi,
            loss: s.cfg.cable_loss_db,
            submerged: false,
            station: Some(j),
            rider: None,
        }
    }

    fn rib_ep(&self, k: usize) -> Ep {
        let r = &self.ribs[k];
        Ep {
            pos: r.pos,
            ll: self.proj.to_latlon(r.pos),
            h: r.cfg.antenna_height_m,
            gain: r.cfg.antenna_gain_dbi,
            loss: r.cfg.cable_loss_db,
            submerged: false,
            station: None,
            rider: None,
        }
    }

    fn ep(&self, n: Node) -> Option<Ep> {
        match n {
            Node::Tag(i) => Some(self.tag_ep(i)),
            Node::Station(j) => Some(self.station_ep(j)),
            Node::Rib(k) => Some(self.rib_ep(k)),
            Node::Foreign | Node::Hil(_) => None,
        }
    }

    fn node_key(&self, n: Node) -> u64 {
        match n {
            Node::Tag(i) => i as u64 + 1,
            Node::Station(j) => u64::from(self.stations[j].id),
            Node::Rib(k) => u64::from(self.ribs[k].id),
            Node::Foreign => 0,
            Node::Hil(id) => (1 << 32) | u64::from(id),
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::many_single_char_names,
        clippy::too_many_lines,
        reason = "one match over every tag action; i, a, f, p and t are the tag index, action, frame, position and time; delays are positive seconds"
    )]
    fn tag_action(&mut self, i: usize, a: Action) {
        match a {
            Action::Transmit {
                frame,
                airtime_us,
                msg_type,
                ..
            } => {
                if msg_type == MsgType::Relay {
                    self.metrics.relay_frames += 1;
                    self.metrics.relay_airtime_s += f64::from(airtime_us) / 1e6;
                    let (rider, id) = (self.tags[i].rider.number, self.tags[i].id);
                    self.log_event(
                        json!({"event": "relay", "t_ms": self.now, "rider": rider, "id": id}),
                    );
                }
                let bytes = frame.as_slice().to_vec();
                self.tags[i].last_tx = Some((bytes.clone(), airtime_us));
                let decoded = frame::decode(&self.tags[i].keys, &bytes).ok();
                let state = decoded.and_then(|f| f.position_body().map(|p| p.state));
                if let Some(f) = decoded
                    && let Some(p) = f.position_body()
                {
                    self.tags[i].last_frame = Some((f.header.msg_type, *p));
                }
                let ep = self.tag_ep(i);
                let power = f64::from(self.sc.radio.tag_tx_power_dbm);
                let channel = self.radio;
                self.start_tx(
                    Node::Tag(i),
                    bytes,
                    power,
                    Some(ep),
                    state,
                    airtime_us,
                    channel,
                );
                match self.metrics.visitors.as_mut() {
                    Some(v) if self.tags[i].visitor => v.frames_sent += 1,
                    _ => self.metrics.tag_frames_sent += 1,
                }
            }
            Action::OpenRx { from, until } => self.tags[i]
                .rx_windows
                .push((from.as_millis(), until.as_millis())),
            Action::Buzz(Pattern::PreAlert) => {
                if !self.tags[i].cancel_pending {
                    self.tags[i].cancel_pending = true;
                    let b = self.sc.behaviour.clone();
                    let tag = &mut self.tags[i];
                    let p = tag.rider.cancel_prob(&b);
                    if rng::chance(&mut tag.rider.rng, p) {
                        let delay = rng::range(&mut tag.rider.rng, b.prealert_reaction_s);
                        let t = self.now + (delay * 1000.0) as u64;
                        self.push(t, Ev::Press(i, Press::Short));
                    }
                }
            }
            // A failing flash confirms nothing, so the tag asks again before
            // every transmission (ADR 0033 amendment, ADR 0039 #4).
            Action::Persist(r) if !self.tags[i].flash_fail => {
                self.tags[i].flash_seq = r.0;
                self.tags[i].app.persisted(r);
            }
            Action::Retain(r) if !self.tags[i].flash_fail => {
                self.tags[i].flash_retained = r;
                self.tags[i].app.retained_written(r);
            }
            Action::Persist(_) | Action::Retain(_) | Action::Buzz(_) => {}
            Action::StateChanged { from, to, cause } => {
                let t = self.now_s();
                let station_distance_m = self
                    .stations
                    .iter()
                    .map(|s| dist(s.pos, self.tags[i].rider.pos))
                    .min_by(f64::total_cmp);
                let tag = &mut self.tags[i];
                if from == State::PreAlert {
                    tag.cancel_pending = false;
                }
                if to == State::PreAlert {
                    let ashore = u64::from(tag.rider.activity == Activity::Ashore);
                    let (causes, on_beach) = match self.metrics.visitors.as_mut() {
                        Some(v) if tag.visitor => (&mut v.prealert_causes, &mut v.prealert_ashore),
                        _ => (
                            &mut self.metrics.prealert_causes,
                            &mut self.metrics.prealert_ashore,
                        ),
                    };
                    *causes.entry(format!("{cause:?}")).or_default() += 1;
                    *on_beach += ashore;
                }
                if to == State::Sos
                    && tag.rider.condition == Condition::Normal
                    && tag.incident_since.is_none()
                {
                    // A manual SOS is an incident by definition, until the
                    // tag leaves SOS (ADR 0016).
                    tag.incident_since = Some(t);
                    tag.manual_sos = true;
                }
                if from == State::Sos && cause == Cause::SosCancelled {
                    // The rider's own cancel: an injected SOS is over.
                    tag.rider.cancel_sos();
                }
                let true_incident = tag.incident_since.is_some_and(|s| s <= t);
                let ep = |rider: u32| Episode {
                    rider,
                    start_s: t,
                    detected_s: None,
                    seen_s: None,
                    seen_level: 0,
                    true_incident,
                    continuously_submerged: tag.rider.submerged(t),
                    station_distance_m,
                    visitor: tag.visitor,
                    detected_via_relay: false,
                    seen_via_relay: false,
                };
                let rider = tag.rider.number;
                let id = tag.id;
                if to == State::Sos && from != State::Sos {
                    tag.open_sos = Some(self.metrics.sos.len());
                    self.metrics.sos.push(ep(rider));
                }
                if to == State::Alert {
                    tag.open_alert = Some(self.metrics.alert.len());
                    self.metrics.alert.push(ep(rider));
                }
                if from == State::Sos && to != State::Sos {
                    tag.open_sos = None;
                }
                if from == State::Alert && to != State::Alert {
                    tag.open_alert = None;
                }
                if !to.is_emergency() {
                    tag.seen_level = 0;
                }
                self.log_event(json!({"event": "state", "t_ms": self.now, "rider": rider, "id": id, "from": from.name(), "to": to.name(), "cause": format!("{cause:?}")}));
                self.update_incident(i);
            }
            Action::SeenAccepted { level, from_id } => {
                let t = self.now_s();
                let tag = &mut self.tags[i];
                tag.seen_level = tag.seen_level.max(level as u8);
                let eps = [
                    tag.open_sos.and_then(|k| self.metrics.sos.get_mut(k)),
                    tag.open_alert.and_then(|k| self.metrics.alert.get_mut(k)),
                ];
                let via_relay = tag.rx_via_relay;
                for e in eps.into_iter().flatten() {
                    if e.seen_s.is_none() {
                        e.seen_s = Some(t);
                        e.seen_via_relay = via_relay;
                    }
                    e.seen_level = e.seen_level.max(level as u8);
                }
                let (rider, id) = (tag.rider.number, tag.id);
                self.log_event(json!({"event": "seen", "t_ms": self.now, "rider": rider, "id": id, "level": level as u8, "from": from_id}));
            }
        }
    }

    /// A babbling tag re-sends its last frame, then waits nine airtimes: a
    /// 10% duty cycle on top of its own beacons (spec 11.2). Before its first
    /// frame it checks again a second later.
    fn babble(&mut self, i: usize) {
        if !self.tags[i].alive || !self.tags[i].babble {
            return;
        }
        let next_ms = match self.tags[i].last_tx.clone() {
            Some((bytes, airtime_us)) => {
                let ep = self.tag_ep(i);
                let power = f64::from(self.sc.radio.tag_tx_power_dbm);
                let channel = self.radio;
                self.start_tx(
                    Node::Tag(i),
                    bytes,
                    power,
                    Some(ep),
                    None,
                    airtime_us,
                    channel,
                );
                u64::from(airtime_us).div_ceil(1000).max(1) * 10
            }
            None => 1000,
        };
        self.push(self.now + next_ms, Ev::Babble(i));
    }

    /// A watchdog reset (spec 7.8): the tag boots from its flash, a fresh
    /// `TagApp` on the stored seq reservation, resuming the stored state as
    /// after a fault reset. The flash works again. The boot itself takes no
    /// time here.
    fn reset_tag(&mut self, i: usize) {
        let tag = &mut self.tags[i];
        if !tag.alive {
            return;
        }
        let cfg = *tag.app.config();
        let Ok(mut app) = TagApp::new(cfg, tag.keys.clone(), tag.flash_seq) else {
            return;
        };
        app.resume(tag.flash_retained.after(Start::Fault));
        tag.app = app;
        tag.flash_fail = false;
        tag.rx_windows.clear();
        tag.wake_at = None;
        self.tag_handle(i, Event::Tick);
    }

    // ------------------------------------------------------------ air

    #[allow(clippy::too_many_arguments)]
    fn start_tx(
        &mut self,
        src: Node,
        bytes: Vec<u8>,
        power_dbm: f64,
        ep: Option<Ep>,
        tag_state: Option<u8>,
        airtime_us: u32,
        channel: RadioConfig,
    ) {
        let start = self.now;
        let end = start + u64::from(airtime_us).div_ceil(1000).max(1);
        self.push_tx(Tx {
            id: 0,
            src,
            start,
            end,
            bytes,
            power_dbm,
            ep,
            tag_state,
            airtime_us,
            channel,
            real: None,
            cut: false,
        });
    }

    /// Puts a frame on the shared channel; it is resolved at its end.
    fn push_tx(&mut self, mut tx: Tx) -> u64 {
        tx.id = self.next_tx_id;
        self.next_tx_id += 1;
        let (id, end) = (tx.id, tx.end);
        self.air.push(tx);
        self.push(end, Ev::TxEnd(id));
        end
    }

    /// An internal responder (batch station model, RIB autopilot) asks its
    /// radio to transmit `len` bytes at `t`. As a modem does on request
    /// (spec 8, ADR 0012), it refuses when the slot overlaps a transmission
    /// the radio already accepted, or when the duty ledger is full, which is
    /// charged on acceptance.
    fn accept_internal_tx(&mut self, t: u64, node: Node, len: usize) -> bool {
        let air = airtime::airtime_us(&self.modulation, len);
        let end = t + u64::from(air).div_ceil(1000).max(1);
        let now = self.now;
        let (ledger, accepted, modem) = match node {
            Node::Station(j) => {
                let s = &mut self.stations[j];
                (&mut s.ledger, &mut s.accepted, s.modem.as_mut())
            }
            Node::Rib(k) => {
                let r = &mut self.ribs[k];
                (&mut r.ledger, &mut r.accepted, r.modem.as_mut())
            }
            _ => return false,
        };
        // A twin radio also carries its host's transmissions. It is one radio,
        // so both use the modem's busy list and duty ledger, and each sees the
        // other's transmissions.
        let (ledger, accepted) = if let Some(m) = modem {
            m.prune(now);
            (&mut m.ledger, &mut m.scheduled)
        } else {
            accepted.retain(|&(_, e)| e > now);
            (ledger, accepted)
        };
        if accepted.iter().any(|&(s, e)| overlaps(s, e, t, end))
            || !ledger.can_transmit(t * 1000, u64::from(air))
        {
            return false;
        }
        ledger.record(t * 1000, u64::from(air));
        accepted.push((t, end));
        true
    }

    #[expect(
        clippy::many_single_char_names,
        reason = "a, b, c and d are the two endpoints, the channel and the distance, as in the path-loss formulas"
    )]
    fn path_loss(&self, a: &Ep, b: &Ep) -> f64 {
        let c = &self.sc.channel;
        let d = dist(a.pos, b.pos);
        let (station, other) = match (a.station, b.station) {
            (Some(j), _) => (Some(j), b),
            (_, Some(j)) => (Some(j), a),
            _ => (None, b),
        };
        let model = station
            .and_then(|j| self.stations[j].cfg.model)
            .unwrap_or(c.model);
        match model {
            PathLossModel::LogDistance => channel::log_distance_db(d, c.n, c.ref_loss_db),
            PathLossModel::TwoRay => {
                channel::two_ray_db(d, a.h, b.h, f64::from(self.sc.radio.freq_hz))
            }
            PathLossModel::Raster => {
                let rasters = station.map(|j| &self.stations[j].rasters);
                match rasters.and_then(|rs| {
                    rs.iter()
                        .min_by(|x, y| (x.0 - other.h).abs().total_cmp(&(y.0 - other.h).abs()))
                }) {
                    Some((_, r)) => {
                        let pl = r.sample(other.ll);
                        if pl.is_finite() { pl } else { f64::INFINITY }
                    }
                    None => channel::log_distance_db(d, c.n, c.ref_loss_db),
                }
            }
        }
    }

    fn rssi(&self, tx: &Tx, rx: Node, rx_ep: &Ep) -> f64 {
        let c = &self.sc.channel;
        let key = self.node_key(rx);
        let Some(src) = tx.ep else {
            if let Some((rssi_x10, _)) = tx.real {
                // HIL frame without a usable position (ADR 0016).
                return f64::from(rssi_x10) / 10.0;
            }
            return c.background_rssi_mean_dbm
                + c.background_rssi_sd_db * rng::hashed_normal(&[self.seed, tx.id, key, 77]);
        };
        if self.blocked(&src, rx_ep) {
            return f64::NEG_INFINITY;
        }
        let mut extra = 0.0;
        for sub in [src.submerged, rx_ep.submerged] {
            if sub {
                match c.submerged {
                    Submerged::Drop => return f64::NEG_INFINITY,
                    Submerged::Partial => extra += c.submerged_loss_db,
                }
            }
        }
        let pl = self.path_loss(&src, rx_ep);
        if !pl.is_finite() {
            return f64::NEG_INFINITY;
        }
        let shadow = if c.slow_sigma_db > 0.0 {
            // Part of σ is slow and correlated over the link's moving end
            // (ADR 0016); the variance of the whole is unchanged.
            let fast = (c.sigma_db.powi(2) - c.slow_sigma_db.powi(2))
                .max(0.0)
                .sqrt();
            let a = self.node_key(tx.src);
            let link = rng::hash(&[a.min(key), a.max(key)]);
            let at = match (src.station, rx_ep.station) {
                (Some(_), None) => rx_ep.pos,
                (None, Some(_)) => src.pos,
                _ => (
                    f64::midpoint(src.pos.0, rx_ep.pos.0),
                    f64::midpoint(src.pos.1, rx_ep.pos.1),
                ),
            };
            fast * rng::hashed_normal(&[self.seed, tx.id, key])
                + channel::slow_shadow_db(
                    self.seed,
                    link,
                    at,
                    tx.start as f64 / 1000.0,
                    c.slow_sigma_db,
                    c.slow_decorr_m,
                    c.slow_decorr_s,
                )
        } else {
            c.sigma_db * rng::hashed_normal(&[self.seed, tx.id, key])
        };
        Budget {
            tx_power_dbm: tx.power_dbm,
            gains_dbi: src.gain + rx_ep.gain,
            losses_db: src.loss + rx_ep.loss + extra,
        }
        .rssi(pl, shadow)
    }

    /// A station link the scenario blocks, both ways (11.9).
    fn blocked(&self, a: &Ep, b: &Ep) -> bool {
        [(a, b), (b, a)].into_iter().any(|(s, t)| {
            s.station
                .zip(t.rider)
                .is_some_and(|(j, r)| self.stations[j].cfg.blocked_riders.contains(&r))
        })
    }

    /// Reception of `tx` at `rx` (whose state is sampled now, at frame end).
    fn receive(&self, tx: &Tx, rx: Node) -> (Outcome, f64, f64) {
        if self
            .air
            .iter()
            .any(|g| g.src == rx && overlaps(g.start, g.end, tx.start, tx.end))
        {
            return (Outcome::HalfDuplex, f64::NEG_INFINITY, f64::NEG_INFINITY);
        }
        let Some(rx_ep) = self.ep(rx) else {
            return (Outcome::Weak, f64::NEG_INFINITY, f64::NEG_INFINITY);
        };
        let rssi = self.rssi(tx, rx, &rx_ep);
        let snr = rssi - self.noise_dbm;
        let floor = self.noise_dbm - self.sc.channel.interference_floor_db;
        let inter: Vec<f64> = self
            .air
            .iter()
            .filter(|g| {
                g.id != tx.id
                    && g.src != rx
                    && interferes(&g.channel, &tx.channel)
                    && overlaps(g.start, g.end, tx.start, tx.end)
            })
            .map(|g| self.rssi(g, rx, &rx_ep))
            .filter(|r| *r > floor)
            .collect();
        let mut outcome = resolve(rssi, snr, self.snr_thr, &inter, self.sc.channel.capture_db);
        if outcome == Outcome::Decoded
            && self.sc.channel.capture == Capture::PreambleLock
            && !self.takes_lock(tx, rx, &rx_ep, rssi)
        {
            outcome = Outcome::Collision;
        }
        (outcome, rssi, snr)
    }

    /// `capture = "preamble_lock"` (spec 11.7, ADR 0016): does the receiver
    /// lock onto `w` when it arrives? Replays, in arrival order, the frames
    /// that reached `rx` before `w`: an idle receiver locks onto any frame
    /// whose SNR clears the threshold; a frame arriving during the locked
    /// frame's preamble takes the lock if it is `capture_db` stronger; a
    /// later one is ignored. A tag's receiver is idle from the start of its
    /// RX window, and frames that overlap the receiver's own transmission
    /// never lock it. Frames older than the air retention (5 s) are gone.
    fn takes_lock(&self, w: &Tx, rx: Node, rx_ep: &Ep, w_dbm: f64) -> bool {
        let capture_db = self.sc.channel.capture_db;
        let listening_from = match rx {
            Node::Tag(i) if !self.tags[i].app.rx_continuous() => self.tags[i]
                .rx_windows
                .iter()
                .filter(|win| win.0 <= w.start && w.end <= win.1)
                .map(|win| win.0)
                .min(),
            _ => None,
        };
        let rx_channel = self.rx_channel(rx);
        let own: Vec<(u64, u64)> = self
            .air
            .iter()
            .filter(|g| g.src == rx)
            .map(|g| (g.start, g.end))
            .collect();
        let mut earlier: Vec<&Tx> = self
            .air
            .iter()
            .filter(|g| {
                g.src != rx
                    && (g.start, g.id) < (w.start, w.id)
                    && listening_from.is_none_or(|from| g.start >= from)
                    && same_channel(&g.channel, &rx_channel)
                    && !own.iter().any(|&(s, e)| overlaps(s, e, g.start, g.end))
            })
            .collect();
        earlier.sort_by_key(|g| (g.start, g.id));
        // (preamble end µs, frame end ms, power dBm) of the locked frame.
        let lock_of = |g: &Tx, dbm: f64| (g.start * 1000 + preamble_us(&g.channel), g.end, dbm);
        let mut lock: Option<(u64, u64, f64)> = None;
        for g in earlier {
            if lock.is_some_and(|l| l.1 <= g.start) {
                lock = None;
            }
            let dbm = self.rssi(g, rx, rx_ep);
            if dbm - self.noise_dbm < self.snr_thr {
                continue;
            }
            match lock {
                None => lock = Some(lock_of(g, dbm)),
                Some(l) if g.start * 1000 < l.0 && dbm >= l.2 + capture_db => {
                    lock = Some(lock_of(g, dbm));
                }
                Some(_) => {}
            }
        }
        match lock {
            Some(l) if l.1 > w.start => w.start * 1000 < l.0 && w_dbm >= l.2 + capture_db,
            _ => true,
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "RSSI and SNR in dB x10 fit i16, and as saturates"
    )]
    fn tx_end(&mut self, id: u64) {
        let Some(tx) = self.air.iter().find(|t| t.id == id).cloned() else {
            return;
        };
        if tx.src == Node::Foreign || tx.cut {
            return;
        }
        let home_tag = matches!(tx.src, Node::Tag(i) if !self.tags[i].visitor);
        // Stations and RIBs hear everything.
        let mut receivers: Vec<Node> = (0..self.stations.len()).map(Node::Station).collect();
        receivers.extend((0..self.ribs.len()).map(Node::Rib));
        for rx in receivers {
            if rx == tx.src || !same_channel(&tx.channel, &self.rx_channel(rx)) {
                continue;
            }
            let (outcome, rssi, snr) = self.receive(&tx, rx);
            if home_tag && let Some(src_ep) = tx.ep {
                let d = dist(src_ep.pos, self.ep(rx).map_or(src_ep.pos, |e| e.pos));
                let idx = match rx {
                    Node::Station(j) => j,
                    Node::Rib(k) => self.stations.len() + k,
                    _ => continue,
                };
                let rm = &mut self.metrics.receivers[idx];
                rm.all.add(d, outcome);
                if tx.tag_state == Some(State::Riding as u8) {
                    rm.riding.add(d, outcome);
                }
            }
            if outcome == Outcome::Decoded {
                if let (Node::Station(_), Node::Tag(i)) = (rx, tx.src)
                    && let Some(t) = self.tags.get_mut(i)
                {
                    t.station_heard_ms = Some(tx.end);
                    if t.visitor
                        && let Some(v) = self.metrics.visitors.as_mut()
                    {
                        v.station_decoded += 1;
                    }
                }
                self.deliver(rx, &tx, rssi, snr);
            }
        }
        // Tags hear everything on their fixed channel while they listen:
        // continuously above critical battery, otherwise only inside an RX
        // window (7.6, ADR 0112). Another tag's frame counts only within
        // `relay_link_max_m` (11.9); a real tag's frame needs a position.
        if same_channel(&tx.channel, &self.radio) {
            let from_tag = matches!(tx.src, Node::Tag(_) | Node::Hil(_));
            let via_relay =
                frame::peek_header(&tx.bytes).is_ok_and(|h| h.msg_type == MsgType::Relay);
            for i in 0..self.tags.len() {
                let t = &self.tags[i];
                if !t.alive || tx.src == Node::Tag(i) {
                    continue;
                }
                let listening = t.app.rx_continuous()
                    || t.rx_windows
                        .iter()
                        .any(|w| w.0 <= tx.start && tx.end <= w.1);
                let in_reach = !from_tag
                    || tx.ep.is_some_and(|e| {
                        dist(e.pos, t.rider.pos) <= self.sc.channel.relay_link_max_m
                    });
                if !listening || !in_reach {
                    continue;
                }
                let (outcome, rssi, snr) = self.receive(&tx, Node::Tag(i));
                // A shore SEEN for this tag lost at the tag to a collision:
                // what two stations answering in one slot cost (ADR 0137).
                if outcome == Outcome::Collision
                    && matches!(tx.src, Node::Station(_))
                    && frame::decode(&self.keys, &tx.bytes)
                        .ok()
                        .and_then(|f| f.seen_body().map(|b| b.target_id))
                        == Some(self.tags[i].id)
                {
                    self.metrics.seen_lost_collision += 1;
                }
                if outcome == Outcome::Decoded {
                    let rx = RxFrame {
                        bytes: &tx.bytes,
                        rssi_dbm_x10: (rssi * 10.0) as i16,
                        snr_db_x10: (snr * 10.0) as i16,
                    };
                    self.tags[i].rx_via_relay = via_relay;
                    self.tag_handle(i, Event::Rx(rx));
                    self.tags[i].rx_via_relay = false;
                }
            }
        }
        match tx.src {
            Node::Tag(i) if self.tags[i].alive => self.tag_handle(
                i,
                Event::TxDone {
                    end: Instant::from_millis(tx.end),
                },
            ),
            node @ (Node::Station(_) | Node::Rib(_)) => {
                if let Some(m) = self.modem_mut(node) {
                    m.outbox.push(ModemEvent::TxDone {
                        tx_end_us: m.clock_us(tx.end * 1000),
                        airtime_us: tx.airtime_us,
                    });
                }
            }
            _ => {}
        }
    }

    /// The channel a receiver listens on: a twin modem follows its host's
    /// CONFIG, everything else the scenario's radio.
    fn rx_channel(&self, rx: Node) -> RadioConfig {
        let modem = match rx {
            Node::Station(j) => self.stations.get(j).and_then(|s| s.modem.as_ref()),
            Node::Rib(k) => self.ribs.get(k).and_then(|r| r.modem.as_ref()),
            _ => None,
        };
        modem.map_or(self.radio, |m| m.config)
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "RSSI and SNR are clamped to the i16 range just before"
    )]
    fn deliver(&mut self, rx: Node, tx: &Tx, rssi: f64, snr: f64) {
        // A faulty twin modem hears nothing, for its host and autopilot alike.
        if self.modem(rx).is_some_and(|m| !m.radio_up()) {
            return;
        }
        let rx_done = tx.end;
        // A real tag's frame reports what the real modem measured.
        let (rssi_dbm_x10, snr_db_x10) = tx.real.unwrap_or((
            (rssi * 10.0).clamp(-32768.0, 32767.0) as i16,
            (snr * 10.0).clamp(-32768.0, 32767.0) as i16,
        ));
        let ev = |m: &VirtualModem| ModemEvent::Rx {
            rx_done_us: m.clock_us(rx_done * 1000),
            rssi_dbm_x10,
            snr_db_x10,
            frame: tx.bytes.clone(),
        };
        match rx {
            Node::Station(j) => {
                if let Some(m) = self.stations[j].modem.as_mut() {
                    m.rx_count += 1;
                    m.outbox.push(ev(m));
                }
                let outs = match self.stations[j].model.as_mut() {
                    Some(model) => model.on_frame(rx_done, &tx.bytes, snr),
                    None => Vec::new(),
                };
                self.station_outputs(j, outs);
            }
            Node::Rib(k) => {
                if let Some(m) = self.ribs[k].modem.as_mut() {
                    m.rx_count += 1;
                    m.outbox.push(ev(m));
                }
                let rib = &mut self.ribs[k];
                let send = match rib.auto.as_mut() {
                    Some(auto) => auto.on_frame(rx_done, &tx.bytes, &mut rib.rng),
                    None => None,
                };
                if let Some((at, bytes)) = send {
                    let t = at.max(self.now);
                    self.schedule_node_tx(t, Node::Rib(k), bytes, false);
                }
            }
            _ => {}
        }
    }

    fn station_outputs(&mut self, j: usize, outs: Vec<StationOut>) {
        let t = self.now_s();
        for o in outs {
            match o {
                StationOut::Alert { tag, rule, level } => {
                    let tg = self.tag_index.get(&tag).and_then(|&i| self.tags.get(i));
                    let rider = tg.map_or(0, |tg| tg.rider.number);
                    let visitor = tg.is_some_and(|tg| tg.visitor);
                    let truth = tg.is_some_and(|tg| tg.incident_since.is_some_and(|s| s <= t));
                    if let Some(inc) = tg
                        .and_then(|tg| tg.incident_idx)
                        .and_then(|k| self.metrics.incidents.get_mut(k))
                        && inc.first_alert_s.is_none()
                        && level >= crate::station::Level::Watch
                    {
                        inc.first_alert_s = Some(t);
                        inc.first_alert_rule = Some(rule.into());
                        inc.first_alert_level = Some(level.name().into());
                    }
                    self.metrics.alerts.push(AlertRecord {
                        t_s: t,
                        rider,
                        id: tag,
                        rule: rule.into(),
                        level: level.name().into(),
                        true_incident: truth,
                        visitor,
                    });
                }
                StationOut::Send { at_ms, bytes } => {
                    let at = at_ms.max(self.now);
                    self.schedule_node_tx(at, Node::Station(j), bytes, false);
                }
                StationOut::Accepted {
                    tag,
                    msg_type,
                    state,
                    via,
                } => {
                    let Some(tg) = self.tag_index.get(&tag).and_then(|&i| self.tags.get(i)) else {
                        continue;
                    };
                    if tg.visitor
                        && let Some(v) = self.metrics.visitors.as_mut()
                    {
                        v.station_accepted += 1;
                    }
                    let detect = |e: &mut Episode| {
                        if e.detected_s.is_none() {
                            e.detected_s = Some(t);
                            e.detected_via_relay = via.is_some();
                        }
                    };
                    if msg_type == MsgType::Sos
                        && let Some(e) = tg.open_sos.and_then(|i| self.metrics.sos.get_mut(i))
                    {
                        detect(e);
                    }
                    if state == State::Alert as u8
                        && let Some(e) = tg.open_alert.and_then(|i| self.metrics.alert.get_mut(i))
                    {
                        detect(e);
                    }
                }
            }
        }
    }

    fn node_tx(&mut self, node: Node, bytes: Vec<u8>, external: bool) {
        // A host-driven twin modem transmits with the CONFIG its host sent.
        let modem_cfg = match node {
            Node::Station(j) => self.stations[j].modem.as_ref().map(|m| m.config),
            Node::Rib(k) => self.ribs[k].modem.as_ref().map(|m| m.config),
            _ => None,
        };
        let channel = modem_cfg.filter(|_| external).unwrap_or(self.radio);
        let airtime = airtime::airtime_us(&channel.modulation(), bytes.len());
        let (power, ep) = match node {
            Node::Station(j) => {
                let s = &self.stations[j];
                (
                    f64::from(
                        s.cfg
                            .tx_power_dbm
                            .unwrap_or(self.sc.radio.station_tx_power_dbm),
                    ),
                    self.station_ep(j),
                )
            }
            Node::Rib(k) => (f64::from(self.ribs[k].cfg.tx_power_dbm), self.rib_ep(k)),
            _ => return,
        };
        if !external {
            // Internal responders: accepted when scheduled (busy and duty
            // checks in `accept_internal_tx`); count what goes on air.
            if frame::peek_header(&bytes).is_ok_and(|h| h.msg_type == MsgType::Shore) {
                self.metrics.shore_sent += 1;
            } else {
                self.metrics.seen_sent += 1;
                if let Node::Rib(k) = node {
                    self.ribs[k].record.seen_sent += 1;
                }
            }
        }
        let power = match modem_cfg.filter(|_| external) {
            Some(c) => f64::from(c.tx_power_dbm),
            None => power,
        };
        self.start_tx(node, bytes, power, Some(ep), None, airtime, channel);
    }

    // ------------------------------------------------------------ events & control

    fn rider_index(&self, rider: u32) -> Result<usize, String> {
        if rider == 0 || rider as usize > self.tags.len() {
            return Err(format!("rider {rider} out of 1..={}", self.tags.len()));
        }
        Ok(rider as usize - 1)
    }

    /// An injected incident starts now, unless one is already open; it
    /// supersedes a manual SOS, which ended only when the tag left SOS.
    fn begin_incident(&mut self, i: usize, kind: &str) {
        let t = self.now_s();
        let tag = &mut self.tags[i];
        tag.incident_since.get_or_insert(t);
        tag.manual_sos = false;
        self.open_incident(i, kind);
    }

    /// Ends tag `i`'s open incident once the rider is out of trouble by
    /// ground truth (ADR 0016): a manual SOS when the tag leaves SOS, any
    /// other incident when the rider's condition is normal again. A killed
    /// tag's incident never ends. Later alerts for the rider are false.
    fn update_incident(&mut self, i: usize) {
        let t = self.now_s();
        let tag = &mut self.tags[i];
        if tag.incident_since.is_none() {
            return;
        }
        let over = if tag.manual_sos {
            tag.app.state() != State::Sos
        } else {
            tag.alive && tag.rider.condition == Condition::Normal
        };
        if !over {
            return;
        }
        if let Some(inc) = tag
            .incident_idx
            .and_then(|k| self.metrics.incidents.get_mut(k))
        {
            inc.end_s = Some(t);
        }
        tag.incident_since = None;
        tag.incident_idx = None;
        tag.manual_sos = false;
        // The rider's answer to the next pre-alert buzz follows their new
        // condition rather than the one they were in.
        tag.cancel_pending = false;
    }

    fn open_incident(&mut self, i: usize, kind: &str) {
        let t = self.now_s();
        if self.tags[i].incident_idx.is_some() {
            return;
        }
        self.tags[i].incident_idx = Some(self.metrics.incidents.len());
        self.metrics.incidents.push(Incident {
            rider: self.tags[i].rider.number,
            kind: kind.into(),
            t_s: t,
            first_alert_s: None,
            first_alert_rule: None,
            first_alert_level: None,
            visitor: self.tags[i].visitor,
            end_s: None,
        });
    }

    #[expect(
        clippy::many_single_char_names,
        reason = "e, t, b and i are the event, its time, the behaviour and the rider index"
    )]
    pub fn apply_event(&mut self, e: &EventSpec) {
        let t = self.now_s();
        let b = self.sc.behaviour.clone();
        let idx = e.rider.and_then(|r| self.rider_index(r).ok());
        match (e.kind, idx) {
            (EventKind::Crash, Some(i)) => {
                self.tags[i].rider.crash(t, &b, e.submerged_s);
                self.begin_incident(i, "crash");
                if self.tags[i].alive {
                    self.tag_handle(
                        i,
                        Event::Impact {
                            g: b.crash_impact_g,
                        },
                    );
                }
            }
            (EventKind::Sos, Some(i)) => {
                self.tags[i].rider.sos();
                self.begin_incident(i, "sos");
                if self.tags[i].alive {
                    self.tag_handle(i, Event::Button(Press::Hold3s));
                }
                // The first SOS frame is on air; then the antenna is washed
                // over (spec 11.2, ADR 0016).
                if let Some(r) = e.submerged_s {
                    self.tags[i].rider.submerge_intermittently(t, r);
                }
            }
            (EventKind::Kill, Some(i)) => {
                self.tags[i].alive = false;
                self.begin_incident(i, "kill");
            }
            (EventKind::RideOut, Some(i)) => {
                let pos = self.tags[i].rider.pos;
                let nearest =
                    self.stations.iter().map(|s| s.pos).min_by(|a, b| {
                        crate::geo::dist(*a, pos).total_cmp(&crate::geo::dist(*b, pos))
                    });
                if let Some(st) = nearest {
                    self.tags[i]
                        .rider
                        .ride_out(t, st, e.duration_s.unwrap_or(1800.0));
                }
            }
            (EventKind::Babble, Some(i)) => {
                if !self.tags[i].babble {
                    self.tags[i].babble = true;
                    self.push(self.now, Ev::Babble(i));
                }
            }
            (EventKind::Reset, Some(i)) => self.reset_tag(i),
            (EventKind::FlashFail, Some(i)) => self.tags[i].flash_fail = true,
            (EventKind::SensorFault, Some(i)) => self.tags[i].app.set_sensor_fault(true),
            (EventKind::GnssDead, Some(i)) => self.tags[i].gnss_dead = true,
            (EventKind::Submerge, Some(i)) => {
                let secs = e.duration_s.unwrap_or(30.0);
                self.tags[i].rider.submerge(t, secs);
            }
            (EventKind::Press, Some(i)) => {
                let p = match e.press.as_deref() {
                    Some("hold1") => Press::Hold1s,
                    Some("hold3") => Press::Hold3s,
                    Some("hold10") => Press::Hold10s,
                    _ => Press::Short,
                };
                if self.tags[i].alive {
                    self.tag_handle(i, Event::Button(p));
                }
            }
            (EventKind::WindDrop, _) => {
                for i in 0..self.tags.len() {
                    let tag = &mut self.tags[i];
                    let was_on_water = tag.rider.on_water();
                    tag.rider.wind_drop(t, &b);
                    if was_on_water && tag.rider.condition == Condition::Stranded {
                        self.begin_incident(i, "wind_drop");
                    }
                }
            }
            _ => {}
        }
        self.log_event(json!({"event": "inject", "t_ms": self.now, "kind": format!("{:?}", e.kind), "rider": e.rider}));
    }

    /// Applies one control command (ADR 0006 grammar).
    ///
    /// # Errors
    ///
    /// Fails on an empty or unknown command, a missing or unknown rider, or a malformed
    /// number.
    pub fn command(&mut self, line: &str) -> Result<(), String> {
        let parts: Vec<&str> = line.split_whitespace().collect();
        let rider = |i: usize| -> Result<u32, String> {
            parts
                .get(i)
                .ok_or("missing rider")?
                .parse::<u32>()
                .map_err(|e| e.to_string())
        };
        let ev = |kind, r: Option<u32>| EventSpec {
            at_s: 0.0,
            kind,
            rider: r,
            submerged_s: None,
            duration_s: None,
            press: None,
        };
        match parts.first().copied() {
            Some(
                cmd @ ("sos" | "crash" | "kill" | "ride_out" | "babble" | "reset" | "flash_fail"
                | "sensor_fault" | "gnss_dead"),
            ) => {
                let r = rider(1)?;
                self.rider_index(r)?;
                let kind = match cmd {
                    "sos" => EventKind::Sos,
                    "crash" => EventKind::Crash,
                    "kill" => EventKind::Kill,
                    "ride_out" => EventKind::RideOut,
                    "babble" => EventKind::Babble,
                    "reset" => EventKind::Reset,
                    "flash_fail" => EventKind::FlashFail,
                    "gnss_dead" => EventKind::GnssDead,
                    _ => EventKind::SensorFault,
                };
                self.apply_event(&ev(kind, Some(r)));
            }
            Some("wind_drop") => self.apply_event(&ev(EventKind::WindDrop, None)),
            Some("battery") => {
                let i = self.rider_index(rider(1)?)?;
                let pct: u8 = parts
                    .get(2)
                    .ok_or("missing percent")?
                    .parse()
                    .map_err(|e: std::num::ParseIntError| e.to_string())?;
                if pct > 100 {
                    return Err(format!("battery percent must be 0..=100, got {pct}"));
                }
                self.tags[i].battery = f64::from(pct);
                if self.tags[i].alive {
                    self.tag_handle(i, Event::Battery { percent: pct });
                }
            }
            Some("submerge") => {
                let r = rider(1)?;
                self.rider_index(r)?;
                let secs: f64 = parts
                    .get(2)
                    .ok_or("missing seconds")?
                    .parse()
                    .map_err(|e: std::num::ParseFloatError| e.to_string())?;
                self.apply_event(&EventSpec {
                    duration_s: Some(secs),
                    ..ev(EventKind::Submerge, Some(r))
                });
            }
            Some("press") => {
                let r = rider(1)?;
                self.rider_index(r)?;
                let kind = match parts.get(2).copied() {
                    Some("short") => "short",
                    Some("hold3") => "hold3",
                    Some("hold10") => "hold10",
                    other => {
                        return Err(format!(
                            "press kind must be short|hold3|hold10, got {other:?}"
                        ));
                    }
                };
                self.apply_event(&EventSpec {
                    press: Some(kind.into()),
                    ..ev(EventKind::Press, Some(r))
                });
            }
            Some("modem") => self.modem_command(&parts)?,
            Some("station") => {
                let placed = self.station_move(line)?.compute()?;
                self.place_station(placed);
            }
            Some("pause") => self.paused = true,
            Some("resume") => self.paused = false,
            Some(other) => return Err(format!("unknown command {other:?}")),
            None => return Err("empty command".into()),
        }
        Ok(())
    }

    /// World state for `GET /state` (ADR 0006).
    #[must_use]
    pub fn state_json(&self) -> Value {
        let t = self.now_s();
        let tags: Vec<Value> = self
            .tags
            .iter()
            .map(|tg| {
                let ll = self.proj.to_latlon(tg.rider.pos);
                let flags = tg.last_frame.map(|(_, p)| p.flags);
                json!({
                    "rider": tg.rider.number,
                    "id": tg.id,
                    "visitor": tg.visitor,
                    "lat": ll.lat,
                    "lon": ll.lon,
                    "state": tg.app.state().name(),
                    "seq": tg.app.seq(),
                    "alive": tg.alive,
                    "submerged": tg.rider.submerged(t),
                    "activity": tg.rider.activity,
                    "condition": tg.rider.condition,
                    "seen_level": tg.seen_level,
                    "relaying": tg.app.relaying().collect::<Vec<u32>>(),
                    "covered": tg.app.covered(Instant::from_millis(self.now)),
                    "flags": flags.map(|f| json!({
                        "fix_valid": f.fix_valid(),
                        "low_battery": f.low_battery(),
                        "impact_detected": f.impact_detected(),
                        "seen_received": f.seen_received(),
                        "responder_coming": f.responder_coming(),
                        "test_mode": f.test_mode(),
                    })),
                })
            })
            .collect();
        let ribs: Vec<Value> = self.ribs.iter().map(|r| self.rib_json(r)).collect();
        json!({ "t_ms": self.now, "paused": self.paused, "tags": tags, "ribs": ribs })
    }

    fn rib_json(&self, r: &RibSim) -> Value {
        let ll = self.proj.to_latlon(r.pos);
        let target = r.steer.map(|(xy, s)| {
            let t = self.proj.to_latlon(xy);
            json!({"lat": t.lat, "lon": t.lon, "speed_mps": s})
        });
        json!({"id": r.id, "lat": ll.lat, "lon": ll.lon, "heading_deg": r.heading, "speed_mps": r.speed, "target": target})
    }

    #[must_use]
    pub fn rib_index(&self, id: u32) -> Option<usize> {
        self.ribs.iter().position(|r| r.id == id)
    }

    /// `GET /rib/<id>`: the RIB's own GNSS.
    #[must_use]
    pub fn rib_gnss(&self, id: u32) -> Option<Value> {
        let r = &self.ribs[self.rib_index(id)?];
        let ll = self.proj.to_latlon(r.pos);
        Some(json!({"lat": ll.lat, "lon": ll.lon, "heading_deg": r.heading, "speed_mps": r.speed}))
    }

    /// `POST /rib/<id>/steer`.
    ///
    /// # Errors
    ///
    /// Fails when `id` is not a RIB of this world.
    pub fn rib_steer(&mut self, id: u32, target: Option<(LatLon, f64)>) -> Result<(), String> {
        let k = self.rib_index(id).ok_or("unknown rib")?;
        let t = self.now_s();
        let xy = target.map(|(ll, s)| (self.proj.to_xy(ll), s));
        let rib = &mut self.ribs[k];
        rib.steer = xy;
        if xy.is_some() && rib.record.dispatched_s.is_none() {
            rib.record.dispatched_s = Some(t);
        }
        Ok(())
    }

    /// Ground truth position of a rider (for virtual-RIB checks).
    #[must_use]
    pub fn rider_position(&self, rider: u32) -> Option<LatLon> {
        self.tags
            .get(rider.checked_sub(1)? as usize)
            .map(|t| self.proj.to_latlon(t.rider.pos))
    }

    // ------------------------------------------------------------ virtual modems (twin)

    /// Handles a raw host message (type ‖ payload, CRC already verified) for
    /// the modem of station `j` or RIB `k`. `now_us` is the modem clock.
    #[expect(
        clippy::similar_names,
        reason = "now_ms (world clock) and now_us (modem clock) both appear; the suffix is the unit"
    )]
    pub fn host_message(&mut self, node: Node, msg: HostMsg<'_>, now_us: u64) {
        let now_ms = self.now;
        let tol = self.tx_late_tolerance_ms;
        let modem = match node {
            Node::Station(j) => self.stations[j].modem.as_mut(),
            Node::Rib(k) => self.ribs[k].modem.as_mut(),
            _ => return,
        };
        let Some(modem) = modem else { return };
        // A hung modem ignores its host; a deaf one only answers from its USB
        // task, as `fw-modem` does (spec 11.8).
        if modem.hung()
            || (!modem.radio_up() && !matches!(msg, HostMsg::Ping { .. } | HostMsg::GetStatus))
        {
            return;
        }
        match msg {
            HostMsg::Config(c) => {
                if c.is_valid() {
                    modem.config = c;
                } else {
                    modem.outbox.push(ModemEvent::Log {
                        level: 3,
                        text: "CONFIG rejected: outside the 869.4–869.65 MHz sub-band or invalid"
                            .into(),
                    });
                }
            }
            HostMsg::Ping { token } => modem.outbox.push(ModemEvent::Pong {
                token,
                modem_now_us: modem.clock_us(now_us),
            }),
            HostMsg::GetStatus => {
                let s = modem.status(now_ms);
                modem.outbox.push(ModemEvent::Status(s));
            }
            HostMsg::Tx { tx_at_us, frame } => {
                let at_ms = if tx_at_us == 0 {
                    now_ms
                } else {
                    modem.sim_ms(tx_at_us)
                };
                if at_ms + tol < now_ms {
                    modem
                        .outbox
                        .push(ModemEvent::TxRejected(RejectReason::TooLate));
                    return;
                }
                if !modem.config.is_valid() {
                    modem
                        .outbox
                        .push(ModemEvent::TxRejected(RejectReason::BadConfig));
                    return;
                }
                let at_ms = at_ms.max(now_ms);
                let air = airtime::airtime_us(&modem.config.modulation(), frame.len());
                let end = at_ms + u64::from(air).div_ceil(1000);
                modem.prune(now_ms);
                if modem.busy(at_ms, end) {
                    modem
                        .outbox
                        .push(ModemEvent::TxRejected(RejectReason::Busy));
                    return;
                }
                if !modem.ledger.can_transmit(at_ms * 1000, u64::from(air)) {
                    modem
                        .outbox
                        .push(ModemEvent::TxRejected(RejectReason::DutyCycle));
                    return;
                }
                modem.ledger.record(at_ms * 1000, u64::from(air));
                modem.scheduled.push((at_ms, end));
                let bytes = frame.to_vec();
                self.schedule_node_tx(at_ms, node, bytes, true);
            }
        }
    }

    /// HIL (spec 11.5, ADR 0016): a frame a real modem received from a real
    /// tag enters the twin as one more tag. It becomes a transmission on the
    /// shared channel over `[now, now + airtime)`: every frame it overlaps
    /// is still unresolved, so it collides with virtual frames, and blocks
    /// them, under the same capture rule. It is sent from the position in
    /// the frame or the tag's last on-spot position; without either, every
    /// twin receiver gets it at the real RSSI. Twin hosts see the real RSSI
    /// and SNR. Returns the tag ID and the twin `rx_done` (ms) at which
    /// receivers will get it, for the real-to-twin clock offset.
    ///
    /// # Errors
    ///
    /// Fails when the frame does not decode, its source is not a tag, or it clashes with a
    /// twin tag's ID.
    pub fn inject_real_frame(
        &mut self,
        bytes: &[u8],
        rssi_dbm_x10: i16,
        snr_db_x10: i16,
    ) -> Result<(u32, u64), String> {
        let f = frame::decode(&self.keys, bytes).map_err(|e| format!("{e:?}"))?;
        let id = f.header.src_id;
        if IdKind::of(id) != IdKind::Tag {
            return Err(format!("{id:#08x} is not a tag"));
        }
        if let Some(rider) = self.rider_of(id) {
            return Err(format!(
                "real tag {id:#08x} has the same ID as virtual rider {rider}; give the virtual riders other IDs (riders.first_id or riders.ids)"
            ));
        }
        self.hil_tags.insert(id);
        let body = f.position_body().copied();
        if let Some(p) = body.filter(Position::has_position)
            && self.on_spot(p.latlon())
        {
            self.hil_pos.insert(id, p.latlon());
        }
        let riding = body.is_some_and(|p| p.state <= State::Riding as u8);
        let r = &self.sc.radio;
        let ep = self.hil_pos.get(&id).map(|&ll| Ep {
            pos: self.proj.to_xy(ll),
            ll,
            h: if riding {
                r.tag_antenna_height_m
            } else {
                r.tag_in_water_height_m
            },
            gain: r.tag_antenna_gain_dbi,
            loss: self.sc.channel.mount_loss_db,
            submerged: false,
            station: None,
            rider: None,
        });
        let airtime_us = airtime::airtime_us(&self.modulation, bytes.len());
        let start = self.now;
        let rx_done = self.push_tx(Tx {
            id: 0,
            src: Node::Hil(id),
            start,
            end: start + u64::from(airtime_us).div_ceil(1000).max(1),
            bytes: bytes.to_vec(),
            power_dbm: f64::from(r.tag_tx_power_dbm),
            ep,
            tag_state: None,
            airtime_us,
            channel: self.radio,
            real: Some((rssi_dbm_x10, snr_db_x10)),
            cut: false,
        });
        let placed = if ep.is_some() {
            "position"
        } else {
            "real_rssi"
        };
        self.log_event(json!({"event": "hil_rx", "t_ms": self.now, "id": id, "seq": f.header.seq, "rx_done_ms": rx_done, "placed": placed}));
        Ok((id, rx_done))
    }

    /// On the spot for HIL placement: inside the water polygon, or within
    /// 10 km of the spot origin when the scenario has none. A real tag on a
    /// desk somewhere else is not (ADR 0016).
    fn on_spot(&self, ll: LatLon) -> bool {
        let p = self.proj.to_xy(ll);
        match &self.water {
            Some(w) => w.contains(p),
            None => dist(p, (0.0, 0.0)) <= HIL_SPOT_RADIUS_M,
        }
    }

    /// Drains the outbox of a virtual modem.
    pub fn take_modem_out(&mut self, node: Node) -> Vec<ModemEvent> {
        self.modem_mut(node)
            .map(|m| std::mem::take(&mut m.outbox))
            .unwrap_or_default()
    }

    /// Wire bytes the twin modem of `node` sends its host, garbled if it is
    /// told to (spec 11.8).
    pub fn take_modem_wire(&mut self, node: Node) -> Vec<u8> {
        self.modem_mut(node)
            .map(VirtualModem::take_wire)
            .unwrap_or_default()
    }

    fn modem(&self, node: Node) -> Option<&VirtualModem> {
        match node {
            Node::Station(j) => self.stations.get(j)?.modem.as_ref(),
            Node::Rib(k) => self.ribs.get(k)?.modem.as_ref(),
            _ => None,
        }
    }

    fn modem_mut(&mut self, node: Node) -> Option<&mut VirtualModem> {
        match node {
            Node::Station(j) => self.stations.get_mut(j)?.modem.as_mut(),
            Node::Rib(k) => self.ribs.get_mut(k)?.modem.as_mut(),
            _ => None,
        }
    }

    /// Reboots the twin modem of `node`. A frame of its own on air is cut,
    /// and the TX it had queued never go out.
    fn reboot_modem(&mut self, node: Node) {
        let now = self.now;
        if let Some(m) = self.modem_mut(node) {
            m.reboot(now);
            for tx in &mut self.air {
                if tx.src == node && tx.end > now {
                    tx.cut = true;
                }
            }
        }
    }

    /// The watchdog: a deaf or hung modem reboots when its fault runs out.
    fn modem_watchdog(&mut self) {
        let now = self.now;
        let nodes: Vec<Node> = (0..self.stations.len())
            .map(Node::Station)
            .chain((0..self.ribs.len()).map(Node::Rib))
            .collect();
        for node in nodes {
            let due = match self.modem(node).and_then(|m| m.fault) {
                Some(Fault::Deaf { until_ms } | Fault::Hang { until_ms }) => until_ms <= now,
                None => false,
            };
            if due {
                self.reboot_modem(node);
            }
        }
    }

    /// `modem <receiver id> <fault>` (spec 11.8, ADR 0110).
    /// Station links over the station's own terrain from now on (ADR 0135).
    ///
    /// # Errors
    /// A station outside the DEM.
    pub fn use_terrain(&mut self, terrain: crate::terrain::Terrain) -> Result<(), String> {
        self.terrain = Some(Arc::new(terrain));
        for j in 0..self.stations.len() {
            let (ll, h) = (self.stations[j].ll, self.stations[j].cfg.antenna_height_m);
            let placed = self.station_move_for(j, ll, h, false).compute()?;
            self.place_station(placed);
        }
        Ok(())
    }

    fn station_move_for(
        &mut self,
        j: usize,
        ll: LatLon,
        height_m: f64,
        above_water: bool,
    ) -> StationMove {
        let r = &self.sc.radio;
        let mut h_rx = vec![r.tag_in_water_height_m, r.tag_antenna_height_m];
        h_rx.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        self.move_seq = self.move_seq.saturating_add(1);
        StationMove {
            j,
            seq: self.move_seq,
            ll,
            height_m,
            above_water,
            terrain: self.terrain.clone(),
            h_rx,
        }
    }

    /// Parses and checks `station <id> at <lat> <lon> <height_m> [surface|water]`
    /// (spec 11.4). The rasters are computed by [`StationMove::compute`], off the
    /// twin's world thread, and applied by [`World::place_station`].
    ///
    /// # Errors
    /// An unknown station, a malformed command or values out of range.
    pub fn station_move(&mut self, line: &str) -> Result<StationMove, String> {
        let parts: Vec<&str> = line.split_whitespace().collect();
        let id_s = parts.get(1).ok_or("missing station id")?;
        let id = match id_s.strip_prefix("0x").or_else(|| id_s.strip_prefix("0X")) {
            Some(h) => u32::from_str_radix(h, 16),
            None => id_s.parse(),
        }
        .map_err(|e| format!("station id {id_s:?}: {e}"))?;
        let j = self
            .stations
            .iter()
            .position(|s| s.id == id)
            .ok_or_else(|| format!("no station with ID {id:#X}"))?;
        if parts.first() != Some(&"station") || parts.get(2) != Some(&"at") {
            return Err("usage: station <id> at <lat> <lon> <height_m> [surface|water]".into());
        }
        let num = |i: usize, what: &str| -> Result<f64, String> {
            let v: f64 = parts
                .get(i)
                .ok_or(format!("missing {what}"))?
                .parse()
                .map_err(|e: std::num::ParseFloatError| format!("{what}: {e}"))?;
            if v.is_finite() {
                Ok(v)
            } else {
                Err(format!("{what} must be finite"))
            }
        };
        let (lat, lon, h) = (num(3, "lat")?, num(4, "lon")?, num(5, "height")?);
        if !(-90.0..=90.0).contains(&lat)
            || !(-180.0..=180.0).contains(&lon)
            || !(0.0..=500.0).contains(&h)
        {
            return Err(format!("station at {lat}, {lon}, {h} m: out of range"));
        }
        let above_water = match parts.get(6).copied() {
            None | Some("surface") => false,
            Some("water") => true,
            Some(other) => {
                return Err(format!(
                    "height reference must be surface|water, got {other:?}"
                ));
            }
        };
        Ok(self.station_move_for(j, LatLon::new(lat, lon), h, above_water))
    }

    /// Applies a computed move, unless a newer move of the same station was applied first.
    pub fn place_station(&mut self, p: PlacedStation) {
        let pos = self.proj.to_xy(p.ll);
        let Some(s) = self.stations.get_mut(p.j) else {
            return;
        };
        if p.seq < s.placed_seq {
            return;
        }
        s.placed_seq = p.seq;
        (s.ll, s.pos, s.cfg.antenna_height_m) = (p.ll, pos, p.height_m);
        if let Some(r) = p.rasters {
            s.rasters = r;
            s.cfg.model = Some(PathLossModel::Raster);
        }
    }

    fn modem_command(&mut self, parts: &[&str]) -> Result<(), String> {
        let id_s = parts.get(1).ok_or("missing receiver id")?;
        let id = match id_s.strip_prefix("0x").or_else(|| id_s.strip_prefix("0X")) {
            Some(h) => u32::from_str_radix(h, 16),
            None => id_s.parse(),
        }
        .map_err(|e| format!("receiver id {id_s:?}: {e}"))?;
        let node = self
            .receivers()
            .into_iter()
            .find(|r| r.1 == id)
            .map(|r| r.2)
            .ok_or_else(|| format!("no receiver with ID {id:#X}"))?;
        let arg = |what: &str| -> Result<f64, String> {
            let v: f64 = parts
                .get(3)
                .ok_or(format!("missing {what}"))?
                .parse()
                .map_err(|e: std::num::ParseFloatError| e.to_string())?;
            if v.is_finite() && v >= 0.0 {
                Ok(v)
            } else {
                Err(format!("{what} must be a number >= 0, got {v}"))
            }
        };
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "seconds are checked non-negative and finite; as saturates"
        )]
        let until = |secs: f64, now: u64| now.saturating_add((secs * 1000.0) as u64);
        let now = self.now;
        match parts.get(2).copied() {
            Some("reboot") => self.reboot_modem(node),
            Some("deaf") => {
                let until_ms = until(arg("seconds")?, now);
                if let Some(m) = self.modem_mut(node) {
                    m.fault = Some(Fault::Deaf { until_ms });
                }
            }
            Some("hang") => {
                let until_ms = until(arg("seconds")?, now);
                if let Some(m) = self.modem_mut(node) {
                    m.fault = Some(Fault::Hang { until_ms });
                    m.outbox.clear();
                }
            }
            Some("garble") => {
                let p = arg("probability")?;
                if p > 1.0 {
                    return Err(format!("garble probability must be in 0..=1, got {p}"));
                }
                if let Some(m) = self.modem_mut(node) {
                    m.garble = p;
                }
            }
            other => {
                return Err(format!(
                    "modem fault must be reboot|deaf <secs>|hang <secs>|garble <p>, got {other:?}"
                ));
            }
        }
        self.log_event(
            json!({"event": "modem_fault", "t_ms": now, "receiver": id, "fault": parts[2..].join(" ")}),
        );
        Ok(())
    }

    /// All virtual-modem receivers in scenario order: `(kind, id, node)`.
    #[must_use]
    pub fn receivers(&self) -> Vec<(&'static str, u32, Node)> {
        let mut v: Vec<(&'static str, u32, Node)> = self
            .stations
            .iter()
            .enumerate()
            .map(|(j, s)| ("station", s.id, Node::Station(j)))
            .collect();
        v.extend(
            self.ribs
                .iter()
                .enumerate()
                .map(|(k, r)| ("rib", r.id, Node::Rib(k))),
        );
        v
    }

    /// Key for tools that need to decode (twin only prints it).
    #[must_use]
    pub fn key_hex(&self) -> String {
        self.sc.keys.community_key.clone()
    }

    /// True when `id` is the tag ID of a simulated rider or visitor.
    #[must_use]
    pub fn is_tag(&self, id: u32) -> bool {
        self.tag_index.contains_key(&id)
    }

    /// Rider number of a simulated tag ID.
    #[must_use]
    pub fn rider_of(&self, id: u32) -> Option<u32> {
        self.tag_index.get(&id).map(|&i| self.tags[i].rider.number)
    }

    /// Airtime of a SEEN at the scenario modulation, µs.
    #[must_use]
    pub fn seen_airtime_us(&self) -> u32 {
        airtime::airtime_us(&self.modulation, SEEN_FRAME_LEN)
    }

    /// Airtime of a BEACON at the scenario modulation, µs.
    #[must_use]
    pub fn beacon_airtime_us(&self) -> u32 {
        airtime::airtime_us(&self.modulation, POSITION_FRAME_LEN)
    }
}

fn random_water_point(
    r: &mut SimRng,
    water: Option<&Polygon>,
    centroid: (f64, f64),
    near: Option<(f64, f64)>,
    max_d: Option<f64>,
    margin: f64,
) -> (f64, f64) {
    let (min, max) = match water {
        Some(w) => w.ring.iter().fold(
            ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN)),
            |(lo, hi), p| {
                (
                    (lo.0.min(p.0), lo.1.min(p.1)),
                    (hi.0.max(p.0), hi.1.max(p.1)),
                )
            },
        ),
        None => (
            (centroid.0 - 2000.0, centroid.1 - 2000.0),
            (centroid.0 + 2000.0, centroid.1 + 2000.0),
        ),
    };
    for _ in 0..10_000 {
        let p = (rng::range(r, [min.0, max.0]), rng::range(r, [min.1, max.1]));
        let ok_water = water.is_none_or(|w| w.contains(p) && w.edge_distance(p) > margin);
        let ok_dist = match (near, max_d) {
            (Some(s), Some(m)) => dist(p, s) <= m,
            _ => true,
        };
        if ok_water && ok_dist {
            return p;
        }
    }
    centroid
}

/// `TagApp::handle`'s result in a simulated tag. Sequence exhaustion is a state the tag
/// reports (6.5). Any other error is a bug the firmware would only log, so a twin or
/// regression run stops on it instead of hiding it (ADR 0075 #12).
///
/// # Panics
///
/// On any error other than [`CoreError::SeqExhausted`].
pub fn check_handled(result: Result<(), CoreError>) {
    match result {
        Ok(()) | Err(CoreError::SeqExhausted) => {}
        Err(e) => panic!("TagApp::handle failed: {e:?}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_twin_rib_s_autopilot_and_host_share_one_radio() {
        let sc = Scenario::from_toml(
            r#"
name = "one-radio"
seed = 1
duration_s = 600
[spot]
origin = { lat = 46.15, lon = 9.35 }
water_polygon = "scenarios/upper-como/water.geojson"
[[station]]
id = 0xF00001
pos = { lat = 46.148633, lon = 9.330871 }
[riders]
count = 1
[[rib]]
id = 0xF10001
start = { lat = 46.149, lon = 9.335 }
"#,
        )
        .unwrap();
        let mut w = World::new(sc, 1, Mode::Twin).unwrap();
        let t = w.now + 1_000;
        assert!(w.accept_internal_tx(t, Node::Rib(0), SEEN_FRAME_LEN));
        let charged = w.ribs[0].modem.as_ref().unwrap().ledger.used_us(t * 1000);
        assert!(
            charged > 0,
            "the autopilot's SEEN is charged to the radio's ledger"
        );

        // The host asks for the same slot.
        let frame = [0u8; SEEN_FRAME_LEN];
        let msg = HostMsg::Tx {
            tx_at_us: t * 1000,
            frame: &frame,
        };
        w.host_message(Node::Rib(0), msg, w.now * 1000);
        let modem = w.ribs[0].modem.as_ref().unwrap();
        assert!(
            modem
                .outbox
                .iter()
                .any(|e| matches!(e, ModemEvent::TxRejected(RejectReason::Busy))),
            "one radio cannot transmit twice at once"
        );
        assert!(!w.accept_internal_tx(t, Node::Rib(0), SEEN_FRAME_LEN));
    }

    #[test]
    fn interference_needs_the_same_frequency_bandwidth_and_spreading_factor() {
        let base = RadioConfig::default();
        let other_sync = RadioConfig {
            sync_word: base.sync_word ^ 0xFF,
            ..base
        };
        assert!(
            interferes(&other_sync, &base),
            "a foreign sync word still jams"
        );
        assert!(!same_channel(&other_sync, &base), "but is not received");
        let other_sf = RadioConfig {
            sf: base.sf + 1,
            ..base
        };
        assert!(!interferes(&other_sf, &base));
        let other_freq = RadioConfig {
            freq_hz: base.freq_hz + 200_000,
            ..base
        };
        assert!(!interferes(&other_freq, &base));
    }

    // ------------------------------------------------------------ modem faults (spec 11.8)

    fn fault_world() -> World {
        let sc = Scenario::from_toml(
            r#"
name = "modem-faults"
seed = 1
duration_s = 600
[spot]
origin = { lat = 46.15, lon = 9.35 }
water_polygon = "scenarios/upper-como/water.geojson"
[[station]]
id = 0xF00001
pos = { lat = 46.148633, lon = 9.330871 }
[riders]
count = 5
start_on_water = true
max_distance_m = 1000
"#,
        )
        .unwrap();
        World::new(sc, 1, Mode::Twin).unwrap()
    }

    const STATION: Node = Node::Station(0);

    /// Coverage assets (spec 12.2) for a flat 200 m lake at 6 arcsec, 46.10–46.20 N,
    /// 9.28–9.40 E, cut by a 400 m ridge along 9.34 E.
    fn ridge_assets(dir: &std::path::Path) {
        let px = 6.0 / 3600.0;
        let (rows, cols) = (60_usize, 72_usize);
        let mut dem = Vec::new();
        for _ in 0..rows {
            for c in 0..cols {
                let lon = 9.28 + (c as f64 + 0.5) * px;
                let h: f32 = if (lon - 9.34).abs() < px {
                    400.0
                } else {
                    200.0
                };
                dem.extend_from_slice(&h.to_le_bytes());
            }
        }
        std::fs::write(dir.join("dem.f32"), dem).unwrap();
        std::fs::write(dir.join("water.u8"), vec![1_u8; rows * cols]).unwrap();
        let meta = serde_json::json!({
            "format": 1, "rows": rows, "cols": cols, "transform": [px, 9.28, -px, 46.20],
            "water_level_m": 200.0, "h_rx_m": 0.3, "freq_hz": 869_525_000.0, "k_factor": 4.0 / 3.0,
            "profile_step_m": 30.0, "max_range_m": 25_000.0, "rx_ground": "dem", "vertical": true,
            "water_medium": [80.0, 0.01], "land_medium": [22.0, 0.003],
            "covered_max_loss_db": 130.0, "marginal_max_loss_db": 145.0
        });
        std::fs::write(dir.join("coverage.json"), meta.to_string()).unwrap();
    }

    #[test]
    fn a_moved_station_hears_over_its_new_terrain() {
        let dir = tempfile::tempdir().unwrap();
        ridge_assets(dir.path());
        let mut w = fault_world();
        w.use_terrain(crate::terrain::Terrain::load(dir.path()).unwrap())
            .unwrap();
        assert_eq!(w.stations[0].cfg.model, Some(PathLossModel::Raster));
        assert_eq!(w.stations[0].rasters.len(), 2); // in the water and riding
        let behind_ridge = LatLon::new(46.149, 9.37);
        let before = w.stations[0].rasters[0].1.sample(behind_ridge);
        w.command("station 0xF00001 at 46.149 9.38 12").unwrap();
        let after = w.stations[0].rasters[0].1.sample(behind_ridge);
        assert!(
            before > after + 20.0,
            "behind the ridge {before} dB, beside it {after} dB"
        );
        assert_eq!(w.stations[0].ll, LatLon::new(46.149, 9.38));
        assert_eq!(w.stations[0].pos, w.proj.to_xy(LatLon::new(46.149, 9.38)));
        // Off the DEM: refused, and the station stays where it was.
        assert!(w.command("station 0xF00001 at 46.5 9.38 12").is_err());
        assert_eq!(w.stations[0].ll, LatLon::new(46.149, 9.38));
    }

    #[test]
    fn an_older_move_finishing_late_is_dropped() {
        let mut w = fault_world();
        let old = w.station_move("station 0xF00001 at 46.16 9.36 20").unwrap();
        let new = w.station_move("station 0xF00001 at 46.17 9.37 8").unwrap();
        w.place_station(new.compute().unwrap());
        w.place_station(old.compute().unwrap());
        assert_eq!(w.stations[0].ll, LatLon::new(46.17, 9.37));
    }

    #[test]
    fn station_command_moves_and_rejects_bad_input() {
        let mut w = fault_world();
        w.command("station 0xF00001 at 46.16 9.36 20 water")
            .unwrap();
        assert_eq!(w.stations[0].ll, LatLon::new(46.16, 9.36));
        assert!((w.stations[0].cfg.antenna_height_m - 20.0).abs() < 1e-9);
        for bad in [
            "station",
            "station 0xF00002 at 46.16 9.36 20",
            "station 0xF00001 near 46.16 9.36 20",
            "station 0xF00001 at 95 9.36 20",
            "station 0xF00001 at 46.16 9.36 -1",
            "station 0xF00001 at 46.16 9.36 NaN",
            "station 0xF00001 at 46.16 9.36 20 roof",
        ] {
            assert!(w.command(bad).is_err(), "{bad}");
        }
    }

    fn rx_count(evs: &[ModemEvent]) -> usize {
        evs.iter()
            .filter(|e| matches!(e, ModemEvent::Rx { .. }))
            .count()
    }

    fn ping(w: &mut World) -> Option<u64> {
        let now_us = w.now * 1000;
        w.host_message(STATION, HostMsg::Ping { token: 7 }, now_us);
        w.take_modem_out(STATION).iter().find_map(|e| match e {
            ModemEvent::Pong { modem_now_us, .. } => Some(*modem_now_us),
            _ => None,
        })
    }

    #[test]
    fn a_rebooted_modem_says_hello_restarts_its_clock_and_drops_its_queue() {
        let mut w = fault_world();
        w.advance_to(60_000);
        let custom = RadioConfig {
            tx_power_dbm: 3,
            ..RadioConfig::station_v0()
        };
        w.host_message(STATION, HostMsg::Config(custom), w.now * 1000);
        let frame = [0u8; SEEN_FRAME_LEN];
        let at_us = (w.now + 2_000) * 1000;
        w.host_message(
            STATION,
            HostMsg::Tx {
                tx_at_us: at_us,
                frame: &frame,
            },
            w.now * 1000,
        );
        w.take_modem_out(STATION);

        w.command("modem 0xF00001 reboot").unwrap();
        let out = w.take_modem_out(STATION);
        assert_eq!(out.first(), Some(&ModemEvent::Hello));
        let m = w.stations[0].modem.as_ref().unwrap();
        assert_eq!(m.config, RadioConfig::station_v0(), "boot settings");
        assert_eq!(m.ledger.used_us(w.now * 1000), 0, "duty ledger cleared");

        w.advance_to(w.now + 5_000);
        assert!(
            !w.take_modem_out(STATION)
                .iter()
                .any(|e| matches!(e, ModemEvent::TxDone { .. })),
            "the queued TX never went out"
        );
        assert_eq!(ping(&mut w), Some(5_000_000), "the clock restarted at 0");
    }

    #[test]
    fn a_reboot_cuts_the_frame_on_air() {
        let mut w = fault_world();
        w.advance_to(10_000);
        let frame = [0u8; SEEN_FRAME_LEN];
        w.host_message(
            STATION,
            HostMsg::Tx {
                tx_at_us: 0,
                frame: &frame,
            },
            w.now * 1000,
        );
        w.advance_to(w.now + 1);
        assert!(w.air.iter().any(|t| t.src == STATION), "on air");
        w.command("modem 0xF00001 reboot").unwrap();
        assert!(w.air.iter().filter(|t| t.src == STATION).all(|t| t.cut));
        w.advance_to(w.now + 2_000);
        assert!(
            !w.take_modem_out(STATION)
                .iter()
                .any(|e| matches!(e, ModemEvent::TxDone { .. }))
        );
    }

    #[test]
    fn a_deaf_modem_answers_ping_hears_nothing_and_reboots_when_the_fault_ends() {
        let mut w = fault_world();
        w.advance_to(120_000);
        assert!(
            rx_count(&w.take_modem_out(STATION)) > 0,
            "the station hears riders"
        );

        w.command("modem 0xF00001 deaf 60").unwrap();
        assert!(ping(&mut w).is_some(), "the USB task still answers");
        let frame = [0u8; SEEN_FRAME_LEN];
        w.host_message(
            STATION,
            HostMsg::Tx {
                tx_at_us: 0,
                frame: &frame,
            },
            w.now * 1000,
        );
        w.advance_to(w.now + 59_000);
        let out = w.take_modem_out(STATION);
        assert_eq!(rx_count(&out), 0, "deaf");
        assert_eq!(out, [], "the TX is swallowed without a reply");
        assert!(!w.air.iter().any(|t| t.src == STATION), "nothing sent");

        w.advance_to(w.now + 2_000);
        assert_eq!(w.take_modem_out(STATION).first(), Some(&ModemEvent::Hello));
        w.advance_to(w.now + 60_000);
        assert!(rx_count(&w.take_modem_out(STATION)) > 0, "hears again");
    }

    #[test]
    fn a_hung_modem_sends_nothing_until_the_watchdog_reboots_it() {
        let mut w = fault_world();
        w.advance_to(60_000);
        w.take_modem_wire(STATION);
        w.command("modem 0xF00001 hang 30").unwrap();
        assert_eq!(ping(&mut w), None, "no PONG");
        w.advance_to(w.now + 29_000);
        assert_eq!(w.take_modem_wire(STATION), Vec::<u8>::new());
        w.advance_to(w.now + 2_000);
        assert_eq!(w.take_modem_out(STATION).first(), Some(&ModemEvent::Hello));
    }

    #[test]
    fn garble_flips_bits_in_what_the_host_receives_and_zero_stops_it() {
        let mut w = fault_world();
        let clean = ModemEvent::Hello.encode();
        assert_eq!(w.take_modem_wire(STATION), clean, "boot HELLO, clean");

        w.command("modem 0xF00001 garble 1").unwrap();
        w.stations[0]
            .modem
            .as_mut()
            .unwrap()
            .outbox
            .push(ModemEvent::Hello);
        let wire = w.take_modem_wire(STATION);
        assert_eq!(wire.len(), clean.len());
        for (a, b) in wire.iter().zip(&clean) {
            assert_eq!((a ^ b).count_ones(), 1, "one bit flipped per byte");
        }

        w.command("modem 0xF00001 garble 0").unwrap();
        w.stations[0]
            .modem
            .as_mut()
            .unwrap()
            .outbox
            .push(ModemEvent::Hello);
        assert_eq!(w.take_modem_wire(STATION), clean);
    }

    #[test]
    fn a_babbling_tag_adds_its_last_frame_at_a_tenth_of_the_airtime() {
        let toml = r#"
name = "babble"
seed = 7
duration_s = 600
[spot]
origin = { lat = 46.15, lon = 9.35 }
water_polygon = "scenarios/upper-como/water.geojson"
[[station]]
id = 0xF00001
pos = { lat = 46.148633, lon = 9.330871 }
[riders]
count = 1
start_on_water = true
"#;
        let txs = |babble: bool| {
            let mut w = World::new(Scenario::from_toml(toml).unwrap(), 1, Mode::Batch).unwrap();
            if babble {
                w.command("babble 1").unwrap();
            }
            w.advance_to(120_000);
            (w.next_tx_id, w.tags[0].last_tx.as_ref().map(|t| t.1))
        };
        let (clean, _) = txs(false);
        let (with_copies, last_airtime_us) = txs(true);
        let extra = with_copies - clean;
        let airtime_ms = u64::from(last_airtime_us.unwrap()).div_ceil(1000);
        // One copy per ten airtimes, from the tag's first frame, which leaves
        // within a minute.
        assert!(extra >= 60_000 / (airtime_ms * 10), "{extra} copies");
        assert!(
            extra <= 120_000 / (airtime_ms * 10) + 1,
            "{extra} copies: at most 10% of the time"
        );
        assert!(
            World::new(Scenario::from_toml(toml).unwrap(), 1, Mode::Batch)
                .unwrap()
                .command("babble")
                .is_err()
        );
    }

    const ONE_RIDER: &str = r#"
name = "one-rider"
seed = 7
duration_s = 3600
[spot]
origin = { lat = 46.15, lon = 9.35 }
water_polygon = "scenarios/upper-como/water.geojson"
[[station]]
id = 0xF00001
pos = { lat = 46.148633, lon = 9.330871 }
[riders]
count = 1
start_on_water = true
max_distance_m = 1000
"#;

    fn one_rider() -> World {
        World::new(Scenario::from_toml(ONE_RIDER).unwrap(), 1, Mode::Batch).unwrap()
    }

    #[test]
    fn a_reset_in_sos_resumes_sos_on_a_seq_the_station_accepts() {
        let mut w = one_rider();
        w.advance_to(60_000);
        w.command("sos 1").unwrap();
        w.advance_to(90_000);
        let sent = w.tags[0].app.stats().tx_frames;
        assert!(sent > 0);
        w.command("reset 1").unwrap();
        assert_eq!(w.tags[0].app.state(), State::Sos, "resumed at once");
        w.advance_to(120_000);
        assert!(
            w.tags[0].app.stats().tx_frames > 0,
            "transmits after the boot"
        );
        let station = w.stations[0].model.as_ref().unwrap();
        assert_eq!(station.replayed, 0, "the seq moved past every frame sent");
        assert!(w.tags[0].station_heard_ms.unwrap() > 90_000);
    }

    #[test]
    fn a_reset_after_a_failed_flash_rewinds_the_seq_and_forgets_the_sos() {
        let mut w = one_rider();
        w.advance_to(60_000);
        w.command("flash_fail 1").unwrap();
        // SOS frames at 5 s use up more than one reservation step of 64.
        w.command("sos 1").unwrap();
        w.advance_to(60_000 + 64 * 5_000 + 60_000);
        let before = w.tags[0].app.seq();
        w.command("reset 1").unwrap();
        // The SOS was never retained: the tag boots out of it, on the last
        // reservation that reached the flash (ADR 0039 #4).
        assert_ne!(w.tags[0].app.state(), State::Sos);
        assert!(w.tags[0].app.seq() < before);
        w.advance_to(60_000 + 64 * 5_000 + 600_000);
        let station = w.stations[0].model.as_ref().unwrap();
        assert!(station.replayed > 0, "frames under the old seq are dropped");
    }

    #[test]
    fn a_dead_gnss_reads_as_stillness_and_survives_a_reset() {
        let stop_timer = |w: &World| w.metrics.prealert_causes.get("StopTimer").copied();
        let run = |fault: bool| {
            let mut w = one_rider();
            w.advance_to(60_000);
            if fault {
                w.command("gnss_dead 1").unwrap();
                w.command("reset 1").unwrap();
            }
            // Speed holds for fix_timeout (30 s), STOPPED after 20 s more,
            // then the 300 s stopped timer (7.4, ADR 0008).
            w.advance_to(60_000 + 30_000 + 20_000 + 300_000 + 10_000);
            w
        };
        let w = run(true);
        assert_eq!(stop_timer(&w), Some(1), "the stopped timer fired");
        let pos = w.tags[0].app.position(Instant::from_millis(w.now));
        assert!(
            !pos.flags.has(beacon_core::frame::Flags::FIX_VALID),
            "no fix after the reset"
        );
        // The last fix lived in RAM: only the station still has it (ADR 0026).
        assert!(!pos.has_position(), "the reset forgot the last position");
        assert_eq!(stop_timer(&run(false)), None, "the rider rode on");
    }

    #[test]
    fn modem_commands_reject_bad_input() {
        let mut w = fault_world();
        for bad in [
            "modem",
            "modem 0xF00002 reboot",
            "modem 0xF00001",
            "modem 0xF00001 melt",
            "modem 0xF00001 deaf",
            "modem 0xF00001 hang -1",
            "modem 0xF00001 garble 1.5",
            "modem 0xF00001 garble NaN",
        ] {
            assert!(w.command(bad).is_err(), "{bad}");
        }
        assert!(w.command("modem 15728641 reboot").is_ok(), "decimal ID");
    }
}

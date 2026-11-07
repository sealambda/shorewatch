//! Real-time digital twin (spec 11.4, ADR 0006).
//!
//! One pseudo-terminal per station and RIB speaks the spec 8 modem protocol;
//! the modem clock is simulation time, running `speed` times faster than the
//! wall clock. A control interface on stdin and local HTTP injects events and
//! exposes the world state and the RIB helm.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration as StdDuration, Instant as StdInstant};

use beacon_core::geo::LatLon;
use serde_json::{Value, json};

use crate::pty::{HostOwned, ModemOwned, Pty, open_serial, spawn_host_reader, spawn_modem_reader};
use crate::scenario::Scenario;
use crate::world::{Mode, Node, World};

#[derive(Clone, Debug)]
pub struct TwinOpts {
    pub speed: f64,
    /// Control address, e.g. "127.0.0.1:0" (0 = any free port).
    pub control: String,
    pub seed: Option<u64>,
    pub tx_late_tolerance_ms: u64,
    /// HIL bridge (spec 11.5): serial path of a real modem.
    pub hil_modem: Option<PathBuf>,
    /// The station's coverage assets: station links over terrain (ADR 0135).
    pub terrain: Option<PathBuf>,
}

impl Default for TwinOpts {
    fn default() -> Self {
        Self {
            speed: 1.0,
            control: "127.0.0.1:0".into(),
            seed: None,
            tx_late_tolerance_ms: 0,
            hil_modem: None,
            terrain: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReceiverInfo {
    pub kind: &'static str,
    pub id: u32,
    pub pty: PathBuf,
    /// A station's `no_position_slot` from the scenario (14.10).
    pub no_position_slot: Option<beacon_core::areas::Slot>,
}

/// Control requests answered by the twin loop.
#[derive(Clone, Debug)]
pub enum ControlReq {
    Cmd(String),
    State,
    RibGet(u32),
    RibSteer(u32, Value),
}

enum Input {
    Host(usize, HostOwned),
    Control(ControlReq, Sender<(u16, Value)>),
    /// A message from the real modem (HIL).
    Hil(ModemOwned),
    /// A station move whose rasters a worker computed (ADR 0135).
    Placed(
        Result<crate::world::PlacedStation, String>,
        Sender<(u16, Value)>,
    ),
}

/// The real modem joined to the twin (spec 11.5).
struct Hil {
    port: std::fs::File,
    /// real modem clock − twin clock (µs), per real tag, from its last RX.
    offset_us: std::collections::BTreeMap<u32, i64>,
    keys: beacon_core::crypto::Keys,
}

/// A running twin. Dropping it does not stop it; call [`TwinHandle::stop`].
pub struct TwinHandle {
    pub receivers: Vec<ReceiverInfo>,
    pub control_url: String,
    pub key: String,
    pub speed: f64,
    /// The scenario's `[spot] areas` file, resolved: the stations load the
    /// same spot, so their areas match the batch stations' (14.10).
    pub spot: Option<PathBuf>,
    input: Sender<Input>,
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
    /// Log events (state changes, SEENs, injections) as JSON.
    pub log: Receiver<Value>,
}

impl TwinHandle {
    /// Sends a control request and waits for the answer.
    #[must_use]
    pub fn request(&self, req: ControlReq) -> (u16, Value) {
        let (tx, rx) = mpsc::channel();
        if self.input.send(Input::Control(req, tx)).is_err() {
            return (503, json!({"ok": false, "error": "twin stopped"}));
        }
        rx.recv_timeout(StdDuration::from_secs(10))
            .unwrap_or((504, json!({"ok": false, "error": "timeout"})))
    }

    /// Sends one control command (ADR 0006 grammar) to the running twin.
    ///
    /// # Errors
    ///
    /// Fails when the world rejects the command or the twin has stopped.
    pub fn command(&self, line: &str) -> Result<(), String> {
        match self.request(ControlReq::Cmd(line.into())) {
            (200, _) => Ok(()),
            (_, v) => Err(v
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("error")
                .to_string()),
        }
    }

    #[must_use]
    pub fn state(&self) -> Value {
        self.request(ControlReq::State).1
    }

    pub fn stop(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }

    /// Discovery lines exactly as `sim twin` prints them (ADR 0006).
    #[must_use]
    pub fn discovery_lines(&self) -> Vec<String> {
        discovery(
            &self.receivers,
            &self.control_url,
            self.speed,
            &self.key,
            self.spot.as_ref(),
        )
        .iter()
        .map(Value::to_string)
        .collect()
    }
}

/// The discovery objects: one `receiver` each, then `ready` (ADR 0006).
/// `GET /discovery` serves them too, so more station hosts can attach.
fn discovery(
    receivers: &[ReceiverInfo],
    control: &str,
    speed: f64,
    key: &str,
    spot: Option<&PathBuf>,
) -> Vec<Value> {
    let mut v: Vec<Value> = receivers
        .iter()
        .map(|r| {
            let mut o = json!({"event": "receiver", "kind": r.kind, "id": r.id, "pty": r.pty});
            if let (Some(slot), Some(m)) = (r.no_position_slot, o.as_object_mut()) {
                m.insert("no_position_slot".into(), json!(slot));
            }
            o
        })
        .collect();
    let mut ready = json!({"event": "ready", "control": control, "speed": speed, "key": key});
    if let (Some(p), Some(m)) = (spot, ready.as_object_mut()) {
        m.insert("spot".into(), json!(p));
    }
    v.push(ready);
    v
}

/// Twin clock: simulation µs from the wall clock, with pause support.
struct Clock {
    speed: f64,
    base_wall: StdInstant,
    base_sim_us: f64,
    paused: bool,
}

impl Clock {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "simulated time in µs is non-negative and far below 2^64"
    )]
    fn now_us(&self) -> u64 {
        if self.paused {
            return self.base_sim_us as u64;
        }
        (self.base_sim_us + self.base_wall.elapsed().as_secs_f64() * 1e6 * self.speed) as u64
    }
    fn pause(&mut self) {
        self.base_sim_us = self.now_us() as f64;
        self.paused = true;
    }
    fn resume(&mut self) {
        if self.paused {
            self.base_wall = StdInstant::now();
            self.paused = false;
        }
    }
}

/// Starts the twin in background threads.
///
/// # Errors
///
/// Fails when HIL runs at another speed than 1, or the world, a pty, the HIL modem or the
/// control server cannot be set up.
#[expect(
    clippy::similar_names,
    clippy::too_many_lines,
    reason = "wires every twin thread in one place; seed and speed are distinct options"
)]
pub fn start(sc: Scenario, opts: &TwinOpts) -> Result<TwinHandle, String> {
    if opts.hil_modem.is_some() && (opts.speed - 1.0).abs() > 1e-9 {
        return Err("the HIL bridge runs in real time: use --speed 1".into());
    }
    let seed = opts.seed.unwrap_or(sc.seed);
    let spot = sc.spot.areas.as_ref().map(|p| sc.resolve(p));
    let slots: Vec<(u32, beacon_core::areas::Slot)> = sc
        .stations
        .iter()
        .map(|s| (s.id, s.no_position_slot))
        .collect();
    let keys = beacon_core::crypto::Keys::derive(&sc.community_key()?);
    let mut world = World::new(sc, seed, Mode::Twin)?;
    if let Some(dir) = &opts.terrain {
        world.use_terrain(crate::terrain::Terrain::load(dir)?)?;
    }
    world.tx_late_tolerance_ms = opts.tx_late_tolerance_ms;
    let key = world.key_hex();
    let stop = Arc::new(AtomicBool::new(false));
    let (in_tx, in_rx) = mpsc::channel::<Input>();
    let (log_tx, log_rx) = mpsc::channel::<Value>();
    let mut threads = Vec::new();

    // One pty per receiver, each with a reader thread.
    let receivers = world.receivers();
    let mut ptys = Vec::new();
    let mut infos = Vec::new();
    let (host_tx, host_rx) = mpsc::channel::<(usize, HostOwned)>();
    for (idx, (kind, id, _)) in receivers.iter().enumerate() {
        let pty = Pty::open()?;
        infos.push(ReceiverInfo {
            kind,
            id: *id,
            pty: pty.path.clone(),
            no_position_slot: slots
                .iter()
                .find(|s| *kind == "station" && s.0 == *id)
                .map(|s| s.1),
        });
        threads.push(spawn_host_reader(
            pty.reader()?,
            idx,
            host_tx.clone(),
            stop.clone(),
        ));
        ptys.push(pty);
    }
    drop(host_tx);
    // Forward host messages into the main input channel.
    {
        let in_tx = in_tx.clone();
        let stop = stop.clone();
        threads.push(std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                match host_rx.recv_timeout(StdDuration::from_millis(100)) {
                    Ok((i, m)) => {
                        if in_tx.send(Input::Host(i, m)).is_err() {
                            return;
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        }));
    }

    // HIL: the real modem, configured like a station radio.
    let mut hil = None;
    if let Some(path) = &opts.hil_modem {
        let port = open_serial(path)?;
        let reader = port.try_clone().map_err(|e| e.to_string())?;
        let (mtx, mrx) = mpsc::channel::<ModemOwned>();
        threads.push(spawn_modem_reader(reader, mtx, stop.clone()));
        let in_tx = in_tx.clone();
        let stop = stop.clone();
        threads.push(std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                match mrx.recv_timeout(StdDuration::from_millis(100)) {
                    Ok(m) => {
                        if in_tx.send(Input::Hil(m)).is_err() {
                            return;
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        }));
        let mut h = Hil {
            port,
            offset_us: std::collections::BTreeMap::new(),
            keys,
        };
        hil_send(
            &mut h,
            &HostOwned::Config(beacon_core::params::RadioConfig::station_v0()),
        );
        hil_send(&mut h, &HostOwned::Ping { token: 1 });
        hil = Some(h);
    }

    // HTTP control.
    let server = tiny_http::Server::http(&opts.control)
        .map_err(|e| format!("control {}: {e}", opts.control))?;
    let control_url = match server.server_addr().to_ip() {
        Some(a) => format!("http://{a}"),
        None => return Err("control server has no IP address".into()),
    };
    {
        let in_tx = in_tx.clone();
        let stop = stop.clone();
        let found = discovery(
            &infos,
            &control_url,
            opts.speed.max(0.001),
            &key,
            spot.as_ref(),
        );
        threads.push(std::thread::spawn(move || {
            http_loop(&server, &in_tx, &stop, &found);
        }));
    }

    // Main loop.
    let nodes: Vec<Node> = receivers.iter().map(|r| r.2).collect();
    let speed = opts.speed.max(0.001);
    {
        let stop = stop.clone();
        let back = in_tx.clone();
        threads.push(std::thread::spawn(move || {
            let mut clock = Clock {
                speed,
                base_wall: StdInstant::now(),
                base_sim_us: 0.0,
                paused: false,
            };
            main_loop(
                &mut world,
                &mut ptys,
                &nodes,
                &mut clock,
                &in_rx,
                &back,
                &log_tx,
                &stop,
                hil.as_mut(),
            );
        }));
    }
    Ok(TwinHandle {
        receivers: infos,
        control_url,
        key,
        speed,
        spot,
        input: in_tx,
        stop,
        threads,
        log: log_rx,
    })
}

fn flush(world: &mut World, ptys: &mut [Pty], nodes: &[Node], log: &Sender<Value>) {
    for (i, node) in nodes.iter().enumerate() {
        let wire = world.take_modem_wire(*node);
        if !wire.is_empty() {
            ptys[i].write_lossy(&wire);
        }
    }
    for v in world.log.drain(..) {
        let _ = log.send(v);
    }
}

fn hil_send(h: &mut Hil, m: &HostOwned) {
    use std::io::Write as _;
    let _ = h.port.write_all(&m.encode());
}

/// Forwards SEENs for real tags to the real modem, mapping the twin clock
/// onto the real modem clock with the offset of that tag's last frame.
#[expect(
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "twin ms and modem µs clocks are far below 2^63, and max(1) keeps the time positive"
)]
fn hil_flush(world: &mut World, h: &mut Hil, log: &Sender<Value>) {
    for (t_ms, bytes) in std::mem::take(&mut world.hil_out) {
        let target = beacon_core::frame::decode(&h.keys, &bytes)
            .ok()
            .and_then(|f| f.seen_body().map(|s| s.target_id));
        let Some(off) = target.and_then(|t| h.offset_us.get(&t)) else {
            continue;
        };
        let at = (t_ms as i64 * 1000 + off).max(1) as u64;
        hil_send(
            h,
            &HostOwned::Tx {
                tx_at_us: at,
                frame: bytes,
            },
        );
        let _ = log.send(json!({"event": "hil_tx", "target": target, "tx_at_us": at}));
    }
}

#[allow(clippy::too_many_arguments)]
#[expect(
    clippy::cast_possible_wrap,
    reason = "modem and twin clocks in µs are far below 2^63"
)]
fn main_loop(
    world: &mut World,
    ptys: &mut [Pty],
    nodes: &[Node],
    clock: &mut Clock,
    input: &Receiver<Input>,
    back: &Sender<Input>,
    log: &Sender<Value>,
    stop: &AtomicBool,
    mut hil: Option<&mut Hil>,
) {
    while !stop.load(Ordering::Relaxed) {
        let first = match input.recv_timeout(StdDuration::from_millis(1)) {
            Ok(i) => Some(i),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let mut pending: Vec<Input> = first.into_iter().collect();
        pending.extend(input.try_iter());
        for inp in pending {
            let now_us = clock.now_us();
            world.advance_to(now_us / 1000);
            match inp {
                Input::Host(i, msg) => {
                    world.host_message(nodes[i], msg.as_msg(), now_us);
                }
                // A station move computes its rasters on a worker, never on the
                // world thread: modems keep answering meanwhile (ADR 0135).
                Input::Control(ControlReq::Cmd(line), reply)
                    if line.trim_start().starts_with("station ") =>
                {
                    match world.station_move(&line) {
                        Ok(mv) => {
                            let back = back.clone();
                            std::thread::spawn(move || {
                                let _ = back.send(Input::Placed(mv.compute(), reply));
                            });
                        }
                        Err(e) => {
                            let _ = reply.send((400, json!({"ok": false, "error": e})));
                        }
                    }
                }
                Input::Placed(placed, reply) => {
                    let r = match placed {
                        Ok(p) => {
                            world.place_station(p);
                            (200, json!({"ok": true}))
                        }
                        Err(e) => (400, json!({"ok": false, "error": e})),
                    };
                    let _ = reply.send(r);
                }
                Input::Control(req, reply) => {
                    let r = control(world, clock, req);
                    let _ = reply.send(r);
                }
                Input::Hil(m) => {
                    if let Some(h) = hil.as_deref_mut() {
                        match m {
                            ModemOwned::Rx {
                                rx_done_us,
                                rssi_dbm_x10,
                                snr_db_x10,
                                frame,
                            } => match world.inject_real_frame(&frame, rssi_dbm_x10, snr_db_x10) {
                                // The twin replays the frame one airtime
                                // later; offset from its twin rx_done.
                                Ok((id, twin_rx_done_ms)) => {
                                    let twin_us = twin_rx_done_ms as i64 * 1000;
                                    h.offset_us.insert(id, rx_done_us as i64 - twin_us);
                                }
                                Err(e) => {
                                    let _ = log.send(json!({"event": "hil_drop", "error": e}));
                                }
                            },
                            ModemOwned::Hello { .. } => {
                                hil_send(
                                    h,
                                    &HostOwned::Config(
                                        beacon_core::params::RadioConfig::station_v0(),
                                    ),
                                );
                            }
                            ModemOwned::TxDone { tx_end_us, .. } => {
                                let _ = log
                                    .send(json!({"event": "hil_tx_done", "tx_end_us": tx_end_us}));
                            }
                            ModemOwned::TxRejected(r) => {
                                let _ = log
                                    .send(json!({"event": "hil_tx_rejected", "reason": r as u8}));
                            }
                            _ => {}
                        }
                    }
                }
            }
            if let Some(h) = hil.as_deref_mut() {
                hil_flush(world, h, log);
            }
            flush(world, ptys, nodes, log);
        }
        world.advance_to(clock.now_us() / 1000);
        if let Some(h) = hil.as_deref_mut() {
            hil_flush(world, h, log);
        }
        flush(world, ptys, nodes, log);
    }
}

fn control(world: &mut World, clock: &mut Clock, req: ControlReq) -> (u16, Value) {
    let ok = json!({"ok": true});
    let bad = |e: String| (400, json!({"ok": false, "error": e}));
    match req {
        ControlReq::Cmd(line) => match line.trim() {
            "pause" => {
                clock.pause();
                (200, ok)
            }
            "resume" => {
                clock.resume();
                (200, ok)
            }
            l => match world.command(l) {
                Ok(()) => (200, ok),
                Err(e) => bad(e),
            },
        },
        ControlReq::State => {
            let mut s = world.state_json();
            if let Some(o) = s.as_object_mut() {
                o.insert("paused".into(), json!(clock.paused));
            }
            (200, s)
        }
        ControlReq::RibGet(id) => match world.rib_gnss(id) {
            Some(v) => (200, v),
            None => (404, json!({"ok": false, "error": "unknown rib"})),
        },
        ControlReq::RibSteer(id, body) => {
            let target = if body.get("stop").and_then(Value::as_bool) == Some(true) {
                None
            } else {
                let lat = body.get("lat").and_then(Value::as_f64);
                let lon = body.get("lon").and_then(Value::as_f64);
                let speed = body.get("speed_mps").and_then(Value::as_f64).unwrap_or(8.0);
                match (lat, lon) {
                    (Some(lat), Some(lon)) => Some((LatLon::new(lat, lon), speed)),
                    _ => return bad("steer needs lat and lon, or stop: true".into()),
                }
            };
            match world.rib_steer(id, target) {
                Ok(()) => (200, ok),
                Err(e) => (404, json!({"ok": false, "error": e})),
            }
        }
    }
}

fn http_loop(
    server: &tiny_http::Server,
    input: &Sender<Input>,
    stop: &AtomicBool,
    discovery: &[Value],
) {
    while !stop.load(Ordering::Relaxed) {
        let mut req = match server.recv_timeout(StdDuration::from_millis(200)) {
            Ok(Some(r)) => r,
            Ok(None) => continue,
            Err(_) => return,
        };
        let mut body = String::new();
        let _ = std::io::Read::read_to_string(req.as_reader(), &mut body);
        let url = req.url().split('?').next().unwrap_or("").to_string();
        let parts: Vec<&str> = url.trim_matches('/').split('/').collect();
        let method = req.method().clone();
        let creq = match (method, parts.as_slice()) {
            (tiny_http::Method::Post, ["cmd"]) => Some(ControlReq::Cmd(body.trim().to_string())),
            (tiny_http::Method::Get, ["state"]) => Some(ControlReq::State),
            (tiny_http::Method::Get, ["rib", id]) => parse_id(id).map(ControlReq::RibGet),
            (tiny_http::Method::Post, ["rib", id, "steer"]) => parse_id(id).map(|i| {
                ControlReq::RibSteer(i, serde_json::from_str(&body).unwrap_or(Value::Null))
            }),
            _ => None,
        };
        let (code, v) = match creq {
            None if req.method() == &tiny_http::Method::Get && parts == ["discovery"] => {
                (200, Value::Array(discovery.to_vec()))
            }
            Some(c) => {
                let (tx, rx) = mpsc::channel();
                if input.send(Input::Control(c, tx)).is_err() {
                    return;
                }
                rx.recv_timeout(StdDuration::from_secs(10))
                    .unwrap_or((504, json!({"ok": false, "error": "timeout"})))
            }
            None => (404, json!({"ok": false, "error": "not found"})),
        };
        let resp = tiny_http::Response::from_string(v.to_string())
            .with_status_code(code)
            .with_header(
                tiny_http::Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..])
                    .expect("static header"),
            );
        let _ = req.respond(resp);
    }
}

fn parse_id(s: &str) -> Option<u32> {
    if let Some(h) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u32::from_str_radix(h, 16).ok()
    } else {
        s.parse().ok()
    }
}

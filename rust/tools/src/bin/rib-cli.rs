//! `rib-cli`: the stand-in for the future RIB phone app (spec 11.4, 15).
//!
//! Attaches to a modem (the twin's RIB pseudo-terminal, or a real modem),
//! decodes frames with `beacon-core`, and prints bearing and distance from
//! the boat's own position to every active SOS or ALERT. A keypress (or
//! `--auto`) sends SEEN level 2 in the mobile slot (`rx_done` + 900 ms ± 50).
//! With `--auto` it also steers the boat to the nearest target.
//!
//! The control URL stands in for the boat's GNSS and helm (ADR 0006); there
//! is no IP link to the station.
//!
//!     rib-cli --pty /dev/ttys005 --control http://127.0.0.1:53123 --id 0xF10001 [--auto]

use std::io::{BufRead, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use beacon_core::crypto::{Keys, parse_hex_key};
use beacon_core::frame::IdKind;
use beacon_core::geo::{self, LatLon};
use beacon_core::params::RadioConfig;
use beacon_sim::pty::{HostOwned, ModemOwned, open_serial, spawn_modem_reader};
use beacon_sim::rib::Responder;
use beacon_sim::scenario::DEFAULT_KEY_HEX;
use clap::Parser;
use rand_chacha::ChaCha8Rng;
use rand_core::SeedableRng;
use serde_json::{Value, json};

#[derive(Parser)]
#[command(name = "rib-cli", about = "Mobile responder console (spec 11.4)")]
struct Args {
    /// Serial device or twin pseudo-terminal of the RIB's modem.
    #[arg(long)]
    pty: PathBuf,
    /// Twin control URL providing the boat's GNSS and helm.
    #[arg(long)]
    control: String,
    /// Responder ID (0xF10000–0xF1FFFF).
    #[arg(long, value_parser = parse_u32)]
    id: u32,
    /// Answer every SOS/ALERT with SEEN level 2 and steer to the nearest target.
    #[arg(long)]
    auto: bool,
    #[arg(long, default_value = DEFAULT_KEY_HEX)]
    key: String,
    /// Persisted sequence reservation (spec 6.5).
    #[arg(long)]
    seq_file: Option<PathBuf>,
    #[arg(long, default_value_t = 8.0)]
    speed_mps: f64,
    /// Print JSON lines instead of the human display.
    #[arg(long)]
    json: bool,
    /// Exit after this many seconds of wall time.
    #[arg(long)]
    max_s: Option<f64>,
}

fn parse_u32(s: &str) -> Result<u32, String> {
    match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Some(h) => u32::from_str_radix(h, 16).map_err(|e| e.to_string()),
        None => s
            .parse()
            .map_err(|e: std::num::ParseIntError| e.to_string()),
    }
}

/// Minimal HTTP/1.1 client for the local control port.
fn http(base: &str, method: &str, path: &str, body: &str) -> Option<Value> {
    let addr = base.trim_start_matches("http://").trim_end_matches('/');
    let mut s = TcpStream::connect(addr).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    write!(
        s,
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .ok()?;
    let mut resp = String::new();
    s.read_to_string(&mut resp).ok()?;
    let (head, body) = resp.split_once("\r\n\r\n")?;
    head.split_whitespace()
        .nth(1)
        .filter(|c| c.starts_with('2'))?;
    serde_json::from_str(body).ok()
}

/// Sequence persistence like a tag (6.5): reserve 1024 ahead on disk.
struct SeqStore {
    path: Option<PathBuf>,
    reserved: u32,
}

impl SeqStore {
    fn open(path: Option<PathBuf>) -> (Self, u32) {
        let start = path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| s.trim().parse::<u32>().ok())
            .unwrap_or(0);
        let mut s = Self {
            path,
            reserved: start,
        };
        s.reserve_from(start);
        (s, start)
    }

    fn reserve_from(&mut self, seq: u32) {
        self.reserved = seq.saturating_add(1024);
        if let Some(p) = &self.path {
            let _ = std::fs::write(p, self.reserved.to_string());
        }
    }

    fn check(&mut self, seq: u32) {
        if seq >= self.reserved {
            self.reserve_from(seq);
        }
    }
}

#[expect(
    clippy::similar_names,
    clippy::too_many_lines,
    reason = "the RIB console's setup and event loop; seqs (the store) and seq0 (its first value) are distinct"
)]
fn main() -> ExitCode {
    let a = Args::parse();
    if IdKind::of(a.id) != IdKind::Mobile {
        eprintln!("--id must be in 0xF10000–0xF1FFFF");
        return ExitCode::from(2);
    }
    let Some(key) = parse_hex_key(&a.key) else {
        eprintln!("--key must be 32 hex characters");
        return ExitCode::from(2);
    };
    let port = match open_serial(&a.pty) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let mut w = match port.try_clone() {
        Ok(w) => w,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let (mtx, mrx) = mpsc::channel();
    spawn_modem_reader(port, mtx, Arc::default());
    let send = |w: &mut std::fs::File, m: HostOwned| {
        let _ = w.write_all(&m.encode());
    };
    // Mobile responders transmit like the station (14 dBm).
    send(&mut w, HostOwned::Config(RadioConfig::station_v0()));
    send(&mut w, HostOwned::Ping { token: 1 });

    let (mut seqs, seq0) = SeqStore::open(a.seq_file.clone());
    let mut resp = Responder::new(a.id, Keys::derive(&key), seq0);
    resp.auto_seen = a.auto;
    let mut rng = ChaCha8Rng::seed_from_u64(u64::from(a.id) ^ u64::from(seq0));

    // Keypresses: "r" acknowledges the nearest target, "q" quits.
    let (ktx, krx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if ktx.send(line.trim().to_string()).is_err() {
                return;
            }
        }
    });

    let t0 = Instant::now();
    // Two seconds back, so the first loop ticks at once. `Instant - Duration`
    // panics when the monotonic clock is younger than that (just after boot).
    let mut last_tick = Instant::now()
        .checked_sub(Duration::from_secs(2))
        .unwrap_or_else(Instant::now);
    let mut pending_ack: Option<u32> = None;
    let mut here = LatLon::default();
    loop {
        if a.max_s.is_some_and(|m| t0.elapsed().as_secs_f64() >= m) {
            return ExitCode::SUCCESS;
        }
        for k in krx.try_iter() {
            match k.as_str() {
                "q" => return ExitCode::SUCCESS,
                "r" | "s" | "" => {
                    pending_ack = resp.nearest(here).map(|t| t.id);
                    if let Some(id) = pending_ack {
                        eprintln!("acknowledging {id:#08x} on its next frame (SEEN level 2)");
                    }
                }
                _ => {}
            }
        }
        while let Ok(m) = mrx.recv_timeout(Duration::from_millis(20)) {
            match m {
                ModemOwned::Rx {
                    rx_done_us,
                    frame,
                    rssi_dbm_x10,
                    ..
                } => {
                    let rx_ms = rx_done_us / 1000;
                    let mut out = resp.on_frame(rx_ms, &frame, &mut rng);
                    if out.is_none()
                        && let Some(id) = pending_ack
                        && let Some(t) = resp.targets.get(&id).copied()
                        && t.last_seen_ms == rx_ms
                    {
                        out = resp.seen(id, t.last_seq, 2, rx_ms, &mut rng);
                        pending_ack = None;
                    }
                    if let Some((at_ms, bytes)) = out {
                        seqs.check(resp.seq());
                        send(
                            &mut w,
                            HostOwned::Tx {
                                tx_at_us: at_ms * 1000,
                                frame: bytes,
                            },
                        );
                        if a.json {
                            println!(
                                "{}",
                                json!({"event": "seen_tx", "at_us": at_ms * 1000, "rssi_dbm": f64::from(rssi_dbm_x10) / 10.0})
                            );
                        }
                    }
                }
                ModemOwned::TxRejected(r) => eprintln!("TX rejected: {r:?}"),
                ModemOwned::Hello { .. } => {
                    send(&mut w, HostOwned::Config(RadioConfig::station_v0()));
                }
                _ => {}
            }
        }
        if last_tick.elapsed() >= Duration::from_secs(1) {
            last_tick = Instant::now();
            let path = format!("/rib/{}", a.id);
            if let Some(g) = http(&a.control, "GET", &path, "") {
                here = LatLon::new(
                    g["lat"].as_f64().unwrap_or(0.0),
                    g["lon"].as_f64().unwrap_or(0.0),
                );
            }
            let mut rows = Vec::new();
            for t in resp.targets.values() {
                let d = geo::distance_m(here, t.pos);
                let b = geo::bearing_deg(here, t.pos);
                rows.push(json!({
                    "event": "target",
                    "id": t.id,
                    "kind": if t.sos { "SOS" } else { "ALERT" },
                    "lat": t.pos.lat,
                    "lon": t.pos.lon,
                    "bearing_deg": b,
                    "distance_m": d,
                }));
                if !a.json {
                    println!(
                        "{:<5} tag {:#08x}  bearing {:>3.0}°  distance {:>6.0} m",
                        if t.sos { "SOS" } else { "ALERT" },
                        t.id,
                        b,
                        d
                    );
                }
            }
            if a.json {
                for r in rows {
                    println!("{r}");
                }
            }
            if a.auto
                && let Some(t) = resp.nearest(here)
            {
                let body = json!({"lat": t.pos.lat, "lon": t.pos.lon, "speed_mps": a.speed_mps})
                    .to_string();
                let _ = http(&a.control, "POST", &format!("/rib/{}/steer", a.id), &body);
            }
            let _ = std::io::stdout().flush();
        }
    }
}

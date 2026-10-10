//! Deployment registry and tag provisioning console client (spec 6.1, 10.3).
//!
//! The registry is a TOML file per deployment that allocates device IDs from
//! the spec 6.1 ranges. It never stores the community key: it stores the key
//! check value (first three bytes of `K_enc`, spec 10.3) so a wrong key file is
//! caught before a tag is programmed.

use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::AsFd;
use std::path::Path;
use std::time::{Duration, Instant};

use beacon_core::crypto::{Keys, parse_hex_key};
use beacon_core::frame::{IdKind, U24_MAX};
use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
use serde::{Deserialize, Serialize};

/// Device kinds and their ID ranges (spec 6.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Tag,
    Station,
    Mobile,
}

impl Kind {
    /// First and last allocatable ID.
    #[must_use]
    pub fn range(self) -> (u32, u32) {
        match self {
            Kind::Tag => (0x00_0001, 0x0F_FFFF),
            Kind::Station => (0xF0_0001, 0xF0_FFFF),
            Kind::Mobile => (0xF1_0001, 0xF1_FFFF),
        }
    }
}

/// One allocated device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    /// Hex string such as `0x00002a`, for readability in the file.
    pub id: String,
    pub kind: Kind,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provisioned_at: Option<String>,
}

impl Device {
    /// The entry's ID as a number.
    ///
    /// # Errors
    ///
    /// As [`parse_id`].
    pub fn id_value(&self) -> Result<u32, String> {
        parse_id(&self.id)
    }
}

/// A per-deployment registry file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Registry {
    pub deployment: String,
    /// Key check value of the deployment's community key.
    pub kcv: String,
    #[serde(default, rename = "device")]
    pub devices: Vec<Device>,
}

/// Parses a hex tag ID, with or without `0x`.
///
/// # Errors
///
/// Fails on non-hex text or an ID that is reserved or out of range.
pub fn parse_id(s: &str) -> Result<u32, String> {
    let t = s.trim();
    let t = t
        .strip_prefix("0x")
        .or_else(|| t.strip_prefix("0X"))
        .unwrap_or(t);
    let v = u32::from_str_radix(t, 16).map_err(|e| format!("bad id {s:?}: {e}"))?;
    if v > U24_MAX || IdKind::of(v) == IdKind::Reserved {
        return Err(format!("id {s} is reserved or out of range"));
    }
    Ok(v)
}

#[must_use]
pub fn fmt_id(id: u32) -> String {
    format!("0x{id:06x}")
}

/// First three bytes of `K_enc` in hex (spec 10.3).
#[must_use]
pub fn kcv(key: &[u8; 16]) -> String {
    hex::encode(&Keys::derive(key).k_enc()[..3])
}

/// Reads a key file (32 hex digits, surrounding whitespace ignored).
///
/// # Errors
///
/// Fails when the file cannot be read or does not hold 32 hex digits.
pub fn read_key(path: &Path) -> Result<[u8; 16], String> {
    let s = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse_hex_key(s.trim()).ok_or_else(|| format!("{}: expected 32 hex digits", path.display()))
}

impl Registry {
    #[must_use]
    pub fn new(deployment: &str, key: &[u8; 16]) -> Self {
        Self {
            deployment: deployment.to_string(),
            kcv: kcv(key),
            devices: Vec::new(),
        }
    }

    /// Loads the registry.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be read or is not a valid registry.
    pub fn load(path: &Path) -> Result<Self, String> {
        let s = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let r: Registry = toml::from_str(&s).map_err(|e| format!("{}: {e}", path.display()))?;
        r.validate()?;
        Ok(r)
    }

    /// Saves the registry atomically (write to a temporary file, then rename).
    ///
    /// # Errors
    ///
    /// Fails when the registry cannot be serialised or the file cannot be written or renamed
    /// into place.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        self.validate()?;
        let body = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        let text = format!(
            "# Deployment registry (spec 6.1). Managed by `beacon-provision`.\n\
             # Holds IDs and the key check value only, never the community key.\n\n{body}"
        );
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
    }

    fn validate(&self) -> Result<(), String> {
        let mut seen = std::collections::HashSet::new();
        for d in &self.devices {
            let id = d.id_value()?;
            let (lo, hi) = d.kind.range();
            if !(lo..=hi).contains(&id) {
                return Err(format!("{} is outside the {:?} range", d.id, d.kind));
            }
            if !seen.insert(id) {
                return Err(format!("duplicate id {}", d.id));
            }
        }
        Ok(())
    }

    /// Checks `key` against the registry's key check value.
    ///
    /// # Errors
    ///
    /// Fails when `key`'s check value differs from the registry's.
    pub fn check_key(&self, key: &[u8; 16]) -> Result<(), String> {
        let k = kcv(key);
        if k == self.kcv {
            Ok(())
        } else {
            Err(format!(
                "key check value {k} does not match the registry's {} (wrong key file?)",
                self.kcv
            ))
        }
    }

    /// Allocates the lowest free ID of `kind`.
    ///
    /// # Errors
    ///
    /// Fails when `label` already exists or no ID of `kind` is free.
    pub fn allocate(
        &mut self,
        kind: Kind,
        label: &str,
        profile: Option<&str>,
    ) -> Result<u32, String> {
        if self.devices.iter().any(|d| d.label == label) {
            return Err(format!("label {label:?} already exists"));
        }
        let used: std::collections::HashSet<u32> = self
            .devices
            .iter()
            .filter_map(|d| d.id_value().ok())
            .collect();
        let (lo, hi) = kind.range();
        let id = (lo..=hi)
            .find(|id| !used.contains(id))
            .ok_or_else(|| format!("no free {kind:?} IDs left"))?;
        self.devices.push(Device {
            id: fmt_id(id),
            kind,
            label: label.to_string(),
            profile: profile.map(str::to_string),
            provisioned_at: None,
        });
        Ok(id)
    }

    #[must_use]
    pub fn find(&self, id: u32) -> Option<&Device> {
        self.devices.iter().find(|d| d.id_value().ok() == Some(id))
    }

    #[must_use]
    pub fn find_label(&self, label: &str) -> Option<&Device> {
        self.devices.iter().find(|d| d.label == label)
    }

    pub fn mark_provisioned(&mut self, id: u32, profile: &str, when: &str) {
        if let Some(d) = self
            .devices
            .iter_mut()
            .find(|d| d.id_value().ok() == Some(id))
        {
            d.profile = Some(profile.to_string());
            d.provisioned_at = Some(when.to_string());
        }
    }
}

/// A launch zone to program (spec 7.4).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Zone {
    pub lat: f64,
    pub lon: f64,
    pub radius_m: f64,
}

impl std::str::FromStr for Zone {
    type Err = String;
    /// `lat,lon,radius_m`
    fn from_str(s: &str) -> Result<Self, String> {
        let parts: Vec<&str> = s.split(',').map(str::trim).collect();
        let [lat, lon, r] = parts.as_slice() else {
            return Err(format!("zone {s:?}: expected lat,lon,radius_m"));
        };
        let f = |v: &str| v.parse::<f64>().map_err(|e| format!("zone {s:?}: {e}"));
        Ok(Zone {
            lat: f(lat)?,
            lon: f(lon)?,
            radius_m: f(r)?,
        })
    }
}

/// Reads `launch_zones` from a spot file such as
/// `scenarios/upper-como/spot.placeholder.toml`.
///
/// # Errors
///
/// Fails when the file cannot be read or is not a valid spot file.
pub fn zones_from_spot(path: &Path) -> Result<Vec<Zone>, String> {
    #[derive(Deserialize)]
    struct Spot {
        #[serde(default)]
        launch_zones: Vec<Zone>,
    }
    let s = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let spot: Spot = toml::from_str(&s).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(spot.launch_zones)
}

/// Line-based client for the tag's USB provisioning console (spec 10.3).
pub struct Console {
    port: File,
    pending: Vec<u8>,
    timeout: Duration,
}

impl Console {
    #[must_use]
    pub fn new(port: File, timeout: Duration) -> Self {
        Self {
            port,
            pending: Vec::new(),
            timeout,
        }
    }

    fn read_line(&mut self, deadline: Instant) -> Result<String, String> {
        loop {
            if let Some(pos) = self.pending.iter().position(|&b| b == b'\n') {
                let line: Vec<u8> = self.pending.drain(..=pos).collect();
                let text = String::from_utf8_lossy(&line);
                return Ok(text.trim_end_matches(['\r', '\n']).to_string());
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err("timed out waiting for the tag console".into());
            }
            let ms = u16::try_from(left.as_millis()).unwrap_or(u16::MAX);
            let mut fds = [PollFd::new(self.port.as_fd(), PollFlags::POLLIN)];
            match poll(&mut fds, PollTimeout::from(ms)) {
                Ok(0) | Err(nix::errno::Errno::EINTR) => continue,
                Ok(_) => {}
                Err(e) => return Err(format!("poll: {e}")),
            }
            let mut buf = [0u8; 256];
            match self.port.read(&mut buf) {
                Ok(0) => return Err("tag console closed".into()),
                Ok(n) => self.pending.extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => return Err(format!("read: {e}")),
            }
        }
    }

    /// Sends one command and returns its info lines; `err …` becomes `Err`.
    /// The banner and any stale output before the command are discarded.
    ///
    /// # Errors
    ///
    /// Fails when the port cannot be written, the console times out or closes, or the tag
    /// answers `err`.
    pub fn command(&mut self, line: &str) -> Result<Vec<String>, String> {
        self.pending.clear();
        self.port
            .write_all(format!("{line}\r\n").as_bytes())
            .map_err(|e| format!("write: {e}"))?;
        let deadline = Instant::now() + self.timeout;
        let mut info = Vec::new();
        loop {
            let l = self.read_line(deadline)?;
            if l == "ok" || l.starts_with("ok ") {
                return Ok(info);
            }
            if let Some(reason) = l.strip_prefix("err ") {
                let shown = if line.starts_with("key ") {
                    "key <redacted>"
                } else {
                    line
                };
                return Err(format!("{shown}: {reason}"));
            }
            if !l.is_empty() && !l.starts_with("beacon tag console") {
                info.push(l);
            }
        }
    }
}

/// Parsed `show` report (spec 10.3).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShowReport {
    pub id: Option<u32>,
    pub kcv: Option<String>,
    pub profile: Option<String>,
    pub test: Option<bool>,
    pub zones: Vec<Zone>,
    pub seq_reserved: Option<u32>,
    pub fw: Option<String>,
    pub provisioned: Option<bool>,
}

pub fn parse_show(lines: &[String]) -> ShowReport {
    let mut r = ShowReport::default();
    for l in lines {
        let w: Vec<&str> = l.split_whitespace().collect();
        match w.as_slice() {
            ["id", v, ..] => r.id = parse_id(v).ok(),
            ["key", "set", kcv, ..] => r.kcv = kcv.strip_prefix("kcv=").map(str::to_string),
            ["profile", p, ..] => r.profile = Some((*p).to_string()),
            ["test", v, ..] => r.test = Some(*v == "on"),
            ["zone", _, lat, lon, radius, ..] => {
                if let (Ok(lat), Ok(lon), Ok(radius_m)) = (lat.parse(), lon.parse(), radius.parse())
                {
                    r.zones.push(Zone { lat, lon, radius_m });
                }
            }
            ["seq_reserved", v, ..] => r.seq_reserved = v.parse().ok(),
            ["fw", v, ..] => r.fw = Some((*v).to_string()),
            ["provisioned", v, ..] => r.provisioned = Some(*v == "yes"),
            _ => {}
        }
    }
    r
}

/// What to program into a tag.
pub struct TagPlan<'a> {
    pub id: u32,
    pub key: &'a [u8; 16],
    pub profile: &'a str,
    pub zones: &'a [Zone],
    pub test_mode: bool,
}

/// Programs a tag and verifies the result with `show`.
///
/// # Errors
///
/// Fails when a console command fails or `show` disagrees with the plan.
pub fn provision_tag(console: &mut Console, plan: &TagPlan<'_>) -> Result<ShowReport, String> {
    console.command(&format!("id {}", fmt_id(plan.id)))?;
    console.command(&format!("key {}", hex::encode(plan.key)))?;
    console.command(&format!("profile {}", plan.profile))?;
    console.command("zone clear")?;
    for z in plan.zones {
        console.command(&format!(
            "zone add {:.7} {:.7} {}",
            z.lat,
            z.lon,
            z.radius_m.round()
        ))?;
    }
    console.command(if plan.test_mode {
        "test on"
    } else {
        "test off"
    })?;
    let report = parse_show(&console.command("show")?);

    let mut problems = Vec::new();
    if report.id != Some(plan.id) {
        problems.push(format!("id reads back as {:?}", report.id.map(fmt_id)));
    }
    if report.kcv.as_deref() != Some(kcv(plan.key).as_str()) {
        problems.push(format!("key check value reads back as {:?}", report.kcv));
    }
    if report.profile.as_deref() != Some(plan.profile) {
        problems.push(format!("profile reads back as {:?}", report.profile));
    }
    if report.test != Some(plan.test_mode) {
        problems.push(format!("test mode reads back as {:?}", report.test));
    }
    if report.zones.len() != plan.zones.len() {
        problems.push(format!(
            "{} zones read back, expected {}",
            report.zones.len(),
            plan.zones.len()
        ));
    }
    if report.provisioned != Some(true) {
        problems.push("tag does not report itself provisioned".into());
    }
    if problems.is_empty() {
        Ok(report)
    } else {
        Err(format!("verification failed: {}", problems.join("; ")))
    }
}

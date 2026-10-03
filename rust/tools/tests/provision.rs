//! `beacon-provision` against a fake tag console on a pty that speaks the
//! spec 10.3 grammar, plus registry allocation rules.

use std::io::{ErrorKind, Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use beacon_sim::pty::{Pty, open_serial};
use beacon_tools::provision::{
    Console, Kind, Registry, TagPlan, Zone, kcv, parse_id, provision_tag, zones_from_spot,
};

#[derive(Default, Clone)]
struct FakeTag {
    id: Option<String>,
    key: Option<[u8; 16]>,
    profile: String,
    test: bool,
    zones: Vec<(String, String, String)>,
    /// Simulates a tag that stores a corrupted key.
    corrupt_key: bool,
}

impl FakeTag {
    fn respond(&mut self, line: &str) -> Vec<String> {
        let w: Vec<&str> = line.split_whitespace().collect();
        let ok = |mut v: Vec<String>| {
            v.push("ok".into());
            v
        };
        match w.as_slice() {
            ["id", v] => match parse_id(v) {
                Ok(id) if id <= 0x0F_FFFF => {
                    self.id = Some(format!("0x{id:06x}"));
                    ok(vec![])
                }
                _ => vec!["err id must be 0x000001..0x0fffff".into()],
            },
            ["key", k] => match beacon_core::crypto::parse_hex_key(k) {
                Some(mut key) => {
                    if self.corrupt_key {
                        key[0] ^= 1;
                    }
                    self.key = Some(key);
                    ok(vec![])
                }
                None => vec!["err key must be 32 hex digits".into()],
            },
            ["profile", p @ ("wing" | "kite")] => {
                self.profile = (*p).into();
                ok(vec![])
            }
            ["zone", "clear"] => {
                self.zones.clear();
                ok(vec![])
            }
            ["zone", "add", lat, lon, r] => {
                self.zones.push(((*lat).into(), (*lon).into(), (*r).into()));
                ok(vec![])
            }
            ["test", "on"] | ["test", "off"] => {
                self.test = w[1] == "on";
                ok(vec![])
            }
            ["show"] => {
                let mut v = vec![
                    format!("id {}", self.id.clone().unwrap_or("unset".into())),
                    match self.key {
                        Some(k) => format!("key set kcv={}", kcv(&k)),
                        None => "key unset".into(),
                    },
                    format!("profile {}", self.profile),
                    format!("test {}", if self.test { "on" } else { "off" }),
                ];
                for (i, (lat, lon, r)) in self.zones.iter().enumerate() {
                    v.push(format!("zone {i} {lat} {lon} {r}"));
                }
                v.push("seq_reserved 2048".into());
                v.push("fw 0.1.0".into());
                let prov = self.id.is_some() && self.key.is_some();
                v.push(format!("provisioned {}", if prov { "yes" } else { "no" }));
                ok(v)
            }
            _ => vec!["err unknown command".into()],
        }
    }
}

/// Runs a fake tag console on the pty master until the test ends.
fn spawn_fake(tag: FakeTag) -> (Pty, Arc<Mutex<FakeTag>>) {
    let pty = Pty::open().unwrap();
    let mut master = pty.reader().unwrap();
    let state = Arc::new(Mutex::new(tag));
    let st = state.clone();
    thread::spawn(move || {
        let _ = master.write_all(b"beacon tag console. Type help.\r\n");
        let mut buf = Vec::new();
        let mut chunk = [0u8; 256];
        loop {
            match master.read(&mut chunk) {
                Ok(0) => return,
                Ok(n) => buf.extend_from_slice(&chunk[..n]),
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(2));
                    continue;
                }
                Err(_) => return,
            }
            while let Some(pos) = buf.iter().position(|&b| b == b'\n') {
                let line: Vec<u8> = buf.drain(..=pos).collect();
                let text = String::from_utf8_lossy(&line).trim().to_string();
                let out = st.lock().unwrap().respond(&text);
                for l in out {
                    let _ = master.write_all(format!("{l}\r\n").as_bytes());
                }
            }
        }
    });
    (pty, state)
}

fn key() -> [u8; 16] {
    [0x5a; 16]
}

fn zones() -> Vec<Zone> {
    vec![
        Zone {
            lat: 46.152,
            lon: 9.33,
            radius_m: 120.0,
        },
        "46.1,9.3,50".parse().unwrap(),
    ]
}

#[test]
fn provisions_and_verifies_a_tag() {
    let (pty, state) = spawn_fake(FakeTag {
        profile: "wing".into(),
        ..FakeTag::default()
    });
    let mut console = Console::new(open_serial(&pty.path).unwrap(), Duration::from_secs(2));
    let z = zones();
    let report = provision_tag(
        &mut console,
        &TagPlan {
            id: 0x2a,
            key: &key(),
            profile: "kite",
            zones: &z,
            test_mode: false,
        },
    )
    .unwrap();
    assert_eq!(report.id, Some(0x2a));
    assert_eq!(report.kcv.as_deref(), Some(kcv(&key()).as_str()));
    assert_eq!(report.profile.as_deref(), Some("kite"));
    assert_eq!(report.zones.len(), 2);
    assert_eq!(report.seq_reserved, Some(2048));
    let s = state.lock().unwrap();
    assert_eq!(
        s.zones[0],
        ("46.1520000".into(), "9.3300000".into(), "120".into())
    );
}

#[test]
fn detects_a_key_that_does_not_read_back() {
    let (pty, _state) = spawn_fake(FakeTag {
        profile: "wing".into(),
        corrupt_key: true,
        ..FakeTag::default()
    });
    let mut console = Console::new(open_serial(&pty.path).unwrap(), Duration::from_secs(2));
    let err = provision_tag(
        &mut console,
        &TagPlan {
            id: 1,
            key: &key(),
            profile: "wing",
            zones: &[],
            test_mode: true,
        },
    )
    .unwrap_err();
    assert!(err.contains("key check value"), "{err}");
}

#[test]
fn console_errors_never_echo_the_key() {
    let (pty, _state) = spawn_fake(FakeTag::default());
    let mut console = Console::new(open_serial(&pty.path).unwrap(), Duration::from_secs(2));
    let err = console.command("key nothex").unwrap_err();
    assert!(err.starts_with("key <redacted>:"), "{err}");
    let err = console.command("id 0x200000").unwrap_err();
    assert!(err.contains("0x000001"), "{err}");
}

#[test]
fn registry_allocates_per_range_and_checks_the_key() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("reg.toml");
    let mut r = Registry::new("test", &key());
    assert_eq!(
        r.allocate(Kind::Tag, "Tag 01", Some("wing")).unwrap(),
        0x000001
    );
    assert_eq!(r.allocate(Kind::Tag, "Tag 02", None).unwrap(), 0x000002);
    assert_eq!(r.allocate(Kind::Station, "Shore", None).unwrap(), 0xF00001);
    assert_eq!(r.allocate(Kind::Mobile, "RIB", None).unwrap(), 0xF10001);
    assert!(
        r.allocate(Kind::Tag, "Tag 01", None).is_err(),
        "duplicate label"
    );
    r.save(&path).unwrap();
    let mut back = Registry::load(&path).unwrap();
    assert_eq!(back, r);
    assert!(back.check_key(&key()).is_ok());
    assert!(back.check_key(&[0; 16]).is_err());
    // Freed gaps are reused lowest-first.
    back.devices.retain(|d| d.label != "Tag 01");
    assert_eq!(back.allocate(Kind::Tag, "Tag 03", None).unwrap(), 0x000001);
}

#[test]
fn registry_rejects_ids_outside_their_range() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bad.toml");
    std::fs::write(
        &path,
        "deployment = \"x\"\nkcv = \"000000\"\n[[device]]\nid = \"0xf00001\"\nkind = \"tag\"\nlabel = \"wrong\"\n",
    )
    .unwrap();
    assert!(Registry::load(&path).unwrap_err().contains("outside"));
}

#[test]
fn reads_zones_from_the_placeholder_spot() {
    let spot = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scenarios/upper-como/spot.placeholder.toml");
    let z = zones_from_spot(&spot).unwrap();
    assert_eq!(z.len(), 1);
    assert_eq!(z[0].radius_m, 120.0);
}

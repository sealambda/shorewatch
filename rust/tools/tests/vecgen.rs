//! `vecgen` guards the frozen over-the-air, modem and firmware-image bytes (spec 6.6, 8, 10.7;
//! CLAUDE.md "Frozen bytes"): the committed vectors are current, and a
//! changed byte is caught.

use std::path::Path;
use std::process::{Command, Output};

use beacon_sim::scenario::repo_root;

const FILES: [&str; 3] = ["v0.json", "modem-v0.json", "fwimage-v1.json"];

fn vecgen(args: &[&str], out_dir: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_vecgen"))
        .args(args)
        .arg("--out-dir")
        .arg(out_dir)
        .output()
        .unwrap()
}

#[test]
fn committed_vectors_are_current() {
    let o = vecgen(&["--check"], &repo_root().join("spec/test-vectors"));
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
}

#[test]
fn generation_reproduces_the_committed_files() {
    let tmp = tempfile::tempdir().unwrap();
    let out = tmp.path().join("new");
    let o = vecgen(&[], &out);
    assert!(o.status.success());
    for f in FILES {
        let committed = std::fs::read(repo_root().join("spec/test-vectors").join(f)).unwrap();
        assert_eq!(std::fs::read(out.join(f)).unwrap(), committed, "{f}");
    }
}

#[test]
fn check_catches_a_changed_or_missing_file() {
    let tmp = tempfile::tempdir().unwrap();
    for f in FILES {
        std::fs::copy(
            repo_root().join("spec/test-vectors").join(f),
            tmp.path().join(f),
        )
        .unwrap();
    }
    assert!(vecgen(&["--check"], tmp.path()).status.success());
    // One frame byte changed in the committed file.
    let p = tmp.path().join("v0.json");
    let text = std::fs::read_to_string(&p).unwrap();
    let i = text.find("\"frame_hex\": \"").unwrap() + 14;
    let mut bytes = text.into_bytes();
    bytes[i] = if bytes[i] == b'0' { b'1' } else { b'0' };
    std::fs::write(&p, bytes).unwrap();
    let o = vecgen(&["--check"], tmp.path());
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("v0.json is out of date"));
    std::fs::remove_file(tmp.path().join("modem-v0.json")).unwrap();
    let o = vecgen(&["--check"], tmp.path());
    assert!(String::from_utf8_lossy(&o.stderr).contains("modem-v0.json is out of date"));
}

#[test]
fn unknown_arguments_print_usage() {
    let o = Command::new(env!("CARGO_BIN_EXE_vecgen"))
        .arg("--bogus")
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).starts_with("usage: vecgen"));
}

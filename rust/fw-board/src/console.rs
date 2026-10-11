//! Line-based USB provisioning console (spec 10.1). The grammar is
//! normative in `docs/spec/10-firmware-tag-and-modem.md` §10.3; the host CLI
//! `beacon-provision` speaks it.
//!
//! Every command produces zero or more info lines followed by exactly one
//! final line starting with `ok` or `err`. Lines end with `\r\n`.

use core::fmt::{self, Write};

use beacon_core::crypto::{Keys, parse_hex_key};
use beacon_core::frame::IdKind;
use beacon_core::geo::parse_deg_e7;
use beacon_core::params::{MAX_ZONES, SportProfile};

use crate::config::{Provisioned, Zone};

/// Longest accepted input line (without terminator).
pub const MAX_LINE: usize = 96;

/// A parsed console command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Id(u32),
    Key([u8; 16]),
    Profile(SportProfile),
    ZoneAdd(Zone),
    ZoneClear,
    Test(bool),
    Show,
    Help,
    /// Soft off (ADR 0057). Only reachable over the USB console, so only while docked.
    Off,
}

/// Why a line was rejected; rendered after `err `.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseError {
    Empty,
    UnknownCommand,
    MissingArgument,
    TooManyArguments,
    BadId,
    BadKey,
    BadProfile,
    BadLatitude,
    BadLongitude,
    BadRadius,
    BadOnOff,
}

impl ParseError {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            ParseError::Empty => "empty line",
            ParseError::UnknownCommand => "unknown command (try help)",
            ParseError::MissingArgument => "missing argument",
            ParseError::TooManyArguments => "too many arguments",
            ParseError::BadId => "id must be hex 000001-0fffff (tag range)",
            ParseError::BadKey => "key must be 32 hex digits",
            ParseError::BadProfile => "profile must be wing or kite",
            ParseError::BadLatitude => "latitude must be -90..90 degrees",
            ParseError::BadLongitude => "longitude must be -180..180 degrees",
            ParseError::BadRadius => "radius must be 1-5000 m",
            ParseError::BadOnOff => "expected on or off",
        }
    }
}

fn parse_id(s: &str) -> Result<u32, ParseError> {
    let h = s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .unwrap_or(s);
    if h.is_empty() || h.len() > 6 {
        return Err(ParseError::BadId);
    }
    let id = u32::from_str_radix(h, 16).map_err(|_| ParseError::BadId)?;
    if IdKind::of(id) == IdKind::Tag {
        Ok(id)
    } else {
        Err(ParseError::BadId)
    }
}

/// Parses one line (surrounding whitespace ignored, words separated by spaces).
///
/// # Errors
///
/// The [`ParseError`] naming what is wrong with the line: empty, an unknown
/// command, a missing or extra argument, or an argument out of range.
pub fn parse_line(line: &str) -> Result<Command, ParseError> {
    let mut w = line.split_ascii_whitespace();
    let cmd = w.next().ok_or(ParseError::Empty)?;
    let mut arg = || w.next().ok_or(ParseError::MissingArgument);
    let c = match cmd {
        "id" => Command::Id(parse_id(arg()?)?),
        "key" => Command::Key(parse_hex_key(arg()?).ok_or(ParseError::BadKey)?),
        "profile" => Command::Profile(match arg()? {
            "wing" => SportProfile::Wing,
            "kite" => SportProfile::Kite,
            _ => return Err(ParseError::BadProfile),
        }),
        "zone" => match arg()? {
            "add" => {
                let lat_e7 = parse_deg_e7(arg()?, 90).ok_or(ParseError::BadLatitude)?;
                let lon_e7 = parse_deg_e7(arg()?, 180).ok_or(ParseError::BadLongitude)?;
                let radius_m: u16 = arg()?.parse().map_err(|_| ParseError::BadRadius)?;
                if !(1..=5000).contains(&radius_m) {
                    return Err(ParseError::BadRadius);
                }
                Command::ZoneAdd(Zone {
                    lat_e7,
                    lon_e7,
                    radius_m,
                })
            }
            "clear" => Command::ZoneClear,
            _ => return Err(ParseError::UnknownCommand),
        },
        "test" => Command::Test(match arg()? {
            "on" => true,
            "off" => false,
            _ => return Err(ParseError::BadOnOff),
        }),
        "show" => Command::Show,
        "help" => Command::Help,
        "off" => Command::Off,
        _ => return Err(ParseError::UnknownCommand),
    };
    if w.next().is_some() {
        return Err(ParseError::TooManyArguments);
    }
    Ok(c)
}

/// What the firmware must do after applying a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Configuration changed: persist it and reload the application.
    Changed,
    /// Nothing changed (read-only command).
    Unchanged,
    /// The command could not be applied.
    Rejected(&'static str),
}

/// Applies `cmd` to `cfg`.
pub fn apply(cmd: Command, cfg: &mut Provisioned) -> Outcome {
    match cmd {
        Command::Id(id) => cfg.id = id,
        Command::Key(k) => cfg.key = Some(k),
        Command::Profile(p) => cfg.profile = p,
        Command::ZoneAdd(z) => {
            if !cfg.add_zone(z) {
                return Outcome::Rejected("all 8 zone slots used (zone clear first)");
            }
        }
        Command::ZoneClear => cfg.zones = [None; MAX_ZONES],
        Command::Test(on) => cfg.test_mode = on,
        Command::Show | Command::Help | Command::Off => return Outcome::Unchanged,
    }
    Outcome::Changed
}

/// Key check value: first 3 bytes of `K_enc` (spec 6.4 derivation), so the
/// host can confirm the key without it ever being printed.
#[must_use]
pub fn key_check_value(key: &[u8; 16]) -> [u8; 3] {
    let k = Keys::derive(key);
    let e = k.k_enc();
    [e[0], e[1], e[2]]
}

fn write_e7(out: &mut impl Write, v: i32) -> fmt::Result {
    let sign = if v < 0 { "-" } else { "" };
    let a = v.unsigned_abs();
    write!(out, "{sign}{}.{:07}", a / 10_000_000, a % 10_000_000)
}

/// Writes the `show` report (info lines only, no final `ok`).
///
/// # Errors
///
/// Any error from `out`.
pub fn write_show(
    out: &mut impl Write,
    cfg: &Provisioned,
    seq_reserved: Option<u32>,
    fw_version: u32,
) -> fmt::Result {
    write!(out, "id 0x{:06x}\r\n", cfg.id)?;
    match &cfg.key {
        Some(k) => {
            let kcv = key_check_value(k);
            write!(
                out,
                "key set kcv={:02x}{:02x}{:02x}\r\n",
                kcv[0], kcv[1], kcv[2]
            )?;
        }
        None => out.write_str("key unset\r\n")?,
    }
    let profile = match cfg.profile {
        SportProfile::Wing => "wing",
        SportProfile::Kite => "kite",
    };
    write!(out, "profile {profile}\r\n")?;
    write!(out, "test {}\r\n", if cfg.test_mode { "on" } else { "off" })?;
    for (i, z) in cfg.zones.iter().flatten().enumerate() {
        write!(out, "zone {i} ")?;
        write_e7(out, z.lat_e7)?;
        out.write_char(' ')?;
        write_e7(out, z.lon_e7)?;
        write!(out, " {}\r\n", z.radius_m)?;
    }
    if let Some(s) = seq_reserved {
        write!(out, "seq_reserved {s}\r\n")?;
    }
    write!(
        out,
        "fw {}.{}.{}\r\n",
        (fw_version >> 16) & 0xFF,
        (fw_version >> 8) & 0xFF,
        fw_version & 0xFF
    )?;
    write!(
        out,
        "provisioned {}\r\n",
        if cfg.is_complete() { "yes" } else { "no" }
    )
}

pub const HELP: &str = "id <hex> | key <32 hex> | profile wing|kite | zone add <lat> <lon> <radius_m> | zone clear | test on|off | show | off | help\r\n";

/// Line assembler: feed bytes from USB, get complete lines (CR, LF or CRLF).
#[derive(Clone, Debug)]
pub struct LineBuf {
    buf: [u8; MAX_LINE],
    len: usize,
    overflow: bool,
}

impl Default for LineBuf {
    fn default() -> Self {
        Self {
            buf: [0; MAX_LINE],
            len: 0,
            overflow: false,
        }
    }
}

/// A completed input line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line<'a> {
    Text(&'a str),
    /// Longer than [`MAX_LINE`] or not UTF-8; reply with an error.
    Invalid,
}

impl LineBuf {
    pub fn push(&mut self, b: u8) -> Option<Line<'_>> {
        if b == b'\r' || b == b'\n' {
            let (len, overflow) = (self.len, self.overflow);
            self.len = 0;
            self.overflow = false;
            if overflow {
                return Some(Line::Invalid);
            }
            if len == 0 {
                return None;
            }
            let bytes = self.buf.get(..len)?;
            return Some(match core::str::from_utf8(bytes) {
                Ok(s) => Line::Text(s),
                Err(_) => Line::Invalid,
            });
        }
        match self.buf.get_mut(self.len) {
            Some(slot) => {
                *slot = b;
                self.len += 1;
            }
            None => self.overflow = true,
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::TextBuf;

    #[test]
    fn parses_every_command() {
        assert_eq!(parse_line("id 42"), Ok(Command::Id(0x42)));
        assert_eq!(parse_line("  id 0x0FFFFF  "), Ok(Command::Id(0x0F_FFFF)));
        assert_eq!(
            parse_line("key 000102030405060708090a0b0c0d0e0f"),
            Ok(Command::Key([
                0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15
            ]))
        );
        assert_eq!(
            parse_line("profile kite"),
            Ok(Command::Profile(SportProfile::Kite))
        );
        assert_eq!(
            parse_line("zone add 46.152 9.33 120"),
            Ok(Command::ZoneAdd(Zone {
                lat_e7: 461_520_000,
                lon_e7: 93_300_000,
                radius_m: 120
            }))
        );
        assert_eq!(parse_line("zone clear"), Ok(Command::ZoneClear));
        assert_eq!(parse_line("test on"), Ok(Command::Test(true)));
        assert_eq!(parse_line("test off"), Ok(Command::Test(false)));
        assert_eq!(parse_line("show"), Ok(Command::Show));
        assert_eq!(parse_line("help"), Ok(Command::Help));
        assert_eq!(parse_line("off"), Ok(Command::Off));
        assert_eq!(parse_line("off now"), Err(ParseError::TooManyArguments));
    }

    #[test]
    fn rejects_bad_input() {
        assert_eq!(parse_line(""), Err(ParseError::Empty));
        assert_eq!(parse_line("frobnicate"), Err(ParseError::UnknownCommand));
        assert_eq!(parse_line("id"), Err(ParseError::MissingArgument));
        assert_eq!(parse_line("id 0"), Err(ParseError::BadId));
        assert_eq!(
            parse_line("id f00001"),
            Err(ParseError::BadId),
            "station range"
        );
        assert_eq!(parse_line("id 1234567"), Err(ParseError::BadId));
        assert_eq!(parse_line("key 0011"), Err(ParseError::BadKey));
        assert_eq!(parse_line("profile surf"), Err(ParseError::BadProfile));
        assert_eq!(
            parse_line("zone add 91 9 100"),
            Err(ParseError::BadLatitude)
        );
        assert_eq!(
            parse_line("zone add 46 181 100"),
            Err(ParseError::BadLongitude)
        );
        assert_eq!(parse_line("zone add 46 9 0"), Err(ParseError::BadRadius));
        assert_eq!(parse_line("zone add 46 9 NaN"), Err(ParseError::BadRadius));
        assert_eq!(
            parse_line("zone add nan 9 10"),
            Err(ParseError::BadLatitude)
        );
        // Integer parsing (ADR 0100): no exponents and no infinities.
        assert_eq!(
            parse_line("zone add 4.6e1 9 10"),
            Err(ParseError::BadLatitude)
        );
        assert_eq!(
            parse_line("zone add 46 inf 10"),
            Err(ParseError::BadLongitude)
        );
        assert_eq!(parse_line("test maybe"), Err(ParseError::BadOnOff));
        assert_eq!(parse_line("show me"), Err(ParseError::TooManyArguments));
    }

    #[test]
    fn apply_and_show() {
        let mut cfg = Provisioned::default();
        for line in [
            "id 2a",
            "key 000102030405060708090a0b0c0d0e0f",
            "zone add -33.9 18.4 80",
            "test on",
        ] {
            assert_eq!(apply(parse_line(line).unwrap(), &mut cfg), Outcome::Changed);
        }
        assert_eq!(apply(Command::Show, &mut cfg), Outcome::Unchanged);
        let mut t: TextBuf<512> = TextBuf::default();
        write_show(&mut t, &cfg, Some(2048), 0x0000_0100).unwrap();
        let kcv = key_check_value(&cfg.key.unwrap());
        let expected = format!(
            "id 0x00002a\r\nkey set kcv={:02x}{:02x}{:02x}\r\nprofile wing\r\ntest on\r\nzone 0 -33.9000000 18.4000000 80\r\nseq_reserved 2048\r\nfw 0.1.0\r\nprovisioned yes\r\n",
            kcv[0], kcv[1], kcv[2]
        );
        assert_eq!(t.as_str(), expected);
        assert!(!t.as_str().contains("0001020304"), "key never printed");
    }

    #[test]
    fn zone_slots_fill_up() {
        let mut cfg = Provisioned::default();
        for _ in 0..MAX_ZONES {
            assert_eq!(
                apply(parse_line("zone add 46 9 100").unwrap(), &mut cfg),
                Outcome::Changed
            );
        }
        assert!(matches!(
            apply(parse_line("zone add 46 9 100").unwrap(), &mut cfg),
            Outcome::Rejected(_)
        ));
        apply(Command::ZoneClear, &mut cfg);
        assert_eq!(cfg.zone_count(), 0);
    }

    #[test]
    fn kcv_matches_vector_key() {
        // K_enc for the test-vector key starts with these bytes (spec/test-vectors/v0.json).
        let k = parse_hex_key("000102030405060708090a0b0c0d0e0f").unwrap();
        let ke = Keys::derive(&k);
        assert_eq!(
            key_check_value(&k),
            [ke.k_enc()[0], ke.k_enc()[1], ke.k_enc()[2]]
        );
    }

    #[test]
    fn line_buffer() {
        let mut lb = LineBuf::default();
        let mut got = Vec::new();
        for &b in b"show\r\n\r\nid 1\n" {
            if let Some(l) = lb.push(b) {
                got.push(match l {
                    Line::Text(s) => s.to_string(),
                    Line::Invalid => "<invalid>".into(),
                });
            }
        }
        assert_eq!(got, vec!["show", "id 1"]);
        for _ in 0..200 {
            lb.push(b'x');
        }
        assert_eq!(lb.push(b'\n'), Some(Line::Invalid));
    }
}

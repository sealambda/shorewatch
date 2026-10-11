//! `beacon-fwsign`: sign firmware images for the bootloader (spec 10.7,
//! ADR 0102).
//!
//! ```text
//! beacon-fwsign keygen --out prod                    # prod.seed (0600) and prod.pub
//! beacon-fwsign sign   --key rust/fw-boot/keys/dev.seed --image fw-tag.bin --out fw-tag.signed.bin
//! beacon-fwsign verify --keys rust/fw-boot/keys/dev.pub --file fw-tag.signed.bin
//! ```
//!
//! The target and the version come from the image (its image info), never
//! from flags.

use std::io::Read;
use std::path::PathBuf;
use std::process::ExitCode;

use beacon_core::fwimage::{Expect, Target};
use beacon_tools::fwsign::{self, version_str};
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "beacon-fwsign",
    about = "Sign and check firmware images for fw-boot"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Generate a signing key: `<out>.seed` (mode 0600) and `<out>.pub`.
    Keygen {
        #[arg(long)]
        out: PathBuf,
    },
    /// Sign a raw image (`objcopy -O binary` of an application ELF).
    Sign {
        #[arg(long)]
        key: PathBuf,
        #[arg(long)]
        image: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Check a signed file as a bootloader trusting `keys` would.
    Verify {
        #[arg(long)]
        keys: PathBuf,
        #[arg(long)]
        file: PathBuf,
        /// The receiving bootloader's target (tag-wisblock, tag-rev-b, modem);
        /// default: the file's own.
        #[arg(long)]
        target: Option<String>,
        /// The installed version, as 0x00MMmmpp; default: 0.
        #[arg(long, value_parser = parse_u32)]
        min_version: Option<u32>,
    },
}

fn parse_u32(s: &str) -> Result<u32, String> {
    let r = match s.strip_prefix("0x") {
        Some(h) => u32::from_str_radix(h, 16),
        None => s.parse(),
    };
    r.map_err(|e| e.to_string())
}

fn target(name: &str) -> Result<Target, String> {
    [Target::TagWisblock, Target::TagRevB, Target::Modem]
        .into_iter()
        .find(|t| t.name() == name)
        .ok_or_else(|| format!("unknown target {name:?}"))
}

fn run(cli: Cli) -> Result<(), String> {
    match cli.cmd {
        Cmd::Keygen { out } => {
            let mut seed = [0u8; 32];
            std::fs::File::open("/dev/urandom")
                .and_then(|mut f| f.read_exact(&mut seed))
                .map_err(|e| format!("/dev/urandom: {e}"))?;
            let seed_path = out.with_extension("seed");
            let pub_path = out.with_extension("pub");
            write_private(&seed_path, &format!("{}\n", hex::encode(seed)))?;
            std::fs::write(
                &pub_path,
                format!("{}\n", hex::encode(fwsign::public_key(&seed))),
            )
            .map_err(|e| format!("{}: {e}", pub_path.display()))?;
            println!("wrote {} and {}", seed_path.display(), pub_path.display());
        }
        Cmd::Sign { key, image, out } => {
            let seed = fwsign::read_key(&key)?;
            let bytes = std::fs::read(&image).map_err(|e| format!("{}: {e}", image.display()))?;
            let (file, info) = fwsign::sign(&bytes, &seed)
                .map_err(|e| format!("{}: {}", image.display(), e.as_str()))?;
            std::fs::write(&out, &file).map_err(|e| format!("{}: {e}", out.display()))?;
            println!(
                "signed {} {} ({} bytes) -> {}",
                info.target.name(),
                version_str(info.version),
                file.len(),
                out.display()
            );
        }
        Cmd::Verify {
            keys,
            file,
            target: t,
            min_version,
        } => {
            let keys = fwsign::read_keys(&keys)?;
            let bytes = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let expect = match t {
                Some(name) => Some(Expect {
                    target: target(&name)?,
                    min_version: min_version.unwrap_or(0),
                }),
                None if min_version.is_some() => {
                    return Err("--min-version needs --target".to_string());
                }
                None => None,
            };
            let info = fwsign::verify(&bytes, &keys, expect).map_err(|e| e.as_str().to_string())?;
            println!("ok {} {}", info.target.name(), version_str(info.version));
        }
    }
    Ok(())
}

fn write_private(path: &std::path::Path, text: &str) -> Result<(), String> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

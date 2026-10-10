//! `beacon-provision`: allocate device IDs from a per-deployment registry and
//! program tags over their USB console (spec 6.1, 10.1, 10.3).
//!
//! ```text
//! beacon-provision keygen --out upper-como.key
//! beacon-provision init  --registry upper-como.toml --deployment upper-como --key-file upper-como.key
//! beacon-provision alloc --registry upper-como.toml --kind tag --label "Tag 01" --profile wing
//! beacon-provision tag   --registry upper-como.toml --key-file upper-como.key --port /dev/ttyACM0 \
//!                        --label "Tag 01" --spot scenarios/upper-como/spot.placeholder.toml
//! beacon-provision show  --port /dev/ttyACM0
//! beacon-provision list  --registry upper-como.toml
//! ```

use std::io::Read;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use beacon_tools::provision::{
    Console, Kind, Registry, TagPlan, Zone, fmt_id, kcv, parse_id, parse_show, provision_tag,
    read_key, zones_from_spot,
};
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "beacon-provision",
    about = "Deployment registry and tag provisioning"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Generate a new random community key (32 hex digits, file mode 0600).
    Keygen {
        #[arg(long)]
        out: PathBuf,
    },
    /// Create a registry for a deployment, bound to its key's check value.
    Init {
        #[arg(long)]
        registry: PathBuf,
        #[arg(long)]
        deployment: String,
        #[arg(long)]
        key_file: PathBuf,
    },
    /// Allocate the next free ID of a kind.
    Alloc {
        #[arg(long)]
        registry: PathBuf,
        #[arg(long, value_enum, default_value = "tag")]
        kind: Kind,
        #[arg(long)]
        label: String,
        #[arg(long)]
        profile: Option<String>,
    },
    /// List the registry.
    List {
        #[arg(long)]
        registry: PathBuf,
    },
    /// Program a tag over its USB console and verify it with `show`.
    Tag {
        #[arg(long)]
        registry: PathBuf,
        #[arg(long)]
        key_file: PathBuf,
        /// Tag console device, e.g. /dev/ttyACM0.
        #[arg(long)]
        port: PathBuf,
        /// Registry entry by ID …
        #[arg(long, conflicts_with = "label")]
        id: Option<String>,
        /// … or by label; with --new, allocate it first.
        #[arg(long)]
        label: Option<String>,
        #[arg(long, requires = "label")]
        new: bool,
        /// wing or kite; defaults to the registry entry, then wing.
        #[arg(long)]
        profile: Option<String>,
        /// Spot file whose `launch_zones` are programmed.
        #[arg(long)]
        spot: Option<PathBuf>,
        /// Extra launch zone `lat,lon,radius_m` (repeatable).
        #[arg(long = "zone")]
        zones: Vec<Zone>,
        #[arg(long)]
        test_mode: bool,
        #[arg(long, default_value_t = 3000)]
        timeout_ms: u64,
    },
    /// Print a tag's `show` report.
    Show {
        #[arg(long)]
        port: PathBuf,
        #[arg(long, default_value_t = 3000)]
        timeout_ms: u64,
    },
}

fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

#[expect(
    clippy::too_many_lines,
    reason = "CLI dispatch: one arm per subcommand"
)]
fn run(cli: Cli) -> Result<(), String> {
    match cli.cmd {
        Cmd::Keygen { out } => {
            if out.exists() {
                return Err(format!(
                    "{} exists; refusing to overwrite a key",
                    out.display()
                ));
            }
            let mut key = [0u8; 16];
            std::fs::File::open("/dev/urandom")
                .and_then(|mut f| f.read_exact(&mut key))
                .map_err(|e| format!("/dev/urandom: {e}"))?;
            std::fs::write(&out, format!("{}\n", hex::encode(key))).map_err(|e| e.to_string())?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&out, std::fs::Permissions::from_mode(0o600))
                    .map_err(|e| e.to_string())?;
            }
            println!("wrote {} (kcv {})", out.display(), kcv(&key));
        }
        Cmd::Init {
            registry,
            deployment,
            key_file,
        } => {
            if registry.exists() {
                return Err(format!("{} already exists", registry.display()));
            }
            let key = read_key(&key_file)?;
            Registry::new(&deployment, &key).save(&registry)?;
            println!(
                "created {} for {deployment} (kcv {})",
                registry.display(),
                kcv(&key)
            );
        }
        Cmd::Alloc {
            registry,
            kind,
            label,
            profile,
        } => {
            let mut r = Registry::load(&registry)?;
            let id = r.allocate(kind, &label, profile.as_deref())?;
            r.save(&registry)?;
            println!("{} {label}", fmt_id(id));
        }
        Cmd::List { registry } => {
            let r = Registry::load(&registry)?;
            println!("deployment {} (kcv {})", r.deployment, r.kcv);
            for d in &r.devices {
                println!(
                    "{} {:<8} {:<20} {:<5} {}",
                    d.id,
                    format!("{:?}", d.kind).to_lowercase(),
                    d.label,
                    d.profile.as_deref().unwrap_or("-"),
                    d.provisioned_at.as_deref().unwrap_or("not provisioned")
                );
            }
        }
        Cmd::Tag {
            registry,
            key_file,
            port,
            id,
            label,
            new,
            profile,
            spot,
            mut zones,
            test_mode,
            timeout_ms,
        } => {
            let mut r = Registry::load(&registry)?;
            let key = read_key(&key_file)?;
            r.check_key(&key)?;
            let id = match (id, label) {
                (Some(id), _) => parse_id(&id)?,
                (None, Some(label)) if new => r.allocate(Kind::Tag, &label, profile.as_deref())?,
                (None, Some(label)) => r
                    .find_label(&label)
                    .ok_or_else(|| format!("no device labelled {label:?} (use --new)"))?
                    .id_value()?,
                (None, None) => return Err("give --id or --label".into()),
            };
            let dev = r
                .find(id)
                .ok_or_else(|| format!("{} is not in the registry", fmt_id(id)))?;
            if dev.kind != Kind::Tag {
                return Err(format!("{} is a {:?}, not a tag", dev.id, dev.kind));
            }
            let profile = profile
                .or_else(|| dev.profile.clone())
                .unwrap_or_else(|| "wing".into());
            if !matches!(profile.as_str(), "wing" | "kite") {
                return Err(format!("profile {profile:?}: expected wing or kite"));
            }
            if let Some(spot) = spot {
                let mut from_spot = zones_from_spot(&spot)?;
                from_spot.append(&mut zones);
                zones = from_spot;
            }
            let file = beacon_sim::pty::open_serial(&port)?;
            let mut console = Console::new(file, Duration::from_millis(timeout_ms));
            let report = provision_tag(
                &mut console,
                &TagPlan {
                    id,
                    key: &key,
                    profile: &profile,
                    zones: &zones,
                    test_mode,
                },
            )?;
            r.mark_provisioned(id, &profile, &now_iso());
            r.save(&registry)?;
            println!(
                "provisioned {} ({profile}, {} zones, test {}, seq_reserved {}, fw {})",
                fmt_id(id),
                report.zones.len(),
                if test_mode { "on" } else { "off" },
                report
                    .seq_reserved
                    .map_or("unreadable".into(), |s| s.to_string()),
                report.fw.as_deref().unwrap_or("?")
            );
        }
        Cmd::Show { port, timeout_ms } => {
            let file = beacon_sim::pty::open_serial(&port)?;
            let mut console = Console::new(file, Duration::from_millis(timeout_ms));
            let lines = console.command("show")?;
            for l in &lines {
                println!("{l}");
            }
            let r = parse_show(&lines);
            if r.provisioned != Some(true) {
                eprintln!("warning: tag is not provisioned");
            }
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("beacon-provision: {e}");
            ExitCode::FAILURE
        }
    }
}

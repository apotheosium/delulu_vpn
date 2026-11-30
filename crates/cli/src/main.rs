//! Headless helper: turn a `vless://` link into a sing-box config, validate it
//! and print what the app would do. Used for manual testing and the M0 spike.

use std::path::PathBuf;
use std::process::Command;

use clap::{Parser, Subcommand, ValueEnum};
use delulu_core::config::{build, builtin_rules, BuildInput};
use delulu_core::model::{Action, Profile, Rule, Settings};
use delulu_core::vless;

#[derive(Parser)]
#[command(name = "delulu-vpn-cli", version, about = "delulu_vpn helper")]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Parse a vless:// link and print its fields (UUID masked).
    Parse { link: String },
    /// Generate a sing-box config from a link.
    Config {
        #[arg(long)]
        link: String,
        /// Where to write the config; stdout when omitted.
        #[arg(long)]
        out: Option<PathBuf>,
        /// Local resolver for `direct` domains (default: system resolver).
        #[arg(long)]
        dns_local: Option<String>,
        /// Do not mirror direct/block domain rules into DNS rules.
        #[arg(long)]
        no_dns_split: bool,
        /// Enable IPv6 inside the tunnel.
        #[arg(long)]
        ipv6: bool,
        /// What to do with traffic that matches no rule.
        #[arg(long, value_enum, default_value_t = DefaultAction::Proxy)]
        default_action: DefaultAction,
        /// Do not add built-in presets (ru-direct, private).
        #[arg(long)]
        no_presets: bool,
        /// Clash API port.
        #[arg(long, default_value_t = 9090)]
        clash_port: u16,
        /// Clash API secret.
        #[arg(long, default_value = "")]
        clash_secret: String,
        /// Path to sing-box; when set the config is checked after writing.
        #[arg(long, env = "DELULU_VPN_SING_BOX")]
        sing_box: Option<PathBuf>,
    },
    /// Run `sing-box check` on a config file.
    Check {
        path: PathBuf,
        #[arg(long, env = "DELULU_VPN_SING_BOX")]
        sing_box: Option<PathBuf>,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum DefaultAction {
    Proxy,
    Direct,
    Block,
}

impl From<DefaultAction> for Action {
    fn from(value: DefaultAction) -> Self {
        match value {
            DefaultAction::Proxy => Action::Proxy,
            DefaultAction::Direct => Action::Direct,
            DefaultAction::Block => Action::Block,
        }
    }
}

fn main() -> std::process::ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("error: {message}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<std::process::ExitCode, String> {
    match cli.command {
        Cmd::Parse { link } => {
            let parsed = vless::parse(&link).map_err(|e| e.to_string())?;
            println!("name:         {}", parsed.name);
            println!("host:         {}", parsed.host);
            println!("port:         {}", parsed.port);
            println!("sni:          {}", parsed.sni);
            println!("fingerprint:  {}", parsed.fingerprint);
            println!("flow:         {}", parsed.flow.as_deref().unwrap_or("-"));
            println!(
                "short_id:     {}",
                if parsed.short_id.is_empty() {
                    "-"
                } else {
                    &parsed.short_id
                }
            );
            println!("uuid:         {}", mask(&parsed.uuid));
            Ok(std::process::ExitCode::SUCCESS)
        }
        Cmd::Config {
            link,
            out,
            dns_local,
            no_dns_split,
            ipv6,
            default_action,
            no_presets,
            clash_port,
            clash_secret,
            sing_box,
        } => {
            let parsed = vless::parse(&link).map_err(|e| e.to_string())?;
            let profile = Profile {
                id: "cli".into(),
                name: parsed.name.clone(),
                host: parsed.host.clone(),
                port: parsed.port,
                uuid_ref: "cli".into(),
                sni: parsed.sni.clone(),
                public_key: parsed.public_key.clone(),
                short_id: parsed.short_id.clone(),
                flow: parsed.flow.clone(),
                fingerprint: parsed.fingerprint.clone(),
                created_at: 0,
                updated_at: 0,
            };
            let settings = Settings {
                default_action: default_action.into(),
                dns_local,
                ipv6,
                clash_port,
                clash_secret,
                dns_split: !no_dns_split,
                ..Settings::default()
            };
            let rules: Vec<Rule> = if no_presets {
                Vec::new()
            } else {
                builtin_rules()
            };
            let config = build(&BuildInput {
                profile: &profile,
                uuid: &parsed.uuid,
                rules: &rules,
                settings: &settings,
            })
            .map_err(|e| e.to_string())?;
            let json = serde_json::to_string_pretty(&config).map_err(|e| e.to_string())?;

            match &out {
                Some(path) => {
                    std::fs::write(path, json + "\n")
                        .map_err(|e| format!("{}: {e}", path.display()))?;
                    println!("wrote {}", path.display());
                }
                None => println!("{json}"),
            }

            if let (Some(bin), Some(path)) = (sing_box, out) {
                check(&bin, &path)?;
                println!("sing-box check: ok");
            }
            Ok(std::process::ExitCode::SUCCESS)
        }
        Cmd::Check { path, sing_box } => {
            let bin = sing_box
                .or_else(|| std::env::var_os("DELULU_VPN_SING_BOX").map(PathBuf::from))
                .unwrap_or_else(|| PathBuf::from("sing-box"));
            check(&bin, &path)?;
            println!("sing-box check: ok");
            Ok(std::process::ExitCode::SUCCESS)
        }
    }
}

fn check(bin: &std::path::Path, config: &std::path::Path) -> Result<(), String> {
    let out = Command::new(bin)
        .args(["check", "-c"])
        .arg(config)
        .output()
        .map_err(|e| format!("cannot run {}: {e}", bin.display()))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "sing-box check failed:\n{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ))
    }
}

fn mask(uuid: &str) -> String {
    match uuid.len() {
        0..=8 => "****".into(),
        _ => format!("{}…{}", &uuid[..4], &uuid[uuid.len() - 4..]),
    }
}

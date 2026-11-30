//! Domain model shared by the daemon, the Tauri backend and the CLI.

use serde::{Deserialize, Serialize};

/// How a rule matches traffic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchType {
    /// Exact domain match.
    Domain,
    /// Domain suffix, e.g. `.ru`.
    Suffix,
    /// Substring of the domain.
    Keyword,
    /// Regular expression over the domain.
    Regex,
    /// IP network in CIDR notation.
    IpCidr,
    /// Destination port.
    Port,
    /// Executable name of the originating process.
    Process,
    /// Named rule-set (geosite-like bundle).
    RuleSet,
}

impl MatchType {
    /// The sing-box route-rule field this matcher maps to.
    pub fn sing_box_field(self) -> &'static str {
        match self {
            MatchType::Domain => "domain",
            MatchType::Suffix => "domain_suffix",
            MatchType::Keyword => "domain_keyword",
            MatchType::Regex => "domain_regex",
            MatchType::IpCidr => "ip_cidr",
            MatchType::Port => "port",
            MatchType::Process => "process_name",
            MatchType::RuleSet => "rule_set",
        }
    }

    /// Whether the matcher is domain based (and therefore mirrored into DNS rules).
    pub fn is_domain(self) -> bool {
        matches!(
            self,
            MatchType::Domain | MatchType::Suffix | MatchType::Keyword | MatchType::Regex
        )
    }
}

/// What happens to matching traffic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Send through the VPN outbound.
    #[default]
    Proxy,
    /// Send outside the tunnel.
    Direct,
    /// Drop the connection.
    Block,
}

impl Action {
    pub fn outbound(self) -> Option<&'static str> {
        match self {
            Action::Proxy => Some("proxy"),
            Action::Direct => Some("direct"),
            Action::Block => None,
        }
    }
}

/// A user rule. Rules are evaluated top-down, first match wins.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    pub id: String,
    /// `None` means the rule applies to every profile.
    pub profile_id: Option<String>,
    pub position: i64,
    pub enabled: bool,
    pub match_type: MatchType,
    pub match_value: String,
    pub action: Action,
    pub note: Option<String>,
    pub created_at: i64,
    /// Built-in presets can be disabled but not deleted.
    pub system: bool,
}

impl Rule {
    pub fn new(match_type: MatchType, match_value: impl Into<String>, action: Action) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            profile_id: None,
            position: 0,
            enabled: true,
            match_type,
            match_value: match_value.into(),
            action,
            note: None,
            created_at: 0,
            system: false,
        }
    }
}

/// A VLESS + Reality server profile. The UUID itself lives in the keyring,
/// only the reference is stored here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    /// Keyring entry reference, never the UUID itself.
    pub uuid_ref: String,
    pub sni: String,
    pub public_key: String,
    pub short_id: String,
    pub flow: Option<String>,
    pub fingerprint: String,
    pub created_at: i64,
    pub updated_at: i64,
}

/// A VLESS link parsed into its parts, secrets included. Never persisted as-is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedVless {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub uuid: String,
    pub sni: String,
    pub public_key: String,
    pub short_id: String,
    pub flow: Option<String>,
    pub fingerprint: String,
}

/// Runtime settings that shape the generated sing-box config.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Outbound used when no rule matches.
    pub default_action: Action,
    /// DoH endpoint used for proxied domains.
    pub dns_remote: String,
    /// Local resolver used for `direct` domains. `None` means the system resolver.
    pub dns_local: Option<String>,
    /// When false the tunnel carries no IPv6 and DNS answers A only.
    pub ipv6: bool,
    pub tun_mtu: u16,
    /// Loopback port for the Clash API.
    pub clash_port: u16,
    /// Shared secret for the Clash API. Generated per install.
    pub clash_secret: String,
    pub log_level: String,
    /// Mirror `direct` domain rules into DNS rules so RU domains resolve locally.
    pub dns_split: bool,
    /// Enable the nftables kill switch while connected.
    pub kill_switch: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            default_action: Action::Proxy,
            dns_remote: "https://1.1.1.1/dns-query".into(),
            dns_local: None,
            ipv6: false,
            tun_mtu: 1500,
            clash_port: 9090,
            clash_secret: String::new(),
            log_level: "warn".into(),
            dns_split: true,
            kill_switch: true,
        }
    }
}

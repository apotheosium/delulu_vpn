//! Turns profiles + rules + settings into a sing-box config.
//!
//! Target schema: sing-box 1.14.x (`route.rule[].action`, typed DNS servers,
//! `tun.dns_mode`). Golden tests in `tests/` pin the output and CI runs
//! `sing-box check` over it.

use serde::Serialize;

use crate::error::{Error, Result};
use crate::model::{Action, MatchType, Profile, Rule, Settings};

pub const PROXY_TAG: &str = "proxy";
pub const DIRECT_TAG: &str = "direct";
pub const DNS_REMOTE_TAG: &str = "dns-remote";
pub const DNS_LOCAL_TAG: &str = "dns-local";
pub const TUN_ADDRESS_V4: &str = "172.19.0.1/30";
pub const TUN_ADDRESS_V6: &str = "fdfe:dcba:9876::1/126";
/// TUN device name. The kill switch hardcodes it, so it must not be random.
pub const TUN_INTERFACE: &str = "delulu0";

#[derive(Debug, Clone, Serialize)]
pub struct Config {
    pub log: Log,
    pub dns: Dns,
    pub inbounds: Vec<Inbound>,
    pub outbounds: Vec<Outbound>,
    pub route: Route,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub experimental: Option<Experimental>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Log {
    pub level: String,
    pub timestamp: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Dns {
    pub servers: Vec<DnsServer>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<DnsRule>,
    #[serde(rename = "final")]
    pub final_: String,
    pub strategy: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum DnsServer {
    Https(HttpsDnsServer),
    Local(LocalDnsServer),
    Udp(UdpDnsServer),
}

#[derive(Debug, Clone, Serialize)]
pub struct HttpsDnsServer {
    pub tag: String,
    pub server: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server_port: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detour: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LocalDnsServer {
    pub tag: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct UdpDnsServer {
    pub tag: String,
    pub server: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server_port: Option<u16>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DnsRule {
    #[serde(flatten)]
    pub matcher: DnsMatcher,
    /// Server tag for `route`-style resolution.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    /// Set for blocking rules.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct DnsMatcher {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub domain: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub domain_suffix: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub domain_keyword: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub domain_regex: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ip_cidr: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Inbound {
    Tun(TunInbound),
    Mixed(MixedInbound),
}

#[derive(Debug, Clone, Serialize)]
pub struct TunInbound {
    pub tag: String,
    pub interface_name: String,
    pub address: Vec<String>,
    pub mtu: u16,
    pub auto_route: bool,
    pub strict_route: bool,
    pub dns_mode: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub route_exclude_address: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MixedInbound {
    pub tag: String,
    pub listen: String,
    pub listen_port: u16,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Outbound {
    Vless(VlessOutbound),
    Direct(DirectOutbound),
}

#[derive(Debug, Clone, Serialize)]
pub struct VlessOutbound {
    pub tag: String,
    pub server: String,
    pub server_port: u16,
    pub uuid: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flow: Option<String>,
    pub tls: Tls,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain_resolver: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DirectOutbound {
    pub tag: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain_resolver: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Tls {
    pub enabled: bool,
    pub server_name: String,
    pub utls: Utls,
    pub reality: Reality,
}

#[derive(Debug, Clone, Serialize)]
pub struct Utls {
    pub enabled: bool,
    pub fingerprint: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Reality {
    pub enabled: bool,
    pub public_key: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub short_id: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Route {
    pub rules: Vec<RouteRule>,
    #[serde(rename = "final")]
    pub final_: String,
    pub auto_detect_interface: bool,
    pub default_domain_resolver: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct RouteRule {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outbound: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inbound: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub domain: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub domain_suffix: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub domain_keyword: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub domain_regex: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ip_cidr: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub port: Vec<u16>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub process_name: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rule_set: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Experimental {
    pub cache_file: CacheFile,
    pub clash_api: ClashApi,
}

#[derive(Debug, Clone, Serialize)]
pub struct CacheFile {
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ClashApi {
    pub external_controller: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub secret: String,
}

/// Input for one config build.
pub struct BuildInput<'a> {
    pub profile: &'a Profile,
    /// UUID pulled from the keyring.
    pub uuid: &'a str,
    pub rules: &'a [Rule],
    pub settings: &'a Settings,
}

/// Build a full sing-box config. Profile-specific rules are emitted before
/// global ones, and each group is ordered by `position`; the first match wins.
pub fn build(input: &BuildInput<'_>) -> Result<Config> {
    let settings = input.settings;
    let mut ordered: Vec<&Rule> = input
        .rules
        .iter()
        .filter(|r| r.enabled)
        .filter(|r| {
            r.profile_id
                .as_deref()
                .is_none_or(|id| id == input.profile.id)
        })
        .collect();
    // Profile exceptions must beat global presets, otherwise a scoped rule can
    // never override e.g. the built-in `.ru -> direct` rule.
    ordered.sort_by_key(|r| (r.profile_id.is_none(), r.position, r.created_at));

    let mut route_rules = Vec::with_capacity(ordered.len() + 1);
    let mut dns_rules = Vec::new();

    for rule in &ordered {
        route_rules.push(route_rule_for(rule)?);
        if settings.dns_split && rule.match_type.is_domain() {
            match rule.action {
                Action::Direct => dns_rules.push(DnsRule {
                    matcher: matcher_for(rule)?,
                    server: Some(DNS_LOCAL_TAG.into()),
                    action: None,
                }),
                Action::Block => dns_rules.push(DnsRule {
                    matcher: matcher_for(rule)?,
                    server: None,
                    action: Some("reject".into()),
                }),
                Action::Proxy => {}
            }
        }
    }

    let final_outbound = match settings.default_action {
        Action::Direct => DIRECT_TAG,
        Action::Proxy => PROXY_TAG,
        Action::Block => {
            // `final` cannot be a reject action, so append a catch-all rule.
            route_rules.push(RouteRule {
                action: Some("reject".into()),
                ..Default::default()
            });
            PROXY_TAG
        }
    };

    let (remote_server, remote_port, remote_path) = parse_doh(&settings.dns_remote)?;
    let mut servers = vec![DnsServer::Https(HttpsDnsServer {
        tag: DNS_REMOTE_TAG.into(),
        server: remote_server,
        server_port: remote_port,
        path: remote_path,
        detour: Some(PROXY_TAG.into()),
    })];
    servers.push(match &settings.dns_local {
        Some(server) => {
            let (host, port) = split_server(server)?;
            DnsServer::Udp(UdpDnsServer {
                tag: DNS_LOCAL_TAG.into(),
                server: host,
                server_port: port,
            })
        }
        None => DnsServer::Local(LocalDnsServer {
            tag: DNS_LOCAL_TAG.into(),
        }),
    });

    let mut address = vec![TUN_ADDRESS_V4.to_string()];
    if settings.ipv6 {
        address.push(TUN_ADDRESS_V6.to_string());
    }

    Ok(Config {
        log: Log {
            level: settings.log_level.clone(),
            timestamp: true,
        },
        dns: Dns {
            servers,
            rules: dns_rules,
            final_: DNS_REMOTE_TAG.into(),
            strategy: if settings.ipv6 {
                "prefer_ipv4".into()
            } else {
                "ipv4_only".into()
            },
        },
        inbounds: vec![Inbound::Tun(TunInbound {
            tag: "tun-in".into(),
            interface_name: TUN_INTERFACE.into(),
            address,
            mtu: settings.tun_mtu,
            auto_route: true,
            strict_route: true,
            dns_mode: "hijack".into(),
            route_exclude_address: vec![
                "10.0.0.0/8".into(),
                "172.16.0.0/12".into(),
                "192.168.0.0/16".into(),
                "169.254.0.0/16".into(),
                // CGNAT range, used by Tailscale and some carrier networks.
                "100.64.0.0/10".into(),
                "fc00::/7".into(),
                "fe80::/10".into(),
            ],
        })],
        outbounds: vec![
            Outbound::Vless(VlessOutbound {
                tag: PROXY_TAG.into(),
                server: input.profile.host.clone(),
                server_port: input.profile.port,
                uuid: input.uuid.to_string(),
                flow: input.profile.flow.clone(),
                tls: Tls {
                    enabled: true,
                    server_name: input.profile.sni.clone(),
                    utls: Utls {
                        enabled: true,
                        fingerprint: input.profile.fingerprint.clone(),
                    },
                    reality: Reality {
                        enabled: true,
                        public_key: input.profile.public_key.clone(),
                        short_id: input.profile.short_id.clone(),
                    },
                },
                domain_resolver: Some(DNS_REMOTE_TAG.into()),
            }),
            Outbound::Direct(DirectOutbound {
                tag: DIRECT_TAG.into(),
                domain_resolver: Some(DNS_LOCAL_TAG.into()),
            }),
        ],
        route: Route {
            rules: route_rules,
            final_: final_outbound.into(),
            auto_detect_interface: true,
            default_domain_resolver: DNS_REMOTE_TAG.into(),
        },
        experimental: Some(Experimental {
            cache_file: CacheFile { enabled: false },
            clash_api: ClashApi {
                external_controller: format!("127.0.0.1:{}", settings.clash_port),
                secret: settings.clash_secret.clone(),
            },
        }),
    })
}

fn route_rule_for(rule: &Rule) -> Result<RouteRule> {
    let mut out = RouteRule::default();
    fill_matcher(rule, &mut out)?;
    match rule.action {
        Action::Proxy => {
            out.action = Some("route".into());
            out.outbound = Some(PROXY_TAG.into());
        }
        Action::Direct => {
            out.action = Some("route".into());
            out.outbound = Some(DIRECT_TAG.into());
        }
        Action::Block => out.action = Some("reject".into()),
    }
    Ok(out)
}

fn matcher_for(rule: &Rule) -> Result<DnsMatcher> {
    let route = route_rule_for(rule)?;
    Ok(DnsMatcher {
        domain: route.domain,
        domain_suffix: route.domain_suffix,
        domain_keyword: route.domain_keyword,
        domain_regex: route.domain_regex,
        ip_cidr: if route.ip_cidr.is_empty() {
            None
        } else {
            Some(route.ip_cidr)
        },
    })
}

fn fill_matcher(rule: &Rule, out: &mut RouteRule) -> Result<()> {
    let value = rule.match_value.trim();
    if value.is_empty() {
        return Err(Error::InvalidRule(format!(
            "rule {} has an empty value",
            rule.id
        )));
    }
    match rule.match_type {
        MatchType::Domain => out.domain.push(value.to_string()),
        MatchType::Suffix => out.domain_suffix.push(value.to_string()),
        MatchType::Keyword => out.domain_keyword.push(value.to_string()),
        MatchType::Regex => out.domain_regex.push(value.to_string()),
        MatchType::IpCidr => {
            validate_cidr(value)?;
            out.ip_cidr.push(value.to_string());
        }
        MatchType::Port => {
            let port: u16 = value
                .parse()
                .map_err(|_| Error::InvalidRule(format!("port `{value}` is not a number")))?;
            out.port.push(port);
        }
        MatchType::Process => out.process_name.push(value.to_string()),
        MatchType::RuleSet => out.rule_set.push(value.to_string()),
    }
    Ok(())
}

fn validate_cidr(value: &str) -> Result<()> {
    let (addr, prefix) = value
        .split_once('/')
        .ok_or_else(|| Error::InvalidRule(format!("`{value}` is not a CIDR")))?;
    let max = if addr.contains(':') { 128 } else { 32 };
    let prefix: u8 = prefix
        .parse()
        .map_err(|_| Error::InvalidRule(format!("`{value}` has a bad prefix")))?;
    if prefix > max {
        return Err(Error::InvalidRule(format!(
            "`{value}` prefix is larger than {max}"
        )));
    }
    Ok(())
}

/// Split `https://1.1.1.1/dns-query` into host, port and path.
fn parse_doh(url: &str) -> Result<(String, Option<u16>, Option<String>)> {
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| Error::InvalidRule(format!("DoH URL must start with https://: {url}")))?;
    let (authority, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], Some(rest[idx..].to_string())),
        None => (rest, None),
    };
    let (host, port) = split_host_port(authority)?;
    Ok((host, port, path))
}

fn split_server(value: &str) -> Result<(String, Option<u16>)> {
    let value = value.trim();
    if value.is_empty() {
        return Err(Error::InvalidRule("empty DNS server".into()));
    }
    if let Some(stripped) = value.strip_prefix('[') {
        if let Some((host, tail)) = stripped.split_once(']') {
            let port = tail
                .strip_prefix(':')
                .map(|p| p.parse::<u16>())
                .transpose()
                .map_err(|_| Error::InvalidRule(format!("bad DNS port in {value}")))?;
            return Ok((host.to_string(), port));
        }
    }
    match value.rsplit_once(':') {
        Some((host, port)) if !host.contains(':') => {
            let port = port
                .parse::<u16>()
                .map_err(|_| Error::InvalidRule(format!("bad DNS port in {value}")))?;
            Ok((host.to_string(), Some(port)))
        }
        _ => Ok((value.to_string(), None)),
    }
}

fn split_host_port(authority: &str) -> Result<(String, Option<u16>)> {
    if let Some(stripped) = authority.strip_prefix('[') {
        let (host, tail) = stripped
            .split_once(']')
            .ok_or_else(|| Error::InvalidRule(format!("bad authority {authority}")))?;
        let port = tail
            .strip_prefix(':')
            .map(|p| {
                p.parse::<u16>()
                    .map_err(|_| Error::InvalidRule(format!("bad port in {authority}")))
            })
            .transpose()?;
        return Ok((host.to_string(), port));
    }
    match authority.rsplit_once(':') {
        Some((host, port)) if !host.contains(':') => Ok((
            host.to_string(),
            Some(
                port.parse::<u16>()
                    .map_err(|_| Error::InvalidRule(format!("bad port in {authority}")))?,
            ),
        )),
        _ => Ok((authority.to_string(), None)),
    }
}

/// Built-in presets created on first launch.
pub fn builtin_rules() -> Vec<Rule> {
    let mut rules = Vec::new();
    let mut push = |mt: MatchType, value: &str, action: Action, note: &str, position: i64| {
        let mut rule = Rule::new(mt, value, action);
        rule.position = position;
        rule.note = Some(note.to_string());
        rule.system = true;
        rules.push(rule);
    };

    let mut pos = 0;
    // Private networks never go through the tunnel.
    for cidr in [
        "10.0.0.0/8",
        "172.16.0.0/12",
        "192.168.0.0/16",
        "169.254.0.0/16",
        "127.0.0.0/8",
    ] {
        push(
            MatchType::IpCidr,
            cidr,
            Action::Direct,
            "preset: private",
            pos,
        );
        pos += 1;
    }
    // RU domains resolve and connect locally (geolocation stays correct).
    for suffix in [".ru", ".su", ".xn--p1ai", ".by", ".kz"] {
        push(
            MatchType::Suffix,
            suffix,
            Action::Direct,
            "preset: ru-direct",
            pos,
        );
        pos += 1;
    }
    rules
}

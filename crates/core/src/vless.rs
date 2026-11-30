//! Parser for `vless://` share links (VLESS + Reality over TCP).
//!
//! Only what the client can actually run is accepted: `security=reality`,
//! `type=tcp`, `encryption=none`. Anything else is rejected instead of being
//! silently ignored, so a broken link never produces a half-working tunnel.

use crate::error::{Error, Result};
use crate::model::ParsedVless;

const FINGERPRINTS: &[&str] = &[
    "chrome",
    "firefox",
    "safari",
    "ios",
    "android",
    "edge",
    "360",
    "qq",
    "random",
    "randomized",
];

/// Parameters we understand. Everything else is a hard error.
const KNOWN_PARAMS: &[&str] = &[
    "type",
    "security",
    "encryption",
    "sni",
    "pbk",
    "sid",
    "fp",
    "flow",
    "spx",
    "alpn",
    "headerType",
    "allowInsecure",
];

/// Parse a `vless://uuid@host:port?security=reality&...#name` link.
pub fn parse(link: &str) -> Result<ParsedVless> {
    let rest = link.strip_prefix("vless://").ok_or(Error::NotVless)?.trim();

    // Fragment carries the human readable name.
    let (rest, fragment) = match rest.split_once('#') {
        Some((a, b)) => (a, b),
        None => (rest, ""),
    };
    let (rest, query) = match rest.split_once('?') {
        Some((a, b)) => (a, b),
        None => (rest, ""),
    };

    let (userinfo, authority) = rest.rsplit_once('@').ok_or(Error::MissingField("uuid"))?;
    let uuid = percent_decode(userinfo);
    // Strict validation also normalises casing.
    let uuid = uuid::Uuid::parse_str(&uuid)
        .map_err(|_| Error::Invalid {
            field: "uuid",
            value: uuid.clone(),
        })?
        .hyphenated()
        .to_string();

    let (host, port) = split_host_port(authority)?;
    if host.is_empty() {
        return Err(Error::MissingField("host"));
    }

    let params = parse_query(query)?;

    for key in params.keys() {
        if !KNOWN_PARAMS.contains(&key.as_str()) {
            return Err(Error::Unsupported {
                field: "parameter",
                value: key.clone(),
            });
        }
    }

    match params.get("security").map(String::as_str) {
        Some("reality") | None => {}
        Some(other) => {
            return Err(Error::Unsupported {
                field: "security",
                value: other.to_string(),
            })
        }
    }

    match params.get("type").map(String::as_str) {
        Some("tcp") | Some("") | None => {}
        Some(other) => {
            return Err(Error::Unsupported {
                field: "type",
                value: other.to_string(),
            })
        }
    }

    match params.get("encryption").map(String::as_str) {
        Some("none") | Some("") | None => {}
        Some(other) => {
            return Err(Error::Unsupported {
                field: "encryption",
                value: other.to_string(),
            })
        }
    }

    let sni = required(&params, "sni")?;
    let public_key = required(&params, "pbk")?;
    validate_public_key(&public_key)?;

    let short_id = params.get("sid").cloned().unwrap_or_default();
    if !short_id.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(Error::Invalid {
            field: "sid",
            value: short_id,
        });
    }
    if short_id.len() > 16 {
        return Err(Error::Invalid {
            field: "sid",
            value: short_id,
        });
    }

    let flow = match params.get("flow").map(String::as_str) {
        None | Some("") => None,
        Some("xtls-rprx-vision") => Some("xtls-rprx-vision".to_string()),
        Some(other) => {
            return Err(Error::Unsupported {
                field: "flow",
                value: other.to_string(),
            })
        }
    };

    let fingerprint = params
        .get("fp")
        .cloned()
        .unwrap_or_else(|| "chrome".to_string());
    if !FINGERPRINTS.contains(&fingerprint.as_str()) {
        return Err(Error::Unsupported {
            field: "fp",
            value: fingerprint,
        });
    }

    let name = percent_decode(fragment).trim().to_string();
    let name = if name.is_empty() {
        format!("{host}:{port}")
    } else {
        name
    };

    Ok(ParsedVless {
        name,
        host,
        port,
        uuid,
        sni,
        public_key,
        short_id,
        flow,
        fingerprint,
    })
}

/// Render a profile back into a share link. The UUID must come from the keyring.
pub fn to_link(profile: &crate::model::Profile, uuid: &str) -> String {
    let mut out = format!(
        "vless://{uuid}@{}:{}?security=reality&sni={}&pbk={}&fp={}&type=tcp&encryption=none",
        profile.host, profile.port, profile.sni, profile.public_key, profile.fingerprint
    );
    if !profile.short_id.is_empty() {
        out.push_str("&sid=");
        out.push_str(&profile.short_id);
    }
    if let Some(flow) = &profile.flow {
        out.push_str("&flow=");
        out.push_str(flow);
    }
    out.push('#');
    out.push_str(&profile.name);
    out
}

fn required(
    params: &std::collections::BTreeMap<String, String>,
    key: &'static str,
) -> Result<String> {
    match params.get(key) {
        Some(value) if !value.is_empty() => Ok(value.clone()),
        _ => Err(Error::MissingField(key)),
    }
}

fn validate_public_key(key: &str) -> Result<()> {
    let (key, _) = key.split_once('=').unwrap_or((key, ""));
    let decoded = base64url_decode(key);
    match decoded {
        Some(bytes) if bytes.len() == 32 => Ok(()),
        _ => Err(Error::Invalid {
            field: "pbk",
            value: key.to_string(),
        }),
    }
}

fn split_host_port(authority: &str) -> Result<(String, u16)> {
    let (host, port) = if let Some(stripped) = authority.strip_prefix('[') {
        let (host, tail) = stripped.split_once(']').ok_or(Error::Invalid {
            field: "host",
            value: authority.to_string(),
        })?;
        let port = tail.strip_prefix(':').ok_or(Error::MissingField("port"))?;
        (host.to_string(), port)
    } else {
        let (host, port) = authority
            .rsplit_once(':')
            .ok_or(Error::MissingField("port"))?;
        if host.contains(':') {
            return Err(Error::Invalid {
                field: "host",
                value: authority.to_string(),
            });
        }
        (host.to_string(), port)
    };

    if host.is_empty() {
        return Err(Error::MissingField("host"));
    }
    let port: u16 = port.parse().map_err(|_| Error::Invalid {
        field: "port",
        value: port.to_string(),
    })?;
    if port == 0 {
        return Err(Error::Invalid {
            field: "port",
            value: "0".into(),
        });
    }
    Ok((host, port))
}

fn parse_query(query: &str) -> Result<std::collections::BTreeMap<String, String>> {
    let mut params = std::collections::BTreeMap::new();
    for pair in query.split('&').filter(|p| !p.is_empty()) {
        let (key, value) = match pair.split_once('=') {
            Some((k, v)) => (k, v),
            None => (pair, ""),
        };
        params.insert(key.to_string(), percent_decode(value));
    }
    Ok(params)
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push(hi << 4 | lo);
                i += 3;
                continue;
            }
        }
        if bytes[i] == b'+' {
            out.push(b' ');
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn base64url_decode(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits = 0;
    for c in input.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            b'=' => break,
            _ => return None,
        } as u32;
        buf = (buf << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const UUID: &str = "b831381d-6324-4d53-ad4f-8cda48b30811";
    // 32 zero bytes in base64url.
    const PBK: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

    fn link(extra: &str) -> String {
        format!("vless://{UUID}@nl.example.com:443?security=reality&sni=www.microsoft.com&pbk={PBK}&sid=ab12&type=tcp&encryption=none&fp=chrome{extra}#Test%20Node")
    }

    #[test]
    fn parses_full_link() {
        let p = parse(&link("")).unwrap();
        assert_eq!(p.uuid, UUID);
        assert_eq!(p.host, "nl.example.com");
        assert_eq!(p.port, 443);
        assert_eq!(p.sni, "www.microsoft.com");
        assert_eq!(p.public_key, PBK);
        assert_eq!(p.short_id, "ab12");
        assert_eq!(p.flow, None);
        assert_eq!(p.fingerprint, "chrome");
        assert_eq!(p.name, "Test Node");
    }

    #[test]
    fn accepts_vision_flow_and_ipv6() {
        let l = link("&flow=xtls-rprx-vision").replace("nl.example.com", "[2a01:4f8::1]");
        let p = parse(&l).unwrap();
        assert_eq!(p.host, "2a01:4f8::1");
        assert_eq!(p.flow.as_deref(), Some("xtls-rprx-vision"));
    }

    #[test]
    fn missing_pbk_is_an_error() {
        let l = format!("vless://{UUID}@h:443?security=reality&sni=x.com");
        assert_eq!(parse(&l), Err(Error::MissingField("pbk")));
    }

    #[test]
    fn rejects_ws_transport() {
        let l = link("&type=ws");
        assert_eq!(
            parse(&l),
            Err(Error::Unsupported {
                field: "type",
                value: "ws".into()
            })
        );
    }

    #[test]
    fn rejects_unknown_parameter() {
        let l = link("&foo=bar");
        assert_eq!(
            parse(&l),
            Err(Error::Unsupported {
                field: "parameter",
                value: "foo".into()
            })
        );
    }

    #[test]
    fn rejects_bad_uuid() {
        let l = link("").replace(UUID, "not-a-uuid");
        assert!(matches!(
            parse(&l),
            Err(Error::Invalid { field: "uuid", .. })
        ));
    }

    #[test]
    fn rejects_short_public_key() {
        let l = link("").replace(PBK, "AAAA");
        assert!(matches!(
            parse(&l),
            Err(Error::Invalid { field: "pbk", .. })
        ));
    }

    #[test]
    fn defaults_fingerprint_to_chrome() {
        let l = link("").replace("&fp=chrome", "");
        assert_eq!(parse(&l).unwrap().fingerprint, "chrome");
    }

    #[test]
    fn name_defaults_to_host_port() {
        let l = link("").split('#').next().unwrap().to_string();
        assert_eq!(parse(&l).unwrap().name, "nl.example.com:443");
    }

    #[test]
    fn roundtrip_link() {
        let profile = crate::model::Profile {
            id: "p".into(),
            name: "Test Node".into(),
            host: "nl.example.com".into(),
            port: 443,
            uuid_ref: "ref".into(),
            sni: "www.microsoft.com".into(),
            public_key: PBK.into(),
            short_id: "ab12".into(),
            flow: None,
            fingerprint: "chrome".into(),
            created_at: 0,
            updated_at: 0,
        };
        let parsed = parse(&to_link(&profile, UUID)).unwrap();
        assert_eq!(parsed.host, profile.host);
        assert_eq!(parsed.name, profile.name);
        assert_eq!(parsed.public_key, profile.public_key);
    }
}

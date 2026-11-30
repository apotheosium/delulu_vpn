//! Golden tests for the generated sing-box config.
//!
//! Run with `UPDATE_GOLDEN=1 cargo test -p delulu-core` to regenerate the
//! expected files after an intentional change, then review the diff.

use std::path::{Path, PathBuf};

use delulu_core::config::{build, builtin_rules, BuildInput};
use delulu_core::model::{Action, MatchType, Profile, Rule, Settings};
use serde_json::Value;

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn profile() -> Profile {
    Profile {
        id: "p1".into(),
        name: "NL".into(),
        host: "203.0.113.10".into(),
        port: 443,
        uuid_ref: "keyring:p1".into(),
        sni: "www.microsoft.com".into(),
        public_key: "jNXHt1yRo0vDuchQlIP6Z0ZvjT3KtzVI-T4E7RoLJS0".into(),
        short_id: "ab12".into(),
        flow: Some("xtls-rprx-vision".into()),
        fingerprint: "chrome".into(),
        created_at: 0,
        updated_at: 0,
    }
}

const UUID: &str = "b831381d-6324-4d53-ad4f-8cda48b30811";

fn rules() -> Vec<Rule> {
    let mut rules = builtin_rules();
    let mut user = Rule::new(MatchType::Domain, "example.com", Action::Proxy);
    user.position = 100;
    user.note = Some("user".into());
    rules.push(user);
    let mut ads = Rule::new(MatchType::Suffix, ".doubleclick.net", Action::Block);
    ads.position = 101;
    rules.push(ads);
    let mut port = Rule::new(MatchType::Port, "8080", Action::Direct);
    port.position = 102;
    rules.push(port);
    rules.sort_by_key(|r| r.position);
    rules
}

fn settings() -> Settings {
    Settings {
        clash_secret: "test-secret".into(),
        ..Settings::default()
    }
}

fn build_value(settings: &Settings, rules: &[Rule]) -> Value {
    let cfg = build(&BuildInput {
        profile: &profile(),
        uuid: UUID,
        rules,
        settings,
    })
    .expect("config builds");
    serde_json::to_value(cfg).unwrap()
}

fn check_golden(name: &str, value: &Value) {
    let path = workspace_root().join("resources/golden").join(name);
    let rendered = serde_json::to_string_pretty(value).unwrap() + "\n";
    if std::env::var("UPDATE_GOLDEN").is_ok() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &rendered).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_else(|_| {
        panic!(
            "missing golden file {} (run UPDATE_GOLDEN=1)",
            path.display()
        )
    });
    assert_eq!(rendered, expected, "golden mismatch in {}", path.display());
}

#[test]
fn golden_default_config() {
    check_golden("m0-default.json", &build_value(&settings(), &rules()));
}

#[test]
fn golden_block_default() {
    let settings = Settings {
        default_action: Action::Block,
        dns_local: Some("77.88.8.8".into()),
        ipv6: true,
        ..settings()
    };
    check_golden("m0-block-default.json", &build_value(&settings, &rules()));
}

#[test]
fn ipv6_disabled_has_no_v6_address() {
    let value = build_value(&settings(), &rules());
    let address = value["inbounds"][0]["address"].as_array().unwrap();
    assert_eq!(address.len(), 1);
    assert_eq!(value["dns"]["strategy"], "ipv4_only");
}

#[test]
fn dns_split_mirrors_direct_and_block_rules() {
    let value = build_value(&settings(), &rules());
    let dns_rules = value["dns"]["rules"].as_array().unwrap();
    assert!(dns_rules
        .iter()
        .any(|r| r["server"] == "dns-local" && r["domain_suffix"][0] == ".ru"));
    assert!(dns_rules
        .iter()
        .any(|r| r["action"] == "reject" && r["domain_suffix"][0] == ".doubleclick.net"));
}

#[test]
fn profile_rules_precede_global_rules() {
    let mut exception = Rule::new(MatchType::Suffix, ".ru", Action::Proxy);
    exception.profile_id = Some("p1".into());
    exception.position = 999;

    let mut rules = rules();
    rules.push(exception);
    let value = build_value(&settings(), &rules);
    let route_rules = value["route"]["rules"].as_array().unwrap();

    // The scoped exception is emitted first even though its position is last.
    assert_eq!(route_rules[0]["domain_suffix"][0], ".ru");
    assert_eq!(route_rules[0]["outbound"], "proxy");
    // The global preset for the same suffix is still there, later.
    assert!(route_rules[1..]
        .iter()
        .any(|r| r["domain_suffix"][0] == ".ru" && r["outbound"] == "direct"));
}

#[test]
fn rules_of_other_profiles_are_ignored() {
    let mut foreign = Rule::new(MatchType::Domain, "secret.example", Action::Proxy);
    foreign.profile_id = Some("another-profile".into());
    let mut rules = rules();
    rules.push(foreign);
    let value = build_value(&settings(), &rules);
    let rendered = serde_json::to_string(&value).unwrap();
    assert!(!rendered.contains("secret.example"));
}

#[test]
fn rejects_invalid_rule_values() {
    let mut bad = Rule::new(MatchType::Port, "not-a-port", Action::Proxy);
    bad.position = 1;
    let err = build(&BuildInput {
        profile: &profile(),
        uuid: UUID,
        rules: &[bad],
        settings: &settings(),
    });
    assert!(err.is_err());
}

#[test]
fn golden_config_passes_sing_box_check() {
    let bin = workspace_root().join("resources/bin/sing-box");
    if !bin.exists() {
        eprintln!("sing-box binary not found, skipping");
        return;
    }
    let value = build_value(&settings(), &rules());
    let dir = std::env::temp_dir().join("delulu-golden-check");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.json");
    std::fs::write(&path, serde_json::to_vec_pretty(&value).unwrap()).unwrap();
    let out = std::process::Command::new(&bin)
        .args(["check", "-c"])
        .arg(&path)
        .output()
        .expect("sing-box runs");
    assert!(
        out.status.success(),
        "sing-box check failed:\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

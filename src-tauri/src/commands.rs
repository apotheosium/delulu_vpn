//! Tauri commands exposed to the React frontend.
//!
//! Store access is synchronous (`Mutex<Store>` inside [`AppState`]); only the
//! commands that need the daemon are `async`. No command holds the store lock
//! across an `await`, and no command panics: every failure becomes a `String`
//! that the UI shows verbatim.

use delulu_core::config::BuildInput;
use delulu_core::model::{Action, MatchType, Profile, Rule, Settings};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::daemon;
use crate::state::AppState;

// ---------------------------------------------------------------------------
// DTOs
// ---------------------------------------------------------------------------

/// Tunnel status plus the profile the UI should show as selected.
#[derive(Debug, Clone, Serialize)]
pub struct StatusDto {
    pub state: String,
    pub pid: u32,
    pub since: i64,
    pub last_error: String,
    pub profile: Option<ProfileDto>,
}

/// A profile as shown in the UI. The secret UUID never leaves the keyring.
#[derive(Debug, Clone, Serialize)]
pub struct ProfileDto {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub sni: String,
    pub public_key: String,
    pub short_id: String,
    pub flow: Option<String>,
    pub fingerprint: String,
    pub created_at: i64,
    pub updated_at: i64,
}

/// A routing rule. Enums are plain strings so the UI can round-trip them.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuleDto {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub profile_id: Option<String>,
    #[serde(default)]
    pub position: i64,
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub match_type: String,
    pub match_value: String,
    pub action: String,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub system: bool,
}

/// Settings exposed in the Settings tab.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsDto {
    pub default_action: String,
    pub dns_remote: String,
    pub dns_local: Option<String>,
    pub ipv6: bool,
    pub tun_mtu: u16,
    pub clash_port: u16,
    /// Generated per install; preserved when the UI sends an empty value.
    pub clash_secret: String,
    pub log_level: String,
    pub dns_split: bool,
    pub kill_switch: bool,
}

fn default_true() -> bool {
    true
}

// ---------------------------------------------------------------------------
// Conversions
// ---------------------------------------------------------------------------

fn match_type_to_str(value: MatchType) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().map(str::to_string))
        .unwrap_or_else(|| "domain".to_string())
}

fn match_type_from_str(value: &str) -> Result<MatchType, String> {
    serde_json::from_value::<MatchType>(serde_json::Value::String(value.to_string()))
        .map_err(|_| format!("unknown match type `{value}`"))
}

fn action_to_str(value: Action) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().map(str::to_string))
        .unwrap_or_else(|| "proxy".to_string())
}

fn action_from_str(value: &str) -> Result<Action, String> {
    serde_json::from_value::<Action>(serde_json::Value::String(value.to_string()))
        .map_err(|_| format!("unknown action `{value}`"))
}

impl From<&Profile> for ProfileDto {
    fn from(profile: &Profile) -> Self {
        Self {
            id: profile.id.clone(),
            name: profile.name.clone(),
            host: profile.host.clone(),
            port: profile.port,
            sni: profile.sni.clone(),
            public_key: profile.public_key.clone(),
            short_id: profile.short_id.clone(),
            flow: profile.flow.clone(),
            fingerprint: profile.fingerprint.clone(),
            created_at: profile.created_at,
            updated_at: profile.updated_at,
        }
    }
}

impl From<&Rule> for RuleDto {
    fn from(rule: &Rule) -> Self {
        Self {
            id: rule.id.clone(),
            profile_id: rule.profile_id.clone(),
            position: rule.position,
            enabled: rule.enabled,
            match_type: match_type_to_str(rule.match_type),
            match_value: rule.match_value.clone(),
            action: action_to_str(rule.action),
            note: rule.note.clone(),
            created_at: rule.created_at,
            system: rule.system,
        }
    }
}

impl From<&Settings> for SettingsDto {
    fn from(settings: &Settings) -> Self {
        Self {
            default_action: action_to_str(settings.default_action),
            dns_remote: settings.dns_remote.clone(),
            dns_local: settings.dns_local.clone(),
            ipv6: settings.ipv6,
            tun_mtu: settings.tun_mtu,
            clash_port: settings.clash_port,
            clash_secret: settings.clash_secret.clone(),
            log_level: settings.log_level.clone(),
            dns_split: settings.dns_split,
            kill_switch: settings.kill_switch,
        }
    }
}

fn settings_from_dto(dto: &SettingsDto, current: &Settings) -> Result<Settings, String> {
    if dto.tun_mtu == 0 {
        return Err("MTU must be greater than zero".to_string());
    }
    if dto.clash_port == 0 {
        return Err("Clash API port must be greater than zero".to_string());
    }
    if !dto.dns_remote.starts_with("https://") {
        return Err("the remote DNS must be a DoH URL starting with https://".to_string());
    }
    let dns_local = dto
        .dns_local
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let clash_secret = if dto.clash_secret.trim().is_empty() {
        current.clash_secret.clone()
    } else {
        dto.clash_secret.trim().to_string()
    };
    Ok(Settings {
        default_action: action_from_str(&dto.default_action)?,
        dns_remote: dto.dns_remote.trim().to_string(),
        dns_local,
        ipv6: dto.ipv6,
        tun_mtu: dto.tun_mtu,
        clash_port: dto.clash_port,
        clash_secret,
        log_level: dto.log_level.trim().to_string(),
        dns_split: dto.dns_split,
        kill_switch: dto.kill_switch,
    })
}

fn db_error(err: delulu_core::Error) -> String {
    err.to_string()
}

fn now_unix() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Status
// ---------------------------------------------------------------------------

/// Current tunnel state. Read-only: the daemon does not prompt for polkit.
#[tauri::command]
pub async fn status(app: AppHandle) -> Result<StatusDto, String> {
    let daemon_status = daemon::status().await?;
    let state = app.state::<AppState>();
    let profile = state.with_store(|store| {
        let id = store.get_setting("last_profile_id").map_err(db_error)?;
        match id {
            Some(id) if !id.is_empty() => Ok(store
                .profile(&id)
                .map_err(db_error)?
                .as_ref()
                .map(ProfileDto::from)),
            _ => Ok(None),
        }
    })?;
    Ok(StatusDto {
        state: daemon_status.state,
        pid: daemon_status.pid,
        since: i64::try_from(daemon_status.since).unwrap_or(i64::MAX),
        last_error: daemon_status.last_error,
        profile,
    })
}

// ---------------------------------------------------------------------------
// Profiles
// ---------------------------------------------------------------------------

/// All stored profiles, newest last. Never includes the VLESS UUID.
#[tauri::command]
pub fn list_profiles(state: State<'_, AppState>) -> Result<Vec<ProfileDto>, String> {
    state.with_store(|store| {
        Ok(store
            .profiles()
            .map_err(db_error)?
            .iter()
            .map(ProfileDto::from)
            .collect())
    })
}

/// Parse a `vless://` link, store the UUID in the keyring and the profile in SQLite.
#[tauri::command]
pub fn import_profile(state: State<'_, AppState>, link: String) -> Result<ProfileDto, String> {
    let parsed = delulu_core::vless::parse(link.trim()).map_err(|err| err.to_string())?;
    let id = uuid::Uuid::new_v4().to_string();
    let now = now_unix();

    state.keyring_set(&id, &parsed.uuid)?;

    let profile = Profile {
        id: id.clone(),
        name: parsed.name,
        host: parsed.host,
        port: parsed.port,
        uuid_ref: id,
        sni: parsed.sni,
        public_key: parsed.public_key,
        short_id: parsed.short_id,
        flow: parsed.flow,
        fingerprint: parsed.fingerprint,
        created_at: now,
        updated_at: now,
    };

    if let Err(err) = state.with_store(|store| store.insert_profile(&profile).map_err(db_error)) {
        // Do not leave an orphaned secret behind.
        if let Err(cleanup) = state.keyring_delete(&profile.id) {
            eprintln!("[delulu] cannot roll back keyring entry: {cleanup}");
        }
        return Err(err);
    }
    Ok(ProfileDto::from(&profile))
}

/// Delete a profile and its keyring entry.
#[tauri::command]
pub fn delete_profile(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let profile = state.with_store(|store| store.profile(&id).map_err(db_error))?;
    if let Some(profile) = &profile {
        // Best effort: a missing keyring entry must not block deleting the profile.
        if let Err(err) = state.keyring_delete(&profile.uuid_ref) {
            eprintln!(
                "[delulu] cannot delete keyring entry for {}: {err}",
                profile.id
            );
        }
    }
    state.with_store(|store| {
        store.delete_profile(&id).map_err(db_error)?;
        let last = store.get_setting("last_profile_id").map_err(db_error)?;
        if last.as_deref() == Some(id.as_str()) {
            store.set_setting("last_profile_id", "").map_err(db_error)?;
        }
        Ok(())
    })
}

// ---------------------------------------------------------------------------
// Tunnel
// ---------------------------------------------------------------------------

/// Build the exact config for a profile, together with the secret used to build it.
fn build_config(state: &AppState, profile_id: &str) -> Result<(String, String, Profile), String> {
    let (profile, rules, settings) = state.with_store(|store| {
        let profile = store
            .profile(profile_id)
            .map_err(db_error)?
            .ok_or_else(|| format!("profile `{profile_id}` not found"))?;
        Ok((
            profile,
            store.rules().map_err(db_error)?,
            store.settings().map_err(db_error)?,
        ))
    })?;

    let uuid = state.keyring_get(&profile.uuid_ref)?;
    let config = delulu_core::config::build(&BuildInput {
        profile: &profile,
        uuid: &uuid,
        rules: &rules,
        settings: &settings,
    })
    .map_err(|err| err.to_string())?;
    let json = serde_json::to_string(&config)
        .map_err(|err| format!("cannot serialize the sing-box config: {err}"))?;
    Ok((json, uuid, profile))
}

async fn read_status_for(profile: Option<Profile>) -> Result<StatusDto, String> {
    let daemon_status = daemon::status().await?;
    Ok(StatusDto {
        state: daemon_status.state,
        pid: daemon_status.pid,
        since: i64::try_from(daemon_status.since).unwrap_or(i64::MAX),
        last_error: daemon_status.last_error,
        profile: profile.as_ref().map(ProfileDto::from),
    })
}

/// Connect using the given profile. Shared by the command and the tray menu.
pub async fn connect_inner(
    app: &AppHandle,
    profile_id: &str,
    kill_switch: bool,
) -> Result<StatusDto, String> {
    let state = app.state::<AppState>();
    let (json, _, profile) = build_config(&state, profile_id)?;

    let state_name = daemon::connect(&json, kill_switch).await?;

    // Remember the selection and mirror the kill-switch choice into settings.
    if let Err(err) = state.with_store(|store| {
        store
            .set_setting("last_profile_id", profile_id)
            .map_err(db_error)?;
        let mut settings = store.settings().map_err(db_error)?;
        settings.kill_switch = kill_switch;
        store.save_settings(&settings).map_err(db_error)
    }) {
        eprintln!("[delulu] cannot persist the selected profile: {err}");
    }

    let mut dto = read_status_for(Some(profile)).await?;
    // The signal may not have arrived yet; trust the method's return value.
    dto.state = state_name;
    Ok(dto)
}

/// Connect the tunnel through the selected profile.
#[tauri::command]
pub async fn connect(
    app: AppHandle,
    profile_id: String,
    kill_switch: bool,
) -> Result<StatusDto, String> {
    connect_inner(&app, &profile_id, kill_switch).await
}

/// Stop the tunnel and drop the kill switch.
pub async fn disconnect_inner(app: &AppHandle) -> Result<StatusDto, String> {
    let state = app.state::<AppState>();
    let profile = state.with_store(|store| {
        let id = store.get_setting("last_profile_id").map_err(db_error)?;
        match id {
            Some(id) if !id.is_empty() => Ok(store.profile(&id).map_err(db_error)?),
            _ => Ok(None),
        }
    })?;
    let state_name = daemon::disconnect().await?;
    let mut dto = read_status_for(profile).await?;
    dto.state = state_name;
    Ok(dto)
}

/// Stop the tunnel.
#[tauri::command]
pub async fn disconnect(app: AppHandle) -> Result<StatusDto, String> {
    disconnect_inner(&app).await
}

/// The exact JSON that `connect` would send, with the UUID redacted.
#[tauri::command]
pub fn preview_config(state: State<'_, AppState>, profile_id: String) -> Result<String, String> {
    let (json, uuid, _) = build_config(&state, &profile_id)?;
    Ok(json.replace(&uuid, "<redacted>"))
}

// ---------------------------------------------------------------------------
// Rules
// ---------------------------------------------------------------------------

/// All rules in evaluation order.
#[tauri::command]
pub fn list_rules(state: State<'_, AppState>) -> Result<Vec<RuleDto>, String> {
    state.with_store(|store| {
        Ok(store
            .rules()
            .map_err(db_error)?
            .iter()
            .map(RuleDto::from)
            .collect())
    })
}

/// Insert a new rule (empty `id`) or update an existing one.
#[tauri::command]
pub fn save_rule(state: State<'_, AppState>, rule: RuleDto) -> Result<RuleDto, String> {
    let match_type = match_type_from_str(&rule.match_type)?;
    let action = action_from_str(&rule.action)?;
    if rule.match_value.trim().is_empty() {
        return Err("rule value must not be empty".to_string());
    }
    if rule.match_type == "port" && rule.match_value.trim().parse::<u16>().is_err() {
        return Err(format!("`{}` is not a valid port", rule.match_value.trim()));
    }

    state.with_store(|store| {
        let now = now_unix();
        let existing = if rule.id.is_empty() {
            None
        } else {
            store
                .rules()
                .map_err(db_error)?
                .into_iter()
                .find(|stored| stored.id == rule.id)
        };

        let mut stored = Rule {
            id: if rule.id.is_empty() {
                uuid::Uuid::new_v4().to_string()
            } else {
                rule.id.clone()
            },
            profile_id: rule.profile_id.clone(),
            position: rule.position,
            enabled: rule.enabled,
            match_type,
            match_value: rule.match_value.trim().to_string(),
            action,
            note: rule.note.clone(),
            created_at: rule.created_at,
            system: false,
        };

        match existing {
            Some(previous) => {
                // System flags are owned by the store, not by the UI.
                stored.system = previous.system;
                if stored.position < 0 {
                    stored.position = previous.position;
                }
                if stored.created_at == 0 {
                    stored.created_at = previous.created_at;
                }
                store.update_rule(&stored).map_err(db_error)?;
            }
            None => {
                if stored.position < 0 {
                    stored.position = 0;
                }
                if stored.position == 0 {
                    let max = store
                        .rules()
                        .map_err(db_error)?
                        .iter()
                        .map(|rule| rule.position)
                        .max()
                        .unwrap_or(-1);
                    stored.position = max + 1;
                }
                if stored.created_at == 0 {
                    stored.created_at = now;
                }
                store.insert_rule(&stored).map_err(db_error)?;
            }
        }
        Ok(RuleDto::from(&stored))
    })
}

/// Delete a user rule. Built-in presets are rejected by the store.
#[tauri::command]
pub fn delete_rule(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.with_store(|store| {
        let deleted = store.delete_rule(&id).map_err(db_error)?;
        if deleted {
            Ok(())
        } else {
            Err(format!("rule `{id}` not found"))
        }
    })
}

/// Rewrite rule positions to match `ids` (top to bottom).
#[tauri::command]
pub fn reorder_rules(state: State<'_, AppState>, ids: Vec<String>) -> Result<(), String> {
    state.with_store(|store| store.reorder_rules(&ids).map_err(db_error))
}

/// Find the first enabled rule that would match a domain (and optional process).
///
/// Matchers implemented locally: exact `domain`, `suffix` via `ends_with`,
/// `keyword` via `contains`, and `process` against the executable name.
/// `regex`, `ip_cidr`, `port` and `rule_set` are **not** evaluated here because
/// they require the sing-box routing engine; they are skipped, so a domain that
/// only matches such a rule returns `None` instead of a misleading answer.
#[tauri::command]
pub fn test_rule(
    state: State<'_, AppState>,
    domain: String,
    process: Option<String>,
) -> Result<Option<RuleDto>, String> {
    let domain = domain.trim().to_ascii_lowercase();
    if domain.is_empty() {
        return Err("enter a domain to test".to_string());
    }
    let rules = state.with_store(|store| store.rules().map_err(db_error))?;
    Ok(rules
        .iter()
        .filter(|rule| rule.enabled)
        .find(|rule| rule_matches(rule, &domain, process.as_deref()))
        .map(RuleDto::from))
}

fn rule_matches(rule: &Rule, domain: &str, process: Option<&str>) -> bool {
    let value = rule.match_value.trim();
    if value.is_empty() {
        return false;
    }
    match rule.match_type {
        MatchType::Domain => domain.eq_ignore_ascii_case(value),
        MatchType::Suffix => domain.ends_with(&value.to_ascii_lowercase()),
        MatchType::Keyword => domain.contains(&value.to_ascii_lowercase()),
        MatchType::Process => process.is_some_and(|name| name.eq_ignore_ascii_case(value)),
        MatchType::Regex | MatchType::IpCidr | MatchType::Port | MatchType::RuleSet => false,
    }
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

/// Read settings, generating the Clash API secret on first use.
#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<SettingsDto, String> {
    state.with_store(|store| {
        let mut settings = store.settings().map_err(db_error)?;
        if settings.clash_secret.trim().is_empty() {
            settings.clash_secret = uuid::Uuid::new_v4().to_string();
            store.save_settings(&settings).map_err(db_error)?;
        }
        Ok(SettingsDto::from(&settings))
    })
}

/// Persist settings and return the stored result.
#[tauri::command]
pub fn save_settings(
    state: State<'_, AppState>,
    settings: SettingsDto,
) -> Result<SettingsDto, String> {
    state.with_store(|store| {
        let current = store.settings().map_err(db_error)?;
        let mut next = settings_from_dto(&settings, &current)?;
        if next.clash_secret.trim().is_empty() {
            next.clash_secret = if current.clash_secret.trim().is_empty() {
                uuid::Uuid::new_v4().to_string()
            } else {
                current.clash_secret
            };
        }
        store.save_settings(&next).map_err(db_error)?;
        Ok(SettingsDto::from(&next))
    })
}

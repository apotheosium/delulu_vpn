//! Tauri commands exposed to the React frontend.
//!
//! Store access is synchronous (`Mutex<Store>` inside [`AppState`]); only the
//! commands that need the daemon are `async`. No command holds the store lock
//! across an `await`, and no command panics: every failure becomes a `String`
//! that the UI shows verbatim.

use delulu_core::config::BuildInput;
use delulu_core::model::{Action, MatchType, Profile, Rule, Settings};
use delulu_core::store::Store;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::daemon;
use crate::state::{active_profile_id, AppState};

/// Longest accepted profile name, in characters.
const MAX_PROFILE_NAME: usize = 64;
/// Message shown when connect/preview is called without any profile.
const NO_PROFILE_MESSAGE: &str = "Сначала добавьте профиль.";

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

/// Trim and validate a user supplied profile name.
fn normalize_profile_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Имя профиля не может быть пустым.".to_string());
    }
    if name.chars().count() > MAX_PROFILE_NAME {
        return Err(format!(
            "Имя профиля должно быть не длиннее {MAX_PROFILE_NAME} символов."
        ));
    }
    Ok(name.to_string())
}

/// Resolve an explicit profile id or fall back to the active profile.
fn resolve_profile_id(requested: Option<&str>, active: Option<&str>) -> Result<String, String> {
    requested
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .or(active)
        .map(str::to_string)
        .ok_or_else(|| NO_PROFILE_MESSAGE.to_string())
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
        let Some(id) = active_profile_id(store) else {
            return Ok(None);
        };
        Ok(store
            .profile(&id)
            .map_err(db_error)?
            .as_ref()
            .map(ProfileDto::from))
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
///
/// A non-empty `name` from the import form overrides the name embedded in the link.
#[tauri::command]
pub fn import_profile(
    state: State<'_, AppState>,
    link: String,
    name: Option<String>,
) -> Result<ProfileDto, String> {
    let parsed = delulu_core::vless::parse(link.trim()).map_err(|err| err.to_string())?;
    let name = match name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
    {
        Some(name) => normalize_profile_name(name)?,
        None => parsed.name,
    };
    let id = uuid::Uuid::new_v4().to_string();
    let now = now_unix();

    state.keyring_set(&id, &parsed.uuid)?;

    let profile = Profile {
        id: id.clone(),
        name,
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
    // The first profile becomes the active one, so the dashboard is usable
    // straight after the import.
    let _ = state.with_store(|store| {
        if active_profile_id(store).is_none() {
            crate::state::set_active_profile(store, Some(&profile.id))?;
        }
        Ok(())
    });
    Ok(ProfileDto::from(&profile))
}

/// Rename a stored profile. The name is trimmed and limited to 64 characters.
#[tauri::command]
pub fn rename_profile(
    state: State<'_, AppState>,
    id: String,
    name: String,
) -> Result<ProfileDto, String> {
    let name = normalize_profile_name(&name)?;
    state.with_store(|store| {
        let mut profile = store
            .profile(&id)
            .map_err(db_error)?
            .ok_or_else(|| format!("profile `{id}` not found"))?;
        profile.name = name;
        profile.updated_at = now_unix();
        store.update_profile(&profile).map_err(db_error)?;
        Ok(ProfileDto::from(&profile))
    })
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
        let was_active = active_profile_id(store).as_deref() == Some(id.as_str());
        store.delete_profile(&id).map_err(db_error)?;
        let last = store.get_setting("last_profile_id").map_err(db_error)?;
        if last.as_deref() == Some(id.as_str()) {
            store.set_setting("last_profile_id", "").map_err(db_error)?;
        }
        if was_active {
            crate::state::set_active_profile(store, None)?;
        }
        Ok(())
    })
}

/// Select the profile used by default. `None` clears the selection.
#[tauri::command]
pub fn set_active_profile(
    state: State<'_, AppState>,
    id: Option<String>,
) -> Result<Option<ProfileDto>, String> {
    state.with_store(|store| {
        crate::state::set_active_profile(store, id.as_deref())?;
        match id.as_deref().map(str::trim).filter(|id| !id.is_empty()) {
            Some(id) => Ok(store
                .profile(id)
                .map_err(db_error)?
                .as_ref()
                .map(ProfileDto::from)),
            None => Ok(None),
        }
    })
}

/// The currently selected profile, if any.
#[tauri::command]
pub fn active_profile(state: State<'_, AppState>) -> Result<Option<ProfileDto>, String> {
    state.with_store(|store| {
        let Some(id) = active_profile_id(store) else {
            return Ok(None);
        };
        Ok(store
            .profile(&id)
            .map_err(db_error)?
            .as_ref()
            .map(ProfileDto::from))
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
        crate::state::set_active_profile(store, Some(profile_id))?;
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

/// Connect the tunnel through the given profile, or the active one when omitted.
#[tauri::command]
pub async fn connect(
    app: AppHandle,
    profile_id: Option<String>,
    kill_switch: bool,
) -> Result<StatusDto, String> {
    let state = app.state::<AppState>();
    let resolved = state.with_store(|store| {
        let active = active_profile_id(store);
        resolve_profile_id(profile_id.as_deref(), active.as_deref())
    })?;
    connect_inner(&app, &resolved, kill_switch).await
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
pub fn preview_config(
    state: State<'_, AppState>,
    profile_id: Option<String>,
) -> Result<String, String> {
    let resolved = state.with_store(|store| {
        let active = active_profile_id(store);
        resolve_profile_id(profile_id.as_deref(), active.as_deref())
    })?;
    let (json, uuid, _) = build_config(&state, &resolved)?;
    Ok(json.replace(&uuid, "<redacted>"))
}

// ---------------------------------------------------------------------------
// Rules
// ---------------------------------------------------------------------------

/// Fetch all rules in config order: scoped first, then global, each by position.
fn applicable_rules(rules: &[Rule], profile_id: Option<&str>) -> Vec<Rule> {
    let mut rules: Vec<Rule> = rules
        .iter()
        .filter(|rule| match profile_id {
            None => rule.profile_id.is_none(),
            Some(id) => rule.profile_id.as_deref().is_none_or(|owner| owner == id),
        })
        .cloned()
        .collect();
    rules.sort_by_key(|rule| (rule.profile_id.is_none(), rule.position, rule.created_at));
    rules
}

/// The next free position inside one scope (global or a single profile).
fn next_position(rules: &[Rule], profile_id: Option<&str>) -> i64 {
    let max = rules
        .iter()
        .filter(|rule| {
            profile_id.map_or(rule.profile_id.is_none(), |id| {
                rule.profile_id.as_deref() == Some(id)
            })
        })
        .map(|rule| rule.position)
        .max();
    max.map_or(0, |position| position + 10)
}

/// First enabled rule that matches, preserving the given evaluation order.
fn test_rule_in(rules: &[Rule], domain: &str, process: Option<&str>) -> Option<Rule> {
    rules
        .iter()
        .filter(|rule| rule.enabled)
        .find(|rule| rule_matches(rule, domain, process))
        .cloned()
}

/// Delete a user rule; the store rejects built-in presets.
fn delete_user_rule(store: &Store, id: &str) -> Result<(), String> {
    if store.delete_rule(id).map_err(db_error)? {
        Ok(())
    } else {
        Err(format!("rule `{id}` not found"))
    }
}

/// Rules that apply to the given profile, in evaluation order.
#[tauri::command]
pub fn list_rules(
    state: State<'_, AppState>,
    profile_id: Option<String>,
) -> Result<Vec<RuleDto>, String> {
    state.with_store(|store| {
        let rules = store.rules().map_err(db_error)?;
        Ok(applicable_rules(&rules, profile_id.as_deref())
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
        let all = store.rules().map_err(db_error)?;
        let existing = if rule.id.is_empty() {
            None
        } else {
            all.iter()
                .find(|stored: &&Rule| stored.id == rule.id)
                .cloned()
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
                stored.position = next_position(&all, rule.profile_id.as_deref());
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
    state.with_store(|store| delete_user_rule(store, &id))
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
    profile_id: Option<String>,
) -> Result<Option<RuleDto>, String> {
    let domain = domain.trim().to_ascii_lowercase();
    if domain.is_empty() {
        return Err("enter a domain to test".to_string());
    }
    let rules = state.with_store(|store| {
        let all = store.rules().map_err(db_error)?;
        Ok(applicable_rules(&all, profile_id.as_deref()))
    })?;
    Ok(test_rule_in(&rules, &domain, process.as_deref()).map(|rule| RuleDto::from(&rule)))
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

// ---------------------------------------------------------------------------
// Logs
// ---------------------------------------------------------------------------

/// Recent daemon log lines, oldest first.
///
/// The journal of `delulu-vpnd` is readable by ordinary users, so the UI can
/// show the real tunnel log without root and without a new D-Bus method.
#[tauri::command]
pub async fn logs(limit: Option<usize>) -> Result<Vec<String>, String> {
    let limit = limit.unwrap_or(300).clamp(20, 2000);
    tauri::async_runtime::spawn_blocking(move || read_journal(limit))
        .await
        .map_err(|err| format!("не удалось дождаться журнала: {err}"))?
}

fn read_journal(limit: usize) -> Result<Vec<String>, String> {
    let output = std::process::Command::new("journalctl")
        .args([
            "-u",
            "delulu-vpnd",
            "-n",
            &limit.to_string(),
            "-o",
            "cat",
            "-q",
            "--no-pager",
        ])
        .output()
        .map_err(|err| format!("journalctl недоступен: {err}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("не удалось прочитать журнал: {}", stderr.trim()));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Ok(text
        .lines()
        .map(strip_ansi)
        .map(|line| line.trim_end().to_string())
        .filter(|line| !line.is_empty())
        .collect())
}

/// Drop the ANSI colour escapes sing-box writes into the journal.
fn strip_ansi(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(ch) = chars.next() {
        if ch != '\u{1b}' {
            out.push(ch);
            continue;
        }
        if chars.next() == Some('[') {
            for next in chars.by_ref() {
                if ('@'..='~').contains(&next) {
                    break;
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_profile(id: &str) -> Profile {
        Profile {
            id: id.into(),
            name: "Test".into(),
            host: "example.com".into(),
            port: 443,
            uuid_ref: format!("keyring:{id}"),
            sni: "example.com".into(),
            public_key: "pub".into(),
            short_id: "abcd".into(),
            flow: None,
            fingerprint: "chrome".into(),
            created_at: 1,
            updated_at: 1,
        }
    }

    fn sample_rule(id: &str, profile: Option<&str>, position: i64) -> Rule {
        typed_rule(
            id,
            profile,
            position,
            MatchType::Suffix,
            ".example",
            Action::Direct,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn typed_rule(
        id: &str,
        profile: Option<&str>,
        position: i64,
        match_type: MatchType,
        value: &str,
        action: Action,
    ) -> Rule {
        let mut rule = Rule::new(match_type, value, action);
        rule.id = id.into();
        rule.profile_id = profile.map(str::to_string);
        rule.position = position;
        rule.created_at = position;
        rule
    }

    #[test]
    fn applicable_rules_order_profile_before_global() {
        let rules = vec![
            sample_rule("global", None, 0),
            sample_rule("p1-late", Some("p1"), 20),
            sample_rule("other", Some("p2"), 5),
            sample_rule("p1-early", Some("p1"), 10),
        ];

        let ordered: Vec<String> = applicable_rules(&rules, Some("p1"))
            .into_iter()
            .map(|rule| rule.id)
            .collect();
        assert_eq!(ordered, vec!["p1-early", "p1-late", "global"]);

        let globals: Vec<String> = applicable_rules(&rules, None)
            .into_iter()
            .map(|rule| rule.id)
            .collect();
        assert_eq!(globals, vec!["global"]);
    }

    #[test]
    fn next_position_is_max_in_scope_plus_ten() {
        let rules = vec![
            sample_rule("global-a", None, 0),
            sample_rule("global-b", None, 20),
            sample_rule("profile", Some("p1"), 5),
        ];
        assert_eq!(next_position(&rules, None), 30);
        assert_eq!(next_position(&rules, Some("p1")), 15);
        assert_eq!(next_position(&rules, Some("p2")), 0);
    }

    #[test]
    fn system_rule_cannot_be_deleted_via_helper() {
        let store = Store::open_in_memory().unwrap();
        store.seed_builtins().unwrap();
        let system_id = store
            .rules()
            .unwrap()
            .into_iter()
            .find(|rule| rule.system)
            .unwrap()
            .id;

        assert!(delete_user_rule(&store, &system_id).is_err());
        assert!(store
            .rules()
            .unwrap()
            .iter()
            .any(|rule| rule.id == system_id));

        store.insert_rule(&sample_rule("user", None, 100)).unwrap();
        delete_user_rule(&store, "user").unwrap();
        assert!(!store.rules().unwrap().iter().any(|rule| rule.id == "user"));
    }

    #[test]
    fn test_rule_respects_scope_and_matchers() {
        let rules = vec![
            typed_rule(
                "global-suffix",
                None,
                0,
                MatchType::Suffix,
                ".ru",
                Action::Direct,
            ),
            typed_rule(
                "profile-exact",
                Some("p1"),
                0,
                MatchType::Domain,
                "example.ru",
                Action::Proxy,
            ),
            typed_rule(
                "global-keyword",
                None,
                10,
                MatchType::Keyword,
                "exam",
                Action::Block,
            ),
        ];

        let ordered = applicable_rules(&rules, Some("p1"));
        // The profile rule must win over the global suffix rule.
        assert_eq!(
            test_rule_in(&ordered, "example.ru", None).map(|rule| rule.id),
            Some("profile-exact".to_string())
        );
        assert_eq!(
            test_rule_in(&ordered, "other.ru", None).map(|rule| rule.id),
            Some("global-suffix".to_string())
        );
        assert_eq!(
            test_rule_in(&ordered, "exam.net", None).map(|rule| rule.id),
            Some("global-keyword".to_string())
        );
        assert!(test_rule_in(&ordered, "shop.net", None).is_none());

        // Exact matching does not match subdomains.
        let exact_only = vec![rules[1].clone()];
        assert!(test_rule_in(&exact_only, "sub.example.ru", None).is_none());
    }

    #[test]
    fn connect_requires_a_profile() {
        assert_eq!(
            resolve_profile_id(None, None).unwrap_err(),
            NO_PROFILE_MESSAGE
        );
        assert_eq!(
            resolve_profile_id(Some("   "), None).unwrap_err(),
            NO_PROFILE_MESSAGE
        );
        assert_eq!(
            resolve_profile_id(None, Some("active")).unwrap(),
            "active".to_string()
        );
        assert_eq!(
            resolve_profile_id(Some("explicit"), Some("active")).unwrap(),
            "explicit".to_string()
        );
    }

    #[test]
    fn active_profile_roundtrip() {
        let store = Store::open_in_memory().unwrap();
        store.insert_profile(&sample_profile("p1")).unwrap();
        assert_eq!(active_profile_id(&store), None);

        crate::state::set_active_profile(&store, Some("p1")).unwrap();
        assert_eq!(active_profile_id(&store).as_deref(), Some("p1"));

        crate::state::set_active_profile(&store, None).unwrap();
        assert_eq!(active_profile_id(&store), None);

        assert!(crate::state::set_active_profile(&store, Some("missing")).is_err());
    }

    #[test]
    fn ansi_escapes_are_stripped() {
        let line = "\u{1b}[36mINFO\u{1b}[0m [\u{1b}[38;5;81m42\u{1b}[0m 0ms] ok";
        assert_eq!(strip_ansi(line), "INFO [42 0ms] ok");
        assert_eq!(strip_ansi("plain"), "plain");
    }

    #[test]
    fn profile_name_is_validated() {
        assert_eq!(normalize_profile_name("  Home  ").unwrap(), "Home");
        assert!(normalize_profile_name("   ").is_err());
        assert!(normalize_profile_name(&"я".repeat(64)).is_ok());
        assert!(normalize_profile_name(&"я".repeat(65)).is_err());
    }
}

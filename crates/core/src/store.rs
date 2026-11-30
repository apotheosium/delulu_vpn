//! SQLite persistence for profiles, rules, settings and events.
//!
//! The daemon and the Tauri backend share this store. Schema changes are
//! versioned through `PRAGMA user_version` and applied in order.

use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::error::{Error, Result};
use crate::model::{Profile, Rule, Settings};

/// Ordered schema migrations. Index `n` upgrades the database from version
/// `n` to `n + 1`.
const MIGRATIONS: &[&str] = &["
CREATE TABLE profiles (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    host        TEXT NOT NULL,
    port        INTEGER NOT NULL,
    uuid_ref    TEXT NOT NULL,
    sni         TEXT NOT NULL,
    public_key  TEXT NOT NULL,
    short_id    TEXT NOT NULL DEFAULT '',
    flow        TEXT NULL,
    fingerprint TEXT NOT NULL DEFAULT 'chrome',
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL
);

CREATE TABLE rules (
    id          TEXT PRIMARY KEY,
    profile_id  TEXT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    position    INTEGER NOT NULL,
    enabled     INTEGER NOT NULL DEFAULT 1,
    match_type  TEXT NOT NULL,
    match_value TEXT NOT NULL,
    action      TEXT NOT NULL,
    note        TEXT NULL,
    system      INTEGER NOT NULL DEFAULT 0,
    created_at  INTEGER NOT NULL
);

CREATE TABLE rule_sets (
    id           TEXT PRIMARY KEY,
    name         TEXT NOT NULL,
    url          TEXT NOT NULL,
    format       TEXT NOT NULL,
    last_updated INTEGER NULL,
    enabled      INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE events (
    id      INTEGER PRIMARY KEY AUTOINCREMENT,
    ts      INTEGER NOT NULL,
    kind    TEXT NOT NULL,
    payload TEXT NOT NULL
);

CREATE INDEX idx_rules_position ON rules(position);
CREATE INDEX idx_rules_profile ON rules(profile_id);
CREATE INDEX idx_events_ts ON events(ts);
"];

/// A connection to the delulu SQLite database.
pub struct Store {
    conn: Connection,
}

type RawProfile = (
    String,
    String,
    String,
    i64,
    String,
    String,
    String,
    String,
    Option<String>,
    String,
    i64,
    i64,
);

type RawRule = (
    String,
    Option<String>,
    i64,
    bool,
    String,
    String,
    String,
    Option<String>,
    i64,
    bool,
);

impl Store {
    /// Open (or create) the database at `path`, creating parent directories.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|err| Error::Db(err.to_string()))?;
            }
        }
        let conn = Connection::open(path)?;
        let store = Self { conn };
        store.init()?;
        Ok(store)
    }

    /// Open a transient in-memory database, mainly for tests.
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        let store = Self { conn };
        store.init()?;
        Ok(store)
    }

    fn init(&self) -> Result<()> {
        self.conn.execute_batch(
            "PRAGMA journal_mode=WAL;\n\
             PRAGMA foreign_keys=ON;\n\
             PRAGMA busy_timeout=5000;",
        )?;
        self.migrate()
    }

    /// Apply pending migrations. Calling it again is a no-op.
    fn migrate(&self) -> Result<()> {
        let current: i64 = self
            .conn
            .pragma_query_value(None, "user_version", |row| row.get(0))?;
        let current = current.max(0) as usize;
        for (index, sql) in MIGRATIONS.iter().enumerate().skip(current) {
            self.conn.execute_batch(sql)?;
            let next = index + 1;
            self.conn
                .execute_batch(&format!("PRAGMA user_version = {next};"))?;
        }
        Ok(())
    }

    // ----- profiles -----

    /// Insert a new profile.
    pub fn insert_profile(&self, profile: &Profile) -> Result<()> {
        self.conn.execute(
            "INSERT INTO profiles (id, name, host, port, uuid_ref, sni, public_key, short_id, \
             flow, fingerprint, created_at, updated_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                profile.id,
                profile.name,
                profile.host,
                profile.port as i64,
                profile.uuid_ref,
                profile.sni,
                profile.public_key,
                profile.short_id,
                profile.flow,
                profile.fingerprint,
                profile.created_at,
                profile.updated_at,
            ],
        )?;
        Ok(())
    }

    /// Update an existing profile by id.
    pub fn update_profile(&self, profile: &Profile) -> Result<()> {
        self.conn.execute(
            "UPDATE profiles SET name = ?2, host = ?3, port = ?4, uuid_ref = ?5, sni = ?6, \
             public_key = ?7, short_id = ?8, flow = ?9, fingerprint = ?10, created_at = ?11, \
             updated_at = ?12 WHERE id = ?1",
            params![
                profile.id,
                profile.name,
                profile.host,
                profile.port as i64,
                profile.uuid_ref,
                profile.sni,
                profile.public_key,
                profile.short_id,
                profile.flow,
                profile.fingerprint,
                profile.created_at,
                profile.updated_at,
            ],
        )?;
        Ok(())
    }

    /// Delete a profile. Returns `false` when no such row existed.
    pub fn delete_profile(&self, id: &str) -> Result<bool> {
        let rows = self
            .conn
            .execute("DELETE FROM profiles WHERE id = ?1", [id])?;
        Ok(rows > 0)
    }

    /// Fetch a single profile by id.
    pub fn profile(&self, id: &str) -> Result<Option<Profile>> {
        let raw = self
            .conn
            .query_row(
                "SELECT id, name, host, port, uuid_ref, sni, public_key, short_id, flow, \
                 fingerprint, created_at, updated_at FROM profiles WHERE id = ?1",
                [id],
                raw_profile,
            )
            .optional()?;
        raw.map(profile_from_raw).transpose()
    }

    /// Fetch all profiles ordered by creation time.
    pub fn profiles(&self) -> Result<Vec<Profile>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, host, port, uuid_ref, sni, public_key, short_id, flow, \
             fingerprint, created_at, updated_at FROM profiles ORDER BY created_at, id",
        )?;
        let rows = stmt.query_map([], raw_profile)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(profile_from_raw(row?)?);
        }
        Ok(out)
    }

    // ----- rules -----

    /// Insert a new rule.
    pub fn insert_rule(&self, rule: &Rule) -> Result<()> {
        insert_rule_on(&self.conn, rule)
    }

    /// Update an existing rule by id.
    pub fn update_rule(&self, rule: &Rule) -> Result<()> {
        let match_type = enum_to_string(&rule.match_type)?;
        let action = enum_to_string(&rule.action)?;
        self.conn.execute(
            "UPDATE rules SET profile_id = ?2, position = ?3, enabled = ?4, match_type = ?5, \
             match_value = ?6, action = ?7, note = ?8, system = ?9, created_at = ?10 \
             WHERE id = ?1",
            params![
                rule.id,
                rule.profile_id,
                rule.position,
                rule.enabled,
                match_type,
                rule.match_value,
                action,
                rule.note,
                rule.system,
                rule.created_at,
            ],
        )?;
        Ok(())
    }

    /// Delete a rule. System rules cannot be deleted and return
    /// [`Error::InvalidRule`].
    pub fn delete_rule(&self, id: &str) -> Result<bool> {
        let system: Option<bool> = self
            .conn
            .query_row("SELECT system FROM rules WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .optional()?;
        match system {
            None => Ok(false),
            Some(true) => Err(Error::InvalidRule("system rule cannot be deleted".into())),
            Some(false) => {
                let rows = self.conn.execute("DELETE FROM rules WHERE id = ?1", [id])?;
                Ok(rows > 0)
            }
        }
    }

    /// Fetch all rules ordered by position and creation time.
    pub fn rules(&self) -> Result<Vec<Rule>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, profile_id, position, enabled, match_type, match_value, action, note, \
             created_at, system FROM rules ORDER BY position, created_at",
        )?;
        let rows = stmt.query_map([], raw_rule)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(rule_from_raw(row?)?);
        }
        Ok(out)
    }

    /// Fetch the rules that apply to a profile. `None` selects global rules
    /// (those without a profile id).
    pub fn rules_for_profile(&self, profile_id: Option<&str>) -> Result<Vec<Rule>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, profile_id, position, enabled, match_type, match_value, action, note, \
             created_at, system FROM rules WHERE profile_id IS ?1 \
             ORDER BY position, created_at",
        )?;
        let rows = stmt.query_map(params![profile_id], raw_rule)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(rule_from_raw(row?)?);
        }
        Ok(out)
    }

    /// Rewrite rule positions to match the given id order in one transaction.
    pub fn reorder_rules(&self, ids: &[String]) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        {
            let mut stmt = tx.prepare("UPDATE rules SET position = ?1 WHERE id = ?2")?;
            for (position, id) in ids.iter().enumerate() {
                stmt.execute(params![position as i64, id])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    // ----- settings -----

    /// Read a raw setting value.
    pub fn get_setting(&self, key: &str) -> Result<Option<String>> {
        let value = self
            .conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()?;
        Ok(value)
    }

    /// Write a raw setting value.
    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2) \
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// Load settings, filling missing fields with their serde defaults.
    pub fn settings(&self) -> Result<Settings> {
        let mut stmt = self.conn.prepare("SELECT key, value FROM settings")?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut map = serde_json::Map::new();
        for row in rows {
            let (key, value) = row?;
            let parsed = serde_json::from_str(&value)
                .unwrap_or_else(|_| serde_json::Value::String(value.clone()));
            map.insert(key, parsed);
        }
        serde_json::from_value(serde_json::Value::Object(map))
            .map_err(|err| Error::Db(err.to_string()))
    }

    /// Persist all settings fields as JSON-encoded values.
    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        let value = serde_json::to_value(settings).map_err(|err| Error::Db(err.to_string()))?;
        let map = match value {
            serde_json::Value::Object(map) => map,
            _ => return Err(Error::Db("settings did not serialize to an object".into())),
        };
        let tx = self.conn.unchecked_transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO settings (key, value) VALUES (?1, ?2) \
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            )?;
            for (key, value) in &map {
                stmt.execute(params![key, value.to_string()])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    // ----- events -----

    /// Append an event record.
    pub fn append_event(&self, ts: i64, kind: &str, payload: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO events (ts, kind, payload) VALUES (?1, ?2, ?3)",
            params![ts, kind, payload],
        )?;
        Ok(())
    }

    /// Delete events older than `before_ts`, returning the number removed.
    pub fn prune_events(&self, before_ts: i64) -> Result<usize> {
        let rows = self
            .conn
            .execute("DELETE FROM events WHERE ts < ?1", [before_ts])?;
        Ok(rows)
    }

    // ----- seeding -----

    /// Insert the built-in rules unless system rules already exist. Returns
    /// the number of rows inserted.
    pub fn seed_builtins(&self) -> Result<usize> {
        let existing: i64 =
            self.conn
                .query_row("SELECT COUNT(*) FROM rules WHERE system = 1", [], |row| {
                    row.get(0)
                })?;
        if existing > 0 {
            return Ok(0);
        }
        let rules = crate::config::builtin_rules();
        let tx = self.conn.unchecked_transaction()?;
        for rule in &rules {
            insert_rule_on(&tx, rule)?;
        }
        tx.commit()?;
        Ok(rules.len())
    }
}

fn insert_rule_on(conn: &Connection, rule: &Rule) -> Result<()> {
    let match_type = enum_to_string(&rule.match_type)?;
    let action = enum_to_string(&rule.action)?;
    conn.execute(
        "INSERT INTO rules (id, profile_id, position, enabled, match_type, match_value, action, \
         note, system, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            rule.id,
            rule.profile_id,
            rule.position,
            rule.enabled,
            match_type,
            rule.match_value,
            action,
            rule.note,
            rule.system,
            rule.created_at,
        ],
    )?;
    Ok(())
}

fn raw_profile(row: &Row<'_>) -> rusqlite::Result<RawProfile> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
        row.get(7)?,
        row.get(8)?,
        row.get(9)?,
        row.get(10)?,
        row.get(11)?,
    ))
}

fn profile_from_raw(raw: RawProfile) -> Result<Profile> {
    let (
        id,
        name,
        host,
        port,
        uuid_ref,
        sni,
        public_key,
        short_id,
        flow,
        fingerprint,
        created_at,
        updated_at,
    ) = raw;
    Ok(Profile {
        id,
        name,
        host,
        port: port as u16,
        uuid_ref,
        sni,
        public_key,
        short_id,
        flow,
        fingerprint,
        created_at,
        updated_at,
    })
}

fn raw_rule(row: &Row<'_>) -> rusqlite::Result<RawRule> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
        row.get(7)?,
        row.get(8)?,
        row.get(9)?,
    ))
}

fn rule_from_raw(raw: RawRule) -> Result<Rule> {
    let (
        id,
        profile_id,
        position,
        enabled,
        match_type,
        match_value,
        action,
        note,
        created_at,
        system,
    ) = raw;
    Ok(Rule {
        id,
        profile_id,
        position,
        enabled,
        match_type: enum_from_string(&match_type)?,
        match_value,
        action: enum_from_string(&action)?,
        note,
        created_at,
        system,
    })
}

fn enum_to_string<T: serde::Serialize>(value: &T) -> Result<String> {
    match serde_json::to_value(value).map_err(|err| Error::Db(err.to_string()))? {
        serde_json::Value::String(text) => Ok(text),
        other => Ok(other.to_string()),
    }
}

fn enum_from_string<T: serde::de::DeserializeOwned>(value: &str) -> Result<T> {
    serde_json::from_value(serde_json::Value::String(value.to_string()))
        .map_err(|err| Error::Db(err.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Action, MatchType};

    fn sample_profile(id: &str) -> Profile {
        Profile {
            id: id.into(),
            name: "Test".into(),
            host: "example.com".into(),
            port: 443,
            uuid_ref: "keyring:test".into(),
            sni: "example.com".into(),
            public_key: "pub".into(),
            short_id: "abcd".into(),
            flow: None,
            fingerprint: "chrome".into(),
            created_at: 1,
            updated_at: 1,
        }
    }

    fn sample_rule(id: &str, position: i64) -> Rule {
        let mut rule = Rule::new(MatchType::Suffix, ".example", Action::Direct);
        rule.id = id.into();
        rule.position = position;
        rule.created_at = position;
        rule
    }

    #[test]
    fn migrate_twice_is_noop() {
        let store = Store::open_in_memory().unwrap();
        let version: i64 = store
            .conn
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, MIGRATIONS.len() as i64);
        store.migrate().unwrap();
        let again: i64 = store
            .conn
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(again, version);
    }

    #[test]
    fn profile_crud_and_cascade() {
        let store = Store::open_in_memory().unwrap();
        let mut profile = sample_profile("p1");
        store.insert_profile(&profile).unwrap();
        assert_eq!(store.profile("p1").unwrap(), Some(profile.clone()));
        assert_eq!(store.profiles().unwrap().len(), 1);

        let mut rule = sample_rule("r1", 0);
        rule.profile_id = Some("p1".into());
        store.insert_rule(&rule).unwrap();

        profile.name = "Renamed".into();
        profile.updated_at = 2;
        store.update_profile(&profile).unwrap();
        assert_eq!(store.profile("p1").unwrap().unwrap().name, "Renamed");

        assert!(store.delete_profile("p1").unwrap());
        assert_eq!(store.profile("p1").unwrap(), None);
        assert!(store.rules().unwrap().is_empty());
        assert!(!store.delete_profile("p1").unwrap());
    }

    #[test]
    fn rules_ordered_and_reordered() {
        let store = Store::open_in_memory().unwrap();
        store.insert_rule(&sample_rule("a", 2)).unwrap();
        store.insert_rule(&sample_rule("b", 0)).unwrap();
        store.insert_rule(&sample_rule("c", 1)).unwrap();

        let ids: Vec<String> = store.rules().unwrap().into_iter().map(|r| r.id).collect();
        assert_eq!(ids, vec!["b", "c", "a"]);

        store
            .reorder_rules(&["a".into(), "b".into(), "c".into()])
            .unwrap();
        let rules = store.rules().unwrap();
        assert_eq!(
            rules
                .iter()
                .map(|r| (r.id.as_str(), r.position))
                .collect::<Vec<_>>(),
            vec![("a", 0), ("b", 1), ("c", 2)]
        );
    }

    #[test]
    fn system_rule_cannot_be_deleted() {
        let store = Store::open_in_memory().unwrap();
        store.seed_builtins().unwrap();
        let system = store
            .rules()
            .unwrap()
            .into_iter()
            .find(|r| r.system)
            .unwrap();
        let err = store.delete_rule(&system.id).unwrap_err();
        assert_eq!(
            err,
            Error::InvalidRule("system rule cannot be deleted".into())
        );
        assert!(store.rules().unwrap().iter().any(|r| r.id == system.id));
    }

    #[test]
    fn settings_roundtrip() {
        let store = Store::open_in_memory().unwrap();
        let settings = Settings {
            default_action: Action::Block,
            ipv6: true,
            dns_local: Some("9.9.9.9".into()),
            ..Settings::default()
        };
        store.save_settings(&settings).unwrap();
        assert_eq!(store.settings().unwrap(), settings);
        assert_eq!(
            store.get_setting("default_action").unwrap().as_deref(),
            Some("\"block\"")
        );
    }

    #[test]
    fn seed_builtins_idempotent() {
        let store = Store::open_in_memory().unwrap();
        let expected = crate::config::builtin_rules().len();
        assert_eq!(store.seed_builtins().unwrap(), expected);
        assert_eq!(store.seed_builtins().unwrap(), 0);
        assert_eq!(store.rules().unwrap().len(), expected);
    }

    #[test]
    fn events_append_and_prune() {
        let store = Store::open_in_memory().unwrap();
        store.append_event(10, "connected", "{}").unwrap();
        store.append_event(20, "disconnected", "{}").unwrap();
        store.append_event(30, "connected", "{}").unwrap();
        assert_eq!(store.prune_events(25).unwrap(), 2);
        let remaining: i64 = store
            .conn
            .query_row("SELECT COUNT(*) FROM events", [], |row| row.get(0))
            .unwrap();
        assert_eq!(remaining, 1);
        assert_eq!(store.prune_events(0).unwrap(), 0);
    }
}

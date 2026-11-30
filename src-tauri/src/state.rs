//! Shared application state: the SQLite store and the keyring service name.
//!
//! Store access is synchronous and always goes through [`AppState::with_store`],
//! which takes the mutex for the duration of a short closure. Commands that talk
//! to the daemon are async, but they never hold the lock across an `await`:
//! they read what they need, drop the guard, then await the D-Bus call.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use delulu_core::store::Store;

/// Keyring service under which all delulu secrets are stored.
pub const KEYRING_SERVICE: &str = "org.delulu.vpn";

/// Settings key holding the profile the tunnel should use by default.
pub const ACTIVE_PROFILE_KEY: &str = "active_profile_id";

/// Read the active profile id from the store. Empty means "no active profile".
pub fn active_profile_id(store: &Store) -> Option<String> {
    store
        .get_setting(ACTIVE_PROFILE_KEY)
        .ok()
        .flatten()
        .filter(|id| !id.is_empty())
}

/// Persist the active profile, rejecting ids that do not exist. `None` clears it.
pub fn set_active_profile(store: &Store, id: Option<&str>) -> Result<(), String> {
    let id = id.map(str::trim).filter(|id| !id.is_empty());
    match id {
        Some(id) => {
            let exists = store.profile(id).map_err(|err| err.to_string())?.is_some();
            if !exists {
                return Err(format!("profile `{id}` not found"));
            }
            store
                .set_setting(ACTIVE_PROFILE_KEY, id)
                .map_err(|err| err.to_string())
        }
        None => store
            .set_setting(ACTIVE_PROFILE_KEY, "")
            .map_err(|err| err.to_string()),
    }
}

/// State managed by Tauri and injected into commands.
pub struct AppState {
    /// SQLite database shared with the daemon.
    pub store: Mutex<Store>,
    /// Keyring service name; kept configurable so tests can isolate entries.
    pub keyring_service: String,
}

impl AppState {
    /// Open the database at the platform data directory and seed built-in rules.
    pub fn open() -> Result<Self, String> {
        let path = database_path()?;
        let store = Store::open(&path)
            .map_err(|err| format!("cannot open database {}: {err}", path.display()))?;
        store
            .seed_builtins()
            .map_err(|err| format!("cannot seed built-in rules: {err}"))?;
        Ok(Self {
            store: Mutex::new(store),
            keyring_service: KEYRING_SERVICE.to_string(),
        })
    }

    /// Lock the store and run `f` against it.
    ///
    /// The lock is released when the closure returns, so the result must not
    /// borrow from the store.
    pub fn with_store<T>(&self, f: impl FnOnce(&Store) -> Result<T, String>) -> Result<T, String> {
        let guard = self.lock_store()?;
        f(&guard)
    }

    fn lock_store(&self) -> Result<MutexGuard<'_, Store>, String> {
        self.store
            .lock()
            .map_err(|_| "database lock is poisoned; restart the application".to_string())
    }

    /// Store a secret in the keyring for `user`.
    pub fn keyring_set(&self, user: &str, secret: &str) -> Result<(), String> {
        let entry = self.keyring_entry(user)?;
        entry
            .set_password(secret)
            .map_err(|err| format!("cannot store secret in the keyring: {err}"))
    }

    /// Read a secret from the keyring. Missing entries are a readable error.
    pub fn keyring_get(&self, user: &str) -> Result<String, String> {
        let entry = self.keyring_entry(user)?;
        entry.get_password().map_err(|err| match err {
            keyring::Error::NoEntry => format!("no secret stored for profile {user}"),
            other => format!("cannot read secret from the keyring: {other}"),
        })
    }

    /// Delete a keyring entry. A missing entry is not an error.
    pub fn keyring_delete(&self, user: &str) -> Result<(), String> {
        let entry = self.keyring_entry(user)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(format!("cannot delete keyring entry: {err}")),
        }
    }

    fn keyring_entry(&self, user: &str) -> Result<keyring::Entry, String> {
        keyring::Entry::new(&self.keyring_service, user)
            .map_err(|err| format!("cannot open the keyring: {err}"))
    }
}

/// `$XDG_DATA_HOME/delulu-vpn/delulu.db` (or the platform equivalent).
pub fn database_path() -> Result<PathBuf, String> {
    let base =
        dirs::data_dir().ok_or_else(|| "cannot determine the user data directory".to_string())?;
    let dir = base.join("delulu-vpn");
    std::fs::create_dir_all(&dir)
        .map_err(|err| format!("cannot create {}: {err}", dir.display()))?;
    Ok(dir.join("delulu.db"))
}

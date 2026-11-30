//! D-Bus surface: `org.delulu.vpn.Manager` and polkit authorization.
//!
//! Every mutating method resolves the caller's unique bus name to a pid and
//! start time, then asks polkit (`org.freedesktop.PolicyKit1`) whether the
//! caller may run action `org.delulu.vpn.manage`. If polkit cannot be reached
//! the request is denied; there is no fail-open path.

use std::sync::Arc;

use tokio::sync::Mutex;
use zbus::message::Header;
use zbus::object_server::SignalEmitter;
use zbus::{interface, Connection};

use crate::polkit;
use crate::supervisor::{State, SuperError, Supervisor};

/// Bus name owned by the daemon.
pub const SERVICE_NAME: &str = "org.delulu.vpn";
/// Object path of the manager interface.
pub const OBJECT_PATH: &str = "/org/delulu/vpn";

/// Errors returned to D-Bus callers.
#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.delulu.vpn")]
pub enum DaemonError {
    /// Authorization failed or the polkit service was unavailable.
    NotAuthorized(String),
    /// The supplied config was rejected before it reached a process.
    InvalidConfig(String),
    /// Anything else (spawn, probe, firewall).
    Failed(String),
    #[zbus(error)]
    ZBus(zbus::Error),
}

impl From<SuperError> for DaemonError {
    fn from(err: SuperError) -> Self {
        match err {
            SuperError::Config(_) | SuperError::Check(_) => {
                DaemonError::InvalidConfig(err.to_string())
            }
            SuperError::Spawn(_) | SuperError::KillSwitch(_) | SuperError::Io(_) => {
                DaemonError::Failed(err.to_string())
            }
        }
    }
}

/// The exported manager object.
pub struct Manager {
    supervisor: Arc<Mutex<Supervisor>>,
}

impl Manager {
    /// Wrap a shared supervisor.
    pub fn new(supervisor: Arc<Mutex<Supervisor>>) -> Self {
        Self { supervisor }
    }
}

#[interface(name = "org.delulu.vpn.Manager")]
impl Manager {
    /// Validate, install and start a tunnel.
    async fn connect(
        &self,
        config_json: &str,
        kill_switch: bool,
        #[zbus(connection)] connection: &Connection,
        #[zbus(header)] header: Header<'_>,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> Result<String, DaemonError> {
        authorize(connection, &header).await?;
        let result = {
            let mut supervisor = self.supervisor.lock().await;
            supervisor.connect(config_json, kill_switch).await
        };
        finish(&self.supervisor, &emitter, result).await
    }

    /// Replace the config, restarting a running tunnel.
    async fn reload(
        &self,
        config_json: &str,
        #[zbus(connection)] connection: &Connection,
        #[zbus(header)] header: Header<'_>,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> Result<String, DaemonError> {
        authorize(connection, &header).await?;
        let result = {
            let mut supervisor = self.supervisor.lock().await;
            supervisor.reload(config_json).await
        };
        finish(&self.supervisor, &emitter, result).await
    }

    /// Stop the tunnel and drop the firewall rules.
    async fn disconnect(
        &self,
        #[zbus(connection)] connection: &Connection,
        #[zbus(header)] header: Header<'_>,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> Result<String, DaemonError> {
        authorize(connection, &header).await?;
        let result = {
            let mut supervisor = self.supervisor.lock().await;
            supervisor.disconnect().await
        };
        finish(&self.supervisor, &emitter, result).await
    }

    /// Enable or disable the nftables kill switch.
    async fn set_kill_switch(
        &self,
        enabled: bool,
        #[zbus(connection)] connection: &Connection,
        #[zbus(header)] header: Header<'_>,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> Result<String, DaemonError> {
        authorize(connection, &header).await?;
        let result = {
            let mut supervisor = self.supervisor.lock().await;
            supervisor.set_kill_switch(enabled).await
        };
        finish(&self.supervisor, &emitter, result).await
    }

    /// Read-only status. No authorization required.
    async fn status(&self) -> (String, u32, u64, String) {
        let supervisor = self.supervisor.lock().await;
        supervisor.status()
    }

    /// Emitted after every state transition.
    #[zbus(signal)]
    pub async fn state_changed(
        emitter: &SignalEmitter<'_>,
        state: &str,
        error: &str,
    ) -> zbus::Result<()>;
}

async fn finish(
    supervisor: &Arc<Mutex<Supervisor>>,
    emitter: &SignalEmitter<'_>,
    result: Result<State, SuperError>,
) -> Result<String, DaemonError> {
    let (state, error) = match &result {
        Ok(state) => (*state, String::new()),
        Err(_) => {
            let guard = supervisor.lock().await;
            (guard.state(), guard.last_error().to_string())
        }
    };
    if let Err(err) = emitter.state_changed(state.as_str(), &error).await {
        eprintln!("[{}] cannot emit StateChanged: {err}", log_stamp());
    }
    result
        .map(|state| state.as_str().to_string())
        .map_err(DaemonError::from)
}

async fn authorize(connection: &Connection, header: &Header<'_>) -> Result<(), DaemonError> {
    let Some(sender) = header.sender() else {
        return Err(DaemonError::NotAuthorized(
            "message has no sender".to_string(),
        ));
    };
    let pid = polkit::caller_pid(connection, sender.as_str())
        .await
        .map_err(DaemonError::NotAuthorized)?;
    let start_time = polkit::process_start_time(pid).map_err(DaemonError::NotAuthorized)?;

    match polkit::check_authorization(connection, polkit::POLKIT_ACTION, pid, start_time).await {
        Ok(true) => Ok(()),
        Ok(false) => Err(DaemonError::NotAuthorized(format!(
            "action {} is not authorized for pid {pid}",
            polkit::POLKIT_ACTION
        ))),
        Err(err) => {
            eprintln!("[{}] {err}; denying pid {pid}", log_stamp());
            Err(DaemonError::NotAuthorized(err))
        }
    }
}

fn log_stamp() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supervisor_errors_map_to_expected_names() {
        let invalid: DaemonError = SuperError::Check("boom".into()).into();
        assert!(matches!(invalid, DaemonError::InvalidConfig(_)));
        let failed: DaemonError = SuperError::Spawn("boom".into()).into();
        assert!(matches!(failed, DaemonError::Failed(_)));
    }
}
